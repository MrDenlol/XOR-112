use super::*;
use xor_112::model::Comment;

#[derive(Default)]
pub(super) struct Tools {
    pub(super) placing: bool,
    pub(super) selected: Option<usize>,
    pub(super) edit: Option<Draft>,
    drag: Option<(usize, Pos2, Pos2, bool)>,
    pub(super) map: Option<Map>,
    navigating: bool,
    pub(super) menu_open: bool,
    menu_point: Pos2,
}
impl Tools {
    pub(super) fn deselect(&mut self) {
        self.placing = false;
        self.selected = None;
        self.drag = None;
    }
}
pub(super) struct Draft {
    index: Option<usize>,
    note: Comment,
    focus: bool,
}
fn layout(ctx: &egui::Context, n: &Comment, z: f32) -> Arc<egui::Galley> {
    ctx.fonts(|f| {
        f.layout(
            n.text.clone(),
            FontId::proportional(15. * z),
            ink(),
            220. * z,
        )
    })
}
pub(super) fn note_rect(ctx: &egui::Context, n: &Comment) -> Rect {
    let size = layout(ctx, n, 1.).size();
    Rect::from_min_size(pos2(n.x, n.y), vec2(size.x.max(60.) + 28., size.y + 20.))
}
impl Editor {
    pub(super) fn comment_bounds(&self, ctx: &egui::Context) -> Rect {
        self.circuit
            .comments
            .iter()
            .fold(Rect::NOTHING, |b, n| b.union(note_rect(ctx, n)))
    }
    fn comment_at(&self, ctx: &egui::Context, p: Pos2, rect: Rect) -> Option<usize> {
        let world = self.world(p, rect);
        self.circuit
            .comments
            .iter()
            .rposition(|n| note_rect(ctx, n).contains(world))
    }
    pub(super) fn paint_comments(&self, paint: &egui::Painter, rect: Rect, interactive: bool) {
        let z = self.zoom;
        for (i, n) in self.circuit.comments.iter().enumerate() {
            let r = Rect::from_min_size(
                self.screen(pos2(n.x, n.y), rect),
                note_rect(paint.ctx(), n).size() * z,
            );
            if !r.intersects(rect) {
                continue;
            }
            if z < 0.18 {
                paint.rect_filled(r, 1., accent());
                continue;
            }
            let selected = interactive && self.tools.selected == Some(i);
            paint.rect(
                r,
                7. * z,
                tint(Color32::from_rgb(233, 246, 236)),
                Stroke::new(
                    if selected { 2_f32 } else { 1_f32 },
                    if selected { accent() } else { border() },
                ),
                egui::StrokeKind::Inside,
            );
            paint.rect_filled(
                Rect::from_min_max(
                    r.min + vec2(6., 6.) * z,
                    r.left_bottom() + vec2(9., -6.) * z,
                ),
                2. * z,
                accent(),
            );
            // Scale the same line breaks used by the hit area, independent of screen DPI.
            let g = layout(paint.ctx(), n, 1.);
            let mut y = r.top() + 10. * z;
            for row in &g.rows {
                let text: String = row.glyphs.iter().map(|glyph| glyph.chr).collect();
                paint.text(
                    pos2(r.left() + 16. * z, y),
                    Align2::LEFT_TOP,
                    text,
                    FontId::proportional(15. * z),
                    ink(),
                );
                y += row.height() * z;
            }
        }
    }
    pub(super) fn new_comment(&mut self, pos: Pos2) {
        self.tools.placing = false;
        if self.circuit.comments.len() >= 1024 {
            self.message(tr("Достигнут предел комментариев"), true);
            return;
        }
        let p = snap_position(pos, self.snap);
        self.tools.edit = Some(Draft {
            index: None,
            note: Comment {
                x: p.x,
                y: p.y,
                text: String::new(),
            },
            focus: true,
        });
    }
    pub(super) fn edit_comment(&mut self) {
        if let Some(i) = self.tools.selected {
            if let Some(n) = self.circuit.comments.get(i) {
                self.tools.edit = Some(Draft {
                    index: Some(i),
                    note: n.clone(),
                    focus: true,
                });
            }
        }
    }
    pub(super) fn delete_comment(&mut self) {
        if let Some(i) = self
            .tools
            .selected
            .take()
            .filter(|&i| i < self.circuit.comments.len())
        {
            self.checkpoint();
            self.circuit.comments.remove(i);
            self.tools.deselect();
        }
    }
    fn apply_comment(&mut self) {
        let Some(mut draft) = self.tools.edit.take() else {
            return;
        };
        draft.note.text = draft.note.text.trim().to_owned();
        if draft.note.text.is_empty() {
            return;
        }
        let i = draft.index.unwrap_or(self.circuit.comments.len());
        if self.circuit.comments.get(i) != Some(&draft.note) {
            self.checkpoint();
            if draft.index.is_none() {
                self.circuit.comments.push(draft.note);
            } else if let Some(n) = self.circuit.comments.get_mut(i) {
                *n = draft.note;
            }
        }
        self.clear_selection();
        self.tool = None;
        self.template = None;
        self.custom_template = None;
        self.tools.selected = Some(i);
    }
    pub(super) fn comment_dialog(&mut self, ctx: &egui::Context) {
        let Some(draft) = &mut self.tools.edit else {
            return;
        };
        let mut accept = false;
        let mut cancel = false;
        let resp = egui::Modal::new(Id::new("canvas_comment")).show(ctx, |ui| {
            ui.set_width(360.);
            ui.heading(tr("Комментарий"));
            let edit = ui.add(
                egui::TextEdit::multiline(&mut draft.note.text)
                    .char_limit(500)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr("Введите текст")),
            );
            if std::mem::take(&mut draft.focus) {
                edit.request_focus();
            }
            ui.horizontal(|ui| {
                accept = ui
                    .add_enabled(
                        !draft.note.text.trim().is_empty(),
                        egui::Button::new(tr("Применить")),
                    )
                    .clicked();
                cancel = ui.button(tr("Отмена")).clicked();
                ui.label(
                    RichText::new(format!("{}/500", draft.note.text.chars().count()))
                        .color(muted()),
                );
            });
        });
        if accept
            || (ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Enter))
                && !draft.note.text.trim().is_empty())
        {
            self.apply_comment();
            ctx.request_repaint();
        } else if cancel || resp.should_close() {
            self.tools.edit = None;
        }
    }
    pub(super) fn comment_input(&mut self, response: &egui::Response, rect: Rect) -> bool {
        let ctx = &response.ctx;
        if response.contains_pointer() && ctx.input(|i| i.pointer.primary_pressed()) {
            if let Some(p) = ctx.input(|i| i.pointer.press_origin()) {
                if let Some(i) = self.comment_at(ctx, p, rect) {
                    self.clear_selection();
                    self.tools.selected = Some(i);
                    let n = &self.circuit.comments[i];
                    self.tools.drag = Some((i, p, pos2(n.x, n.y), false));
                }
            }
        }
        let Some((i, p, origin, started)) = self.tools.drag else {
            return false;
        };
        if let Some(q) = ctx.input(|i| i.pointer.interact_pos()) {
            if started || p.distance(q) > 4. {
                if !started {
                    self.checkpoint();
                }
                self.tools.drag = Some((i, p, origin, true));
                let at = snap_position(origin + (q - p) / self.zoom, self.snap);
                if let Some(n) = self.circuit.comments.get_mut(i) {
                    n.x = at.x;
                    n.y = at.y;
                    self.changed();
                }
            }
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            if response.double_clicked() && !started {
                self.edit_comment();
            }
            self.tools.drag = None;
        }
        true
    }
}

pub(super) struct Map {
    bounds: Rect,
    cells: Vec<Rect>,
    links: Vec<[Pos2; 2]>,
}
#[derive(Clone, Copy)]
pub(super) struct View {
    frame: Rect,
    scale: f32,
    center: Pos2,
}
impl View {
    fn project(self, p: Pos2) -> Pos2 {
        self.frame.center() + (p - self.center) * self.scale
    }
    fn unproject(self, p: Pos2) -> Pos2 {
        self.center + (p - self.frame.center()) / self.scale
    }
    fn project_rect(self, r: Rect) -> Rect {
        Rect::from_min_max(self.project(r.min), self.project(r.max))
    }
}
impl Editor {
    // Keep the overview orthogonal even when the main editor uses curves.
    // Large designs use the saved ALU channels and a compact pixel-grid union.
    fn map_segments(&mut self, bounds: &mut Rect) -> Vec<[Pos2; 2]> {
        use routing::Route;
        let dense = self.circuit.wires.len() > 512;
        if !dense {
            self.router.refresh(&self.circuit.nodes);
        }
        for path in &self.circuit.wire_paths {
            for &[x, y] in &path.points {
                bounds.extend_with(pos2(x, y));
            }
        }
        let mut lines = vec![];
        let mut grid = dense.then(|| overview::Grid::new(*bounds));
        let mut add = |a: Pos2, b: Pos2| {
            if a == b {
                return;
            }
            if let Some(grid) = grid.as_mut() {
                grid.add(a, b);
            } else {
                bounds.extend_with(a);
                bounds.extend_with(b);
                lines.push([a, b]);
            }
        };
        for (index, w) in self.circuit.wires.iter().enumerate() {
            let (Some(src), Some(dst)) = (self.indexed_node(w.from), self.indexed_node(w.to))
            else {
                continue;
            };
            let a = pos2(src.x + NODE_SIZE.x, src.y + 40.);
            let b = pos2(
                dst.x,
                dst.y
                    + if dst.kind.inputs() == 1 {
                        40.
                    } else {
                        20. + 40. * w.port as f32
                    },
            );
            let path = self
                .circuit
                .wire_paths
                .get(index)
                .filter(|p| p.wire == *w)
                .or_else(|| {
                    self.manual_index
                        .get(&(w.from, w.to, w.port))
                        .and_then(|&i| self.circuit.wire_paths.get(i))
                })
                .filter(|p| p.wire == *w && p.points.len() >= 4);
            let mut last = a;
            let mut step = |q: Pos2| {
                if q.x != last.x && q.y != last.y {
                    let bend = pos2(q.x, last.y);
                    add(last, bend);
                    last = bend;
                }
                add(last, q);
                last = q;
            };
            if dense {
                if let Some(path) = path {
                    let points = &path.points;
                    step(pos2(points[1][0], a.y));
                    for &[x, y] in &points[1..points.len() - 1] {
                        step(pos2(x, y));
                    }
                    step(pos2(points[points.len() - 2][0], b.y));
                } else {
                    let lane = (a.x + b.x) * 0.5;
                    step(pos2(lane, a.y));
                    step(pos2(lane, b.y));
                }
                step(b);
            } else if let Some(p) = path.and_then(|_| self.manual_wire_path(*w, a, b)) {
                for q in p {
                    step(q);
                }
            } else if let Route::Path(p) = self.router.route(*w, a, b, true) {
                for q in p {
                    step(q);
                }
            }
        }
        if let Some(grid) = grid {
            grid.emit(&mut lines);
        }
        lines
    }
    pub(super) fn map_view(&mut self, ctx: &egui::Context, rect: Rect) -> Option<View> {
        if !self.minimap
            || rect.width() < 320.
            || rect.height() < 220.
            || (self.circuit.nodes.is_empty() && self.circuit.comments.is_empty())
        {
            self.tools.navigating = false;
            return None;
        }
        if self.tools.map.is_none() {
            let mut bounds = self.comment_bounds(ctx);
            for n in &self.circuit.nodes {
                bounds = bounds.union(Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE));
            }
            let links = self.map_segments(&mut bounds);
            let scale = (156. / bounds.width()).min(88. / bounds.height());
            let mut cells = Vec::new();
            let mut occupied = [false; 80 * 46];
            for n in &self.circuit.nodes {
                let b = Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE);
                if self.circuit.nodes.len() > 500 {
                    let p = (b.center() - bounds.min) * (scale / 2.);
                    let slot = &mut occupied[(p.x as usize).min(79) + (p.y as usize).min(45) * 80];
                    if std::mem::replace(slot, true) {
                        continue;
                    }
                }
                cells.push(b);
            }
            cells.extend(self.circuit.comments.iter().map(|n| note_rect(ctx, n)));
            self.tools.map = Some(Map {
                bounds,
                cells,
                links,
            });
        }
        let b = self.tools.map.as_ref()?.bounds;
        let size = vec2(180., 112.) * (rect.width() / 540.).min(1.);
        let frame = Rect::from_min_size(rect.max - size - vec2(12., 12.), size);
        let area = frame.shrink(12.);
        Some(View {
            frame,
            scale: (area.width() / b.width()).min(area.height() / b.height()),
            center: b.center(),
        })
    }
    pub(super) fn map_input(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        map: Option<View>,
        blocked: bool,
    ) -> bool {
        let Some(view) = map else {
            return false;
        };
        let response = ui.interact(
            view.frame,
            ui.id().with("overview"),
            Sense::click_and_drag(),
        );
        if blocked {
            self.tools.navigating = false;
            return false;
        }
        if self.canvas_press.is_some()
            || self.tools.drag.is_some()
            || self.marquee.is_some()
            || self.drag_node.is_some()
            || self.wire_drag.is_some()
        {
            return false;
        }
        if response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down()) {
            self.tools.navigating = true;
        }
        let moving = self.tools.navigating || response.clicked();
        if moving {
            if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                let target = view.unproject(view.frame.shrink(12.).clamp(p));
                self.pan = rect.size() * 0.5 - target.to_vec2() * self.zoom;
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.tools.navigating = false;
        }
        if moving || response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            return true;
        }
        false
    }
    pub(super) fn paint_map(&self, p: &egui::Painter, rect: Rect, map: Option<View>) {
        let (Some(view), Some(map)) = (map, self.tools.map.as_ref()) else {
            return;
        };
        let f = view.frame;
        p.rect(
            f,
            9.,
            panel(),
            Stroke::new(1_f32, border()),
            egui::StrokeKind::Inside,
        );
        for [a, b] in &map.links {
            p.line_segment(
                [view.project(*a), view.project(*b)],
                Stroke::new(1_f32, muted().gamma_multiply(0.55)),
            );
        }
        for b in &map.cells {
            let r = view.project_rect(*b);
            p.rect_filled(
                Rect::from_center_size(r.center(), r.size().max(vec2(1.8, 1.8))),
                2.,
                muted(),
            );
        }
        let visible = Rect::from_min_max(
            view.project(self.world(rect.min, rect)),
            view.project(self.world(rect.max, rect)),
        );
        let clipped = visible.intersect(f.shrink(4.));
        if clipped.is_positive() {
            let r = Rect::from_center_size(clipped.center(), clipped.size().max(vec2(6., 6.)));
            p.rect(
                r,
                3.,
                accent().gamma_multiply(0.14),
                Stroke::new(1.6_f32, accent()),
                egui::StrokeKind::Inside,
            );
        } else {
            p.circle_filled(f.shrink(6.).clamp(visible.center()), 3., accent());
        }
    }
}

impl Editor {
    // Primary axis is the direction of the row or column. On crowded rows,
    // expand the gaps instead of collapsing multiple gates onto one position.
    pub(super) fn arrange(&mut self, row: bool, distribute: bool) {
        let ids = self.selection_ids();
        let mut points: Vec<_> = self
            .circuit
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| ids.contains(&n.id))
            .map(|(i, n)| if row { (i, n.x, n.y) } else { (i, n.y, n.x) })
            .collect();
        if points.len() < if distribute { 3 } else { 2 } {
            return;
        }
        points.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)));
        let lo = points.iter().map(|p| p.2).fold(f32::INFINITY, f32::min);
        let hi = points.iter().map(|p| p.2).fold(f32::NEG_INFINITY, f32::max);
        let center = snap_position(pos2((lo + hi) / 2., 0.), self.snap).x;
        let mut start = points[0].1;
        let end = points.last().unwrap().1;
        let gaps = (points.len() - 1) as f32;
        let spacing = if row { 160. } else { 120. };
        let crowded = points.windows(2).any(|p| p[1].1 - p[0].1 < spacing);
        let gap = if distribute {
            ((end - start) / gaps).max(spacing)
        } else {
            spacing
        };
        if crowded || distribute {
            if gap * gaps > 200_001. {
                self.message(tr("Недостаточно места для размещения"), true);
                return;
            }
            start = start.min(100000. - gap * gaps).max(-100000.);
        }
        let shifts: Vec<_> = points
            .into_iter()
            .enumerate()
            .filter_map(|(k, (i, x, y))| {
                let u = if distribute || crowded {
                    (start + k as f32 * gap).clamp(-100000., 100000.)
                } else {
                    x
                };
                let v = if distribute { y } else { center };
                if (u - x).abs() < 0.01 && (v - y).abs() < 0.01 {
                    return None;
                }
                Some(if row { (i, u, v) } else { (i, v, u) })
            })
            .collect();
        if shifts.is_empty() {
            return;
        }
        self.checkpoint();
        for (i, x, y) in shifts {
            self.circuit.nodes[i].x = x;
            self.circuit.nodes[i].y = y;
        }
        self.message(tr("Расположение изменено"), false);
    }
    pub(super) fn alignment_controls(&mut self, ui: &mut egui::Ui) {
        if ui
            .add_sized(
                [ui.available_width(), 32.],
                egui::Button::new(
                    RichText::new(tr("Авторасстановка"))
                        .strong()
                        .color(accent()),
                ),
            )
            .clicked()
        {
            self.auto_layout(ui.ctx(), false);
        }
        for (row, distribute, label) in [
            (true, false, "Выровнять в ряд"),
            (false, false, "Выровнять в столбец"),
            (true, true, "Равные интервалы по X"),
            (false, true, "Равные интервалы по Y"),
        ] {
            let enabled = !distribute || self.selection_count() > 2;
            if ui
                .add_enabled_ui(enabled, |ui| {
                    ui.add_sized(
                        [ui.available_width(), 30.],
                        egui::Button::new(RichText::new(tr(label)).size(13.)),
                    )
                })
                .inner
                .clicked()
            {
                self.arrange(row, distribute);
            }
        }
    }
    fn select_context(&mut self, ctx: &egui::Context, p: Pos2, rect: Rect) {
        self.tools.menu_point = self.world(p, rect);
        self.pending_pin = None;
        self.rewire = None;
        self.tool = None;
        self.template = None;
        self.custom_template = None;
        let note = self.comment_at(ctx, p, rect);
        let pin = if self.zoom >= 0.3 {
            self.pin_at(p, rect)
        } else {
            None
        };
        let connection = match pin {
            Some(Pin::In(id, port)) => self
                .circuit
                .wires
                .iter()
                .position(|w| w.to == id && w.port == port),
            _ => None,
        };
        let node = self
            .circuit
            .nodes
            .iter()
            .rev()
            .find(|n| self.node_rect(n, rect).contains(p))
            .map(|n| n.id)
            .or_else(|| self.label_at(p, rect));
        let in_group = self.selection_count() > 1
            && node.map_or_else(
                || self.selection_bounds(rect).is_some_and(|r| r.contains(p)),
                |id| self.is_selected(id),
            );
        if note.is_none() && connection.is_none() && in_group {
            return;
        }
        self.clear_selection();
        if note.is_some() {
            self.tools.selected = note;
        } else if connection.is_some() {
            self.selected_wire = connection;
        } else if node.is_some() {
            self.selected = node;
        } else {
            self.selected_wire = self.wire_at(p, rect);
        }
    }
    pub(super) fn canvas_menu(&mut self, response: &egui::Response, rect: Rect) {
        if response.secondary_clicked() {
            if let Some(p) = response.interact_pointer_pos() {
                self.select_context(&response.ctx, p, rect);
            }
        }
        response.context_menu(|ui| {
            ui.set_min_width(202.);
            ui.spacing_mut().item_spacing.y = 4.;
            if self.tools.selected.is_some() {
                if ui.button(tr("Изменить текст")).clicked() {
                    self.edit_comment();
                    ui.close_menu();
                }
                if ui.button(tr("Удалить комментарий")).clicked() {
                    self.delete_comment();
                    ui.close_menu();
                }
            } else if self.selected_wire.is_some() {
                if ui.button(tr("Изменить источник")).clicked() {
                    self.start_rewire(true);
                    ui.close_menu();
                }
                if ui.button(tr("Изменить приёмник")).clicked() {
                    self.start_rewire(false);
                    ui.close_menu();
                }
                if ui.button(tr("Автоматическая форма провода")).clicked()
                {
                    self.reset_wire_path();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr("Удалить провод")).clicked() {
                    self.delete();
                    ui.close_menu();
                }
            } else if let Some(id) = self.selected {
                if self.selection_count() > 1 {
                    ui.menu_button(tr("Выровнять и распределить"), |ui| {
                        ui.set_width(245.);
                        self.alignment_controls(ui);
                    });
                } else if ui.button(tr("Переименовать")).clicked() {
                    if let Some(n) = self.circuit.node(id) {
                        self.rename = Some(Rename {
                            id,
                            draft: n.label.clone(),
                            focus: true,
                        });
                    }
                    ui.close_menu();
                }
                if ui.button(tr("Копировать")).clicked() {
                    self.copy_selection(ui.ctx());
                    ui.close_menu();
                }
                if ui.button(tr("Дублировать")).clicked() {
                    self.duplicate();
                    ui.close_menu();
                }
                if ui.button(tr("Удалить")).clicked() {
                    self.delete();
                    ui.close_menu();
                }
            } else {
                if ui.button(tr("Добавить комментарий")).clicked() {
                    self.new_comment(self.tools.menu_point);
                    ui.close_menu();
                }
                if ui.button(tr("Вставить")).clicked() {
                    self.paste_selection();
                    ui.close_menu();
                }
                if ui.button(tr("Выделить всё")).clicked() {
                    self.select_all();
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .add_enabled(
                        self.circuit.nodes.len() > 1,
                        egui::Button::new(tr("Упорядочить схему")),
                    )
                    .clicked()
                {
                    self.auto_layout(ui.ctx(), true);
                    ui.close_menu();
                }
                if ui.button(tr("Показать всю схему")).clicked() {
                    self.fit_next = true;
                    ui.close_menu();
                }
            }
        });
        self.tools.menu_open = response.context_menu_opened();
    }
}

// Paint a shared channel once, independent of how many signals traverse it.
// Range differences avoid walking every pixel of every long ALU wire.
mod overview {
    use super::*;
    const W: usize = 156;
    const H: usize = 88;
    pub(super) struct Grid {
        origin: Pos2,
        scale: f32,
        horizontal: Vec<i32>,
        vertical: Vec<i32>,
    }
    impl Grid {
        pub(super) fn new(bounds: Rect) -> Self {
            Self {
                origin: bounds.min,
                scale: (W as f32 / bounds.width()).min(H as f32 / bounds.height()),
                horizontal: vec![0; (W + 1) * (H + 1)],
                vertical: vec![0; (W + 1) * (H + 1)],
            }
        }
        pub(super) fn add(&mut self, a: Pos2, b: Pos2) {
            let pixel = |p: Pos2| {
                let q = (p - self.origin) * self.scale;
                (q.x.round() as usize).min(W) + (q.y.round() as usize).min(H) * (W + 1)
            };
            let counts = if a.y == b.y {
                &mut self.horizontal
            } else {
                &mut self.vertical
            };
            let (i, j) = (pixel(a), pixel(b));
            counts[i.min(j)] += 1;
            counts[i.max(j)] -= 1;
        }
        pub(super) fn emit(self, lines: &mut Vec<[Pos2; 2]>) {
            for vertical in [false, true] {
                let (across, along, counts) = if vertical {
                    (W, H, &self.vertical)
                } else {
                    (H, W, &self.horizontal)
                };
                for i in 0..=across {
                    let mut sum = 0;
                    let mut start = Pos2::ZERO;
                    for j in 0..=along {
                        let (x, y) = if vertical { (i, j) } else { (j, i) };
                        let delta = counts[y * (W + 1) + x];
                        if delta == 0 {
                            continue;
                        }
                        let p = self.origin + vec2(x as f32, y as f32) / self.scale;
                        if sum == 0 {
                            start = p;
                        }
                        sum += delta;
                        if sum == 0 {
                            lines.push([start, p]);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v250b_rectangular_minimap_including_alu() {
        let ctx = egui::Context::default();
        for c in [Circuit::half_adder(), Circuit::alu64_example()] {
            let mut app = Editor::from_context(&ctx);
            app.replace(c, None);
            app.cached_evaluation();
            let mut bounds = Rect::NOTHING;
            for n in &app.circuit.nodes {
                bounds = bounds.union(Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE));
            }
            let lines = app.map_segments(&mut bounds);
            assert!(
                lines.len() > 5 && lines.len() < 10000,
                "{} lines",
                lines.len()
            );
            assert!(lines.iter().any(|[a, b]| a.y != b.y));
            assert!(lines.iter().any(|[a, b]| a.x != b.x));
            assert!(lines.iter().all(|[a, b]| a.x == b.x || a.y == b.y));
        }
    }
}
