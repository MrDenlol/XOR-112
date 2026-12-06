use super::*;
use std::collections::HashSet;

impl Editor {
    // Presentation only: the saved netlist and every editable wire stay intact.
    pub(super) fn compact_connection(&self, w: &Wire) -> bool {
        if self.circuit.netlist.is_none() {
            return false;
        }
        let (Some(a), Some(b)) = (self.indexed_node(w.from), self.indexed_node(w.to)) else {
            return false;
        };
        self.fanout.get(&w.from).copied().unwrap_or(0) > 4
            || b.x < a.x + NODE_SIZE.x
            || (b.x - a.x).abs() > 360.0
            || (b.y - a.y).abs() > 160.0
    }

    pub(super) fn connection_node_name(&self, id: NodeId) -> String {
        self.indexed_node(id)
            .map(|n| {
                format!(
                    "{} #{id}",
                    if n.label.is_empty() {
                        n.kind.name()
                    } else {
                        &n.label
                    }
                )
            })
            .unwrap_or_else(|| format!("#{id}"))
    }

    fn source_tag(&self, id: NodeId) -> String {
        match self.indexed_node(id) {
            Some(n)
                if n.kind == Kind::Input && !n.label.is_empty() && n.label.chars().count() <= 6 =>
            {
                n.label.clone()
            }
            _ => format!("#{id}"),
        }
    }

    fn stub_label_rect(&self, pin: Pos2, output: bool) -> Rect {
        let z = self.zoom;
        let left = if output {
            pin.x + 4.0 * z
        } else {
            pin.x - 56.0 * z
        };
        Rect::from_min_size(pos2(left, pin.y - 18.0 * z), vec2(52.0 * z, 16.0 * z))
    }

    pub(super) fn compact_source_at(&self, p: Pos2, rect: Rect) -> Option<NodeId> {
        if self.circuit.netlist.is_none() || self.zoom < 0.3 {
            return None;
        }
        // Examine nearby output pins first; a distant net cannot be clicked here.
        self.circuit
            .nodes
            .iter()
            .filter(|n| n.kind.has_output())
            .find_map(|n| {
                let a = self.screen(pos2(n.x + NODE_SIZE.x, n.y + 40.0), rect);
                let hit = self.stub_label_rect(a, true).contains(p)
                    || segment_distance(
                        p,
                        a + vec2(10.0, 0.0) * self.zoom,
                        a + vec2(32.0, 0.0) * self.zoom,
                    ) < 5.0;
                if !hit {
                    return None;
                }
                self.outgoing
                    .get(&n.id)?
                    .iter()
                    .any(|&i| {
                        self.circuit
                            .wires
                            .get(i)
                            .is_some_and(|w| self.compact_connection(w))
                    })
                    .then_some(n.id)
            })
    }

    pub(super) fn connection_candidates(&self, area: Rect, canvas: Rect) -> Vec<usize> {
        if self.circuit.netlist.is_none() {
            return (0..self.circuit.wires.len()).collect();
        }
        // A full local wire spans at most 360 world units horizontally and 160
        // vertically. Include its destination even if only the curve is visible.
        // The extra screen-space margin covers Bezier handles at small zoom.
        let world = Rect::from_two_pos(self.world(area.min, canvas), self.world(area.max, canvas));
        let nearby = world.expand(520.0 + 60.0 / self.zoom);
        let outputs = world.expand(180.0 + 60.0 / self.zoom);
        let mut candidates = Vec::new();
        for n in &self.circuit.nodes {
            let point = pos2(n.x, n.y);
            if !nearby.contains(point) {
                continue;
            }
            if let Some(edges) = self.incoming.get(&n.id) {
                candidates.extend_from_slice(edges);
            }
            if outputs.contains(point) {
                // One representative is sufficient for a shared output stub,
                // even for a constant with thousands of distant destinations.
                if let Some(i) = self.outgoing.get(&n.id).into_iter().flatten().find(|&&i| {
                    self.selected_wire != Some(i)
                        && self
                            .circuit
                            .wires
                            .get(i)
                            .is_some_and(|w| self.compact_connection(w))
                }) {
                    candidates.push(*i);
                }
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        candidates
    }

    pub(super) fn connection_hit(&self, i: usize, p: Pos2, rect: Rect) -> bool {
        let Some(w) = self.circuit.wires.get(i) else {
            return false;
        };
        let (Some(a), Some(b)) = (
            self.pin_pos(Pin::Out(w.from), rect),
            self.pin_pos(Pin::In(w.to, w.port), rect),
        ) else {
            return false;
        };
        if self.compact_connection(w) && self.selected_wire != Some(i) {
            return (self.zoom >= 0.6 && self.stub_label_rect(b, false).contains(p))
                || segment_distance(p, b - vec2(32.0, 0.0) * self.zoom, b) < 6.0;
        }
        wire_bounds(a, b).expand(7.0).contains(p)
            && wire_points(a, b)
                .windows(2)
                .any(|s| segment_distance(p, s[0], s[1]) < 7.0)
    }

    pub(super) fn wire_end_controls(&mut self, ui: &mut egui::Ui) {
        let Some((index, w)) = self
            .selected_wire
            .and_then(|i| self.circuit.wires.get(i).copied().map(|w| (i, w)))
        else {
            return;
        };
        for (label, id) in [(tr("К источнику"), w.from), (tr("К приёмнику"), w.to)]
        {
            let name = self.connection_node_name(id);
            ui.label(&name);
            if ui.small_button(label).clicked() {
                self.focus_gate(id);
                self.selected = None;
                self.selected_wire = Some(index);
            }
        }
        ui.label(format!("{} {}", tr("Контакт"), w.port + 1));
        ui.separator();
    }

    pub(super) fn paint_connections(&self, painter: &egui::Painter, rect: Rect, eval: &Evaluation) {
        if self.zoom < 0.12 {
            return;
        }
        let mut sources = HashSet::new();
        let z = self.zoom;
        let time = painter.ctx().input(|i| i.time);
        for i in self.connection_candidates(rect, rect) {
            let w = &self.circuit.wires[i];
            if self.selected_wire == Some(i) {
                continue;
            }
            let (Some(a), Some(b)) = (
                self.pin_pos(Pin::Out(w.from), rect),
                self.pin_pos(Pin::In(w.to, w.port), rect),
            ) else {
                continue;
            };
            let value = eval.values.get(&w.from).copied().flatten();
            let color = signal_color(value);
            let stroke = Stroke::new(2.6 * z, color);
            if self.compact_connection(w) {
                if rect.expand(60.0 * z).contains(a) && sources.insert(w.from) {
                    let end = a + vec2(32.0, 0.0) * z;
                    wire_animation::draw_signal_wire(
                        painter,
                        a,
                        end,
                        stroke,
                        self.animate_wires && value == Some(Bit::One),
                        time,
                        w.from as f64,
                    );
                    painter.line_segment([end - vec2(5.0, 4.0) * z, end], stroke);
                    painter.line_segment([end - vec2(5.0, -4.0) * z, end], stroke);
                    if z >= 0.6 {
                        painter.text(
                            a + vec2(4.0, -3.0) * z,
                            Align2::LEFT_BOTTOM,
                            format!("×{}", self.fanout.get(&w.from).copied().unwrap_or(0)),
                            FontId::monospace(12.0 * z),
                            color,
                        );
                    }
                }
                if rect.expand(60.0 * z).contains(b) {
                    let start = b - vec2(32.0, 0.0) * z;
                    wire_animation::draw_signal_wire(
                        painter,
                        start,
                        b,
                        stroke,
                        self.animate_wires && value == Some(Bit::One),
                        time,
                        w.from as f64,
                    );
                    painter.circle_filled(start, 2.5 * z, color);
                    if z >= 0.6 {
                        let label = self.stub_label_rect(b, false);
                        painter.rect_filled(label, 2.0 * z, paper());
                        painter.text(
                            b - vec2(4.0, 3.0) * z,
                            Align2::RIGHT_BOTTOM,
                            self.source_tag(w.from),
                            FontId::monospace(12.0 * z),
                            color,
                        );
                    }
                }
            } else if wire_bounds(a, b).intersects(rect) {
                wire_animation::draw_signal_wire(
                    painter,
                    a,
                    b,
                    stroke,
                    self.animate_wires && value == Some(Bit::One),
                    time,
                    w.from.wrapping_mul(17).wrapping_add(w.to) as f64,
                );
            }
        }
        // Draw one selected connection last, on top of the rest.
        if let Some(w) = self.selected_wire.and_then(|i| self.circuit.wires.get(i)) {
            if let (Some(a), Some(b)) = (
                self.pin_pos(Pin::Out(w.from), rect),
                self.pin_pos(Pin::In(w.to, w.port), rect),
            ) {
                draw_wire(painter, a, b, Stroke::new(7.0 * z, panel()));
                wire_animation::draw_signal_wire(
                    painter,
                    a,
                    b,
                    Stroke::new(3.5 * z, accent()),
                    self.animate_wires && eval.values.get(&w.from) == Some(&Some(Bit::One)),
                    time,
                    w.from as f64,
                );
            }
        }
    }
}
