use super::*;
use xor_112::logic::{self, t};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Build,
    Simplify,
    Compare,
    Basis,
    Forms,
    Laws,
}
use Tool::*;
impl Tool {
    fn label(self) -> &'static str {
        match self {
            Build => t("По таблице", "From table"),
            Simplify => t("Упростить", "Simplify"),
            Compare => t("Сравнить", "Compare"),
            Basis => "NAND / NOR",
            Forms => t("СДНФ / СКНФ", "PDNF / PCNF"),
            Laws => t("Законы", "Laws"),
        }
    }
    fn title(self) -> &'static str {
        match self {
            Build => t(
                "Построение схемы по таблице истинности",
                "Build a circuit from a truth table",
            ),
            Simplify => t("Упрощение схемы", "Simplify circuit"),
            Compare => t("Сравнение двух схем", "Compare circuits"),
            Basis => t(
                "Преобразование в универсальный базис",
                "Convert to a universal gate basis",
            ),
            Forms => t("Совершенные нормальные формы", "Canonical normal forms"),
            Laws => t("Законы булевой алгебры", "Boolean algebra laws"),
        }
    }
}
struct Draft {
    inputs: Vec<String>,
    outputs: Vec<String>,
    rows: Vec<Vec<bool>>,
}
impl Default for Draft {
    fn default() -> Self {
        Self {
            inputs: vec!["A".into(), "B".into()],
            outputs: vec!["F".into()],
            rows: vec![vec![false]; 4],
        }
    }
}
fn counter(ui: &mut egui::Ui, title: &str, n: usize, max: usize) -> usize {
    ui.label(title);
    let mut next = n;
    if ui.add_enabled(n > 1, egui::Button::new("−")).clicked() {
        next -= 1
    }
    ui.strong(n.to_string());
    if ui.add_enabled(n < max, egui::Button::new("+")).clicked() {
        next += 1
    }
    next
}
fn action(ui: &mut egui::Ui, s: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(s).strong().color(accent()))
            .stroke(Stroke::new(1.0_f32, accent()))
            .min_size(vec2(112., 32.)),
    )
    .clicked()
}
impl Draft {
    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let n = counter(ui, t("Входы", "Inputs"), self.inputs.len(), 8);
            if n > self.inputs.len() {
                self.inputs.push(((b'A' + n as u8 - 1) as char).to_string());
                self.rows = self
                    .rows
                    .iter()
                    .flat_map(|r| [r.clone(), r.clone()])
                    .collect();
            } else if n < self.inputs.len() {
                self.inputs.pop();
                self.rows = self.rows.iter().step_by(2).cloned().collect();
            }
            ui.separator();
            let m = counter(ui, t("Выходы", "Outputs"), self.outputs.len(), 4);
            if m > self.outputs.len() {
                self.outputs.push(format!("F{m}"))
            } else {
                self.outputs.truncate(m)
            }
            for r in &mut self.rows {
                r.resize(m, false)
            }
        });
        ui.label(t(
            "Измените имена столбцов и нажимайте на биты выходов для переключения между 0 и 1.",
            "Edit column names and click output bits to switch between 0 and 1.",
        ));
        let n = self.inputs.len();
        let width =
            ((ui.available_width() - 30.) / (n + self.outputs.len()) as f32 - 5.).clamp(34., 86.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            for (i, s) in self.inputs.iter_mut().chain(&mut self.outputs).enumerate() {
                let color = if i < n { ink() } else { accent() };
                ui.add_sized(
                    [width, 26.],
                    egui::TextEdit::singleline(s)
                        .char_limit(48)
                        .text_color(color)
                        .horizontal_align(egui::Align::Center),
                );
            }
        });
        ui.separator();
        let h = (ui.ctx().screen_rect().height() - 355.).clamp(110., 334.);
        egui::ScrollArea::vertical()
            .id_salt("assignments")
            .max_height(h)
            .auto_shrink([false, true])
            .show_rows(ui, 28., self.rows.len(), |ui, range| {
                ui.spacing_mut().button_padding = vec2(6., 4.);
                for r in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        for i in 0..n {
                            ui.add_sized(
                                [width, 28.],
                                egui::Label::new(
                                    RichText::new(if logic::bit(r, n, i) { "1" } else { "0" })
                                        .monospace(),
                                ),
                            );
                        }
                        for value in &mut self.rows[r] {
                            let color = if *value { accent() } else { muted() };
                            let button = egui::Button::new(
                                RichText::new(if *value { "1" } else { "0" })
                                    .strong()
                                    .color(color),
                            )
                            .stroke(Stroke::new(1.0_f32, color));
                            if ui.add_sized([width, 28.], button).clicked() {
                                *value = !*value;
                            }
                        }
                    });
                }
            });
    }
}
enum Apply {
    Replace(Circuit),
    Insert(Circuit),
    Close,
}
pub(super) struct Lab {
    tool: Tool,
    basis: Kind,
    proposed: Option<Circuit>,
    draft: Draft,
    parts: Vec<Circuit>,
    left: usize,
    right: usize,
    comparison: Option<logic::Comparison>,
    tab: Option<logic::Table>,
    output: usize,
    forms: Option<[String; 2]>,
    form: usize,
    steps: Vec<(&'static str, String)>,
    error: String,
}
impl Lab {
    fn open(tool: Tool, c: &Circuit) -> Self {
        let mut lab = Self {
            tool,
            basis: Kind::Nand,
            proposed: None,
            draft: Draft::default(),
            parts: vec![],
            left: 0,
            right: 0,
            comparison: None,
            tab: None,
            output: 0,
            forms: None,
            form: 0,
            steps: vec![],
            error: String::new(),
        };
        match tool {
            Compare => {
                if c.nodes.len() <= 4096 {
                    lab.parts = c.truth_components();
                }
                if lab.parts.len() > 1 {
                    lab.left = 1;
                    lab.right = 2;
                    lab.compare(c)
                } else {
                    lab.parts.clear()
                }
            }
            Simplify | Basis => lab.preview(c),
            Forms | Laws => match logic::table(c) {
                Ok(v) => {
                    lab.tab = Some(v);
                    lab.describe(c)
                }
                Err(e) => lab.error = e,
            },
            Build => {}
        }
        lab
    }
    fn preview(&mut self, c: &Circuit) {
        self.error.clear();
        self.proposed = None;
        match logic::transform(c, (self.tool == Basis).then_some(self.basis)) {
            Ok(Some(mut next)) => match auto_layout::generated(&mut next) {
                Ok(()) => self.proposed = Some(next),
                Err(s) => self.error = s,
            },
            Ok(None) => {}
            Err(s) => self.error = s,
        }
    }
    fn describe(&mut self, c: &Circuit) {
        self.error.clear();
        self.forms = None;
        self.steps.clear();
        if self.tool == Forms {
            if let Some(tab) = &self.tab {
                match tab.forms(self.output) {
                    Ok(v) => self.forms = Some(v),
                    Err(e) => self.error = e,
                }
            }
        } else {
            match logic::explain(c, self.output) {
                Ok(v) => self.steps = v,
                Err(e) => self.error = e,
            }
        }
    }
    fn compare(&mut self, c: &Circuit) {
        self.error.clear();
        self.comparison = None;
        if self.right == 0 {
            return;
        }
        let a = if self.left == 0 {
            c
        } else {
            &self.parts[self.left - 1]
        };
        match logic::compare(a, &self.parts[self.right - 1]) {
            Ok(v) => self.comparison = Some(v),
            Err(e) => self.error = e,
        }
    }
    fn compare_ui(&mut self, ui: &mut egui::Ui, c: &Circuit) {
        let old = (self.left, self.right);
        let mut names = vec![t("Весь холст", "Entire canvas").to_owned()];
        names.extend(self.parts.iter().map(|p| p.title.clone()));
        ui.horizontal_wrapped(|ui| {
            for (i, sel) in [&mut self.left, &mut self.right].into_iter().enumerate() {
                ui.strong(if i == 0 { "A" } else { "B" });
                let current = if i == 1 && *sel == 0 {
                    t("Выберите схему", "Choose circuit")
                } else {
                    &names[*sel]
                };
                egui::ComboBox::from_id_salt(("side", i))
                    .width(196.)
                    .truncate()
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (j, s) in names.iter().enumerate().skip(i) {
                            ui.selectable_value(sel, j, s);
                        }
                    });
            }
            if ui.button(t("Открыть файл B…", "Open file B…")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(tr("Бинарная схема"), &["binary", "bin", "json"])
                    .pick_file()
                {
                    match storage::load(&path) {
                        Ok(mut file) => {
                            file.title = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into();
                            self.parts.push(file);
                            self.right = self.parts.len();
                        }
                        Err(e) => {
                            self.error = e;
                            self.comparison = None;
                            self.right = 0
                        }
                    }
                }
            }
        });
        if old != (self.left, self.right) {
            self.compare(c)
        }
        let Some(v) = &self.comparison else {
            if self.error.is_empty() {
                ui.label(t("Откройте вторую схему из файла .binary или .bin либо разместите две независимые схемы на холсте.","Open another .binary or .bin file or place two independent circuits on the canvas."));
            }
            return;
        };
        ui.label(
            RichText::new(t(
                "Контакты сопоставляются по именам, а при несовпадении имён — по порядку.",
                "Pins are matched by name, or by order when names differ.",
            ))
            .color(muted()),
        );
        for (caption, a, b, map) in [
            (
                t("Входы", "Inputs"),
                &v.left.inputs,
                &v.right.inputs,
                &v.inputs,
            ),
            (
                t("Выходы", "Outputs"),
                &v.left.outputs,
                &v.right.outputs,
                &v.outputs,
            ),
        ] {
            let pairs = map
                .iter()
                .enumerate()
                .map(|(i, &j)| {
                    if a[i] == b[j] {
                        a[i].clone()
                    } else {
                        format!("{} ↔ {}", a[i], b[j])
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            ui.label(format!("{caption}    {pairs}"));
        }
        ui.separator();
        if v.differences.is_empty() {
            ui.colored_label(
                accent(),
                format!(
                    "{}  {}",
                    t(
                        "Схемы эквивалентны. Проверено комбинаций",
                        "Equivalent circuits. Combinations checked"
                    ),
                    v.left.rows()
                ),
            );
        } else {
            ui.colored_label(
                error(),
                format!(
                    "{}   {} / {}",
                    t(
                        "Схемы различаются. Несовпадений",
                        "Circuits differ. Mismatches"
                    ),
                    v.differences.len(),
                    v.left.rows()
                ),
            );
            let n = v.inputs.len();
            egui::ScrollArea::horizontal()
                .id_salt("wide_compare")
                .show(ui, |ui| {
                    let m = v.outputs.len();
                    let w = (m as f32 * 10. + 22.).max(156.);
                    ui.set_min_width(210. + w * 2.);
                    ui.horizontal(|ui| {
                        for (s, width) in [
                            (t("Входы", "Inputs"), 180.),
                            (t("Выходы A", "Outputs A"), w),
                            (t("Выходы B", "Outputs B"), w),
                        ] {
                            ui.add_sized([width, 22.], egui::Label::new(RichText::new(s).strong()));
                        }
                    });
                    egui::ScrollArea::vertical()
                        .id_salt("diff")
                        .max_height(240.)
                        .show_rows(ui, 22., v.differences.len(), |ui, range| {
                            for i in range {
                                let (r, s) = v.differences[i];
                                ui.horizontal(|ui| {
                                    let input: String =
                                        (0..n).map(|k| digit(logic::bit(r, n, k))).collect();
                                    let a: String =
                                        (0..m).map(|k| digit(v.left.at(r, k))).collect();
                                    let b: String = v
                                        .outputs
                                        .iter()
                                        .map(|&k| digit(v.right.at(s, k)))
                                        .collect();
                                    for (txt, width, color) in
                                        [(input, 180., muted()), (a, w, ink()), (b, w, error())]
                                    {
                                        ui.add_sized(
                                            [width, 22.],
                                            egui::Label::new(
                                                RichText::new(txt).monospace().color(color),
                                            ),
                                        );
                                    }
                                });
                            }
                        });
                });
        }
    }
    fn formulas(&mut self, ui: &mut egui::Ui, c: &Circuit) {
        let Some(tab) = &self.tab else { return };
        let old = self.output;
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Выход", "Output"));
            egui::ComboBox::from_id_salt("output_logic")
                .width(160.)
                .truncate()
                .selected_text(&tab.outputs[self.output])
                .show_ui(ui, |ui| {
                    for (i, s) in tab.outputs.iter().enumerate() {
                        ui.selectable_value(&mut self.output, i, s);
                    }
                });
            if self.tool == Forms {
                ui.selectable_value(&mut self.form, 0, t("СДНФ", "PDNF"));
                ui.selectable_value(&mut self.form, 1, t("СКНФ", "PCNF"));
            }
        });
        if old != self.output {
            self.describe(c)
        }
        ui.label(
            RichText::new(t(
                "¬  НЕ     &  И     |  ИЛИ     XOR  исключающее ИЛИ",
                "¬  NOT     &  AND     |  OR     XOR  exclusive OR",
            ))
            .color(muted()),
        );
        if let Some(forms) = &self.forms {
            let s = &forms[self.form];
            if ui.button(t("Копировать формулу", "Copy formula")).clicked() {
                ui.ctx().copy_text(s.clone())
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("formula", self.form, self.output))
                .max_height(310.)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(s).monospace())
                            .selectable(true)
                            .wrap(),
                    );
                });
        }
        if !self.steps.is_empty() {
            ui.separator();
            for (i, (law, text)) in self.steps.iter().enumerate() {
                ui.label(
                    RichText::new(format!("{i}.  {law}"))
                        .strong()
                        .color(accent()),
                );
                ui.add(
                    egui::Label::new(RichText::new(text).monospace())
                        .selectable(true)
                        .wrap(),
                );
            }
            if self.steps.len() == 1 {
                ui.label(t(
                    "Для этого выражения подходящих сокращений не найдено.",
                    "No matching reduction rules for this expression.",
                ));
            }
        }
    }
    fn content(&mut self, ui: &mut egui::Ui, c: &Circuit) -> Option<Apply> {
        match self.tool {
            Build => {
                self.draft.ui(ui);
                ui.separator();
                let insert = ui
                    .horizontal_wrapped(|ui| {
                        if c.alu64.is_none()
                            && c.netlist.is_none()
                            && action(ui, t("Вставить на холст", "Insert on canvas"))
                        {
                            return Some(true);
                        }
                        if ui.button(t("Заменить схему", "Replace circuit")).clicked()
                        {
                            return Some(false);
                        }
                        None
                    })
                    .inner;
                if let Some(insert) = insert {
                    let d = &self.draft;
                    match logic::build(&d.inputs, &d.outputs, &d.rows).and_then(|mut v| {
                        auto_layout::generated(&mut v)?;
                        Ok(v)
                    }) {
                        Ok(v) => {
                            return Some(if insert {
                                Apply::Insert(v)
                            } else {
                                Apply::Replace(v)
                            })
                        }
                        Err(s) => self.error = s,
                    }
                }
            }
            Compare => self.compare_ui(ui, c),
            Forms | Laws => self.formulas(ui, c),
            Simplify | Basis => {
                if self.tool == Basis {
                    let prev = self.basis;
                    ui.horizontal(|ui| {
                        ui.label(t("Базис", "Gate basis"));
                        ui.selectable_value(&mut self.basis, Kind::Nand, "NAND");
                        ui.selectable_value(&mut self.basis, Kind::Nor, "NOR");
                    });
                    if prev != self.basis {
                        self.preview(c)
                    }
                }
                if let Some(v) = &self.proposed {
                    ui.label(
                        RichText::new(format!(
                            "{}    {}  →  {}",
                            t("Вентили", "Gates"),
                            logic::gates(c),
                            logic::gates(v)
                        ))
                        .size(20.)
                        .strong(),
                    );
                    let count = 1usize << v.nodes.iter().filter(|n| n.kind == Kind::Input).count();
                    ui.colored_label(
                        accent(),
                        format!(
                            "{}  {count}",
                            t(
                                "Выходы совпали на всех комбинациях. Проверено",
                                "All output values match. Combinations checked"
                            )
                        ),
                    );
                    ui.label(t("Преобразуется весь холст. Расположение элементов и провода будут построены заново. Отмена — Ctrl+Z.","The entire canvas will be rebuilt with new positions and wiring. Undo with Ctrl+Z."));
                    ui.separator();
                    if action(ui, t("Применить", "Apply")) {
                        return self.proposed.take().map(Apply::Replace);
                    }
                } else if self.error.is_empty() {
                    ui.label(t(
                        "Схема с меньшим числом вентилей не найдена. Холст оставлен без изменений.",
                        "No smaller equivalent circuit found. The canvas is unchanged.",
                    ));
                }
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(error(), &self.error);
        }
        None
    }
}
fn digit(v: bool) -> char {
    if v {
        '1'
    } else {
        '0'
    }
}
impl Editor {
    pub(super) fn logic_commands(&mut self, ui: &mut egui::Ui) {
        for (i, (name, buttons)) in [
            (
                t("Синтез", "Synthesis"),
                [(Build, Icon::Table), (Simplify, Icon::Pulse)],
            ),
            (
                t("Схемы", "Circuits"),
                [(Compare, Icon::Check), (Basis, Icon::Library)],
            ),
            (
                t("Булева алгебра", "Boolean algebra"),
                [(Forms, Icon::Copy), (Laws, Icon::Info)],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                ribbon::divider(ui)
            }
            ribbon::group(ui, 194., name, |ui| {
                ui.add_space(2.);
                ui.horizontal(|ui| {
                    for (tool, icon) in buttons {
                        if icons::command(ui, icon, tool.label(), tool.title(), true, 94.).clicked()
                        {
                            self.lab = Some(Lab::open(tool, &self.circuit))
                        }
                    }
                });
            });
        }
    }
    pub(super) fn lab_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut lab) = self.lab.take() else {
            return;
        };
        let id = Id::new(("logic_dialog", lab.tool as u8));
        let response = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0., 36.)))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 72.).clamp(340., 760.));
                // Each egui Area remembers its previous size. Give the scroll area
                // the full usable viewport again after a short preview or a closed popup.
                ui.set_max_height((ctx.screen_rect().height() - 96.).max(216.));
                ui.spacing_mut().item_spacing = vec2(8., 8.);
                ui.horizontal(|ui| {
                    ui.heading(lab.tool.title());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.button(t("Закрыть", "Close")).clicked()
                    })
                    .inner
                })
                .inner
                .then_some(Apply::Close)
                .or_else(|| {
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt(("logic_page", lab.tool as u8))
                        .min_scrolled_height((ctx.screen_rect().height() - 162.).max(150.))
                        .max_height((ctx.screen_rect().height() - 162.).max(150.))
                        .auto_shrink([false, true])
                        .show(ui, |ui| lab.content(ui, &self.circuit))
                        .inner
                })
            });
        let close = response.should_close();
        match response.inner {
            Some(Apply::Insert(c)) => {
                self.clear_selection();
                self.tool = None;
                self.template = None;
                self.custom_template = Some(Arc::new(c));
                self.message(tr("Нажмите на холст для вставки схемы"), false);
            }
            Some(Apply::Replace(c)) => {
                self.checkpoint();
                self.circuit = c;
                self.clear_selection();
                self.tool = None;
                self.template = None;
                self.custom_template = None;
                self.fit_next = true;
                self.truth = None;
                self.truth_parts.clear();
                self.message(
                    t(
                        "Схема построена. Отмена — Ctrl+Z",
                        "Circuit built. Undo with Ctrl+Z",
                    ),
                    false,
                );
            }
            None if !close => self.lab = Some(lab),
            _ => {}
        }
    }
}
