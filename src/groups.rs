use super::*;
use std::collections::BTreeSet;

impl Editor {
    pub(super) fn is_selected(&self, id: NodeId) -> bool {
        self.selected == Some(id)
            || self.selected.is_some_and(|s| self.group.contains(&s)) && self.group.contains(&id)
    }
    pub(super) fn selection_count(&self) -> usize {
        if self.selected.is_some_and(|s| self.group.contains(&s)) {
            self.group.len()
        } else {
            usize::from(self.selected.is_some())
        }
    }
    pub(super) fn selection_ids(&self) -> BTreeSet<NodeId> {
        if self.selected.is_some_and(|s| self.group.contains(&s)) {
            self.group.clone()
        } else {
            self.selected.into_iter().collect()
        }
    }
    pub(super) fn select_all(&mut self) {
        self.tools.deselect();
        self.tool = None;
        self.template = None;
        self.custom_template = None;
        self.pending_pin = None;
        self.rewire = None;
        self.group = self.circuit.nodes.iter().map(|n| n.id).collect();
        self.selected = self.group.first().copied();
        self.selected_wire = None;
    }
    pub(super) fn toggle_group(&mut self, id: NodeId) {
        self.tools.deselect();
        self.tool = None;
        self.template = None;
        self.custom_template = None;
        self.group = self.selection_ids();
        if !self.group.remove(&id) {
            self.group.insert(id);
        }
        self.selected = self.group.first().copied();
        self.selected_wire = None;
        self.pending_pin = None;
        self.rewire = None;
    }
    pub(super) fn paste_selection(&mut self) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(text) => {
                self.paste_payload(&text);
            }
            Err(_) if self.clipboard.is_some() => self.paste_group(),
            Err(_) => self.message(tr("Скопируйте элементы схемы перед вставкой"), true),
        }
    }
    pub(super) fn paste_payload(&mut self, text: &str) -> bool {
        if let Some(json) = text.strip_prefix("XOR-112 selection\n") {
            if text != self.clipboard_payload && json.len() <= 128 * 1024 * 1024 {
                if let Ok(c) = serde_json::from_str::<Circuit>(json) {
                    if c.validate().is_ok() {
                        self.clipboard = Some(c);
                        self.clipboard_payload = text.to_owned();
                    }
                }
            }
            if text == self.clipboard_payload && self.clipboard.is_some() {
                self.paste_group();
                return true;
            }
        }
        self.message(tr("Скопируйте элементы схемы перед вставкой"), true);
        false
    }
    pub(super) fn copy_selection(&mut self, ctx: &egui::Context) {
        if self.selection_count() == 0 {
            return;
        }
        self.copy_group();
        if let Some(c) = &self.clipboard {
            if let Ok(text) = serde_json::to_string(c) {
                self.clipboard_payload = format!("XOR-112 selection\n{text}");
                ctx.copy_text(self.clipboard_payload.clone());
            }
        }
    }
    pub(super) fn copy_group(&mut self) {
        let ids = self.selection_ids();
        if ids.is_empty() {
            return;
        }
        self.clipboard = Some(Circuit {
            nodes: self
                .circuit
                .nodes
                .iter()
                .filter(|n| ids.contains(&n.id))
                .cloned()
                .collect(),
            wires: self
                .circuit
                .wires
                .iter()
                .filter(|w| ids.contains(&w.from) && ids.contains(&w.to))
                .copied()
                .collect(),
            wire_paths: self
                .circuit
                .wire_paths
                .iter()
                .filter(|p| ids.contains(&p.wire.from) && ids.contains(&p.wire.to))
                .cloned()
                .collect(),
            ..Default::default()
        });
        self.message(tr("Группа скопирована — Ctrl+V — вставить"), false);
    }
    pub(super) fn paste_group(&mut self) {
        let Some(source) = self.clipboard.clone() else {
            return;
        };
        let x = source
            .nodes
            .iter()
            .map(|n| n.x)
            .fold(f32::INFINITY, f32::min)
            + 40.0;
        let y = source
            .nodes
            .iter()
            .map(|n| n.y)
            .fold(f32::INFINITY, f32::min)
            + 120.0;
        self.place_custom(&source, snap_position(pos2(x, y), self.snap));
        // Repeated paste offsets the new copy instead of stacking duplicates.
        if self.selected.is_some() {
            self.copy_group();
        }
    }
    pub(super) fn place_custom(&mut self, source: &Circuit, p: Pos2) {
        let mut next = self.circuit.clone();
        match next.insert_circuit(source, p.x, p.y) {
            Ok(ids) => {
                self.checkpoint();
                self.circuit = next;
                self.clear_selection();
                self.group = ids.into_iter().collect();
                self.selected = self.group.first().copied();
                self.custom_template = None;
                self.template = None;
                self.tool = None;
                self.message(tr("Схема вставлена"), false);
            }
            Err(e) => self.message(e, true),
        }
    }
    pub(super) fn group_drag(
        &mut self,
        ctx: &egui::Context,
        response: &egui::Response,
        rect: Rect,
    ) {
        if self.tools.placing
            || self.template.is_some()
            || self.custom_template.is_some()
            || self.tool.is_some()
        {
            return;
        }
        if response.contains_pointer() && ctx.input(|i| i.pointer.primary_pressed()) {
            self.canvas_press = ctx.input(|i| i.pointer.press_origin());
        }
        let start = self.canvas_press.filter(|&p| {
            self.drag_origin.is_none()
                && self.marquee.is_none()
                && self.wire_drag.is_none()
                && ctx.input(|i| {
                    i.pointer
                        .interact_pos()
                        .is_some_and(|q| q.distance(p) > 4.0)
                        && (i.pointer.primary_down() || i.pointer.primary_released())
                })
        });
        if let Some(p) = start {
            let hit = self
                .circuit
                .nodes
                .iter()
                .rev()
                .find(|n| self.node_rect(n, rect).expand(4.0).contains(p))
                .map(|n| n.id)
                .or_else(|| self.label_at(p, rect))
                .or_else(|| {
                    // The retained selection rectangle can also be grabbed in its gaps.
                    (self.selection_count() > 1
                        && self.selection_bounds(rect).is_some_and(|r| r.contains(p)))
                    .then_some(self.selected)
                    .flatten()
                });
            if self.zoom >= 0.3
                && self.pin_at(p, rect).is_some()
                && !hit.is_some_and(|id| self.is_selected(id) && self.selection_count() > 1)
            {
                return;
            }
            if let Some(id) = hit {
                if !self.is_selected(id) {
                    self.group.clear();
                    self.selected = Some(id);
                }
                self.selected_wire = None;
                let ids = self.selection_ids();
                self.group_origins = self
                    .circuit
                    .nodes
                    .iter()
                    .filter(|n| ids.contains(&n.id))
                    .map(|n| (n.id, pos2(n.x, n.y)))
                    .collect();
                self.checkpoint();
                let n = self.circuit.node(id).unwrap();
                self.drag_node = Some(id);
                self.drag_origin = Some((pos2(n.x, n.y), self.world(p, rect)));
            } else if self.start_wire_drag(p, rect) {
                return;
            } else {
                let base = if ctx.input(|i| i.modifiers.shift || i.modifiers.command) {
                    self.selection_ids()
                } else {
                    BTreeSet::new()
                };
                let world = self.world(p, rect);
                self.marquee = Some((world, world, base));
                self.pending_pin = None;
                self.rewire = None;
                self.selected_wire = None;
            }
        }
        if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
            if ctx.input(|i| {
                i.pointer.primary_down() || i.pointer.button_released(PointerButton::Primary)
            }) {
                let world = self.world(p, rect);
                if let Some((a, b, base)) = &mut self.marquee {
                    *b = world;
                    let r = Rect::from_two_pos(*a, *b);
                    self.group = base.clone();
                    self.group.extend(
                        self.circuit
                            .nodes
                            .iter()
                            .filter(|n| {
                                r.intersects(Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE))
                            })
                            .map(|n| n.id),
                    );
                    self.selected = self.group.first().copied();
                } else if let Some((origin, grab)) = self.drag_origin {
                    self.changed();
                    let mut delta = drag_position(origin, grab, world, self.snap) - origin;
                    for (_, p) in &self.group_origins {
                        delta.x = delta.x.clamp(-100000.0 - p.x, 100000.0 - p.x);
                        delta.y = delta.y.clamp(-100000.0 - p.y, 100000.0 - p.y);
                    }
                    if let Some(before) = self.undo.last() {
                        for path in &before.wire_paths {
                            if self.is_selected(path.wire.from) && self.is_selected(path.wire.to) {
                                for p in &path.points {
                                    delta.x = delta.x.clamp(-100000.0 - p[0], 100000.0 - p[0]);
                                    delta.y = delta.y.clamp(-100000.0 - p[1], 100000.0 - p[1]);
                                }
                            }
                        }
                    }
                    let positions: HashMap<_, _> = self
                        .group_origins
                        .iter()
                        .map(|(id, p)| (*id, *p + delta))
                        .collect();
                    for n in &mut self.circuit.nodes {
                        if let Some(p) = positions.get(&n.id) {
                            n.x = p.x;
                            n.y = p.y;
                        }
                    }
                    if let Some(before) = self.undo.last() {
                        for (path_index, path) in self.circuit.wire_paths.iter_mut().enumerate() {
                            if positions.contains_key(&path.wire.from)
                                && positions.contains_key(&path.wire.to)
                            {
                                if let Some(old) = before
                                    .wire_paths
                                    .get(path_index)
                                    .filter(|old| old.wire == path.wire)
                                {
                                    path.points = old
                                        .points
                                        .iter()
                                        .map(|p| [p[0] + delta.x, p[1] + delta.y])
                                        .collect();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    pub(super) fn selection_bounds(&self, rect: Rect) -> Option<Rect> {
        self.circuit
            .nodes
            .iter()
            .filter(|n| self.is_selected(n.id))
            .map(|n| self.node_rect(n, rect).expand(4.0))
            .reduce(|a, b| a.union(b))
    }
}
