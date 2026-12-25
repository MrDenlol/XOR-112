use crate::icons::{self, Icon};
use xor_112::circuit_examples::Template;
use xor_112::i18n::tr;
#[path = "alu_truth_view.rs"]
mod alu_truth_view;
#[path = "alu_view.rs"]
mod alu_view;
#[path = "appearance.rs"]
mod appearance;
#[path = "help.rs"]
mod help;
#[path = "logic_lab.rs"]
mod logic_lab;
#[path = "netlist_view.rs"]
mod netlist_view;
#[path = "ribbon.rs"]
mod ribbon;
#[path = "shell_view.rs"]
mod shell_view;
use shell_view::{panel_heading, result_band};
#[path = "auto_layout.rs"]
mod auto_layout;
#[path = "compact_wires.rs"]
mod compact_wires;
#[path = "gate_shapes.rs"]
mod gate_shapes;
#[path = "groups.rs"]
mod groups;
#[path = "png_export.rs"]
mod png_export;
#[path = "recovery.rs"]
mod recovery;
#[path = "routing.rs"]
mod routing;
#[path = "settings_view.rs"]
mod settings_view;
#[path = "user_library.rs"]
mod user_library;
#[path = "wire_animation.rs"]
mod wire_animation;
#[path = "wire_edit.rs"]
mod wire_edit;
#[path = "workspace_tools.rs"]
mod workspace_tools;
use appearance::*;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Id, Key, PointerButton, Pos2, Rect, RichText, Sense,
    Stroke, Vec2,
};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    path::PathBuf,
    sync::Arc,
};
use xor_112::preferences::{Language, Preferences, Theme};
use xor_112::{
    model::{Bit, Circuit, Evaluation, Kind, Node, NodeId, TruthTable, Wire},
    storage,
};

const NODE_SIZE: Vec2 = vec2(120.0, 80.0);
const GRID_STEP: f32 = 20.0;

#[derive(Clone, Copy, PartialEq)]
enum Pin {
    Out(NodeId),
    In(NodeId, usize),
}
#[derive(Clone, Copy)]
enum Action {
    New,
    Open,
    Half,
    Full,
    Majority,
    Mux8,
    Alu32,
    Alu64,
    Quit,
}

struct Rename {
    id: NodeId,
    draft: String,
    focus: bool,
}

pub struct Editor {
    circuit: Circuit,
    saved: Circuit,
    path: Option<PathBuf>,
    selected: Option<NodeId>,
    group: std::collections::BTreeSet<NodeId>,
    group_origins: Vec<(NodeId, Pos2)>,
    marquee: Option<(Pos2, Pos2, std::collections::BTreeSet<NodeId>)>,
    clipboard: Option<Circuit>,
    clipboard_payload: String,
    custom_template: Option<Arc<Circuit>>,
    user_library: Vec<(String, PathBuf)>,
    library_rename: Option<(PathBuf, String)>,
    library_delete: Option<PathBuf>,
    canvas_press: Option<Pos2>,
    wire_drag: Option<wire_edit::Drag>,
    orthogonal: bool,
    router: routing::Router,
    manual_index: HashMap<(NodeId, NodeId, usize), usize>,
    wire_cells: HashMap<(i32, i32), Vec<usize>>,
    wire_global: Vec<usize>,
    wire_spatial_key: Option<(u64, u64)>,
    candidate_cache: std::cell::RefCell<HashMap<[u32; 4], Vec<usize>>>,
    dirty_cache: std::cell::Cell<Option<bool>>,
    dirty_pending: bool,
    alu_paint_cache: std::cell::RefCell<Option<compact_wires::PaintCache>>,
    selected_wire: Option<usize>,
    tool: Option<Kind>,
    template: Option<Template>,
    pending_pin: Option<Pin>,
    rewire: Option<Wire>,
    undo: Vec<Circuit>,
    redo: Vec<Circuit>,
    zoom: f32,
    pan: Vec2,
    drag_node: Option<NodeId>,
    drag_origin: Option<(Pos2, Pos2)>,
    canvas_rect: Rect,
    fit_next: bool,
    grid: bool,
    minimap: bool,
    tools: workspace_tools::Tools,
    recovery: recovery::Recovery,
    autosave: bool,
    interval: u64,
    snap: bool,
    show_frames: bool,
    animate_wires: bool,
    hide_properties: bool,
    hide_library: bool,
    library_width: f32,
    help_open: bool,
    status: String,
    status_error: bool,
    confirm: Option<Action>,
    allow_close: bool,

    alu_truth: Option<Result<alu_truth_view::View, String>>,
    lab: Option<logic_lab::Lab>,
    truth: Option<Result<TruthTable, String>>,
    truth_parts: Vec<Circuit>,
    truth_part: usize,
    zoom_edit: Option<(Id, String, bool)>,
    alu_a: String,
    alu_b: String,
    rename: Option<Rename>,
    node_index: HashMap<NodeId, usize>,
    sources: HashMap<(NodeId, usize), NodeId>,
    fanout: HashMap<NodeId, usize>,
    incoming: HashMap<NodeId, Vec<usize>>,
    outgoing: HashMap<NodeId, Vec<usize>>,
    evaluation: Option<(u64, Arc<Evaluation>)>,
    find_gate: String,
    language: Language,
    theme: Theme,
    dark: bool,
    tab: ribbon::Tab,
    settings_path: Option<PathBuf>,
    settings_seen: Preferences,
    settings_saved: Preferences,
    save_preferences_at: Option<std::time::Instant>,
}

impl Editor {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::from_context(&cc.egui_ctx);
        app.restore_preferences(&cc.egui_ctx, xor_112::preferences::path());
        app.reload_library();
        app.find_recovery();
        app.circuit = Circuit::half_adder();
        app.saved = app.circuit.clone();
        if let Some(path) = std::env::args_os().nth(1) {
            let path = PathBuf::from(path);
            match storage::load(&path) {
                Ok(c) => app.replace(c, Some(path)),
                Err(e) => app.message(e, true),
            }
        }
        app
    }
    pub fn from_context(ctx: &egui::Context) -> Self {
        xor_112::i18n::set_language(Language::Russian);
        appearance::set_theme(Theme::Green);
        appearance::set_dark(false);
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.override_text_color = Some(ink());
        style.visuals.panel_fill = panel();
        style.visuals.window_fill = panel();
        style.visuals.extreme_bg_color = Color32::WHITE;
        style.visuals.faint_bg_color = paper();
        style.visuals.selection.bg_fill = tint(Color32::from_rgb(216, 237, 223));
        style.visuals.selection.stroke = Stroke::new(1.0_f32, accent());
        style.visuals.widgets.inactive.bg_fill = tint(Color32::from_rgb(239, 245, 241));
        style.visuals.widgets.inactive.weak_bg_fill = tint(Color32::from_rgb(239, 245, 241));
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border());
        style.visuals.widgets.hovered.bg_fill = tint(Color32::from_rgb(221, 239, 227));
        for widget in [
            &mut style.visuals.widgets.noninteractive,
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
            &mut style.visuals.widgets.open,
        ] {
            widget.corner_radius = egui::CornerRadius::same(9);
        }
        style.visuals.window_corner_radius = egui::CornerRadius::same(14);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(10);
        style.spacing.item_spacing = vec2(10.0, 10.0);
        style.spacing.button_padding = vec2(12.0, 8.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(egui::TextStyle::Heading, FontId::proportional(21.0));
        // Store the custom style for the explicit theme: the first native theme
        // event must not switch back to egui's default square controls.
        ctx.set_theme(egui::ThemePreference::Light);
        ctx.set_style_of(egui::Theme::Light, style);
        appearance::apply(ctx, Theme::Green);
        let circuit = Circuit::half_adder();
        Self {
            saved: circuit.clone(),
            circuit,
            path: None,
            selected: None,
            group: Default::default(),
            group_origins: vec![],
            marquee: None,
            clipboard: None,
            clipboard_payload: String::new(),
            custom_template: None,
            user_library: vec![],
            library_rename: None,
            library_delete: None,
            canvas_press: None,
            wire_drag: None,
            orthogonal: false,
            router: Default::default(),
            manual_index: HashMap::new(),
            wire_cells: HashMap::new(),
            wire_global: vec![],
            wire_spatial_key: None,
            candidate_cache: Default::default(),
            dirty_cache: Default::default(),
            dirty_pending: false,
            alu_paint_cache: Default::default(),
            selected_wire: None,
            tool: None,
            template: None,
            pending_pin: None,
            rewire: None,
            undo: vec![],
            redo: vec![],
            zoom: 1.0,
            pan: vec2(40.0, 70.0),
            drag_node: None,
            drag_origin: None,
            canvas_rect: Rect::NOTHING,
            fit_next: true,
            grid: true,
            minimap: true,
            tools: Default::default(),
            recovery: Default::default(),
            autosave: true,
            interval: 30,
            snap: true,
            show_frames: true,
            animate_wires: true,
            hide_properties: false,
            hide_library: false,
            library_width: 250.0,
            help_open: false,
            status: tr("Готово").into(),
            status_error: false,
            confirm: None,
            allow_close: false,

            alu_truth: None,
            lab: None,
            truth: None,
            truth_parts: Vec::new(),
            truth_part: 0,
            zoom_edit: None,
            alu_a: String::new(),
            alu_b: String::new(),
            rename: None,
            node_index: HashMap::new(),
            sources: HashMap::new(),
            fanout: HashMap::new(),
            incoming: HashMap::new(),
            outgoing: HashMap::new(),
            evaluation: None,
            find_gate: String::new(),
            language: Language::Russian,
            theme: Theme::Green,
            dark: false,
            tab: ribbon::Tab::Home,
            settings_path: None,
            settings_seen: Preferences::default(),
            settings_saved: Preferences::default(),
            save_preferences_at: None,
        }
    }
    fn dirty(&self) -> bool {
        if let Some(value) = self.dirty_cache.get() {
            return value;
        }
        let value = self.circuit != self.saved;
        self.dirty_cache.set(Some(value));
        value
    }
    fn message(&mut self, s: impl Into<String>, error: bool) {
        self.status = s.into();
        self.status_error = error;
    }
    fn changed(&mut self) {
        self.tools.map = None;
        self.recovery.changed = true;
        self.dirty_cache.set(None);
    }
    fn checkpoint(&mut self) {
        self.changed();
        self.dirty_pending = true;
        self.alu_paint_cache.get_mut().take();
        self.dirty_cache.set(None);
        if self.undo.last() != Some(&self.circuit) {
            self.undo.push(self.circuit.clone());
        }
        if self.undo.len()
            > if self.circuit.nodes.len() > 10000 {
                6
            } else {
                80
            }
        {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    fn undo(&mut self) {
        if let Some(c) = self.undo.pop() {
            self.changed();
            self.redo.push(std::mem::replace(&mut self.circuit, c));
            self.clear_selection();
            self.message(tr("Действие отменено"), false);
        }
    }
    fn redo(&mut self) {
        if let Some(c) = self.redo.pop() {
            self.changed();
            self.undo.push(std::mem::replace(&mut self.circuit, c));
            self.clear_selection();
            self.message(tr("Действие повторено"), false);
        }
    }
    fn clear_selection(&mut self) {
        self.tools.placing = false;
        self.tools.deselect();
        self.alu_paint_cache.get_mut().take();
        self.dirty_cache.set(None);
        self.manual_index.clear();
        self.group.clear();
        self.group_origins.clear();
        self.marquee = None;
        self.canvas_press = None;
        self.wire_drag = None;
        self.sync_alu_inputs();
        self.sync_netlist_inputs();
        self.selected = None;
        self.selected_wire = None;
        self.pending_pin = None;
        self.rewire = None;
        self.drag_node = None;
        self.drag_origin = None;
        self.rename = None;
    }
    fn replace(&mut self, c: Circuit, path: Option<PathBuf>) {
        self.discard_snapshot();
        self.tools = Default::default();
        self.saved = c.clone();
        self.circuit = c;
        self.path = path;
        self.undo.clear();
        self.redo.clear();
        self.clear_selection();
        self.tool = None;
        self.template = None;
        self.custom_template = None;
        self.fit_next = true;
        self.alu_truth = None;
        self.truth = None;
        self.truth_parts.clear();
        self.message(tr("Схема открыта"), false);
    }
    fn save(&mut self, save_as: bool) -> bool {
        self.save_format(save_as, None)
    }
    fn save_format(&mut self, save_as: bool, format: Option<&str>) -> bool {
        let ext = format.unwrap_or("binary");
        let target = if save_as || self.path.is_none() {
            let name = self
                .path
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|n| n.to_str())
                .unwrap_or("scheme");
            let name = format!("{name}.{ext}");
            rfd::FileDialog::new()
                .set_title(tr("Сохранить схему"))
                .add_filter(
                    if ext == "bin" {
                        "XOR-112 BIN"
                    } else {
                        tr("Бинарная схема")
                    },
                    &[ext],
                )
                .set_file_name(name)
                .save_file()
        } else {
            self.path.clone()
        };
        let Some(mut path) = target else {
            return false;
        };
        if path.extension().is_none() {
            path.set_extension(ext);
        }
        if (save_as || self.path.is_none())
            && !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case(ext))
        {
            self.message(
                xor_112::logic::t(
                    "Проверьте расширение выбранного формата файла.",
                    "Check the selected file extension.",
                ),
                true,
            );
            return false;
        }
        match storage::save(&path, &self.circuit) {
            Ok(()) => {
                self.discard_snapshot();
                self.saved = self.circuit.clone();
                self.dirty_cache.set(Some(false));
                self.message(
                    if xor_112::i18n::is_english() {
                        format!("Saved: {}", path.display())
                    } else {
                        format!("Сохранено: {}", path.display())
                    },
                    false,
                );
                self.path = Some(path);
                true
            }
            Err(e) => {
                self.message(e, true);
                false
            }
        }
    }
    fn request(&mut self, action: Action) {
        if self.dirty() {
            self.confirm = Some(action);
        } else {
            self.perform(action);
        }
    }
    fn perform(&mut self, action: Action) {
        match action {
            Action::New => self.replace(Circuit::default(), None),
            Action::Half => self.replace(Circuit::half_adder(), None),
            Action::Full => self.replace(Circuit::full_adder(), None),
            Action::Majority => self.replace(Circuit::majority(), None),
            Action::Mux8 => self.replace(Circuit::mux8(), None),
            Action::Alu32 => self.replace(Circuit::alu32_example(), None),
            Action::Alu64 => self.replace(Circuit::alu64_example(), None),
            Action::Open => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title(tr("Открыть схему"))
                    .add_filter(tr("Бинарная схема"), &["binary", "bin", "json"])
                    .pick_file()
                {
                    match storage::load(&path) {
                        Ok(c) => self.replace(c, Some(path)),
                        Err(e) => self.message(e, true),
                    }
                }
            }
            Action::Quit => {
                self.discard_snapshot();
                self.allow_close = true;
            }
        }
    }
    fn delete(&mut self) {
        if self.tools.selected.is_some() && self.selected.is_none() && self.selected_wire.is_none()
        {
            self.delete_comment();
            return;
        }
        if self.selected.is_some() {
            let ids = self.selection_ids();
            self.checkpoint();
            self.circuit.nodes.retain(|n| !ids.contains(&n.id));
            self.circuit
                .wires
                .retain(|w| !ids.contains(&w.from) && !ids.contains(&w.to));
            self.circuit.prune_wire_paths();
            self.clear_selection();
        } else if let Some(i) = self.selected_wire {
            if i < self.circuit.wires.len() {
                self.checkpoint();
                self.circuit.wires.remove(i);
                self.circuit.prune_wire_paths();
                self.selected_wire = None;
            }
        }
    }
    fn open_truth(&mut self) {
        self.alu_truth = None;
        if self.circuit.netlist.is_some() || self.circuit.alu64.is_some() {
            self.truth = None;
            self.truth_parts.clear();
            self.alu_truth = Some(alu_truth_view::View::new(&self.circuit));
            return;
        }
        self.truth_parts = self.circuit.truth_components();
        self.truth_part = 0;
        self.truth = Some(self.truth_page(0));
    }
    fn truth_page(&self, page: usize) -> Result<TruthTable, String> {
        self.truth_parts
            .get(self.truth_part)
            .unwrap_or(&self.circuit)
            .truth_table_page(page)
    }
    fn duplicate(&mut self) {
        if self.selected.is_none() {
            return;
        }
        self.clipboard_payload.clear();
        self.copy_group();
        self.paste_group();
    }
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.tools.edit.is_some() || self.recovery.has_offer() || self.tools.menu_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F1))
            && self.confirm.is_none()
            && self.rename.is_none()
            && self.truth.is_none()
        {
            self.help_open = !self.help_open;
        }
        if self.help_open {
            return;
        }
        if self.zoom_edit.is_some() {
            return;
        }
        if self.library_rename.is_some() || self.library_delete.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.library_rename = None;
                self.library_delete = None;
            }
            return;
        }
        if self.confirm.is_some() || self.truth.is_some() || self.rename.is_some() {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.pending_pin = None;
            self.rewire = None;
            self.tool = None;
            self.template = None;
            self.custom_template = None;
            self.clear_selection();
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let command = ctx.input(|i| i.modifiers.command);
        if ctx.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::Copy))
                || command && i.key_pressed(Key::C)
        }) {
            self.copy_selection(ctx);
        }
        let pasted = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Paste(s) = e {
                    Some(s.clone())
                } else {
                    None
                }
            })
        });
        if let Some(text) = pasted {
            self.paste_payload(&text);
        } else if command && ctx.input(|i| i.key_pressed(Key::V)) {
            self.paste_group();
        }

        if command {
            if ctx.input(|i| {
                i.modifiers.shift
                    && !i.modifiers.alt
                    && i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Key {
                                key: Key::M,
                                pressed: true,
                                repeat: false,
                                ..
                            }
                        )
                    })
            }) {
                self.minimap = !self.minimap;
                return;
            }
            if ctx.input(|i| !i.modifiers.shift && i.key_pressed(Key::M))
                && self.circuit.alu64.is_none()
            {
                let p = ctx
                    .pointer_hover_pos()
                    .filter(|p| self.canvas_rect.contains(*p))
                    .unwrap_or(self.canvas_rect.center());
                self.new_comment(self.world(p, self.canvas_rect));
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::A)) {
                self.select_all();
            }
            if ctx.input(|i| i.key_pressed(Key::S)) {
                self.save(ctx.input(|i| i.modifiers.shift));
            }
            if ctx.input(|i| i.key_pressed(Key::O)) {
                self.request(Action::Open);
            }
            if ctx.input(|i| i.key_pressed(Key::N)) {
                self.request(Action::New);
            }
            if ctx.input(|i| i.key_pressed(Key::Z)) {
                if ctx.input(|i| i.modifiers.shift) {
                    self.redo();
                } else {
                    self.undo();
                }
            }
            if ctx.input(|i| i.key_pressed(Key::Y)) {
                self.redo();
            }
            if ctx.input(|i| i.key_pressed(Key::D)) {
                self.duplicate();
            }
        } else {
            if ctx.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
                self.delete();
            }
            if ctx.input(|i| i.key_pressed(Key::F)) {
                self.fit_next = true;
            }
            if ctx.input(|i| i.key_pressed(Key::Space)) {
                if let Some(n) = self
                    .selected
                    .and_then(|id| self.circuit.node(id))
                    .cloned()
                    .filter(|n| n.kind == Kind::Input)
                {
                    self.checkpoint();
                    self.circuit
                        .nodes
                        .iter_mut()
                        .find(|x| x.id == n.id)
                        .unwrap()
                        .value = n.value.flipped();
                }
            }
        }
    }
    fn zoom_control(&mut self, ui: &mut egui::Ui, key: &str) {
        let id = ui.make_persistent_id(key);
        let editing = self
            .zoom_edit
            .as_ref()
            .is_some_and(|(active, _, _)| *active == id);
        if editing {
            let (_, mut text, focus) = self.zoom_edit.take().unwrap();
            let mut output = egui::TextEdit::singleline(&mut text)
                .id(id)
                .desired_width(60.0)
                .min_size(vec2(72.0, 32.0))
                .margin(vec2(6.0, 5.0))
                .horizontal_align(egui::Align::Center)
                .vertical_align(egui::Align::Center)
                .char_limit(8)
                .hint_text("100%")
                .show(ui);
            if focus {
                output.response.request_focus();
                output
                    .state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(text.chars().count()),
                    )));
                output.state.store(ui.ctx(), id);
            }
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let finished = enter || (!focus && output.response.lost_focus());
            if escape {
                output.response.surrender_focus();
            } else if finished {
                if let Some(zoom) = parse_zoom(&text) {
                    self.set_zoom(zoom);
                    output.response.surrender_focus();
                } else {
                    self.message(tr("Введите масштаб от 0,5 до 250 процентов"), true);
                    if enter {
                        self.zoom_edit = Some((id, text, true));
                    }
                }
            } else {
                self.zoom_edit = Some((id, text, false));
            }
        } else if ui
            .add_sized(
                [72.0, 32.0],
                egui::Button::new(format!("{}%", zoom_text(self.zoom))).corner_radius(9),
            )
            .on_hover_text(tr(
                "Нажмите и введите масштаб: 0,5–250%. Enter — применить, Esc — отменить.",
            ))
            .clicked()
        {
            self.zoom_edit = Some((id, zoom_text(self.zoom), true));
        }
    }
    fn set_zoom(&mut self, zoom: f32) {
        if self.canvas_rect.is_positive() {
            let center = self.canvas_rect.center();
            let world = self.world(center, self.canvas_rect);
            self.zoom = zoom.clamp(0.005, 2.5);
            self.pan = center - self.canvas_rect.min - world.to_vec2() * self.zoom;
        } else {
            self.zoom = zoom.clamp(0.005, 2.5);
        }
    }
    fn inspector(&mut self, ctx: &egui::Context, eval: &Evaluation) {
        egui::SidePanel::right("inspector")
            .default_width(264.0)
            .width_range(0.0..=264.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(card_frame())
            .show(ctx, |ui| {
                ui.set_min_width(0.);
                panel_heading(ui, Icon::Info, tr("Свойства"));
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(tr("Схема"))
                            .size(11.0)
                            .strong()
                            .color(muted()),
                    );
                    ui.add_space(3.0);
                    let mut title = self.circuit.title.clone();
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut title)
                            .desired_width(f32::INFINITY)
                            .margin(vec2(8., 6.))
                            .char_limit(120)
                            .hint_text(tr("Название схемы")),
                    );
                    if response.changed() {
                        self.checkpoint();
                        self.circuit.title = title;
                    }
                    ui.label(
                        RichText::new(if self.dirty() {
                            tr("Есть несохранённые изменения")
                        } else if self.path.is_some() {
                            tr("Все изменения сохранены")
                        } else {
                            tr("Схема ещё не записана в файл")
                        })
                        .size(11.0)
                        .color(muted()),
                    );
                    ui.add_space(3.0);
                    ui.separator();
                    ui.add_space(3.0);
                    if self.selection_count() > 1 {
                        ui.label(RichText::new(format!(
                            "{}: {}",
                            tr("Выбрано элементов"),
                            self.selection_count()
                        )).size(16.).strong());
                        self.alignment_controls(ui);
                        if ui.add_sized([ui.available_width(),30.],egui::Button::new(tr("Копировать группу"))).clicked() {
                            self.copy_selection(ctx);
                        }
                        if ui.add_sized([ui.available_width(),30.],egui::Button::new(tr("Удалить группу"))).clicked() {
                            self.delete();
                        }
                    } else if self.tools.selected.is_some() && self.selected.is_none() && self.selected_wire.is_none() {
                        ui.heading(tr("Комментарий"));
                        if ui.add_sized([ui.available_width(),32.],egui::Button::new(tr("Изменить текст"))).clicked(){self.edit_comment();}
                        if ui.add_sized([ui.available_width(),32.],egui::Button::new(tr("Удалить комментарий"))).clicked(){self.delete_comment();}
                    } else if let Some(n) =
                        self.selected.and_then(|id| self.circuit.node(id)).cloned()
                    {
                        ui.label(
                            RichText::new(tr("Выбранный элемент"))
                                .size(10.0)
                                .color(muted()),
                        );
                        ui.heading(n.kind.name());
                        ui.label(RichText::new(n.kind.description()).size(12.0));
                        ui.add_space(3.0);
                        ui.label(RichText::new(tr("Подпись")).size(12.0).color(muted()));
                        let mut label = n.label.clone();
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut label)
                                    .char_limit(48)
                                    .desired_width(f32::INFINITY)
                                    .margin(vec2(8., 6.)),
                            )
                            .changed()
                        {
                            self.checkpoint();
                            self.circuit
                                .nodes
                                .iter_mut()
                                .find(|x| x.id == n.id)
                                .unwrap()
                                .label = label;
                        }
                        ui.add_space(3.0);
                        if n.kind == Kind::Input {
                            ui.horizontal(|ui| {
                                ui.label(tr("Значение"));
                                if ui
                                    .button(
                                        RichText::new(n.value.text())
                                            .size(22.0)
                                            .color(signal_color(Some(n.value))),
                                    )
                                    .clicked()
                                {
                                    self.checkpoint();
                                    self.circuit
                                        .nodes
                                        .iter_mut()
                                        .find(|x| x.id == n.id)
                                        .unwrap()
                                        .value = n.value.flipped();
                                }
                            });
                        } else {
                            result_band(ui, eval.values.get(&n.id).copied().flatten());
                        }
                        if ui
                            .add_sized(
                                [ui.available_width(), 32.],
                                egui::Button::new(tr("Дублировать")),
                            )
                            .on_hover_text(tr("Ctrl+D — без соединений"))
                            .clicked()
                        {
                            self.duplicate();
                        }
                        if ui
                            .add_sized(
                                [ui.available_width(), 32.],
                                egui::Button::new(tr("Удалить элемент")),
                            )
                            .on_hover_text("Delete")
                            .clicked()
                        {
                            self.delete();
                        }
                    } else if self.selected_wire.is_some() {
                        ui.heading(tr("Соединение"));
                        ui.label(tr("Выбран провод."));
                        ui.label(tr("Перетащите участок провода или его маркер. Ctrl+щелчок — разделить участок."));
                        if ui.add_sized([ui.available_width(), 36.0], egui::Button::new(tr("Автоматическая форма провода"))).clicked() { self.reset_wire_path(); }
                        self.wire_end_controls(ui);
                        if ui.add_sized([ui.available_width(), 36.0], egui::Button::new(tr("Изменить источник"))).clicked() {
                            self.start_rewire(true);
                        }
                        if ui.add_sized([ui.available_width(), 36.0], egui::Button::new(tr("Изменить приёмник"))).clicked() {
                            self.start_rewire(false);
                        }
                        if ui.add_sized([ui.available_width(), 36.0], egui::Button::new(tr("Удалить провод"))).clicked() {
                            self.delete();
                        }
                    } else {
                        ui.label(
                            RichText::new(tr("СВОЙСТВА ЭЛЕМЕНТА"))
                                .size(10.0)
                                .color(muted()),
                        );
                        ui.label(
                            RichText::new(tr("Элемент не выбран"))
                                .size(13.0)
                                .color(muted()),
                        );
                        if self.circuit.nodes.len()>1 && self.circuit.netlist.is_none() {
                            let layout=ui.add_sized([ui.available_width(),32.],egui::Button::new(tr("Упорядочить схему")));
                            if layout.clicked(){self.auto_layout(ctx,true);}
                        }
                    }
                    ui.add_space(3.0);
                    ui.separator();
                    ui.add_space(3.0);
                    if self.circuit.netlist.is_some() {
                        self.netlist_controls(ui, eval);
                    } else {
                        ui.label(RichText::new(tr("Выходы схемы")).size(10.0).color(muted()));
                        let outputs: Vec<_> = self
                            .circuit
                            .nodes
                            .iter()
                            .filter(|n| n.kind == Kind::Output)
                            .collect();
                        if outputs.is_empty() {
                            ui.label(
                                RichText::new(tr("Добавьте элемент «Выход»"))
                                    .size(12.0)
                                    .color(muted()),
                            );
                        }
                        for n in outputs {
                            let value = eval.values.get(&n.id).copied().flatten();
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(bit_text(value))
                                        .size(23.0)
                                        .strong()
                                        .color(signal_color(value)),
                                );
                                ui.add(
                                    egui::Label::new(if n.label.is_empty() {
                                        tr("Выход")
                                    } else {
                                        &n.label
                                    })
                                    .wrap(),
                                );
                            });
                        }
                        ui.add_space(3.0);
                        ui.separator();
                        ui.add_space(3.0);
                    }
                    ui.label(RichText::new(tr("ПРОВЕРКА")).size(10.0).color(muted()));
                    if self.circuit.nodes.is_empty() {
                        ui.label(RichText::new(tr("Холст пуст")).color(muted()));
                    } else if eval.missing.is_empty() {
                        ui.label(
                            RichText::new(tr("Все контакты подключены"))
                                .size(12.0)
                                .color(high()),
                        );
                    } else {
                        ui.label(RichText::new(tr("Есть свободные входы")).color(error()));
                        ui.label(
                            RichText::new(tr("«—» означает, что результат пока нельзя вычислить."))
                                .size(12.0)
                                .color(muted()),
                        );
                        for &(id, port) in eval.missing.iter().take(5) {
                            if let Some(n) = self.circuit.node(id) {
                                let name = if n.label.is_empty() {
                                    n.kind.name()
                                } else {
                                    &n.label
                                };
                                if ui
                                    .add_sized([ui.available_width(), 32.0], egui::Button::new(if xor_112::i18n::is_english() {
                                        format!(
                                            "{} — input {}",
                                            name,
                                            if port == 0 { "A" } else { "B" }
                                        )
                                    } else {
                                        format!(
                                            "{} — вход {}",
                                            name,
                                            if port == 0 { "A" } else { "B" }
                                        )
                                    }).truncate())
                                    .clicked()
                                {
                                    self.selected = Some(id);
                                    self.selected_wire = None;
                                }
                            }
                        }
                    }
                });
            });
    }
    fn screen(&self, p: Pos2, rect: Rect) -> Pos2 {
        rect.min + self.pan + p.to_vec2() * self.zoom
    }
    fn world(&self, p: Pos2, rect: Rect) -> Pos2 {
        ((p - rect.min - self.pan) / self.zoom).to_pos2()
    }
    fn node_rect(&self, n: &Node, rect: Rect) -> Rect {
        Rect::from_min_size(self.screen(pos2(n.x, n.y), rect), NODE_SIZE * self.zoom)
    }
    fn pin_pos(&self, pin: Pin, rect: Rect) -> Option<Pos2> {
        let (id, x, y) = match pin {
            Pin::Out(id) => (id, 120.0, 40.0),
            Pin::In(id, p) => {
                let n = self.indexed_node(id)?;
                (
                    id,
                    0.0,
                    if n.kind.inputs() == 1 {
                        40.0
                    } else if p == 0 {
                        20.0
                    } else {
                        60.0
                    },
                )
            }
        };
        let n = self.indexed_node(id)?;
        Some(self.screen(pos2(n.x + x, n.y + y), rect))
    }
    fn pin_at(&self, p: Pos2, rect: Rect) -> Option<Pin> {
        if self.zoom < 0.3 {
            return None;
        }
        for n in self.circuit.nodes.iter().rev() {
            if !self.node_rect(n, rect).expand(14.0).contains(p) {
                continue;
            }
            let pins = (0..n.kind.inputs())
                .map(|port| Pin::In(n.id, port))
                .chain(n.kind.has_output().then_some(Pin::Out(n.id)));
            for pin in pins {
                if self
                    .pin_pos(pin, rect)
                    .is_some_and(|v| v.distance(p) < 11.0 * self.zoom.max(0.8))
                {
                    return Some(pin);
                }
            }
        }
        None
    }
    fn fit(&mut self, ctx: &egui::Context, rect: Rect) {
        if self.circuit.nodes.is_empty() && self.circuit.comments.is_empty() {
            self.zoom = 1.0;
            self.pan = vec2(60.0, 100.0);
            return;
        }
        let mut bounds = self.comment_bounds(ctx);
        for n in &self.circuit.nodes {
            bounds = bounds.union(Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE));
        }
        let available = rect.size() - vec2(80.0, 80.0);
        self.zoom = (available.x / bounds.width())
            .min(available.y / bounds.height())
            .clamp(0.005, 1.25);
        self.pan = (rect.size() - bounds.size() * self.zoom) * 0.5
            - bounds.min.to_vec2() * self.zoom
            + vec2(0.0, 10.0);
    }
    fn start_rewire(&mut self, source: bool) {
        if let Some(wire) = self
            .selected_wire
            .and_then(|i| self.circuit.wires.get(i))
            .copied()
        {
            self.rewire = Some(wire);
            self.pending_pin = Some(if source {
                Pin::In(wire.to, wire.port)
            } else {
                Pin::Out(wire.from)
            });
            self.tool = None;
            self.template = None;
            self.custom_template = None;
            self.message(
                tr(if source {
                    "Выберите новый выход-источник. Esc — отмена."
                } else {
                    "Выберите новый вход-приёмник. Esc — отмена."
                }),
                false,
            );
        }
    }
    fn connect_pin(&mut self, pin: Pin) {
        if self.pending_pin.is_none() {
            if let Some(w) = self
                .selected_wire
                .and_then(|i| self.circuit.wires.get(i))
                .copied()
            {
                if pin == Pin::Out(w.from) || pin == Pin::In(w.to, w.port) {
                    self.start_rewire(pin == Pin::Out(w.from));
                    return;
                }
            }
        }
        if let Some(start) = self.pending_pin {
            let connection = match (start, pin) {
                (Pin::Out(a), Pin::In(b, p)) | (Pin::In(b, p), Pin::Out(a)) => Some((a, b, p)),
                _ => None,
            };
            if let Some((a, b, p)) = connection {
                let old = self.circuit.clone();
                let result = if let Some(original) = self.rewire {
                    self.circuit.reconnect(
                        original,
                        Wire {
                            from: a,
                            to: b,
                            port: p,
                        },
                    )
                } else {
                    self.circuit.connect(a, b, p)
                };
                match result {
                    Ok(()) => {
                        self.dirty_cache.set(None);
                        if old != self.circuit {
                            self.changed();
                            self.undo.push(old);
                            if self.undo.len()
                                > if self.circuit.nodes.len() > 10000 {
                                    6
                                } else {
                                    80
                                }
                            {
                                self.undo.remove(0);
                            }
                            self.redo.clear();
                        }
                        self.pending_pin = None;
                        self.rewire = None;
                        self.message(tr("Контакты соединены"), false);
                    }
                    Err(e) => self.message(e, true),
                }
            } else if self.rewire.is_none() {
                self.pending_pin = Some(pin);
            }
        } else {
            self.pending_pin = Some(pin);
            self.tool = None;
            self.template = None;
            self.custom_template = None;
            self.message(tr("Выбран первый контакт"), false);
        }
    }
    fn update_canvas_rect(&mut self, rect: Rect) {
        if !self.fit_next && self.canvas_rect.is_positive() {
            self.pan += self.canvas_rect.min - rect.min;
        }
        self.canvas_rect = rect;
    }
    fn canvas(&mut self, ctx: &egui::Context, _eval: &Evaluation) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(paper())
                    .corner_radius(12)
                    .stroke(Stroke::new(1.0_f32, border()))
                    .outer_margin(egui::Margin::symmetric(4, 6)),
            )
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                self.update_canvas_rect(rect);
                if self.fit_next {
                    self.fit(ctx, rect);
                    self.fit_next = false;
                }
                let modal = self.alu_truth.is_some()
                    || self.lab.is_some()
                    || self.tools.edit.is_some()
                    || self.recovery.has_offer()
                    || self.confirm.is_some()
                    || self.truth.is_some()
                    || self.rename.is_some()
                    || self.help_open
                    || self.library_rename.is_some()
                    || self.library_delete.is_some();
                let popup = response.context_menu_opened();
                let map = self.map_view(ctx, rect);
                let on_map = self.map_input(ui, rect, map, modal || popup);
                let on_comment = !modal
                    && !popup
                    && !on_map
                    && !self.tools.placing
                    && self.comment_input(&response, rect);
                let blocked = modal || popup || on_map || on_comment;
                let pointer = response.hover_pos().filter(|_| !blocked);
                if !blocked {
                    if let Some(p) = pointer {
                        let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                        if scroll != 0.0 {
                            let before = self.world(p, rect);
                            self.zoom = (self.zoom * (scroll * 0.002).exp()).clamp(0.005, 2.5);
                            self.pan = p - rect.min - before.to_vec2() * self.zoom;
                        }
                    }
                    if !self.tools.placing
                        && response.contains_pointer()
                        && ctx.input(|i| i.pointer.primary_pressed())
                    {
                        self.tools.deselect();
                    }
                    self.group_drag(ctx, &response, rect);
                    self.update_wire_drag(ctx, rect);
                    let was_dragging = self.drag_origin.is_some()
                        || self.marquee.is_some()
                        || self.wire_drag.is_some();
                    if response.dragged_by(PointerButton::Middle)
                        || response.dragged_by(PointerButton::Secondary)
                    {
                        self.pan += ctx.input(|i| i.pointer.delta());
                    }
                    // A global release also covers releasing outside the canvas.
                    if ctx.input(|i| i.pointer.button_released(PointerButton::Primary))
                        || response.drag_stopped_by(PointerButton::Primary)
                    {
                        self.drag_node = None;
                        self.drag_origin = None;
                        self.group_origins.clear();
                        self.marquee = None;
                        self.canvas_press = None;
                        self.wire_drag = None;
                    }
                    if response.clicked_by(PointerButton::Primary) && !was_dragging {
                        if let Some(p) = pointer {
                            if self.tools.placing {
                                self.new_comment(self.world(p, rect));
                            } else if let Some(source) = self.custom_template.clone() {
                                let world = snap_position(self.world(p, rect), self.snap);
                                self.place_custom(&source, world);
                            } else if ctx.input(|i| i.modifiers.shift || i.modifiers.command) {
                                if let Some(n) = self
                                    .circuit
                                    .nodes
                                    .iter()
                                    .rev()
                                    .find(|n| self.node_rect(n, rect).expand(12.0).contains(p))
                                {
                                    self.toggle_group(n.id);
                                } else if let Some(i) = self.wire_at(p, rect) {
                                    self.split_wire_segment(i, p, rect);
                                }
                            } else if let Some(template) = self.template {
                                let world = snap_position(self.world(p, rect), self.snap);
                                self.place_template(template, world);
                            } else if self.zoom < 0.3 {
                                let closest = self
                                    .circuit
                                    .nodes
                                    .iter()
                                    .filter_map(|n| {
                                        let d = self.node_rect(n, rect).center().distance(p);
                                        (d < 20.0).then_some((n.id, d))
                                    })
                                    .min_by(|a, b| a.1.total_cmp(&b.1));
                                if let Some((id, _)) = closest {
                                    self.focus_gate(id);
                                }
                            } else if let Some(id) = self.label_at(p, rect) {
                                let n = self.circuit.node(id).unwrap();
                                self.group.clear();
                                self.rename = Some(Rename {
                                    id,
                                    draft: if n.label.is_empty() {
                                        n.kind.name().into()
                                    } else {
                                        n.label.clone()
                                    },
                                    focus: true,
                                });
                                self.selected = Some(id);
                                self.selected_wire = None;
                                self.pending_pin = None;
                                self.rewire = None;
                                self.tool = None;
                                self.template = None;
                                self.custom_template = None;
                            } else if let Some(pin) = self.pin_at(p, rect) {
                                self.connect_pin(pin);
                            } else if let Some(n) = self
                                .circuit
                                .nodes
                                .iter()
                                .rev()
                                .find(|n| self.node_rect(n, rect).contains(p))
                                .cloned()
                            {
                                let was_group =
                                    self.is_selected(n.id) && self.selection_count() > 1;
                                if !was_group {
                                    self.group.clear();
                                }
                                self.selected = Some(n.id);
                                self.selected_wire = None;
                                if !was_group && self.pending_pin.is_none() && n.kind == Kind::Input
                                {
                                    self.checkpoint();
                                    self.circuit
                                        .nodes
                                        .iter_mut()
                                        .find(|x| x.id == n.id)
                                        .unwrap()
                                        .value = n.value.flipped();
                                }
                            } else if let Some(kind) = self.tool {
                                let world = placement_position(self.world(p, rect), self.snap);
                                if world.x.abs() <= 100_000.0 && world.y.abs() <= 100_000.0 {
                                    self.checkpoint();
                                    match self.circuit.add(kind, world.x, world.y) {
                                        Ok(id) => {
                                            self.selected = Some(id);
                                            self.selected_wire = None;
                                            self.tool = None;
                                            self.template = None;
                                            self.custom_template = None;
                                            self.message(tr("Элемент добавлен"), false);
                                        }
                                        Err(e) => self.message(e, true),
                                    }
                                }
                            } else {
                                self.selected = None;
                                self.group.clear();
                                self.pending_pin = None;
                                self.rewire = None;
                                if let Some(id) = self.compact_source_at(p, rect) {
                                    self.selected = Some(id);
                                    self.selected_wire = None;
                                } else {
                                    self.selected_wire = self.wire_at(p, rect);
                                }
                            }
                        }
                    }
                }
                if !blocked || response.context_menu_opened() {
                    self.canvas_menu(&response, rect);
                }
                let painter = ui.painter_at(rect);
                if self.grid {
                    let mut step = GRID_STEP * self.zoom;
                    while step < 8.0 {
                        step *= 5.0;
                    }
                    let origin = rect.min + self.pan;
                    for vertical in [true, false] {
                        let (low, high, offset) = if vertical {
                            (rect.left(), rect.right(), origin.x)
                        } else {
                            (rect.top(), rect.bottom(), origin.y)
                        };
                        let first = ((low - offset) / step).floor() as i32;
                        let last = ((high - offset) / step).ceil() as i32;
                        for index in first..=last {
                            let position = offset + index as f32 * step;
                            let major = index.rem_euclid(5) == 0;
                            let color = if major {
                                tint(Color32::from_rgb(222, 229, 225))
                            } else {
                                tint(Color32::from_rgb(239, 243, 241))
                            };
                            let points = if vertical {
                                [pos2(position, rect.top()), pos2(position, rect.bottom())]
                            } else {
                                [pos2(rect.left(), position), pos2(rect.right(), position)]
                            };
                            painter.line_segment(
                                points,
                                Stroke::new(if major { 1.0_f32 } else { 0.6_f32 }, color),
                            );
                        }
                    }
                }
                let fresh = self.cached_evaluation();
                self.router.refresh(&self.circuit.nodes);
                self.prepare_wire_spatial();
                self.paint_connections(&painter, rect, &fresh);
                if let Some(pin) = self.pending_pin {
                    if let (Some(a), Some(p)) = (self.pin_pos(pin, rect), pointer) {
                        let (a, b) = if matches!(pin, Pin::Out(_)) {
                            (a, p)
                        } else {
                            (p, a)
                        };
                        draw_wire(&painter, a, b, Stroke::new(2.0 * self.zoom, accent()));
                    }
                }
                if !blocked {
                    if let Some(p) = pointer {
                        if let Some(i) = self.wire_at(p, rect) {
                            let w = self.circuit.wires[i];
                            if matches!(self.routed(&w, rect), routing::Route::Blocked) {
                                response.clone().on_hover_text(tr(
                                    "Не удалось проложить провод: раздвиньте элементы",
                                ));
                            }
                            response.clone().on_hover_text(format!(
                                "{} → {} — {} {}",
                                self.connection_node_name(w.from),
                                self.connection_node_name(w.to),
                                tr("Контакт"),
                                w.port + 1
                            ));
                        } else if let Some(id) = self.compact_source_at(p, rect) {
                            response.clone().on_hover_text(format!(
                                "{} — {}",
                                self.connection_node_name(id),
                                tr("Выберите соединение, чтобы проследить провод.")
                            ));
                        }
                    }
                }
                let hover_pin = pointer.and_then(|p| self.pin_at(p, rect));
                for n in &self.circuit.nodes {
                    self.paint_node(&painter, n, rect, &fresh, hover_pin);
                }
                if self.selection_count() > 1 {
                    if let Some(bounds) = self.selection_bounds(rect) {
                        painter.rect_stroke(
                            bounds,
                            3.0,
                            Stroke::new(1.0_f32, accent()),
                            egui::StrokeKind::Outside,
                        );
                    }
                }
                self.paint_wire_handles(&painter, rect);
                if let Some((a, b, _)) = &self.marquee {
                    let selection =
                        Rect::from_two_pos(self.screen(*a, rect), self.screen(*b, rect));
                    painter.rect(
                        selection,
                        0.0,
                        accent().gamma_multiply(0.10),
                        Stroke::new(1.0_f32, accent()),
                        egui::StrokeKind::Inside,
                    );
                }
                if self.zoom < 0.12 {
                    if let Some(layout) = &self.circuit.netlist {
                        for section in &layout.sections {
                            let compact = self.zoom < 0.02;
                            if compact
                                && matches!(
                                    section.name.as_str(),
                                    "ADD" | "SUB" | "SELECT" | "Выходы"
                                )
                            {
                                continue;
                            }
                            if let Some(n) = self.indexed_node(section.anchor) {
                                let p = self.screen(pos2(n.x, n.y), rect);
                                painter.text(
                                    p - vec2(0.0, 8.0),
                                    Align2::LEFT_BOTTOM,
                                    if compact && section.name == "Входы" {
                                        tr("Входы — ADD — SUB — SELECT — Выходы")
                                    } else {
                                        tr(&section.name)
                                    },
                                    FontId::proportional(13.0),
                                    ink(),
                                );
                            }
                        }
                    }
                }
                if self.circuit.nodes.is_empty() && self.circuit.comments.is_empty() {
                    painter.text(
                        rect.center() - vec2(0.0, 20.0),
                        Align2::CENTER_CENTER,
                        tr("Пустая схема"),
                        FontId::proportional(21.0),
                        muted(),
                    );
                }
                if self.tools.placing {
                    if let Some(p) = pointer {
                        let top = self.screen(snap_position(self.world(p, rect), self.snap), rect);
                        painter.rect(
                            Rect::from_min_size(top, vec2(180., 40.) * self.zoom),
                            6.,
                            accent().gamma_multiply(0.10),
                            Stroke::new(1.3_f32, accent()),
                            egui::StrokeKind::Inside,
                        );
                        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                    }
                } else if self.template.is_some() || self.custom_template.is_some() {
                    if let Some(p) = pointer.filter(|p| rect.contains(*p)) {
                        let source = self
                            .custom_template
                            .clone()
                            .unwrap_or_else(|| Arc::new(self.template.unwrap().build()));
                        let min = source
                            .nodes
                            .iter()
                            .fold(pos2(f32::INFINITY, f32::INFINITY), |p, n| {
                                pos2(p.x.min(n.x), p.y.min(n.y))
                            });
                        let origin = snap_position(self.world(p, rect), self.snap);
                        for n in &source.nodes {
                            painter.rect_stroke(
                                Rect::from_min_size(
                                    self.screen(origin + vec2(n.x - min.x, n.y - min.y), rect),
                                    NODE_SIZE * self.zoom,
                                ),
                                12.0 * self.zoom,
                                Stroke::new(1.2_f32, accent()),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                } else if self.tool.is_some() {
                    if let Some(p) = pointer {
                        if rect.contains(p) {
                            painter.rect_stroke(
                                Rect::from_min_size(
                                    self.screen(
                                        placement_position(self.world(p, rect), self.snap),
                                        rect,
                                    ),
                                    NODE_SIZE * self.zoom,
                                ),
                                12.0,
                                Stroke::new(1.5_f32, accent()),
                                egui::StrokeKind::Outside,
                            );
                        }
                    }
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                } else if pointer.is_some_and(|p| self.label_at(p, rect).is_some()) {
                    ctx.set_cursor_icon(egui::CursorIcon::Text);
                } else if hover_pin.is_some() {
                    ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                }
                self.paint_comments(&painter, rect, true);
                self.paint_map(&painter, rect, map);
            });
    }
    fn place_template(&mut self, template: Template, position: Pos2) {
        let mut next = self.circuit.clone();
        match next.insert_template(template, position.x, position.y) {
            Ok(_) => {
                self.checkpoint();
                self.circuit = next;
                self.clear_selection();
                self.template = None;
                self.custom_template = None;
                self.tool = None;
                self.message(tr("Схема вставлена"), false);
            }
            Err(e) => self.message(e, true),
        }
    }
    fn label_at(&self, p: Pos2, rect: Rect) -> Option<NodeId> {
        if self.zoom < 0.3 {
            return None;
        }
        self.circuit
            .nodes
            .iter()
            .rev()
            .find(|n| {
                let r = self.node_rect(n, rect);
                let label = Rect::from_center_size(
                    r.center_top() - vec2(0.0, 16.0 * self.zoom),
                    vec2(155.0, 26.0) * self.zoom,
                );
                let kind = Rect::from_min_max(
                    r.min + vec2(24.0, 64.0) * self.zoom,
                    r.min + vec2(96.0, 80.0) * self.zoom,
                );
                label.contains(p)
                    || (!matches!(n.kind, Kind::Input | Kind::Output) && kind.contains(p))
            })
            .map(|n| n.id)
    }
    fn wire_at(&self, p: Pos2, rect: Rect) -> Option<usize> {
        if self.zoom < 0.12 {
            return None;
        }
        // The explicitly selected full route has priority over compact stubs.
        if let Some(i) = self.selected_wire {
            if self.connection_hit(i, p, rect) {
                return Some(i);
            }
        }
        self.connection_candidates(Rect::from_min_max(p, p), rect)
            .into_iter()
            .rev()
            .find(|&i| self.connection_hit(i, p, rect))
    }

    fn paint_node(
        &self,
        painter: &egui::Painter,
        n: &Node,
        rect: Rect,
        eval: &Evaluation,
        hover: Option<Pin>,
    ) {
        let r = self.node_rect(n, rect);
        if !rect.intersects(r.expand(40.0)) {
            return;
        }
        let z = self.zoom;
        let selected = self.is_selected(n.id);
        let value = eval.values.get(&n.id).copied().flatten();
        let color = signal_color(value);
        // Selection is independent of decorative element frames, including inputs and outputs.
        if selected {
            painter.rect(
                r.expand(4.0),
                if self.show_frames {
                    (12.0 * z + 4.0).clamp(3.0, 34.0)
                } else {
                    3.0
                },
                accent().gamma_multiply(0.20),
                if self.show_frames {
                    Stroke::NONE
                } else {
                    Stroke::new(1.5_f32, accent())
                },
                egui::StrokeKind::Outside,
            );
        }
        if z < 0.12 {
            painter.rect_filled(r, 0.0, color);
            return;
        }
        if self.show_frames {
            painter.rect_filled(
                r,
                (12.0 * z).clamp(3.0, 30.0),
                if selected {
                    tint(Color32::from_rgb(232, 246, 236))
                } else {
                    panel()
                },
            );
            painter.rect_stroke(
                r,
                (12.0 * z).clamp(3.0, 30.0),
                Stroke::new(
                    if selected { 1.7_f32 } else { 1.0_f32 },
                    if selected { accent() } else { border() },
                ),
                egui::StrokeKind::Outside,
            );
        }
        let at = |x: f32, y: f32| r.min + vec2(x, y - 2.0) * z;
        if n.kind == Kind::Input || n.kind == Kind::Output {
            let center = at(60.0, 42.0);
            painter.circle_filled(
                center,
                23.0 * z,
                if value == Some(Bit::One) {
                    tint(Color32::from_rgb(229, 245, 238))
                } else {
                    tint(Color32::from_rgb(238, 244, 240))
                },
            );
            painter.circle_stroke(center, 23.0 * z, Stroke::new(1.6 * z, color));
            painter.text(
                center,
                Align2::CENTER_CENTER,
                bit_text(value),
                FontId::proportional(25.0 * z),
                color,
            );
            if n.kind == Kind::Input {
                painter.line_segment(
                    [at(84.0, 42.0), at(113.0, 42.0)],
                    Stroke::new(1.8 * z, color),
                );
            } else {
                painter.line_segment([at(7.0, 42.0), at(36.0, 42.0)], Stroke::new(1.8 * z, color));
            }
        } else {
            let stroke = Stroke::new(
                if selected { 2.4 * z } else { 1.8 * z },
                if selected { accent() } else { ink() },
            );
            gate_shapes::draw(painter, r.min, z, n.kind, stroke);
            painter.text(
                at(60.0, 74.0),
                Align2::CENTER_CENTER,
                n.kind.name(),
                FontId::proportional(9.0 * z),
                muted(),
            );
        }
        {
            let name = if n.label.is_empty() {
                n.kind.name()
            } else {
                &n.label
            };
            let label = if name.chars().count() > 19 {
                format!("{}…", name.chars().take(18).collect::<String>())
            } else {
                name.to_owned()
            };
            painter.text(
                at(60.0, -14.0),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(13.0 * z),
                if selected { accent() } else { ink() },
            );
        }
        let pins = (0..n.kind.inputs())
            .map(|p| Pin::In(n.id, p))
            .chain(n.kind.has_output().then_some(Pin::Out(n.id)));
        for pin in pins {
            let p = self.pin_pos(pin, rect).unwrap();
            let input_value = match pin {
                Pin::Out(_) => value,
                Pin::In(id, port) => self
                    .sources
                    .get(&(id, port))
                    .and_then(|from| eval.values.get(from).copied().flatten()),
            };
            let active = hover == Some(pin) || self.pending_pin == Some(pin);
            if active {
                painter.circle_filled(p, 10.0 * z, tint(Color32::from_rgb(211, 237, 220)));
            }
            painter.circle_filled(p, 5.5 * z, panel());
            painter.circle_stroke(
                p,
                5.5 * z,
                Stroke::new(
                    2.0 * z,
                    if active {
                        accent()
                    } else {
                        signal_color(input_value)
                    },
                ),
            );
        }
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        self.help_dialog(ctx);
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.confirm = None;

            self.truth = None;
            self.truth_parts.clear();
            self.rename = None;
        }
        if let Some(mut rename) = self.rename.take() {
            let mut accept = false;
            let mut cancel = false;
            egui::Modal::new(Id::new("rename_element")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading(tr("Название элемента"));
                ui.label(tr("Введите новую подпись на схеме."));
                let response = ui.add(
                    egui::TextEdit::singleline(&mut rename.draft)
                        .char_limit(48)
                        .desired_width(f32::INFINITY),
                );
                if rename.focus {
                    response.request_focus();
                    rename.focus = false;
                }
                accept = ctx.input(|i| i.key_pressed(Key::Enter));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(tr("Применить")).clicked() {
                        accept = true;
                    }
                    if ui.button(tr("Отмена")).clicked() {
                        cancel = true;
                    }
                });
            });
            if accept {
                let label = rename.draft.trim().to_owned();
                if self
                    .circuit
                    .node(rename.id)
                    .is_some_and(|n| n.label != label)
                {
                    self.checkpoint();
                    self.circuit
                        .nodes
                        .iter_mut()
                        .find(|n| n.id == rename.id)
                        .unwrap()
                        .label = label;
                    self.message(tr("Название элемента изменено"), false);
                }
            } else if !cancel {
                self.rename = Some(rename);
            }
        }
        if let Some(action) = self.confirm {
            egui::Modal::new(Id::new("unsaved")).show(ctx, |ui| {
                ui.set_width(420.0);
                ui.heading(tr("Сохранить изменения?"));
                ui.label(tr(
                    "В текущей схеме есть изменения, которые ещё не записаны в файл.",
                ));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button(tr("Сохранить")).clicked() && self.save(false) {
                        self.confirm = None;
                        self.perform(action);
                    }
                    if ui.button(tr("Не сохранять")).clicked() {
                        self.confirm = None;
                        self.perform(action);
                    }
                    if ui.button(tr("Отмена")).clicked() {
                        self.confirm = None;
                    }
                });
            });
        }
        if let Some(table) = self.truth.clone() {
            egui::Modal::new(Id::new("truth"))
                .area(
                    egui::Modal::default_area(Id::new("truth"))
                        .anchor(Align2::CENTER_TOP, vec2(0.0, 24.0)),
                )
                .show(ctx, |ui| {
                    ui.set_width((ctx.screen_rect().width() - 80.0).clamp(360.0, 1200.0));
                    ui.heading(tr("Таблица истинности"));
                    ui.label(
                        RichText::new(tr("Все сочетания входных битов и вычисленные выходы"))
                            .size(12.0)
                            .color(muted()),
                    );
                    ui.separator();
                    if self.truth_parts.len() > 1 {
                        let before = self.truth_part;
                        egui::ComboBox::from_id_salt("truth_component")
                            .width(ui.available_width())
                            .selected_text(&self.truth_parts[self.truth_part].title)
                            .show_ui(ui, |ui| {
                                for (i, part) in self.truth_parts.iter().enumerate() {
                                    ui.selectable_value(&mut self.truth_part, i, &part.title);
                                }
                            });
                        if before != self.truth_part {
                            self.truth = Some(self.truth_page(0));
                        }
                        ui.label(
                            RichText::new(tr("Каждая независимая схема имеет свою таблицу"))
                                .size(12.0)
                                .color(muted()),
                        );
                    }
                    match &table {
                        Err(e) => {
                            ui.colored_label(error(), e);
                        }
                        Ok(table) => {
                            let pages = table.total_rows.div_ceil(256);
                            let mut page = table.start_row / 256 + 1;
                            ui.horizontal(|ui| {
                                if ui.add_enabled(page > 1, egui::Button::new("◀")).clicked() {
                                    page -= 1;
                                }
                                ui.label(tr("Страница"));
                                ui.add(egui::DragValue::new(&mut page).range(1..=pages));
                                ui.label(format!("/ {pages}"));
                                if ui
                                    .add_enabled(page < pages, egui::Button::new("▶"))
                                    .clicked()
                                {
                                    page += 1;
                                }
                            });
                            if page != table.start_row / 256 + 1 {
                                self.truth = Some(self.truth_page(page - 1));
                            }
                            egui::ScrollArea::both()
                                .id_salt(("truth_rows", self.truth_part, table.start_row))
                                .max_width(ui.available_width())
                                .auto_shrink([false, true])
                                .max_height(
                                    (ctx.screen_rect().height() - 260.0).clamp(160.0, 700.0),
                                )
                                .show_rows(ui, 22.0, table.rows.len() + 1, |ui, visible| {
                                    let columns = table.inputs.len() + table.outputs.len();
                                    let width = columns as f32 * 76.0;
                                    ui.set_min_width(width);
                                    for row in visible {
                                        let (r, _) = ui
                                            .allocate_exact_size(vec2(width, 22.0), Sense::hover());
                                        if row == 0 || row % 2 == 0 {
                                            ui.painter().rect_filled(
                                                r,
                                                0.0,
                                                ctx.style().visuals.faint_bg_color,
                                            );
                                        }
                                        ui.scope_builder(
                                            egui::UiBuilder::new().max_rect(r).layout(
                                                egui::Layout::left_to_right(egui::Align::Center),
                                            ),
                                            |ui| {
                                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                                if row == 0 {
                                                    for (id, name) in
                                                        table.inputs.iter().chain(&table.outputs)
                                                    {
                                                        let title = if name.is_empty() {
                                                            format!("{} #{id}", tr("Бит"))
                                                        } else {
                                                            name.clone()
                                                        };
                                                        ui.add_sized(
                                                            [76.0, 22.0],
                                                            egui::Label::new(
                                                                RichText::new(&title).strong(),
                                                            )
                                                            .truncate(),
                                                        )
                                                        .on_hover_text(title);
                                                    }
                                                } else {
                                                    let (input, output) = &table.rows[row - 1];
                                                    for bit in input.iter().chain(output) {
                                                        ui.add_sized(
                                                            [76.0, 22.0],
                                                            egui::Label::new(
                                                                RichText::new(bit.text())
                                                                    .monospace()
                                                                    .color(signal_color(Some(
                                                                        *bit,
                                                                    ))),
                                                            ),
                                                        );
                                                    }
                                                }
                                            },
                                        );
                                        let x = r.left() + table.inputs.len() as f32 * 76.0;
                                        ui.painter().line_segment(
                                            [pos2(x, r.top()), pos2(x, r.bottom())],
                                            Stroke::new(1.0_f32, border()),
                                        );
                                    }
                                });
                            if ui.button(tr("Скопировать страницу")).clicked() {
                                let mut t = table
                                    .inputs
                                    .iter()
                                    .chain(&table.outputs)
                                    .map(|(_, s)| s.as_str())
                                    .collect::<Vec<_>>()
                                    .join("\t");
                                for (a, b) in &table.rows {
                                    t.push('\n');
                                    t.push_str(
                                        &a.iter()
                                            .chain(b)
                                            .map(|v| v.text())
                                            .collect::<Vec<_>>()
                                            .join("\t"),
                                    );
                                }
                                ctx.copy_text(t);
                            }
                        }
                    }
                    if ui.button(tr("Закрыть")).clicked() {
                        self.truth = None;
                        self.truth_parts.clear();
                    }
                });
        }
    }
}

impl Editor {
    pub fn ui(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.dirty() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.confirm = Some(Action::Quit);
            } else {
                self.allow_close = true;
            }
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.prepare_preferences(ctx);
        // Rounded panels leave gaps: paint an opaque workspace beneath them.
        ctx.layer_painter(egui::LayerId::background()).rect_filled(
            ctx.screen_rect(),
            0.,
            workspace(),
        );
        if self.lab.is_none() && self.alu_truth.is_none() {
            self.shortcuts(ctx);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(
            if xor_112::i18n::is_english() {
                format!(
                    "{}{} — XOR-112",
                    self.circuit.title,
                    if self.dirty() { " *" } else { "" }
                )
            } else {
                format!(
                    "{}{} — XOR-112",
                    self.circuit.title,
                    if self.dirty() { " *" } else { "" }
                )
            },
        ));
        self.toolbar(ctx);
        self.status_bar(ctx);
        if self.circuit.alu64.is_some() {
            if !self.hide_properties {
                self.alu_panel(ctx);
            }
            self.alu_canvas(ctx);
        } else {
            let eval = self.cached_evaluation();
            if !self.hide_library {
                self.palette(ctx);
            }
            if !self.hide_properties {
                self.inspector(ctx, &eval);
            }
            self.canvas(ctx, &eval);
        }
        self.dialogs(ctx);
        self.lab_dialog(ctx);
        self.alu_truth_dialog(ctx);
        self.library_dialogs(ctx);
        self.comment_dialog(ctx);
        self.recovery_dialog(ctx);
        self.persist_preferences(ctx);
        if std::mem::take(&mut self.dirty_pending) {
            self.dirty_cache.set(None);
        }
        if self.selected.is_some() || self.selected_wire.is_some() {
            self.tools.deselect();
        }
        self.autosave_tick(ctx);
        // Immediate-mode painting can display a just-edited value one frame late.
        if ctx.input(|i| i.pointer.any_released() || !i.events.is_empty()) {
            ctx.request_repaint();
        }
    }
}

fn signal_color(value: Option<Bit>) -> Color32 {
    match value {
        Some(Bit::One) => high(),
        Some(Bit::Zero) => low(),
        None => error(),
    }
}
fn bit_text(value: Option<Bit>) -> &'static str {
    value.map(Bit::text).unwrap_or("—")
}
fn wire_controls(a: Pos2, b: Pos2) -> [Pos2; 4] {
    let bend = ((b.x - a.x).abs() * 0.5).clamp(45.0, 200.0);
    [a, a + vec2(bend, 0.0), b - vec2(bend, 0.0), b]
}
fn draw_wire(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        wire_controls(a, b),
        false,
        Color32::TRANSPARENT,
        stroke,
    ));
}
fn wire_points(a: Pos2, b: Pos2) -> Vec<Pos2> {
    let [a, b, c, d] = wire_controls(a, b);
    (0..=40)
        .map(|i| {
            let t = i as f32 / 40.0;
            let u = 1.0 - t;
            (a.to_vec2() * u * u * u
                + b.to_vec2() * 3.0 * u * u * t
                + c.to_vec2() * 3.0 * u * t * t
                + d.to_vec2() * t * t * t)
                .to_pos2()
        })
        .collect()
}
fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(0.0001)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn ribbon_caption(ui: &mut egui::Ui, title: &str, width: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(11.0),
        muted(),
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), title));
}

impl eframe::App for Editor {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        appearance::set_theme(self.theme);
        appearance::set_dark(self.dark);
        workspace().to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_preferences();
    }
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ui(ctx);
    }
}

fn snap_position(position: Pos2, enabled: bool) -> Pos2 {
    let bounded = pos2(
        position.x.clamp(-100_000.0, 100_000.0),
        position.y.clamp(-100_000.0, 100_000.0),
    );
    if enabled {
        pos2(
            (bounded.x / GRID_STEP).round() * GRID_STEP,
            (bounded.y / GRID_STEP).round() * GRID_STEP,
        )
    } else {
        bounded
    }
}
fn placement_position(pointer: Pos2, snap: bool) -> Pos2 {
    snap_position(pointer - NODE_SIZE * 0.5, snap)
}
fn drag_position(origin: Pos2, grab: Pos2, pointer: Pos2, snap: bool) -> Pos2 {
    snap_position(origin + (pointer - grab), snap)
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui::{Event, Modifiers, RawInput};
    include!("revision_tests.rs");
    include!("update250_tests.rs");
    include!("update260_tests.rs");
    include!("alu_layout_tests.rs");

    fn frame(
        app: &mut Editor,
        ctx: &egui::Context,
        time: &mut f64,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        *time += 0.02;
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
                time: Some(*time),
                events,
                ..Default::default()
            },
            |ctx| app.ui(ctx),
        )
    }
    fn fixture() -> (Editor, egui::Context, f64) {
        let ctx = egui::Context::default();
        let mut app = Editor::from_context(&ctx);
        let mut time = 0.0;
        frame(&mut app, &ctx, &mut time, vec![]);
        frame(&mut app, &ctx, &mut time, vec![]);
        (app, ctx, time)
    }
    fn pointer(p: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }
    fn click(app: &mut Editor, ctx: &egui::Context, time: &mut f64, p: Pos2) {
        frame(app, ctx, time, vec![Event::PointerMoved(p)]);
        frame(app, ctx, time, vec![pointer(p, true)]);
        frame(app, ctx, time, vec![pointer(p, false)]);
    }
    #[test]
    fn drag_snaps_live_at_different_zoom_and_releases_outside_canvas() {
        for zoom in [0.5, 1.0, 1.6] {
            let (mut app, ctx, mut time) = fixture();
            app.zoom = zoom;
            app.pan = vec2(20.0, 70.0);
            app.fit_next = false;
            frame(&mut app, &ctx, &mut time, vec![]);
            let before = app.circuit.clone();
            let start = app
                .node_rect(app.circuit.node(3).unwrap(), app.canvas_rect)
                .center();
            frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(start)]);
            frame(&mut app, &ctx, &mut time, vec![pointer(start, true)]);
            for delta in [vec2(13.0, 12.0), vec2(23.0, 21.0), vec2(37.0, 29.0)] {
                frame(
                    &mut app,
                    &ctx,
                    &mut time,
                    vec![Event::PointerMoved(start + delta * zoom)],
                );
            }
            let n = app.circuit.node(3).unwrap();
            assert_eq!((n.x, n.y), (380.0, 120.0), "live snap at zoom {zoom}");
            let outside = app.canvas_rect.right_bottom() + vec2(25.0, 12.0);
            frame(
                &mut app,
                &ctx,
                &mut time,
                vec![Event::PointerMoved(outside), pointer(outside, false)],
            );
            assert!(app.drag_node.is_none());
            let n = app.circuit.node(3).unwrap();
            assert_eq!(n.x.rem_euclid(GRID_STEP), 0.0);
            assert_eq!(n.y.rem_euclid(GRID_STEP), 0.0);
            assert_eq!(app.undo.len(), 1);
            app.undo();
            assert_eq!(app.circuit, before);
        }
    }
    #[test]
    fn snap_can_be_disabled_and_small_movements_accumulate() {
        let (mut app, ctx, mut time) = fixture();
        app.snap = false;
        app.zoom = 1.0;
        app.pan = vec2(20.0, 70.0);
        app.fit_next = false;
        frame(&mut app, &ctx, &mut time, vec![]);
        let start = app
            .node_rect(app.circuit.node(3).unwrap(), app.canvas_rect)
            .center();
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![Event::PointerMoved(start), pointer(start, true)],
        );
        for i in 1..=37 {
            frame(
                &mut app,
                &ctx,
                &mut time,
                vec![Event::PointerMoved(start + vec2(i as f32, 0.0))],
            );
        }
        let n = app.circuit.node(3).unwrap();
        assert_eq!(n.x, 377.0);
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![pointer(start + vec2(37.0, 0.0), false)],
        );
        assert_eq!(app.circuit.node(3).unwrap().x, 377.0);
    }
    #[test]
    fn placement_and_all_pins_align_with_grid() {
        let (mut app, ctx, mut time) = fixture();
        app.zoom = 0.8;
        app.pan = vec2(20.0, 70.0);
        app.fit_next = false;
        app.tool = Some(Kind::Not);
        frame(&mut app, &ctx, &mut time, vec![]);
        let p = app.screen(pos2(503.0, 461.0), app.canvas_rect);
        click(&mut app, &ctx, &mut time, p);
        let n = app.circuit.nodes.last().unwrap();
        assert_eq!(n.kind, Kind::Not);
        assert_eq!((n.x, n.y), (440.0, 420.0));
        for n in &app.circuit.nodes {
            for pin in (0..n.kind.inputs())
                .map(|p| Pin::In(n.id, p))
                .chain(n.kind.has_output().then_some(Pin::Out(n.id)))
            {
                let p = app.world(app.pin_pos(pin, app.canvas_rect).unwrap(), app.canvas_rect);
                assert!((p.x / GRID_STEP - (p.x / GRID_STEP).round()).abs() < 0.0001);
                assert!((p.y / GRID_STEP - (p.y / GRID_STEP).round()).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn clicking_a_name_renames_without_toggling_the_input() {
        let (mut app, ctx, mut time) = fixture();
        let value = app.circuit.node(1).unwrap().value;
        let p = app
            .node_rect(app.circuit.node(1).unwrap(), app.canvas_rect)
            .center_top()
            - vec2(0.0, 16.0 * app.zoom);
        click(&mut app, &ctx, &mut time, p);
        assert_eq!(app.rename.as_ref().unwrap().id, 1);
        assert_eq!(app.circuit.node(1).unwrap().value, value);
        app.rename.as_mut().unwrap().draft = "Вход A".into();
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert_eq!(app.circuit.node(1).unwrap().label, "Вход A");
        app.undo();
        assert_eq!(app.circuit.node(1).unwrap().label, "A");
    }
    #[test]
    fn selected_palette_is_rounded_and_cards_can_be_hidden() {
        let (mut app, ctx, mut time) = fixture();
        assert!(app.show_frames);
        app.tool = Some(Kind::And);
        app.selected = Some(3);
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let selected: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Rect(r) = &s.shape {
                    Some(r)
                } else {
                    None
                }
            })
            .filter(|r| {
                r.rect.left() < 204.0
                    && r.rect.top() > app.canvas_rect.top()
                    && r.fill == ctx.style().visuals.selection.bg_fill
            })
            .collect();
        assert!(!selected.is_empty());
        assert!(selected.iter().all(|r| r.corner_radius.nw > 0
            && r.corner_radius.ne > 0
            && r.corner_radius.sw > 0
            && r.corner_radius.se > 0));
        let node_rect = app.node_rect(app.circuit.node(3).unwrap(), app.canvas_rect);
        let has_card = |out: &egui::FullOutput| {
            out.shapes
                .iter()
                .any(|s| matches!(&s.shape,egui::Shape::Rect(r) if r.rect==node_rect))
        };
        assert!(has_card(&out));
        app.show_frames = false;
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        assert!(!has_card(&out));
    }
    #[test]
    fn workspace_covers_panel_gaps_in_every_theme() {
        for theme in [Theme::Green, Theme::Blue, Theme::Gray] {
            let (mut app, ctx, mut time) = fixture();
            app.theme = theme;
            let out = frame(&mut app, &ctx, &mut time, vec![]);
            let clear = eframe::App::clear_color(&app, &ctx.style().visuals);
            assert_eq!(clear[3], 1.0);
            assert!(clear[..3].iter().all(|c| *c > 0.85));
            assert!(out.shapes.iter().any(|s| matches!(&s.shape,
                egui::Shape::Rect(r) if r.rect.contains_rect(ctx.screen_rect()) && r.fill == workspace() && r.fill.a() == 255)));
        }
    }
    #[test]
    fn redesigned_shell_keeps_one_bottom_zoom_and_fit_in_both_languages() {
        for language in [Language::Russian, Language::English] {
            for theme in [Theme::Green, Theme::Blue, Theme::Gray] {
                let (mut app, ctx, mut time) = fixture();
                app.language = language;
                app.theme = theme;
                app.zoom = 2.;
                app.pan = vec2(10000., 10000.);
                let out = frame(&mut app, &ctx, &mut time, vec![]);
                let texts: Vec<_> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some(t),
                        _ => None,
                    })
                    .collect();
                for label in [
                    tr("Библиотека элементов"),
                    tr("Свойства"),
                    tr("Создать"),
                    tr("Открыть"),
                ] {
                    assert!(
                        texts.iter().any(|t| t.galley.text() == label),
                        "missing {label}"
                    );
                }
                assert!(!texts
                    .iter()
                    .any(|t| ["Масштаб", "Zoom", "Вся схема", "Fit circuit"]
                        .contains(&t.galley.text())));
                let zoom: Vec<_> = texts.iter().filter(|t| t.galley.text() == "200%").collect();
                assert_eq!(zoom.len(), 1);
                assert!(zoom[0].pos.y > app.canvas_rect.bottom());
                click(&mut app, &ctx, &mut time, pos2(1230., 776.));
                assert!(
                    app.pan.length() < 5000.,
                    "bottom fit icon must recenter the circuit"
                );
                assert!(app.zoom < 2.);
            }
        }
    }
    #[test]
    fn template_placement_preserves_existing_circuit_and_undoes_as_one_action() {
        for template in Template::ALL {
            for zoom in [0.2, 0.8] {
                let (mut app, ctx, mut time) = fixture();
                app.zoom = zoom;
                app.pan = vec2(20., 70.);
                app.fit_next = false;
                app.snap = true;
                app.template = Some(template);
                let before = app.circuit.clone();
                let location = app.screen(pos2(503., 461.), app.canvas_rect);
                click(&mut app, &ctx, &mut time, location);
                let inserted = app.circuit.clone();
                assert!(app.template.is_none());
                assert_eq!(
                    inserted.nodes.len(),
                    before.nodes.len() + template.build().nodes.len()
                );
                assert_eq!(inserted.nodes[..before.nodes.len()], before.nodes);
                assert_eq!(inserted.wires[..before.wires.len()], before.wires);
                for node in &inserted.nodes[before.nodes.len()..] {
                    assert_eq!(node.x.rem_euclid(GRID_STEP), 0.);
                    assert_eq!(node.y.rem_euclid(GRID_STEP), 0.);
                }
                inserted.validate().unwrap();
                assert!(app.cached_evaluation().missing.is_empty());
                assert_eq!(app.undo.len(), 1);
                app.undo();
                assert_eq!(app.circuit, before);
                app.redo();
                assert_eq!(app.circuit, inserted);
                app.template = Some(template);
                frame(
                    &mut app,
                    &ctx,
                    &mut time,
                    vec![Event::Key {
                        key: Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
                assert!(app.template.is_none());
                assert_eq!(app.circuit, inserted);
            }
        }
    }
    #[test]
    fn library_templates_can_be_selected_in_both_languages() {
        for language in [Language::Russian, Language::English] {
            let (mut app, ctx, mut time) = fixture();
            app.language = language;
            let out = frame(&mut app, &ctx, &mut time, vec![]);
            let text_position = |out: &egui::FullOutput, text: &str| {
                out.shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == text => {
                            Some(t.pos + vec2(5., 5.))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing library label: {text}"))
            };
            let gates = text_position(&out, tr("Логические вентили"));
            click(&mut app, &ctx, &mut time, gates);
            time += 1.;
            let out = frame(&mut app, &ctx, &mut time, vec![]);
            text_position(&out, tr("Готовые схемы"));
            for template in Template::ALL {
                let out = frame(&mut app, &ctx, &mut time, vec![]);
                let pos = text_position(&out, template.name());
                click(&mut app, &ctx, &mut time, pos);
                assert_eq!(app.template, Some(template));
                assert!(app.tool.is_none());
            }
        }
    }
    #[test]
    fn blue_theme_recolors_signals_and_native_icon() {
        let (mut app, ctx, mut time) = fixture();
        app.theme = Theme::Blue;
        let output = frame(&mut app, &ctx, &mut time, vec![]);
        assert!(high().b() > high().g());
        assert!(low().b() > low().g());
        assert!(panel().b() >= panel().g());
        let icon = output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .iter()
            .find_map(|cmd| {
                if let egui::ViewportCommand::Icon(Some(icon)) = cmd {
                    Some(icon)
                } else {
                    None
                }
            })
            .expect("changing theme must update native icon");
        assert!(icon
            .rgba
            .chunks_exact(4)
            .any(|rgba| rgba == [36, 101, 180, 255]));
        assert!(!icon
            .rgba
            .chunks_exact(4)
            .any(|rgba| rgba == [33, 115, 70, 255]));
    }
    #[test]
    fn panel_visibility_keeps_nodes_at_the_same_screen_position() {
        for zoom in [0.5, 1., 2.] {
            let (mut app, ctx, mut time) = fixture();
            app.zoom = zoom;
            app.fit_next = false;
            let initial = app.screen(pos2(340., 100.), app.canvas_rect);
            for (library, properties) in
                [(true, false), (true, true), (false, true), (false, false)]
            {
                app.hide_library = library;
                app.hide_properties = properties;
                frame(&mut app, &ctx, &mut time, vec![]);
                assert!(
                    app.screen(pos2(340., 100.), app.canvas_rect)
                        .distance(initial)
                        < 0.01
                );
                assert_eq!(app.zoom, zoom);
            }
        }
    }
    #[test]
    fn rewire_by_clicking_endpoints_supports_undo_and_cancel() {
        let (mut app, ctx, mut time) = fixture();
        let before = app.circuit.clone();
        app.selected = None;
        app.selected_wire = Some(0);
        let source = app.pin_pos(Pin::Out(1), app.canvas_rect).unwrap();
        click(&mut app, &ctx, &mut time, source);
        assert!(app.rewire.is_some());
        assert_eq!(app.circuit, before);
        let new_source = app.pin_pos(Pin::Out(2), app.canvas_rect).unwrap();
        click(&mut app, &ctx, &mut time, new_source);
        assert_eq!(app.circuit.wires[0].from, 2);
        assert!(app.rewire.is_none());
        app.undo();
        assert_eq!(app.circuit, before);
        app.redo();
        let changed = app.circuit.clone();
        app.selected_wire = Some(0);
        app.start_rewire(false);
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert!(app.rewire.is_none() && app.pending_pin.is_none());
        assert_eq!(app.circuit, changed);
    }
    #[test]
    fn hiding_panels_expands_canvas_and_survives_restart() {
        for language in [Language::Russian, Language::English] {
            let (mut app, ctx, mut time) = fixture();
            app.language = language;
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            app.settings_path = Some(path.clone());
            frame(&mut app, &ctx, &mut time, vec![]);
            let original_rect = app.canvas_rect;
            let original_circuit = app.circuit.clone();
            let original_zoom = app.zoom;
            for (label, hide_properties, hide_library) in [
                ("Скрыть свойства", true, false),
                ("Скрыть библиотеку элементов", true, true),
                ("Скрыть свойства", false, true),
                ("Скрыть библиотеку элементов", false, false),
            ] {
                let out = frame(&mut app, &ctx, &mut time, vec![]);
                let p = out
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == tr(label) => {
                            Some(t.pos + vec2(5., 5.))
                        }
                        _ => None,
                    })
                    .expect("panel control is always accessible in the ribbon");
                click(&mut app, &ctx, &mut time, p);
                let out = frame(&mut app, &ctx, &mut time, vec![]);
                assert_eq!(
                    (app.hide_properties, app.hide_library),
                    (hide_properties, hide_library)
                );
                let r = app.canvas_rect;
                assert_eq!(r.left() < original_rect.left(), hide_library);
                assert_eq!(r.right() > original_rect.right(), hide_properties);
                assert_eq!(r.top(), original_rect.top());
                assert_eq!(r.bottom(), original_rect.bottom());
                for (heading, hidden) in [
                    ("Свойства", hide_properties),
                    ("Библиотека элементов", hide_library),
                ] {
                    assert_eq!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == tr(heading))), !hidden);
                }
                assert_eq!(app.circuit, original_circuit);
                assert_eq!(app.zoom, original_zoom);
                // Save through the application's normal preference path, then recreate the app.
                app.flush_preferences();
                let ctx2 = egui::Context::default();
                let mut restored = Editor::from_context(&ctx2);
                restored.restore_preferences(&ctx2, Some(path.clone()));
                frame(&mut restored, &ctx2, &mut time, vec![]);
                frame(&mut restored, &ctx2, &mut time, vec![]);
                assert_eq!(
                    (restored.hide_properties, restored.hide_library),
                    (hide_properties, hide_library)
                );
                assert_eq!(restored.canvas_rect, r);
            }
            assert_eq!(app.canvas_rect, original_rect);
        }
    }
    #[test]
    fn alu_connections_are_compact_pickable_and_still_editable() {
        for width in [32, 64] {
            let (mut app, ctx, mut time) = fixture();
            app.circuit = xor_112::netlist::build(width);
            let original = app.circuit.clone();
            app.cached_evaluation();
            let id = app.circuit.netlist.as_ref().unwrap().a[5];
            app.focus_gate(id);
            frame(&mut app, &ctx, &mut time, vec![]);
            let branches: Vec<_> = app
                .circuit
                .wires
                .iter()
                .enumerate()
                .filter(|(_, w)| w.from == id)
                .map(|(i, w)| (i, *w))
                .collect();
            assert!(branches.len() > 10);
            assert!(branches.iter().all(|(_, w)| !app.compact_connection(w)));
            assert_eq!(app.fanout[&id], branches.len());
            let out = app.pin_pos(Pin::Out(id), app.canvas_rect).unwrap();
            assert_eq!(
                app.compact_source_at(out + vec2(20.0, 0.0) * app.zoom, app.canvas_rect),
                None
            );
            assert_eq!(app.circuit, original, "view must not change saved wiring");
            let (index, w) = branches[branches.len() - 1];
            app.focus_gate(w.to);
            let input = app.pin_pos(Pin::In(w.to, w.port), app.canvas_rect).unwrap();
            assert!(app.connection_hit(index, input - vec2(20.0, 0.0) * app.zoom, app.canvas_rect));
            app.selected = None;
            app.selected_wire = Some(index);
            let points = match app.routed(&w, app.canvas_rect) {
                routing::Route::Path(p) => p,
                routing::Route::Curve(p) => routing::sample_curve(p),
                routing::Route::Blocked => panic!("selected ALU connection must have a route"),
            };
            let segment = points
                .windows(2)
                .max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])))
                .unwrap();
            let on_route = segment[0] + (segment[1] - segment[0]) * 0.5;
            assert!(app.connection_hit(index, on_route, app.canvas_rect));
            app.start_rewire(true);
            let replacement = app.circuit.netlist.as_ref().unwrap().b[5];
            app.connect_pin(Pin::Out(replacement));
            assert_eq!(app.circuit.wires[index].from, replacement);
            app.undo();
            assert_eq!(app.circuit, original);
        }
    }

    #[test]
    fn alu_culling_preserves_visible_connections_after_edits() {
        let (mut app, ctx, mut time) = fixture();
        app.circuit = xor_112::netlist::build(32);
        frame(&mut app, &ctx, &mut time, vec![]);
        for moved in [false, true] {
            if moved {
                // User edits may move gates far away from their generated section.
                app.circuit.nodes[100].x = -1800.0;
                app.circuit.nodes[100].y = -1400.0;
                app.circuit.nodes[101].x = -1620.0;
                app.circuit.nodes[101].y = -1400.0;
            }
            for section in [0, 1, 2, 3, 4] {
                let id = if moved {
                    101
                } else {
                    app.circuit.netlist.as_ref().unwrap().sections[section].anchor
                };
                app.focus_gate(id);
                for zoom in [0.12, 0.8, 2.5] {
                    app.zoom = zoom;
                    let rect = app.canvas_rect;
                    let candidates = app.connection_candidates(rect, rect);
                    assert!(
                        candidates.len() < app.circuit.wires.len() / 2,
                        "must cull distant wires"
                    );
                    let set: std::collections::HashSet<_> = candidates.iter().copied().collect();
                    let sources: std::collections::HashSet<_> = candidates
                        .iter()
                        .map(|&i| app.circuit.wires[i].from)
                        .collect();
                    for (i, w) in app.circuit.wires.iter().enumerate() {
                        let a = app.pin_pos(Pin::Out(w.from), rect).unwrap();
                        let b = app.pin_pos(Pin::In(w.to, w.port), rect).unwrap();
                        if app.compact_connection(w) {
                            if rect.expand(60.0 * zoom).contains(b) {
                                assert!(set.contains(&i), "visible input {i}");
                            }
                            if rect.expand(60.0 * zoom).contains(a) {
                                assert!(sources.contains(&w.from), "visible output");
                            }
                        } else if rect.contains(a)
                            || rect.contains(b)
                            || app
                                .manual_index
                                .get(&(w.from, w.to, w.port))
                                .and_then(|&j| app.circuit.wire_paths.get(j))
                                .is_some_and(|p| {
                                    p.points.windows(2).any(|s| {
                                        Rect::from_two_pos(
                                            app.screen(pos2(s[0][0], s[0][1]), rect),
                                            app.screen(pos2(s[1][0], s[1][1]), rect),
                                        )
                                        .intersects(rect)
                                    })
                                })
                        {
                            assert!(set.contains(&i), "visible curve {i}");
                        }
                    }
                }
            }
        }
        // Rebuild adjacency after editing the actual wiring, not after panning.
        let old = app.circuit.wires[0];
        let new_source = app.circuit.netlist.as_ref().unwrap().b[0];
        app.circuit
            .reconnect(
                old,
                Wire {
                    from: new_source,
                    ..old
                },
            )
            .unwrap();
        app.cached_evaluation();
        assert!(app.outgoing[&new_source].contains(&0));
        assert!(!app.outgoing.get(&old.from).is_some_and(|v| v.contains(&0)));
        app.circuit.wires.remove(0);
        app.cached_evaluation();
        for (i, w) in app.circuit.wires.iter().enumerate() {
            assert!(app.incoming[&w.to].contains(&i));
            assert!(app.outgoing[&w.from].contains(&i));
        }
    }

    #[test]
    fn benchmark_alu_frames_when_requested() {
        if std::env::var_os("XOR_BENCH").is_none() {
            return;
        }
        for width in [32, 64] {
            let (mut app, ctx, mut time) = fixture();
            app.circuit = xor_112::netlist::build(width);
            app.saved = app.circuit.clone();
            frame(&mut app, &ctx, &mut time, vec![]);
            for section in [0, 1] {
                let id = app.circuit.netlist.as_ref().unwrap().sections[section].anchor;
                app.focus_gate(id);
                let p = app.canvas_rect.left_top() + vec2(15.0, 15.0);
                for _ in 0..3 {
                    frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(p)]);
                }
                let begin = std::time::Instant::now();
                for _ in 0..30 {
                    frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(p)]);
                }
                println!(
                    "BENCH bits={width} section={section} ms/frame={:.3}",
                    begin.elapsed().as_secs_f64() * 1000.0 / 30.0
                );
            }
        }
    }

    #[test]
    fn marquee_moves_a_group_without_toggling_bits_and_undoes_once() {
        let (mut app, ctx, mut time) = fixture();
        app.zoom = 0.8;
        app.pan = vec2(20.0, 60.0);
        app.fit_next = false;
        frame(&mut app, &ctx, &mut time, vec![]);
        let before = app.circuit.clone();
        let a = app.screen(pos2(60.0, 75.0), app.canvas_rect);
        let b = app.screen(pos2(225.0, 395.0), app.canvas_rect);
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![Event::PointerMoved(a), pointer(a, true)],
        );
        frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(b)]);
        frame(&mut app, &ctx, &mut time, vec![pointer(b, false)]);
        assert_eq!(app.selection_ids(), [1, 2].into_iter().collect());
        let start = app
            .node_rect(app.circuit.node(1).unwrap(), app.canvas_rect)
            .center();
        let end = start + vec2(61.0, 39.0) * app.zoom;
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![Event::PointerMoved(start), pointer(start, true)],
        );
        frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(end)]);
        frame(&mut app, &ctx, &mut time, vec![pointer(end, false)]);
        for id in [1, 2] {
            let old = before.node(id).unwrap();
            let n = app.circuit.node(id).unwrap();
            assert_eq!((n.x, n.y), (old.x + 60.0, old.y + 40.0));
            assert_eq!(n.value, old.value);
        }
        assert_eq!(app.circuit.wires, before.wires);
        assert_eq!(app.undo.len(), 1);
        app.undo();
        assert_eq!(app.circuit, before);
    }
    #[test]
    fn native_clipboard_copies_internal_wires_and_group_delete_undoes() {
        let (mut app, ctx, mut time) = fixture();
        let before = app.circuit.clone();
        app.group = [1, 2, 3].into_iter().collect();
        app.selected = Some(1);
        frame(&mut app, &ctx, &mut time, vec![Event::Copy]);
        let payload = app.clipboard_payload.clone();
        assert!(payload.starts_with("XOR-112 selection\n"));
        frame(&mut app, &ctx, &mut time, vec![Event::Paste(payload)]);
        assert_eq!(app.selection_count(), 3);
        assert_eq!(app.circuit.nodes.len(), before.nodes.len() + 3);
        assert_eq!(app.circuit.wires.len(), before.wires.len() + 2);
        let copy = app.circuit.clone();
        let ids = app.selection_ids();
        assert!(app.circuit.wires[before.wires.len()..]
            .iter()
            .all(|w| ids.contains(&w.from) && ids.contains(&w.to)));
        app.delete();
        assert_eq!(app.circuit, before);
        app.undo();
        assert_eq!(app.circuit, copy);
        app.undo();
        assert_eq!(app.circuit, before);
        app.redo();
        assert_eq!(app.circuit, copy);
    }
    #[test]
    fn custom_library_keeps_its_own_copies_and_restarts() {
        let (mut app, ctx, mut time) = fixture();
        let temp = tempfile::tempdir().unwrap();
        let settings = temp.path().join("config/settings.json");
        app.restore_preferences(&ctx, Some(settings.clone()));
        let source = temp.path().join("Моя схема.binary");
        let original = Circuit::majority();
        storage::save(&source, &original).unwrap();
        app.import_library_file(&source).unwrap();
        app.import_library_file(&source).unwrap();
        assert_eq!(app.user_library.len(), 2);
        std::fs::remove_file(&source).unwrap();
        app.orthogonal = true;
        app.flush_preferences();
        let mut restored = Editor::from_context(&ctx);
        restored.restore_preferences(&ctx, Some(settings));
        assert!(restored.orthogonal);
        assert_eq!(restored.user_library.len(), 2);
        let custom = storage::load(&restored.user_library[0].1).unwrap();
        assert_eq!(custom, original);
        let before = app.circuit.clone();
        app.custom_template = Some(Arc::new(custom));
        app.fit_next = false;
        app.zoom = 0.5;
        frame(&mut app, &ctx, &mut time, vec![]);
        let p = app.canvas_rect.center();
        click(&mut app, &ctx, &mut time, p);
        assert!(app.custom_template.is_none());
        assert_eq!(
            app.circuit.nodes.len(),
            before.nodes.len() + original.nodes.len()
        );
        app.undo();
        assert_eq!(app.circuit, before);
        let bad = temp.path().join("bad.binary");
        std::fs::write(&bad, "invalid").unwrap();
        assert!(app.import_library_file(&bad).is_err());
        assert_eq!(app.user_library.len(), 2);
    }
    #[test]
    fn routed_wire_can_be_selected_along_the_detour() {
        let (mut app, ctx, mut time) = fixture();
        app.circuit = Circuit::default();
        let a = app.circuit.add(Kind::Input, 0.0, 100.0).unwrap();
        let b = app.circuit.add(Kind::Output, 600.0, 100.0).unwrap();
        app.circuit.add(Kind::And, 280.0, 100.0).unwrap();
        app.circuit.connect(a, b, 0).unwrap();
        app.orthogonal = true;
        app.fit_next = true;
        frame(&mut app, &ctx, &mut time, vec![]);
        let route = app.routed(&app.circuit.wires[0], app.canvas_rect);
        let routing::Route::Path(points) = route else {
            panic!("orthogonal route missing")
        };
        let pair = points
            .windows(2)
            .max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])))
            .unwrap();
        let p = pair[0] + (pair[1] - pair[0]) * 0.5;
        click(&mut app, &ctx, &mut time, p);
        assert_eq!(app.selected_wire, Some(0));
        app.start_rewire(false);
        app.connect_pin(Pin::In(b, 0));
        assert_eq!(app.circuit.wires.len(), 1);
    }

    #[test]
    fn modified_click_selects_inputs_without_changing_values() {
        let (mut app, ctx, mut time) = fixture();
        let before = app.circuit.clone();
        for id in [1, 2, 1] {
            let p = app
                .node_rect(app.circuit.node(id).unwrap(), app.canvas_rect)
                .center();
            for pressed in [true, false] {
                time += 1.0 / 60.0;
                let modifiers = Modifiers {
                    shift: true,
                    ..Default::default()
                };
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
                        time: Some(time),
                        modifiers,
                        events: vec![
                            Event::PointerMoved(p),
                            Event::PointerButton {
                                pos: p,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers,
                            },
                        ],
                        ..Default::default()
                    },
                    |ctx| app.ui(ctx),
                );
            }
        }
        assert_eq!(app.selection_ids(), [2].into_iter().collect());
        assert_eq!(app.circuit, before);
    }

    #[test]
    fn render_ui_previews_when_requested() {
        let Some(dir) = std::env::var_os("BINARY_LOGIC_RENDER_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, frames) in [
            ("home", true),
            ("no-frames", false),
            ("alu64", true),
            ("alu-detail", true),
            ("help", true),
            ("home-narrow", true),
            ("home-wide", true),
            ("dark-green", true),
            ("dark-blue", true),
            ("dark-gray", true),
            ("dark-settings-blue", true),
            ("gates-sheet", true),
            ("missing-inputs", true),
            ("wire-properties", true),
            ("truth-parts", true),
            ("truth-alu", true),
            ("truth-alu-narrow-blue", true),
            ("settings-blue-en", true),
            ("home-blue-en", true),
            ("home-gray", true),
            ("alu32-detail", true),
            ("majority", true),
            ("mux8", true),
            ("templates-blue-en", true),
            ("hidden-properties", true),
            ("hidden-library", true),
            ("hidden-both", true),
            ("truth-large", true),
            ("reconnect", true),
            ("alu-inputs", true),
            ("groups-new", true),
            ("groups-no-frames", false),
            ("wire-edit", true),
            ("alu-buttons-blue", true),
            ("routing-new", true),
            ("library-new-blue", true),
            ("alu-trace", true),
            ("alu-inputs64-blue", true),
        ] {
            if let Ok(filter) = std::env::var("BINARY_LOGIC_RENDER_FILTER") {
                if !filter.split(',').any(|item| item == name) {
                    continue;
                }
            }
            let ctx = egui::Context::default();
            let mut app = Editor::from_context(&ctx);
            let mut time = 0.0;
            app.selected = Some(3);
            app.tool = Some(Kind::And);

            app.show_frames = frames;
            app.help_open = name == "help";
            if name == "truth-large" {
                app.circuit = Circuit::mux8();
                app.truth = Some(app.circuit.truth_table_page(7));
            }
            if name == "reconnect" {
                app.selected = None;
                app.selected_wire = Some(0);
                app.start_rewire(true);
            }
            app.hide_properties = matches!(name, "hidden-properties" | "hidden-both");
            app.hide_library = matches!(name, "hidden-library" | "hidden-both");
            if name.contains("blue") {
                app.language = Language::English;
                app.theme = Theme::Blue;
                xor_112::i18n::set_language(app.language);
                appearance::apply(&ctx, app.theme);
                app.circuit = Circuit::half_adder();
                app.saved = app.circuit.clone();
            }
            if name == "settings-blue-en" {
                app.tab = ribbon::Tab::Settings;
            }
            if name == "home-gray" {
                app.theme = Theme::Gray;
                appearance::apply(&ctx, app.theme);
            }
            if name == "alu64" || name == "alu-detail" {
                app.perform(Action::Alu64);
            }
            if matches!(name, "alu32-detail" | "alu-inputs" | "alu-trace") {
                app.perform(Action::Alu32);
            }
            if name == "majority" {
                app.perform(Action::Majority);
            }
            if name == "mux8" {
                app.perform(Action::Mux8);
            }
            if name == "alu-inputs64-blue" || name == "alu-buttons-blue" {
                app.perform(Action::Alu64);
            }
            if name == "groups-new" || name == "groups-no-frames" {
                app.group = [1, 2, 3].into_iter().collect();
                app.selected = Some(1);
                app.tool = None;
            }
            if name == "wire-edit" {
                let mut c = Circuit::default();
                c.add(Kind::Input, 0.0, 80.0).unwrap();
                c.add(Kind::Output, 480.0, 80.0).unwrap();
                c.connect(1, 2, 0).unwrap();
                c.wire_paths.push(xor_112::model::WirePath {
                    wire: c.wires[0],
                    points: vec![
                        [120.0, 120.0],
                        [144.0, 120.0],
                        [144.0, 200.0],
                        [456.0, 200.0],
                        [456.0, 120.0],
                        [480.0, 120.0],
                    ],
                });
                app.circuit = c;
                app.selected = None;
                app.selected_wire = Some(0);
                app.tool = None;
            }
            if name == "routing-new" {
                app.orthogonal = true;
                app.circuit = Circuit::majority();
                app.tool = None;
                app.selected = None;
            }
            if name == "library-new-blue" {
                app.user_library =
                    vec![("My custom circuit".into(), PathBuf::from("preview.binary"))];
            }
            if name.starts_with("dark-") {
                app.dark = true;
            }
            if name == "dark-gray" {
                app.theme = Theme::Gray;
            }
            if name == "dark-settings-blue" {
                app.tab = ribbon::Tab::Settings;
            }
            if name == "gates-sheet" {
                let mut c = Circuit::default();
                for (i, k) in Kind::ALL.into_iter().skip(2).enumerate() {
                    c.add(k, (i % 4) as f32 * 200., (i / 4) as f32 * 180.)
                        .unwrap();
                }
                app.replace(c, None);
                app.selected = None;
            }
            if name == "missing-inputs" {
                let mut c = Circuit::default();
                c.add(Kind::Xor, 0., 0.).unwrap();
                c.add(Kind::Xnor, 0., 160.).unwrap();
                app.replace(c, None);
                app.selected = None;
            }
            if name == "wire-properties" {
                app.selected = None;
                app.selected_wire = Some(0);
            }
            if name.starts_with("truth-alu") {
                app.dark = name.contains("blue");
                app.replace(Circuit::legacy_alu64_example(), None);
                app.open_truth();
            }
            if name == "truth-parts" {
                app.circuit
                    .insert_template(Template::FullAdder, 1000., 0.)
                    .unwrap();
                app.open_truth();
            }
            let show_templates = matches!(
                name,
                "majority" | "mux8" | "templates-blue-en" | "library-new-blue"
            );
            let mut library_header = None;
            let mut templates_header = None;
            let mut textures = vec![];
            let mut last = None;
            for pass in 0..if name == "library-new-blue" { 8 } else { 5 } {
                if name == "library-new-blue" && matches!(pass, 3 | 6) {
                    time += 1.0;
                }
                if pass == 4 {
                    time += 1.;
                }
                if name == "help" && pass == 2 {
                    time += 1.0;
                }
                if (name == "alu-detail" || name == "alu32-detail") && pass == 1 {
                    let id = app.circuit.netlist.as_ref().unwrap().sections[1].anchor + 17;
                    app.focus_gate(id);
                }
                if matches!(name, "alu-inputs" | "alu-trace" | "alu-inputs64-blue") && pass == 1 {
                    let id = app.circuit.netlist.as_ref().unwrap().a[5];
                    app.focus_gate(id);
                    if name == "alu-trace" {
                        app.selected = None;
                        app.selected_wire = app.circuit.wires.iter().position(|w| w.from == id);
                    }
                }
                let out = if matches!(name, "home-narrow" | "truth-alu-narrow-blue")
                    || matches!(name, "home-wide" | "dark-blue")
                {
                    time += 1.0 / 60.0;
                    ctx.run(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                Pos2::ZERO,
                                if matches!(name, "home-wide" | "dark-blue") {
                                    vec2(1920., 1080.)
                                } else {
                                    vec2(1000., 650.)
                                },
                            )),
                            time: Some(time),
                            ..Default::default()
                        },
                        |ctx| app.ui(ctx),
                    )
                } else {
                    let events = if name == "library-new-blue" && matches!(pass, 4 | 5) {
                        let p = templates_header.expect("templates header");
                        vec![Event::PointerMoved(p), pointer(p, pass == 4)]
                    } else if show_templates && matches!(pass, 1 | 2) {
                        let p = library_header.expect("library header in first frame");
                        vec![Event::PointerMoved(p), pointer(p, pass == 1)]
                    } else {
                        vec![]
                    };
                    frame(&mut app, &ctx, &mut time, events)
                };
                if name == "library-new-blue" && pass == 3 {
                    templates_header = out.shapes.iter().find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == tr("Готовые схемы") => {
                            Some(t.pos + vec2(5., 5.))
                        }
                        _ => None,
                    });
                }
                if pass == 0 && show_templates {
                    library_header = out.shapes.iter().find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == tr("Логические вентили") => {
                            Some(t.pos + vec2(5., 5.))
                        }
                        _ => None,
                    });
                }
                for (id, delta) in &out.textures_delta.set {
                    let pixels: Vec<[u8; 4]> = match &delta.image {
                        egui::ImageData::Color(image) => {
                            image.pixels.iter().map(|c| c.to_array()).collect()
                        }
                        egui::ImageData::Font(image) => {
                            image.srgba_pixels(None).map(|c| c.to_array()).collect()
                        }
                    };
                    textures.push(serde_json::json!({"id":format!("{id:?}"),"pos":delta.pos,"size":delta.image.size(),"pixels":pixels}));
                }
                last = Some(out);
            }
            let out = last.unwrap();
            let meshes:Vec<_>=ctx.tessellate(out.shapes,out.pixels_per_point).into_iter().filter_map(|p| {
                if let egui::epaint::Primitive::Mesh(m)=p.primitive {
                    Some(serde_json::json!({"clip":[p.clip_rect.min.x,p.clip_rect.min.y,p.clip_rect.max.x,p.clip_rect.max.y],"texture":format!("{:?}",m.texture_id),"indices":m.indices,"vertices":m.vertices.iter().map(|v|serde_json::json!([v.pos.x,v.pos.y,v.uv.x,v.uv.y,v.color.to_array()])).collect::<Vec<_>>()}))
                }else{None}
            }).collect();
            std::fs::write(dir.join(format!("{name}.json")),serde_json::to_vec(&serde_json::json!({"width":if matches!(name,"home-wide"|"dark-blue"){1920}else if matches!(name,"home-narrow"|"truth-alu-narrow-blue"){1000}else{1280},"height":if matches!(name,"home-wide"|"dark-blue"){1080}else if matches!(name,"home-narrow"|"truth-alu-narrow-blue"){650}else{800},"textures":textures,"meshes":meshes})).unwrap()).unwrap();
        }
    }

    #[test]
    fn help_and_display_controls_are_available_without_canvas_hints() {
        let (mut app, ctx, mut time) = fixture();
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        for label in [
            "Сетка",
            "Привязка к сетке",
            "Рамки элементов",
            "Анимация проводов",
        ] {
            let texts: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => Some(t),
                    _ => None,
                })
                .collect();
            assert_eq!(texts.len(), 1, "one setting in the ribbon: {label}");
            assert!(texts[0].pos.y < app.canvas_rect.top());
        }
        assert!(!out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text().contains("Колесо:")||t.galley.text()=="СОБЕРИТЕ СХЕМУ")));
        let label_pos = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + vec2(5., 5.)),
                    _ => None,
                })
                .unwrap()
        };
        let animation = label_pos(&out, "Анимация проводов");
        assert!(app.animate_wires);
        click(&mut app, &ctx, &mut time, animation);
        assert!(!app.animate_wires);
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let p = label_pos(&out, "Справка");
        click(&mut app, &ctx, &mut time, p);
        assert!(app.help_open);
        app.selected = Some(1);
        let before = app.circuit.clone();
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, &ctx, &mut time, vec![key(Key::Delete)]);
        assert_eq!(app.circuit, before);
        frame(&mut app, &ctx, &mut time, vec![key(Key::Escape)]);
        assert!(!app.help_open);
        frame(&mut app, &ctx, &mut time, vec![key(Key::F1)]);
        assert!(app.help_open);
    }

    #[test]
    fn expanded_alu_is_editable_in_the_real_editor_and_cached() {
        let (mut app, ctx, mut time) = fixture();
        app.perform(Action::Alu64);
        let started = std::time::Instant::now();
        frame(&mut app, &ctx, &mut time, vec![]);
        assert!(app.zoom < 0.1);
        assert!(app.circuit.alu64.is_none());
        let l = app.circuit.netlist.clone().unwrap();
        let eval = app.cached_evaluation();
        frame(&mut app, &ctx, &mut time, vec![]);
        assert!(Arc::ptr_eq(&eval, &app.cached_evaluation()));
        let id = l.sections[1].anchor + 17;
        app.focus_gate(id);
        frame(&mut app, &ctx, &mut time, vec![]);
        let n = app.circuit.node(id).unwrap().clone();
        let p = app.screen(pos2(n.x + 60., n.y + 40.), app.canvas_rect);
        frame(&mut app, &ctx, &mut time, vec![pointer(p, true)]);
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![Event::PointerMoved(p + vec2(32., 16.))],
        );
        frame(
            &mut app,
            &ctx,
            &mut time,
            vec![pointer(p + vec2(32., 16.), false)],
        );
        assert_eq!(app.circuit.node(id).unwrap().x, n.x + 40.);
        assert_eq!(app.circuit.node(id).unwrap().y, n.y + 20.);
        assert!(
            Arc::ptr_eq(&eval, &app.cached_evaluation()),
            "moving gates must not recalculate logic"
        );
        app.undo();
        assert_eq!(app.circuit.node(id).unwrap().x, n.x);
        app.drive_netlist(16, 2, Some(4));
        let e = app.cached_evaluation();
        assert_eq!(e.values[&l.result[2]], Some(Bit::One));
        assert!(!Arc::ptr_eq(&eval, &e));
        app.undo();
        assert_eq!(app.circuit.node(l.a[0]).unwrap().value, Bit::One);
        // Use the same connection handlers as clicks on real pins.
        app.checkpoint();
        app.circuit.wires.retain(|w| w.to != l.result[0]);
        app.connect_pin(Pin::Out(l.a[0]));
        app.focus_gate(l.result[0]);
        app.connect_pin(Pin::In(l.result[0], 0));
        assert_eq!(app.cached_evaluation().values[&l.result[0]], Some(Bit::One));
        eprintln!(
            "Expanded editor open, overview, detail, drag, undo and rewiring: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn settings_survive_restart_and_language_switch_preserves_the_circuit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences/settings.json");
        let (mut app, ctx, mut time) = fixture();
        app.settings_path = Some(path.clone());
        let label_pos = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + vec2(5., 5.)),
                    _ => None,
                })
                .unwrap()
        };
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let p = label_pos(&out, "Настройки");
        click(&mut app, &ctx, &mut time, p);
        assert!(app.tab == ribbon::Tab::Settings);
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let p = label_pos(&out, "English");
        let circuit = app.circuit.clone();
        click(&mut app, &ctx, &mut time, p);
        assert_eq!(app.language, Language::English);
        assert_eq!(app.circuit, circuit);
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let p = label_pos(&out, "Blue");
        click(&mut app, &ctx, &mut time, p);
        assert_eq!(
            ctx.style().visuals.selection.stroke.color,
            Color32::from_rgb(36, 101, 180)
        );
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let p = label_pos(&out, "Home");
        click(&mut app, &ctx, &mut time, p);
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let grid = label_pos(&out, "Grid");
        let animation = label_pos(&out, "Wire animation");
        assert!(animation.x > grid.x + 100. && animation.y > grid.y);
        for label in ["Grid", "Snap to grid", "Element frames", "Wire animation"] {
            let out = frame(&mut app, &ctx, &mut time, vec![]);
            let p = label_pos(&out, label);
            click(&mut app, &ctx, &mut time, p);
        }
        app.set_zoom(0.75);
        app.flush_preferences();
        let expected = app.preferences();
        assert_eq!(xor_112::preferences::load(&path).unwrap(), expected);
        let ctx2 = egui::Context::default();
        let mut restored = Editor::from_context(&ctx2);
        restored.restore_preferences(&ctx2, Some(path));
        frame(&mut restored, &ctx2, &mut time, vec![]);
        assert_eq!(restored.preferences(), expected);
        assert!(
            !restored.grid && !restored.snap && !restored.show_frames && !restored.animate_wires
        );
        let out = frame(&mut restored, &ctx2, &mut time, vec![]);
        assert!(!out.shapes.iter().any(
            |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="КОМБИНАЦИОННАЯ СХЕМА")
        ));
        // A loaded/user-edited title or label is data, not a UI translation key.
        restored.circuit.nodes[0].label = "Мой вход".into();
        let before = restored.circuit.clone();
        restored.language = Language::Russian;
        restored.theme = Theme::Gray;
        frame(&mut restored, &ctx2, &mut time, vec![]);
        assert_eq!(restored.circuit, before);
        assert_eq!(
            ctx2.style().visuals.selection.stroke.color,
            Color32::from_rgb(91, 100, 109)
        );
    }

    #[test]
    fn zoom_percent_inputs_accept_values_and_reject_invalid_text() {
        assert_eq!(parse_zoom("150%"), Some(1.5));
        assert_eq!(parse_zoom(" 75,5 % "), Some(0.755));
        for invalid in ["", "abc", "NaN", "inf", "0.4", "251", "-50"] {
            assert_eq!(parse_zoom(invalid), None);
        }
        for (control, value, expected) in [(0, "150", 1.5), (0, "75", 0.75)] {
            let (mut app, ctx, mut time) = fixture();
            let out = frame(&mut app, &ctx, &mut time, vec![]);
            let expected_label = format!("{:.0}%", app.zoom * 100.0);
            let mut positions: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == expected_label => {
                        Some(t.pos + vec2(5.0, 5.0))
                    }
                    _ => None,
                })
                .collect();
            positions.sort_by(|a, b| a.y.total_cmp(&b.y));
            assert_eq!(positions.len(), 1);
            click(&mut app, &ctx, &mut time, positions[control]);
            frame(&mut app, &ctx, &mut time, vec![]);
            assert!(app.zoom_edit.is_some());
            frame(&mut app, &ctx, &mut time, vec![Event::Text(value.into())]);
            frame(
                &mut app,
                &ctx,
                &mut time,
                vec![Event::Key {
                    key: Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            assert_eq!(app.zoom, expected);
            assert!(app.zoom_edit.is_none());
        }
    }

    #[test]
    fn alu_example_selects_all_five_blocks_and_applies_binary_inputs() {
        use xor_112::alu64::Operation;
        let (mut app, ctx, mut time) = fixture();
        app.replace(Circuit::legacy_alu64_example(), None);
        frame(&mut app, &ctx, &mut time, vec![]);
        frame(&mut app, &ctx, &mut time, vec![]);
        for (i, (operation, answer)) in [
            (Operation::Add, 12),
            (Operation::Subtract, 6),
            (Operation::Multiply, 27),
            (Operation::Divide, 3),
            (Operation::Sqrt, 3),
        ]
        .into_iter()
        .enumerate()
        {
            let p = app.screen(pos2(430.0, 88.0 + i as f32 * 105.0), app.canvas_rect);
            click(&mut app, &ctx, &mut time, p);
            let alu = app.circuit.alu64.as_ref().unwrap();
            assert_eq!(alu.operation, operation);
            assert_eq!(alu.evaluate().low, answer);
        }
        app.alu_a = "10000".into();
        app.alu_b = "10".into();
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let p = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Применить входы" => {
                    Some(t.pos + vec2(5.0, 5.0))
                }
                _ => None,
            })
            .unwrap();
        click(&mut app, &ctx, &mut time, p);
        assert_eq!(app.circuit.alu64.as_ref().unwrap().evaluate().low, 4);
        app.undo();
        assert_eq!(app.circuit.alu64.as_ref().unwrap().a.0, 9);
    }
}

fn parse_zoom(text: &str) -> Option<f32> {
    let percent = text
        .trim()
        .trim_end_matches('%')
        .trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()?;
    if percent.is_finite() && (0.5..=250.0).contains(&percent) {
        Some(percent / 100.0)
    } else {
        None
    }
}

fn zoom_text(zoom: f32) -> String {
    if zoom < 0.1 {
        format!("{:.1}", zoom * 100.0)
    } else {
        format!("{:.0}", zoom * 100.0)
    }
}
#[cfg(test)]
#[allow(dead_code)]
fn wire_bounds(a: Pos2, b: Pos2) -> Rect {
    wire_controls(a, b)
        .into_iter()
        .fold(Rect::NOTHING, |r, p| r.union(Rect::from_min_max(p, p)))
}
