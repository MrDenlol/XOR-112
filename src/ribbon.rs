use super::*;
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Home,
    Logic,
    Settings,
}
impl Editor {
    pub(super) fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(workspace())
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(28., 28.), Sense::hover());
                    icons::logo(ui.painter(), rect, accent());
                    ui.add_space(6.);
                    ui.label(RichText::new("XOR-112").size(20.).strong());
                    ui.add_space(12.);
                    ui.separator();
                    ui.add_space(12.);
                    ui.label(
                        RichText::new(tr("Редактор логических схем"))
                            .size(13.)
                            .color(muted()),
                    );
                });
                ui.add_space(7.);
                ui.horizontal(|ui| {
                    for (tab, icon, label, width) in [
                        (Tab::Home, Icon::Home, tr("Главная"), 132.),
                        (Tab::Logic, Icon::Pulse, xor_112::logic::t("Логика","Logic"), 130.),
                        (Tab::Settings, Icon::Settings, tr("Настройки"), 150.),
                    ] {
                        if icons::tab(ui, icon, label, self.tab == tab, width).clicked() {
                            self.tab = tab;
                        }
                    }
                    if icons::tab(ui, Icon::Help, tr("Справка"), false, 132.)
                        .on_hover_text(tr("Сочетания клавиш — F1"))
                        .clicked()
                    {
                        self.help_open = true;
                    }
                });
                ui.add_space(4.);
                egui::Frame::new()
                    .fill(panel())
                    .corner_radius(13)
                    .stroke(Stroke::new(1.0_f32, border()))
                    .shadow(soft_shadow())
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        // Reserve a fixed gutter inside the content: showing the floating
                        // scrollbar must not animate the height of the canvas below it.
                        ui.spacing_mut().scroll.floating = true;
                        ui.spacing_mut().scroll.floating_allocated_width = 0.0;
                        ui.spacing_mut().scroll.floating_width = 7.0;
                        ui.spacing_mut().scroll.dormant_handle_opacity = 1.0;
                        ui.spacing_mut().scroll.active_handle_opacity = 1.0;
                        ui.spacing_mut().scroll.foreground_color = false;
                        ui.spacing_mut().scroll.bar_width = 7.0;
                        ui.spacing_mut().scroll.handle_min_length = 64.0;
                        ui.visuals_mut().widgets.inactive.bg_fill = accent().gamma_multiply(0.24);
                        ui.visuals_mut().widgets.hovered.bg_fill = accent().gamma_multiply(0.40);
                        ui.visuals_mut().widgets.active.bg_fill = accent().gamma_multiply(0.60);
                        egui::ScrollArea::horizontal()
                            .id_salt("ribbon_scroll")
                            .scroll_bar_visibility(
                                if ctx.input(|i| i.viewport().fullscreen == Some(true)) {
                                    egui::scroll_area::ScrollBarVisibility::AlwaysHidden
                                } else {
                                    egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
                                },
                            )
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = vec2(3., 3.);
                                ui.style_mut()
                                    .text_styles
                                    .insert(egui::TextStyle::Body, FontId::proportional(13.));
                                ui.horizontal_top(|ui| match self.tab {
                                    Tab::Home => {
                                        group(ui, 222., tr("Файл"), |ui| {
                                            ui.add_space(2.);
                                            self.file_buttons(ui);
                                        });
                                        divider(ui);
                                        group(ui, 392., tr("Редактирование"), |ui| {
                                            ui.add_space(2.);
                                            ui.horizontal(|ui| {
                                                if icons::command(
                                                    ui,
                                                    Icon::Undo,
                                                    tr("Отменить"),
                                                    tr("Отменить — Ctrl+Z"),
                                                    !self.undo.is_empty(),
                                                    58.,
                                                )
                                                .clicked()
                                                {
                                                    self.undo();
                                                }
                                                if icons::command(
                                                    ui,
                                                    Icon::Redo,
                                                    tr("Вернуть"),
                                                    tr("Повторить — Ctrl+Y"),
                                                    !self.redo.is_empty(),
                                                    58.,
                                                )
                                                .clicked()
                                                {
                                                    self.redo();
                                                }
                                                if icons::command(
                                                    ui,
                                                    Icon::Copy,
                                                    tr("Копировать"),
                                                    tr("Копировать — Ctrl+C"),
                                                    self.selected.is_some(),
                                                    58.,
                                                )
                                                .clicked()
                                                {
                                                    self.copy_selection(ctx);
                                                }
                                                if icons::command(
                                                    ui,
                                                    Icon::Paste,
                                                    tr("Вставить"),
                                                    tr("Вставить — Ctrl+V"),
                                                    true,
                                                    58.,
                                                )
                                                .clicked()
                                                {
                                                    self.paste_selection();
                                                }
                                                if icons::command(
                                                    ui,
                                                    Icon::Duplicate,
                                                    tr("Дублировать"),
                                                    tr("Дублировать — Ctrl+D"),
                                                    self.selected.is_some(),
                                                    78.,
                                                )
                                                .clicked()
                                                {
                                                    self.duplicate();
                                                }
                                                if icons::command(
                                                    ui,
                                                    Icon::Delete,
                                                    tr("Удалить"),
                                                    tr("Удалить — Delete"),
                                                    self.selected.is_some()
                                                        || self.selected_wire.is_some() || self.tools.selected.is_some(),
                                                    58.,
                                                )
                                                .clicked()
                                                {
                                                    self.delete();
                                                }
                                            });
                                        });
                                        divider(ui);
                                        group(ui, 84., tr("Проверка"), |ui| {
                                            ui.add_space(2.);
                                            ui.horizontal(|ui| {
                                                ui.add_space(13.);
                                                if icons::command(
                                                    ui,
                                                    Icon::Table,
                                                    tr("Таблица"),
                                                    tr("Таблица истинности"),
                                                    true,
                                                    58.,
                                                )
                                                .clicked()
                                                {
                                                    self.open_truth();
                                                }
                                            });
                                        });
                                        divider(ui);
                                        group(ui, 650., tr("Отображение"), |ui| {
                                            ui.horizontal_top(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.set_width(136.);
                                                    ribbon_checkbox(
                                                        ui,
                                                        &mut self.grid,
                                                        tr("Сетка"),
                                                    );
                                                    ui.add_enabled_ui(
                                                        self.circuit.alu64.is_none(),
                                                        |ui| {
                                                            ribbon_checkbox(
                                                                ui,
                                                                &mut self.snap,
                                                                tr("Привязка к сетке"),
                                                            );
                                                            ribbon_checkbox(
                                                                ui,
                                                                &mut self.show_frames,
                                                                tr("Рамки элементов"),
                                                            );
                                                        },
                                                    );
                                                });
                                                ui.vertical(|ui| {
                                                    ui.set_width(196.0);
                                                    ribbon_checkbox(
                                                        ui,
                                                        &mut self.orthogonal,
                                                        tr("Прямоугольные провода"),
                                                    );
                                                    ribbon_checkbox(
                                                        ui,
                                                        &mut self.animate_wires,
                                                        tr("Анимация проводов"),
                                                    );
                                                    ribbon_checkbox(ui,&mut self.minimap,tr("Мини-карта")).on_hover_text("Ctrl+Shift+M");
                                                });
                                                ui.vertical(|ui| {
                                                    ui.set_width(245.0);
                                                    ribbon_checkbox(
                                                        ui,
                                                        &mut self.hide_properties,
                                                        tr("Скрыть свойства"),
                                                    );
                                                    ribbon_checkbox(
                                                        ui,
                                                        &mut self.hide_library,
                                                        tr("Скрыть библиотеку элементов"),
                                                    );
                                                });
                                            });
                                        });
                                    }
                                    Tab::Logic => self.logic_commands(ui),
                                    Tab::Settings => {
                                        group(ui, 240., tr("Язык"), |ui| {
                                            ui.add_space(12.);
                                            ui.horizontal(|ui| {
                                                for (lang, name) in [
                                                    (Language::Russian, tr("Русский")),
                                                    (Language::English, "English"),
                                                ] {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(name)
                                                                .selected(self.language == lang)
                                                                .corner_radius(6),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.language = lang;
                                                        xor_112::i18n::set_language(lang);
                                                        ctx.request_repaint();
                                                    }
                                                }
                                            });
                                        });
                                        divider(ui);
                                        group(ui, 440., tr("Тема"), |ui| {
                                            ui.add_space(12.);
                                            ui.horizontal(|ui| {
                                                for (theme, name) in [
                                                    (Theme::Green, tr("Зелёная")),
                                                    (Theme::Blue, tr("Синяя")),
                                                    (Theme::Gray, tr("Серая")),
                                                ] {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(name)
                                                                .selected(self.theme == theme)
                                                                .corner_radius(6),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.theme = theme;
                                                        appearance::apply(ctx, theme);
                                                        ctx.request_repaint();
                                                    }
                                                }
                                                ui.add_space(10.);
                                                if ribbon_checkbox(
                                                    ui,
                                                    &mut self.dark,
                                                    tr("Тёмное оформление"),
                                                )
                                                .changed()
                                                {
                                                    appearance::set_dark(self.dark);
                                                    appearance::apply(ctx, self.theme);
                                                    ctx.request_repaint();
                                                }
                                            });
                                        });
                                        divider(ui);
                                        group(ui,300.,tr("Восстановление"),|ui| {
                                            ui.add_space(4.);
                                            ribbon_checkbox(ui,&mut self.autosave,tr("Автосохранение копии")).on_hover_text(tr("Исходный файл изменяется только при ручном сохранении."));
                                            ui.add_space(5.);
                                            ui.add_enabled_ui(self.autosave, |ui| {ui.horizontal(|ui|{
                                                for seconds in [10,30,60] {
                                                    let chosen=self.interval==seconds;
                                                    if ui.add_sized([72.,28.],egui::Button::new(format!("{} {}",seconds,tr("сек.")))
                                                        .selected(chosen).corner_radius(6)
                                                        .stroke(Stroke::new(1_f32, if chosen {accent()} else {ui.visuals().widgets.inactive.bg_stroke.color}))).clicked(){
                                                        self.interval=seconds;
                                                    }
                                                }
                                            });});
                                        });
                                    }
                                });
                                ui.add_space(10.0);
                            });
                    });
            });
    }
    fn file_buttons(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if icons::command(
                ui,
                Icon::New,
                tr("Создать"),
                tr("Новая схема — Ctrl+N"),
                true,
                58.,
            )
            .clicked()
            {
                self.request(Action::New);
            }
            if icons::command(
                ui,
                Icon::Open,
                tr("Открыть"),
                tr("Загрузить схему — Ctrl+O"),
                true,
                58.,
            )
            .clicked()
            {
                self.request(Action::Open);
            }
            if icons::command(
                ui,
                Icon::Save,
                tr("Сохранить"),
                tr("Сохранить — Ctrl+S"),
                true,
                64.,
            )
            .clicked()
            {
                self.save(false);
            }
            let more = icons::button(ui, Icon::More, tr("Ещё: сохранить как и примеры"), true);
            let popup = ui.make_persistent_id("file_more");
            if more.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup));
            }
            egui::popup_below_widget(
                ui,
                popup,
                &more,
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_min_width(235.);
                    if ui.button(tr("Сохранить как…")).clicked() {
                        ui.memory_mut(|m| m.close_popup());
                        self.save(true);
                    }
                    if ui
                        .button(xor_112::logic::t(
                            "Сохранить как BIN (.bin)…",
                            "Save as BIN (.bin)…",
                        ))
                        .clicked()
                    {
                        ui.memory_mut(|m| m.close_popup());
                        self.save_format(true, Some("bin"));
                    }
                    if ui
                        .button(xor_112::logic::t(
                            "Экспорт Verilog (.v)…",
                            "Export Verilog (.v)…",
                        ))
                        .clicked()
                    {
                        ui.memory_mut(|m| m.close_popup());
                        self.export_verilog();
                    }
                    for (label, whole) in [
                        ("Сохранить PNG: вся схема…", true),
                        ("Сохранить PNG: видимая область…", false),
                    ] {
                        if ui.button(tr(label)).clicked() {
                            ui.memory_mut(|m| m.close_popup());
                            self.export_png(whole);
                        }
                    }
                    ui.separator();
                    for (label, action) in [
                        (tr("Пример: полусумматор"), Action::Half),
                        (tr("Пример: полный сумматор"), Action::Full),
                        (
                            tr("Пример: большинство от трёх переменных"),
                            Action::Majority,
                        ),
                        (tr("Пример: мультиплексор на 8 входов"), Action::Mux8),
                        (tr("Пример: АЛУ — 32 бита"), Action::Alu32),
                        (tr("Пример: АЛУ — 64 бита"), Action::Alu64),
                    ] {
                        if ui.button(label).clicked() {
                            ui.memory_mut(|m| m.close_popup());
                            self.request(action);
                        }
                    }
                },
            );
        });
    }
}
pub(super) fn group(ui: &mut egui::Ui, width: f32, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.allocate_ui_with_layout(
            vec2(width, 64.),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_height(64.0);
                body(ui);
            },
        );
        ribbon_caption(ui, title, width);
    });
}
pub(super) fn divider(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(8., 84.), Sense::hover());
    ui.painter().line_segment(
        [r.center_top(), r.center_bottom()],
        Stroke::new(1.0_f32, border()),
    );
}

/// Keep each indicator opaque. Rounded translucent rectangles can leave a
/// visible seam across an empty checkbox at fractional display scales.
fn ribbon_checkbox(ui: &mut egui::Ui, value: &mut bool, label: &str) -> egui::Response {
    let spacing = ui.spacing();
    let icon = spacing.icon_width;
    let gap = spacing.icon_spacing;
    let text = egui::RichText::new(label).color(ink());
    let text = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let size = vec2(
        icon + gap + text.size().x,
        text.size().y.max(icon).max(ui.spacing().interact_size.y),
    );
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, label)
    });
    if ui.is_rect_visible(rect) {
        let center = rect.left_center() + vec2(icon * 0.5, 0.);
        let radius = icon * 0.5;
        let active =
            response.hovered() || response.has_focus() || response.is_pointer_button_down_on();
        let outer = if active {
            accent()
        } else {
            panel().lerp_to_gamma(accent(), 0.39)
        };
        let face = panel().lerp_to_gamma(
            accent(),
            if active {
                0.24
            } else if *value {
                0.18
            } else {
                0.08
            },
        );
        let painter = ui.painter();
        painter.circle_filled(center, radius, outer);
        painter.circle_filled(center, radius - 1., face);
        if *value {
            painter.add(egui::Shape::line(
                vec![
                    center + vec2(-0.54, -0.02) * radius,
                    center + vec2(-0.11, 0.42) * radius,
                    center + vec2(0.56, -0.48) * radius,
                ],
                Stroke::new(1.5_f32, accent()),
            ));
        }
        let text_pos = rect.left_center() + vec2(icon + gap, -text.size().y * 0.5);
        painter.galley(text_pos, text, ink());
    }
    response
}
