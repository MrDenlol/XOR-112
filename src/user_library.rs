use super::*;
use std::path::Path;

impl Editor {
    pub(super) fn library_dir(&self) -> Option<PathBuf> {
        self.settings_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.join("library"))
    }
    pub(super) fn reload_library(&mut self) {
        self.user_library.clear();
        if let Some(dir) = self.library_dir() {
            if let Ok(files) = std::fs::read_dir(dir) {
                for file in files.flatten() {
                    let path = file.path();
                    if path.extension().is_some_and(|s| s == "binary") {
                        let name = path
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        self.user_library.push((name, path));
                    }
                }
                self.user_library.sort_by(|a, b| a.0.cmp(&b.0));
                if let Some(dir) = self.library_dir() {
                    if let Ok(bytes) = std::fs::read(dir.join("index.json")) {
                        if let Ok(order) = serde_json::from_slice::<Vec<(String, String)>>(&bytes) {
                            let mut ordered = Vec::new();
                            for (name, file) in order {
                                if let Some(i) = self.user_library.iter().position(|(_, p)| {
                                    p.file_name().is_some_and(|s| s == file.as_str())
                                }) {
                                    let (_, path) = self.user_library.remove(i);
                                    ordered.push((name, path));
                                }
                            }
                            ordered.append(&mut self.user_library);
                            self.user_library = ordered;
                        }
                    }
                }
            }
        }
    }
    pub(super) fn import_library_file(&mut self, path: &Path) -> Result<(), String> {
        let circuit = storage::load(path)?;
        if circuit.nodes.is_empty() || circuit.alu64.is_some() {
            return Err(tr("Нет редактируемых элементов для вставки").into());
        }
        let dir = self
            .library_dir()
            .ok_or(tr("Не найдена папка библиотеки"))?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let safe: String = stem
            .chars()
            .filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c))
            .take(80)
            .collect();
        let name = if safe.trim_matches([' ', '.']).is_empty() {
            "circuit"
        } else {
            safe.trim_matches([' ', '.'])
        };
        let mut target = dir.join(format!("{name}.binary"));
        let mut n = 2;
        while target.exists() {
            target = dir.join(format!("{name} ({n}).binary"));
            n += 1;
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        storage::save(&target, &circuit)?;
        self.reload_library();
        self.save_library_index()?;
        Ok(())
    }
    fn save_library_index(&self) -> Result<(), String> {
        use std::io::Write;
        let dir = self
            .library_dir()
            .ok_or(tr("Не найдена папка библиотеки"))?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let entries: Vec<_> = self
            .user_library
            .iter()
            .map(|(name, path)| {
                (
                    name.clone(),
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                )
            })
            .collect();
        let bytes = serde_json::to_vec_pretty(&entries).map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
        file.write_all(&bytes)
            .and_then(|_| file.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        file.persist(dir.join("index.json"))
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    pub(super) fn rename_library_entry(&mut self, path: &Path, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err(tr("Введите название от 1 до 80 символов").into());
        }
        let old = self.user_library.clone();
        let item = self
            .user_library
            .iter_mut()
            .find(|(_, p)| p == path)
            .ok_or(tr("Схема не найдена"))?;
        item.0 = name.into();
        if let Err(e) = self.save_library_index() {
            self.user_library = old;
            return Err(e);
        }
        Ok(())
    }
    pub(super) fn reorder_library_entry(&mut self, from: usize, to: usize) -> Result<(), String> {
        if from >= self.user_library.len() || to >= self.user_library.len() {
            return Ok(());
        }
        self.user_library.swap(from, to);
        if let Err(e) = self.save_library_index() {
            self.user_library.swap(from, to);
            return Err(e);
        }
        Ok(())
    }
    pub(super) fn delete_library_entry(&mut self, path: &Path) -> Result<(), String> {
        let i = self
            .user_library
            .iter()
            .position(|(_, p)| p == path)
            .ok_or(tr("Схема не найдена"))?;
        // Only the managed copy is removed; the originally imported file is untouched.
        let dir = self
            .library_dir()
            .ok_or(tr("Не найдена папка библиотеки"))?;
        if path.parent() != Some(dir.as_path()) {
            return Err(tr("Схема не найдена").into());
        }
        let trash = dir.join("deleted");
        std::fs::create_dir_all(&trash).map_err(|e| e.to_string())?;
        let mut destination = trash.join(path.file_name().unwrap());
        let mut n = 1;
        while destination.exists() {
            destination = trash.join(format!(
                "{n}-{}",
                path.file_name().unwrap().to_string_lossy()
            ));
            n += 1;
        }
        std::fs::rename(path, &destination).map_err(|e| e.to_string())?;
        let entry = self.user_library.remove(i);
        if let Err(e) = self.save_library_index() {
            self.user_library.insert(i, entry);
            std::fs::rename(&destination, path).map_err(|restore| format!("{e}; {restore}"))?;
            return Err(e);
        }
        self.custom_template = None;
        Ok(())
    }
    pub(super) fn user_library_controls(&mut self, ui: &mut egui::Ui) {
        if ui
            .add_sized(
                [ui.available_width(), 36.0],
                egui::Button::new(tr("Добавить свою схему…")).corner_radius(8),
            )
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new()
                .set_title(tr("Добавить свою схему…"))
                .add_filter(tr("Бинарная схема"), &["binary", "bin", "json"])
                .pick_file()
            {
                match self.import_library_file(&path) {
                    Ok(()) => self.message(tr("Схема сохранена в библиотеке"), false),
                    Err(e) => self.message(e, true),
                }
            }
        }
        for (index, (name, path)) in self.user_library.clone().into_iter().enumerate() {
            let mut insert = false;
            ui.push_id(&path, |ui| {
                ui.horizontal(|ui| {
                    let row = ui
                        .add_sized(
                            [
                                ui.available_width() - 32.0 - ui.spacing().item_spacing.x,
                                36.0,
                            ],
                            egui::Button::new(&name)
                                .truncate()
                                .sense(Sense::click_and_drag()),
                        )
                        .on_hover_text(&name);
                    insert = row.clicked();
                    row.dnd_set_drag_payload(path.clone());
                    if row.dnd_hover_payload::<PathBuf>().is_some() {
                        ui.painter().line_segment(
                            [row.rect.left_top(), row.rect.right_top()],
                            Stroke::new(2.0_f32, accent()),
                        );
                    }
                    if let Some(source) = row.dnd_release_payload::<PathBuf>() {
                        if let Some(from) = self
                            .user_library
                            .iter()
                            .position(|(_, p)| p == source.as_ref())
                        {
                            let old = self.user_library.clone();
                            let item = self.user_library.remove(from);
                            self.user_library.insert(index, item);
                            if let Err(e) = self.save_library_index() {
                                self.user_library = old;
                                self.message(e, true);
                            }
                        }
                    }
                    ui.menu_button("...", |ui| {
                        if ui.button(tr("Переименовать")).clicked() {
                            self.library_rename = Some((path.clone(), name.clone()));
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(index > 0, egui::Button::new(tr("Выше")))
                            .clicked()
                        {
                            if let Err(e) = self.reorder_library_entry(index, index - 1) {
                                self.message(e, true);
                            }
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(
                                index + 1 < self.user_library.len(),
                                egui::Button::new(tr("Ниже")),
                            )
                            .clicked()
                        {
                            if let Err(e) = self.reorder_library_entry(index, index + 1) {
                                self.message(e, true);
                            }
                            ui.close_menu();
                        }
                        if ui.button(tr("Удалить из библиотеки")).clicked() {
                            self.library_delete = Some(path.clone());
                            ui.close_menu();
                        }
                    });
                })
            });
            if insert {
                match storage::load(&path) {
                    Ok(c) => {
                        self.tools.placing = false;
                        self.custom_template = Some(Arc::new(c));
                        self.template = None;
                        self.tool = None;
                        self.pending_pin = None;
                        self.rewire = None;
                        self.message(tr("Нажмите на холст для вставки схемы"), false);
                    }
                    Err(e) => self.message(e, true),
                }
            }
        }
    }
    pub(super) fn library_dialogs(&mut self, ctx: &egui::Context) {
        if let Some((path, mut draft)) = self.library_rename.clone() {
            let mut close = false;
            egui::Window::new(tr("Переименовать схему"))
                .id(Id::new("rename_library"))
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut draft)
                            .char_limit(80)
                            .desired_width(280.0),
                    );
                    ui.horizontal(|ui| {
                        if ui.button(tr("Сохранить")).clicked() {
                            match self.rename_library_entry(&path, &draft) {
                                Ok(()) => close = true,
                                Err(e) => self.message(e, true),
                            }
                        }
                        if ui.button(tr("Отмена")).clicked() {
                            close = true;
                        }
                    });
                });
            self.library_rename = if close { None } else { Some((path, draft)) };
        }
        if let Some(path) = self.library_delete.clone() {
            let mut close = false;
            egui::Window::new(tr("Удалить из библиотеки"))
                .id(Id::new("delete_library"))
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    if let Some((name, _)) = self.user_library.iter().find(|(_, p)| *p == path) {
                        ui.label(name);
                    }
                    ui.label(tr("Исходный файл и уже вставленные элементы сохранятся."));
                    ui.horizontal(|ui| {
                        if ui.button(tr("Удалить")).clicked() {
                            match self.delete_library_entry(&path) {
                                Ok(()) => close = true,
                                Err(e) => self.message(e, true),
                            }
                        }
                        if ui.button(tr("Отмена")).clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.library_delete = None;
            }
        }
    }
}
