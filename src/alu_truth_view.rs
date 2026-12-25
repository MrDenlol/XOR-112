use super::*;
use xor_112::{
    alu64::{parse_word, Operation, Word64},
    alu_table::{mask, Address, Engine, Row, FLAGS},
    logic::t,
};
pub(super) struct View {
    engine: Engine,
    rows: Vec<Row>,
    a: String,
    b: String,
    op: Option<u8>,
    selected: usize,
    full: bool,
    invalid: bool,
}
fn code(op: u8) -> String {
    let label = Operation::ALL
        .get(op as usize)
        .map(|k| k.title())
        .unwrap_or("BAD_OP");
    format!("{op:03b}  {label}")
}
fn parse(s: &str, n: usize) -> Option<u64> {
    if s.chars().filter(|v| !v.is_ascii_whitespace()).count() > n {
        return None;
    }
    parse_word(s).map(|v| v.0)
}
fn field(ui: &mut egui::Ui, label: &str, s: &mut String, n: usize) {
    let valid = parse(s, n).is_some();
    ui.label(
        RichText::new(label)
            .strong()
            .color(if valid { ink() } else { error() }),
    );
    let w = ui.available_width();
    ui.add_sized(
        [w, 30.],
        egui::TextEdit::singleline(s)
            .font(FontId::monospace(13.))
            .vertical_align(egui::Align::Center)
            .margin(egui::Margin::symmetric(10, 4))
            .char_limit(96),
    );
}
fn action(label: &str) -> egui::Button<'_> {
    let fg = if is_dark() {
        Color32::from_rgb(15, 24, 30)
    } else {
        Color32::WHITE
    };
    egui::Button::new(RichText::new(label).color(fg).strong())
        .fill(accent())
        .stroke(Stroke::NONE)
        .corner_radius(8)
}

fn arrow(ui: &mut egui::Ui, back: bool, enabled: bool) -> bool {
    let label = if back {
        t("Предыдущие строки", "Previous rows")
    } else {
        t("Следующие строки", "Next rows")
    };
    let response = ui.add_enabled(enabled, egui::Button::new("").min_size(vec2(38., 30.)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let center = response.rect.center();
    let dir = if back { -1. } else { 1. };
    let stroke = Stroke::new(
        1.8_f32,
        if enabled {
            accent()
        } else {
            muted().gamma_multiply(0.45)
        },
    );
    // A real path stays visible even on systems without arrow glyphs.
    let tip = center + vec2(dir * 6.5, 0.);
    ui.painter()
        .line_segment([center - vec2(dir * 6.5, 0.), tip], stroke);
    ui.painter().add(egui::Shape::line(
        vec![
            center + vec2(dir * 0.8, -5.7),
            tip,
            center + vec2(dir * 0.8, 5.7),
        ],
        stroke,
    ));
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::new(("page_arrow", back)), center));
    response.on_hover_text(label).clicked()
}

fn tag(ui: &mut egui::Ui, label: &str, color: Color32, emphasis: bool) {
    egui::Frame::new()
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .fill(if emphasis {
            color.gamma_multiply(0.12)
        } else {
            workspace()
        })
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(12.).color(color).strong());
        });
}

fn grouped_word(value: u64, bits: usize) -> String {
    let binary = format!("{value:0bits$b}");
    let mut text = String::with_capacity(bits + bits / 8);
    for (i, c) in binary.chars().enumerate() {
        if i != 0 && (bits - i) % 8 == 0 {
            text.push(' ');
        }
        text.push(c);
    }
    text
}

fn flag_hint(i: usize) -> &'static str {
    [
        t("Перенос", "Carry"),
        t("Заём", "Borrow"),
        t("Переполнение", "Overflow"),
        t("Деление на ноль", "Division by zero"),
        t("Недопустимый код операции", "Invalid operation code"),
        t("Результат действителен", "Valid result"),
    ][i]
}

impl View {
    pub(super) fn new(c: &Circuit) -> Result<Self, String> {
        let engine = Engine::new(c)?;
        let current = engine.current;
        let mut v = Self {
            engine,
            rows: vec![],
            a: String::new(),
            b: String::new(),
            op: None,
            selected: 0,
            full: false,
            invalid: false,
        };
        v.jump(Address { op: 0, ..current });
        v.selected = current.op as usize;
        Ok(v)
    }
    fn jump(&mut self, mut first: Address) {
        if let Some(op) = self.op {
            first.op = op
        }
        self.rows = self.engine.page(first, self.op.is_some());
        self.a = format!("{:b}", first.a);
        self.b = format!("{:b}", first.b);
        self.selected = 0;
        self.invalid = false
    }
    fn navigate(&mut self, back: bool) {
        let mut a = self.rows[0].input;
        for _ in 0..64 {
            if let Some(next) = a.step(self.engine.bits, self.op.is_some(), back) {
                a = next
            } else {
                break;
            }
        }
        self.jump(a)
    }
    fn controls(&mut self, ui: &mut egui::Ui) {
        let n = self.engine.bits;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 255.) * 0.5;
            for (name, value) in [("A", &mut self.a), ("B", &mut self.b)] {
                ui.allocate_ui_with_layout(
                    vec2(w, 32.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| field(ui, name, value, n),
                );
            }
            if ui
                .add_sized([98., 32.], action(t("Перейти", "Go")))
                .clicked()
                || ui.input(|i| i.key_pressed(Key::Enter))
            {
                self.go()
            }
            if ui
                .add_sized(
                    [128., 32.],
                    egui::Button::new(t("Входы схемы", "Circuit inputs")),
                )
                .clicked()
            {
                let current = self.engine.current;
                self.op = None;
                self.jump(Address { op: 0, ..current });
                self.selected = current.op as usize;
            }
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 30.;
            let previous = self.op;
            egui::ComboBox::from_id_salt("alu_page_op")
                .width(176.)
                .selected_text(
                    self.op
                        .map(code)
                        .unwrap_or_else(|| t("Все операции", "All operations").into()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.op, None, t("Все операции", "All operations"));
                    for i in 0..8 {
                        ui.selectable_value(&mut self.op, Some(i), code(i));
                    }
                });
            if previous != self.op {
                self.go();
                if self.invalid {
                    self.op = previous;
                }
            }
            ui.add_space(6.);
            ui.checkbox(&mut self.full, t("Все разряды", "All bits"))
                .on_hover_text(t(
                    "Показать все биты, включая ведущие нули",
                    "Show every bit, including leading zeros",
                ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.;
                let fixed = self.op.is_some();
                let can_back = self.rows[0].input.step(n, fixed, true).is_some();
                let can_forward = self
                    .rows
                    .last()
                    .unwrap()
                    .input
                    .step(n, fixed, false)
                    .is_some();
                if ui
                    .add_sized([82., 30.], egui::Button::new(t("Конец", "Last")))
                    .clicked()
                {
                    let mut last = Address {
                        a: mask(n),
                        b: mask(n),
                        op: self.op.unwrap_or(7),
                    };
                    for _ in 1..64 {
                        if let Some(prev) = last.step(n, fixed, true) {
                            last = prev
                        } else {
                            break;
                        }
                    }
                    self.jump(last)
                }
                if arrow(ui, false, can_forward) {
                    self.navigate(false)
                }
                if arrow(ui, true, can_back) {
                    self.navigate(true)
                }
                if ui
                    .add_sized([82., 30.], egui::Button::new(t("Начало", "First")))
                    .clicked()
                {
                    self.jump(Address::default())
                }
            });
        });
    }
    fn go(&mut self) {
        let n = self.engine.bits;
        if let Some((a, b)) = parse(&self.a, n).zip(parse(&self.b, n)) {
            self.jump(Address { a, b, op: 0 })
        } else {
            self.invalid = true
        }
    }
    fn grid(&mut self, ui: &mut egui::Ui) {
        let n = self.engine.bits;
        let width = (ui.available_width() - 16.).floor();
        // Keep columns stable across pages, regardless of the current values.
        let word = ((width - 262.) / 5.).floor().max(88.);
        let word = if self.full {
            word.max(n as f32 * 8. + 22.)
        } else {
            word
        };
        let widths = [word, word, 122., word, word, word, 140.];
        let width = widths.iter().sum::<f32>();
        let rows_visible = ((ui.ctx().screen_rect().height() - 401.) / 32.)
            .floor()
            .clamp(5., 20.);
        let h = rows_visible * 32. - 2.;
        let address = self.rows[0].input;
        egui::ScrollArea::horizontal()
            .id_salt(("alu_cols", self.full))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.set_width(width + 14.);
                ui.spacing_mut().item_spacing = vec2(0., 2.);
                let (header, _) = ui.allocate_exact_size(vec2(width, 34.), Sense::hover());
                ui.painter()
                    .rect_filled(header, 7., tint(Color32::from_rgb(233, 242, 236)));
                let mut x = header.left();
                for (j, ((name, hint), w)) in [
                    ("A", t("Первый операнд", "First operand")),
                    ("B", t("Второй операнд", "Second operand")),
                    ("OP", t("Код операции", "Operation code")),
                    ("R", t("Результат", "Result")),
                    ("HI", t("Старшие биты", "High word")),
                    ("REM", t("Остаток", "Remainder")),
                    (
                        t("Флаги", "Flags"),
                        "CARRY   BORROW   OVERFLOW   DIV0   BAD_OP   VALID",
                    ),
                ]
                .into_iter()
                .zip(widths)
                .enumerate()
                {
                    let cell = Rect::from_min_size(pos2(x, header.top()), vec2(w, 34.));
                    ui.painter().text(
                        cell.center(),
                        Align2::CENTER_CENTER,
                        name,
                        FontId::proportional(14.),
                        if j == 3 { accent() } else { ink() },
                    );
                    ui.interact(cell, ui.id().with(("head", j)), Sense::hover())
                        .on_hover_text(hint);
                    if j > 0 {
                        ui.painter().vline(
                            x,
                            header.top() + 8. ..=header.bottom() - 8.,
                            Stroke::new(1.0_f32, accent().gamma_multiply(0.18)),
                        );
                    }
                    x += w;
                }
                egui::ScrollArea::vertical()
                    .id_salt(("alu_rows", address.a, address.b, address.op, self.op))
                    .max_height(h)
                    .min_scrolled_height(h)
                    .auto_shrink([false, false])
                    .show_rows(ui, 30., self.rows.len(), |ui, range| {
                        for i in range {
                            let r = self.rows[i];
                            let (rect, response) =
                                ui.allocate_exact_size(vec2(width, 30.), Sense::click());
                            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if response.clicked() {
                                self.selected = i
                            }
                            let selected = self.selected == i;
                            let p = ui.painter();
                            if selected || response.hovered() || i % 2 == 1 {
                                let fill = if selected {
                                    accent().gamma_multiply(0.14)
                                } else if response.hovered() {
                                    accent().gamma_multiply(0.07)
                                } else {
                                    workspace()
                                };
                                p.rect_filled(rect, 6., fill);
                            }
                            if selected {
                                p.rect_filled(
                                    Rect::from_min_size(
                                        rect.left_top() + vec2(1., 4.),
                                        vec2(3., 22.),
                                    ),
                                    2.,
                                    accent(),
                                );
                                p.rect_stroke(
                                    rect,
                                    6.,
                                    Stroke::new(1.0_f32, accent().gamma_multiply(0.35)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            let f = |v: u64| {
                                if self.full {
                                    return format!("{v:0n$b}");
                                }
                                let s = format!("{v:b}");
                                let capacity = ((word - 16.) / 8.) as usize;
                                if s.len() > capacity {
                                    format!("{}…{}", &s[..3], &s[s.len() - (capacity - 5)..])
                                } else {
                                    s
                                }
                            };
                            let mut x = rect.left();
                            for (j, (s, w)) in [
                                f(r.input.a),
                                f(r.input.b),
                                code(r.input.op),
                                f(r.r),
                                f(r.hi),
                                f(r.rem),
                                flags(&r),
                            ]
                            .into_iter()
                            .zip(widths)
                            .enumerate()
                            {
                                let color = if j == 6 && !r.flags[5] {
                                    error()
                                } else if j == 3 {
                                    accent()
                                } else if j == 6 {
                                    muted()
                                } else {
                                    ink()
                                };
                                let font = if j == 2 {
                                    FontId::proportional(13.)
                                } else {
                                    FontId::monospace(13.)
                                };
                                p.text(
                                    pos2(x + w / 2., rect.center().y),
                                    Align2::CENTER_CENTER,
                                    s,
                                    font,
                                    color,
                                );
                                x += w;
                            }
                        }
                    });
            });
    }
    fn detail(&self, ui: &mut egui::Ui, legacy: bool) -> Option<Address> {
        let row = self.rows[self.selected];
        let n = self.engine.bits;
        let mut use_row = false;
        egui::Frame::new()
            .stroke(Stroke::new(1.0_f32, border()))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .fill(paper())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(18., 0.);
                    let left = (ui.available_width() * 0.57).max(556.);
                    ui.allocate_ui_with_layout(
                        vec2(left, 116.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(left);
                            ui.spacing_mut().item_spacing = vec2(8., 3.);
                            ui.horizontal(|ui| {
                                ui.strong(t("Выбранная строка", "Selected row"));
                                tag(ui, &code(row.input.op), accent(), true);
                            });
                            for (key, val) in [
                                ("A", row.input.a),
                                ("B", row.input.b),
                                ("R", row.r),
                                ("HI", row.hi),
                                ("REM", row.rem),
                            ] {
                                ui.horizontal(|ui| {
                                    let color = if key == "R" { accent() } else { muted() };
                                    let (area, _) =
                                        ui.allocate_exact_size(vec2(32., 16.), Sense::hover());
                                    ui.painter().text(
                                        area.left_center(),
                                        Align2::LEFT_CENTER,
                                        key,
                                        FontId::proportional(12.),
                                        color,
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(grouped_word(val, n))
                                                .font(FontId::monospace(12.))
                                                .color(if key == "R" { accent() } else { ink() }),
                                        )
                                        .selectable(true),
                                    );
                                });
                            }
                        },
                    );
                    let (rule, _) = ui.allocate_exact_size(vec2(1., 112.), Sense::hover());
                    ui.painter().rect_filled(rule, 0., border());
                    let right = ui.available_width();
                    ui.allocate_ui_with_layout(
                        vec2(right, 116.),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(right);
                            ui.spacing_mut().item_spacing = vec2(5., 6.);
                            let warning = if row.flags[3] {
                                Some(3)
                            } else if row.flags[4] {
                                Some(4)
                            } else {
                                None
                            };
                            ui.label(
                                RichText::new(
                                    warning
                                        .map(flag_hint)
                                        .unwrap_or(t("Флаги состояния", "Status flags")),
                                )
                                .strong()
                                .color(if warning.is_some() { error() } else { ink() }),
                            );
                            for line in 0..2 {
                                ui.horizontal(|ui| {
                                    let w = (right - 10.) / 3.;
                                    for i in line * 3..line * 3 + 3 {
                                        let bit = row.flags[i];
                                        let color = if !bit {
                                            muted()
                                        } else if i == 3 || i == 4 {
                                            error()
                                        } else {
                                            accent()
                                        };
                                        let (r, hover) =
                                            ui.allocate_exact_size(vec2(w, 24.), Sense::hover());
                                        let p = ui.painter();
                                        p.rect_filled(
                                            r,
                                            5.,
                                            if bit {
                                                color.gamma_multiply(0.12)
                                            } else {
                                                workspace()
                                            },
                                        );
                                        p.rect_stroke(
                                            r,
                                            5.,
                                            Stroke::new(
                                                1.0_f32,
                                                if bit {
                                                    color.gamma_multiply(0.32)
                                                } else {
                                                    border()
                                                },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        p.text(
                                            r.left_center() + vec2(7., 0.),
                                            Align2::LEFT_CENTER,
                                            FLAGS[i],
                                            FontId::proportional(11.),
                                            color,
                                        );
                                        p.text(
                                            r.right_center() - vec2(7., 0.),
                                            Align2::RIGHT_CENTER,
                                            if bit { "1" } else { "0" },
                                            FontId::monospace(13.),
                                            color,
                                        );
                                        hover.on_hover_text(flag_hint(i));
                                    }
                                });
                            }
                            ui.add_space(2.);
                            if ui
                                .add_enabled(
                                    !legacy || row.input.op < 5,
                                    action(t("Применить к АЛУ", "Apply to ALU"))
                                        .min_size(vec2(right, 32.)),
                                )
                                .clicked()
                            {
                                use_row = true
                            }
                        },
                    );
                });
            });
        use_row.then_some(row.input)
    }
    fn show(&mut self, ui: &mut egui::Ui, legacy: bool) -> Option<Address> {
        let n = self.engine.bits;
        self.controls(ui);
        if self.invalid {
            ui.colored_label(
                error(),
                format!(
                    "{} {n} {}",
                    t("Введите от 1 до", "Enter 1 to"),
                    t(
                        "двоичных цифр в каждом поле.",
                        "binary digits in each field."
                    )
                ),
            );
        }
        if self.engine.extra > 0 {
            ui.label(t(
                "Дополнительные входы зафиксированы в текущем состоянии.",
                "Extra inputs stay at their current values.",
            ));
        }
        ui.add_space(2.);
        self.grid(ui);
        ui.add_space(3.);
        self.detail(ui, legacy)
    }
}
fn flags(r: &Row) -> String {
    r.flags.iter().map(|&v| if v { '1' } else { '0' }).collect()
}
impl Editor {
    pub(super) fn alu_truth_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut page) = self.alu_truth.take() else {
            return;
        };
        let id = Id::new("alu_truth");
        let mut close = false;
        let modal = egui::Modal::new(id)
            .frame(
                egui::Frame::new()
                    .fill(panel())
                    .corner_radius(15)
                    .stroke(Stroke::new(1.0_f32, border()))
                    .inner_margin(egui::Margin::symmetric(18, 14))
                    .shadow(soft_shadow()),
            )
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0., 20.)))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 84.).clamp(760., 1460.));
                ui.set_max_height(ctx.screen_rect().height() - 64.);
                ui.spacing_mut().item_spacing = vec2(8., 8.);
                ui.spacing_mut().button_padding = vec2(9., 6.);
                ui.style_mut().visuals.widgets.noninteractive.bg_stroke =
                    Stroke::new(1.0_f32, border());
                ui.horizontal(|ui| {
                    let (icon, _) = ui.allocate_exact_size(vec2(24., 24.), Sense::hover());
                    icons::paint(ui.painter(), icon, Icon::Table, accent());
                    ui.heading(t("Таблица истинности АЛУ", "ALU truth table"));
                    if let Ok(v) = &page {
                        tag(
                            ui,
                            &format!("{} {}", v.engine.bits, t("бита", "bit")),
                            accent(),
                            true,
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button(t("Закрыть", "Close")).clicked()
                    });
                });
                ui.separator();
                let h = (ctx.screen_rect().height() - 130.).max(200.);
                egui::ScrollArea::vertical()
                    .min_scrolled_height(h)
                    .max_height(h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| match &mut page {
                        Ok(v) => v.show(ui, self.circuit.alu64.is_some()),
                        Err(e) => {
                            ui.colored_label(error(), e.as_str());
                            None
                        }
                    })
                    .inner
            });
        if let Some(addr) = modal.inner {
            if self.circuit.netlist.is_some() {
                self.drive_netlist(addr.a, addr.b, Some(addr.op as u64))
            } else if let Some(&operation) = Operation::ALL.get(addr.op as usize) {
                self.checkpoint();
                if let Some(alu) = &mut self.circuit.alu64 {
                    alu.a = Word64(addr.a);
                    alu.b = Word64(addr.b);
                    alu.operation = operation;
                }
                self.sync_alu_inputs();
            }
            self.message(tr("Входы АЛУ обновлены"), false);
        } else if !close && !modal.should_close() {
            self.alu_truth = Some(page)
        }
    }
    pub(super) fn export_verilog(&mut self) {
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("xor112");
        let Some(mut path) = rfd::FileDialog::new()
            .set_title(t("Экспорт Verilog", "Export Verilog"))
            .add_filter("Verilog", &["v"])
            .set_file_name(format!("{name}.v"))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("v");
        }
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("v"))
        {
            self.message(t("Выберите расширение .v", "Choose a .v file"), true);
            return;
        }
        match xor_112::verilog::export(&path, &self.circuit) {
            Ok(()) => self.message(
                format!(
                    "{} {}",
                    t("Verilog сохранён", "Verilog saved"),
                    path.display()
                ),
                false,
            ),
            Err(e) => self.message(e, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_groups_preserve_leading_bits() {
        for n in [4, 8, 32, 64] {
            let value = mask(n) ^ 3;
            assert_eq!(parse(&grouped_word(value, n), n), Some(value));
            assert_eq!(grouped_word(1, n).replace(' ', "").len(), n);
        }
    }

    #[test]
    fn jumps_filters_and_end_of_range() {
        let mut v = View::new(&Circuit::legacy_alu64_example()).unwrap();
        v.a = "1 001".into();
        v.b = "11".into();
        v.op = Some(3);
        v.go();
        assert_eq!((v.rows[0].r, v.rows[0].rem), (3, 0));
        assert_eq!(v.rows[63].input.b, 66);
        v.navigate(false);
        assert_eq!(v.rows[0].input.b, 67);
        v.navigate(true);
        assert_eq!(v.rows[0].input.b, 3);
        v.a = "1".repeat(65);
        v.go();
        assert!(v.invalid);
        v.a = "01a".into();
        v.go();
        assert!(v.invalid);
        v.a = "1".repeat(64);
        v.b = v.a.clone();
        v.go();
        assert!(!v.invalid);
        assert_eq!(v.rows.len(), 1);
    }
    #[test]
    fn compact_64_bit_window() {
        let ctx = egui::Context::default();
        let mut editor = Editor::from_context(&ctx);
        editor.replace(Circuit::legacy_alu64_example(), None);
        editor.open_truth();
        for full in [false, true] {
            let view = editor.alu_truth.as_mut().unwrap().as_mut().unwrap();
            view.full = full;
            view.jump(Address {
                a: u64::MAX,
                b: 0,
                op: 0,
            });
            for _ in 0..4 {
                let out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 650.))),
                        ..Default::default()
                    },
                    |ctx| editor.ui(ctx),
                );
                if !full {
                    for s in &out.shapes {
                        if let egui::Shape::Text(txt) = &s.shape {
                            if txt.galley.text() == "Флаги" {
                                assert!(txt.pos.x + txt.galley.size().x < 1000.)
                            }
                        }
                    }
                }
            }
        }
    }
}
