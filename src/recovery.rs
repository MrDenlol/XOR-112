use super::*;
use std::{
    fs::{self, File},
    path::Path,
    thread::JoinHandle,
    time::{Duration, Instant},
};

// One locked slot per document. A process crash releases its OS lock but
// leaves the last atomically committed .binary file available for recovery.
struct Slot {
    path: PathBuf,
    lock: File,
}
impl Slot {
    fn claim(path: PathBuf) -> Option<Self> {
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))
            .ok()?;
        lock.try_lock().ok()?;
        Some(Self { path, lock })
    }
    fn create(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let temp = tempfile::Builder::new()
            .prefix("edit-")
            .suffix(".lock")
            .tempfile_in(dir)
            .map_err(|e| e.to_string())?;
        let (lock, name) = temp.keep().map_err(|e| e.to_string())?;
        lock.try_lock().map_err(|e| e.to_string())?;
        Ok(Self {
            path: name.with_extension("binary"),
            lock,
        })
    }
    fn remove(self) -> std::io::Result<()> {
        if let Err(e) = fs::remove_file(&self.path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e);
            }
        }
        drop(self.lock);
        let _ = fs::remove_file(self.path.with_extension("lock"));
        Ok(())
    }
}
#[derive(Default)]
pub(super) struct Recovery {
    active: Option<Slot>,
    offer: Option<(Slot, Circuit)>,
    writer: Option<JoinHandle<Result<(), String>>>,
    pub(super) changed: bool,
    since: Option<Instant>,
}
impl Recovery {
    pub(super) fn has_offer(&self) -> bool {
        self.offer.is_some()
    }
    fn finish(&mut self) -> Result<(), String> {
        if let Some(handle) = self.writer.take() {
            return handle
                .join()
                .unwrap_or_else(|_| Err(tr("Ошибка автосохранения").into()));
        }
        Ok(())
    }
}
impl Drop for Recovery {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}
impl Editor {
    fn recovery_dir(&self) -> Option<PathBuf> {
        self.settings_path
            .as_ref()?
            .parent()
            .map(|p| p.join("recovery"))
    }
    pub(super) fn find_recovery(&mut self) {
        let Some(dir) = self.recovery_dir() else {
            return;
        };
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter(|e| {
                e.file_type().is_ok_and(|f| f.is_file())
                    && e.file_name().to_string_lossy().starts_with("edit-")
                    && e.path().extension().is_some_and(|s| s == "binary")
            })
            .collect();
        files.sort_by_key(|e| std::cmp::Reverse(e.metadata().and_then(|m| m.modified()).ok()));
        for e in files {
            let Some(slot) = Slot::claim(e.path()) else {
                continue;
            };
            if let Ok(c) = storage::load(&slot.path) {
                self.recovery.offer = Some((slot, c));
                return;
            }
            self.message(tr("Не удалось прочитать резервную копию"), true);
        }
    }
    pub(super) fn discard_snapshot(&mut self) {
        let _ = self.recovery.finish();
        self.recovery.changed = false;
        self.recovery.since = None;
        if let Some(slot) = self.recovery.active.take() {
            if slot.remove().is_err() {
                self.message(tr("Не удалось удалить резервную копию"), true);
            }
        }
    }
    fn restore_snapshot(&mut self) {
        if let Some((slot, c)) = self.recovery.offer.take() {
            self.replace(c, None);
            self.recovery.active = Some(slot);
            // There is no saved document associated with a recovered copy.
            self.saved.version = 0;
            self.dirty_cache.set(Some(true));
            self.message(
                tr("Копия восстановлена. Сохраните её в отдельный файл."),
                false,
            );
        }
    }
    pub(super) fn recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some((_, c)) = self.recovery.offer.as_ref() else {
            return;
        };
        let mut choice = 0;
        let modal = egui::Modal::new(Id::new("recover_document")).show(ctx, |ui| {
            ui.set_width(410.);
            ui.heading(tr("Найдена несохранённая схема"));
            ui.label(RichText::new(&c.title).color(accent()).strong());
            ui.label(tr(
                "Открыть резервную копию? Исходный файл останется без изменений.",
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Восстановить")).clicked() {
                    choice = 1;
                }
                if ui.button(tr("Позже")).clicked() {
                    choice = 2;
                }
                if ui.button(tr("Удалить копию")).clicked() {
                    choice = 3;
                }
            });
        });
        match choice {
            1 => self.restore_snapshot(),
            3 => {
                let (slot, _) = self.recovery.offer.take().unwrap();
                if slot.remove().is_ok() {
                    self.find_recovery();
                } else {
                    self.message(tr("Не удалось удалить резервную копию"), true);
                }
            }
            _ if choice == 2 || modal.should_close() => self.recovery.offer = None,
            _ => {}
        }
    }
    fn spawn_snapshot(&mut self, dir: &Path) -> Result<(), String> {
        if self.recovery.active.is_none() {
            self.recovery.active = Some(Slot::create(dir)?);
        }
        let path = self.recovery.active.as_ref().unwrap().path.clone();
        let data = self.circuit.clone();
        let lang = self.language;
        self.recovery.writer = Some(
            std::thread::Builder::new()
                .name("xor-recovery".into())
                .spawn(move || {
                    xor_112::i18n::set_language(lang);
                    storage::save(&path, &data)
                })
                .map_err(|e| e.to_string())?,
        );
        Ok(())
    }
    pub(super) fn autosave_tick(&mut self, ctx: &egui::Context) {
        if self.settings_path.is_none() {
            return;
        }
        if let Some(handle) = &self.recovery.writer {
            if !handle.is_finished() {
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
            if let Err(e) = self.recovery.finish() {
                self.message(format!("{}: {}", tr("Ошибка автосохранения"), e), true);
                self.recovery.changed = true;
            }
        }
        if !self.dirty() {
            if self.recovery.active.is_some() || self.recovery.changed {
                self.discard_snapshot();
            }
            return;
        }
        if !self.autosave || !self.recovery.changed || self.allow_close {
            return;
        }
        let since = *self.recovery.since.get_or_insert_with(Instant::now);
        let wait = Duration::from_secs(self.interval).saturating_sub(since.elapsed());
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        if self.drag_node.is_some()
            || self.wire_drag.is_some()
            || ctx.input(|i| i.pointer.primary_down())
        {
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }
        let Some(dir) = self.recovery_dir() else {
            return;
        };
        match self.spawn_snapshot(&dir) {
            Ok(()) => {
                self.recovery.changed = false;
                self.recovery.since = None;
                ctx.request_repaint_after(Duration::from_millis(250));
            }
            Err(e) => {
                self.message(format!("{}: {}", tr("Ошибка автосохранения"), e), true);
                self.recovery.since = Some(Instant::now());
                ctx.request_repaint_after(Duration::from_secs(self.interval));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v250_recovery_preserves_original_and_ignores_live_windows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let file = dir.path().join("untouched.binary");
        let ctx = egui::Context::default();
        let mut a = Editor::from_context(&ctx);
        a.settings_path = Some(path.clone());
        a.path = Some(file.clone());
        storage::save(&file, &a.circuit).unwrap();
        a.checkpoint();
        a.circuit.title = "Рабочая копия".into();
        a.autosave_tick(&ctx);
        assert!(a.recovery.writer.is_none());
        a.recovery.since = Some(Instant::now() - Duration::from_secs(31));
        a.autosave_tick(&ctx);
        a.recovery.finish().unwrap();
        let copy = a.recovery.active.as_ref().unwrap().path.clone();
        assert_eq!(storage::load(&copy).unwrap(), a.circuit);
        assert_eq!(storage::load(&file).unwrap(), a.saved);
        let mut b = Editor::from_context(&ctx);
        b.settings_path = Some(path);
        b.find_recovery();
        assert!(!b.recovery.has_offer());
        drop(a);
        b.find_recovery();
        assert!(b.recovery.has_offer());
        b.restore_snapshot();
        assert_eq!(b.circuit.title, "Рабочая копия");
        assert!(b.dirty() && b.path.is_none() && copy.is_file());
        b.path = Some(dir.path().join("restored.binary"));
        assert!(b.save(false));
        assert!(!b.dirty() && !copy.exists());
        assert_ne!(storage::load(&file).unwrap(), b.circuit);
    }
    #[test]
    fn v250_autosave_off_and_discard_during_write() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut a = Editor::from_context(&ctx);
        a.settings_path = Some(dir.path().join("settings.json"));
        a.autosave = false;
        a.interval = 0;
        a.checkpoint();
        a.circuit.title = "edited".into();
        a.autosave_tick(&ctx);
        assert!(a.recovery.active.is_none());
        a.autosave = true;
        a.autosave_tick(&ctx);
        let copy = a.recovery.active.as_ref().unwrap().path.clone();
        a.perform(Action::New);
        assert!(!copy.exists());
        assert!(a.recovery.active.is_none() && a.recovery.writer.is_none());
    }
}
