use super::*;
use xor_112::model::WirePath;

pub(super) struct Drag {
    wire: Wire,
    points: Vec<Pos2>,
    segment: usize,
    grab: Pos2,
    checkpointed: bool,
}

impl Editor {
    pub(super) fn manual_wire_path(&self, w: Wire, a: Pos2, b: Pos2) -> Option<Vec<Pos2>> {
        let saved = self
            .manual_index
            .get(&(w.from, w.to, w.port))
            .and_then(|&i| self.circuit.wire_paths.get(i))
            .filter(|p| p.wire == w)
            .or_else(|| {
                // A missing entry in a complete index means automatic routing.
                if self.manual_index.len() == self.circuit.wire_paths.len() {
                    None
                } else {
                    self.circuit.wire_paths.iter().find(|p| p.wire == w)
                }
            })?;
        let mut p: Vec<_> = saved.points.iter().map(|p| pos2(p[0], p[1])).collect();
        if p.len() < 4 {
            return None;
        }
        // Keep the user's middle segments while the endpoints follow their elements.
        if p[0] != a {
            p[0] = a;
            p.insert(1, pos2(p[1].x, a.y));
        }
        if *p.last()? != b {
            let last = p.len() - 1;
            p[last] = b;
            p.insert(last, pos2(p[last - 1].x, b.y));
        }
        self.router.checked_manual(&p, w).then_some(p)
    }
    fn editable_path(&self, w: Wire, rect: Rect) -> Option<Vec<Pos2>> {
        let a = self.world(self.pin_pos(Pin::Out(w.from), rect)?, rect);
        let b = self.world(self.pin_pos(Pin::In(w.to, w.port), rect)?, rect);
        if let Some(p) = self.manual_wire_path(w, a, b) {
            return Some(p);
        }
        let routing::Route::Path(mut p) = self.router.route(w, a, b, true) else {
            return None;
        };
        // Retain short terminal leads even for a straight wire; they stay attached to the pins.
        if p.len() == 2 {
            let d = (b.x - a.x).abs().min(72.0) / 3.0;
            p = vec![a, a + vec2(d, 0.0), b - vec2(d, 0.0), b];
        } else {
            if p[1].distance(a) > 24.0 {
                p.insert(1, a + (p[1] - a).normalized() * 24.0);
            }
            let last = p.len() - 1;
            if p[last - 1].distance(b) > 24.0 {
                p.insert(last, b + (p[last - 1] - b).normalized() * 24.0);
            }
        }
        Some(p)
    }
    fn nearest_segment(&self, points: &[Pos2], p: Pos2, rect: Rect) -> Option<usize> {
        (1..points.len().saturating_sub(2))
            .filter(|&i| points[i].distance(points[i + 1]) > 0.1)
            .map(|i| {
                (
                    i,
                    segment_distance(
                        p,
                        self.screen(points[i], rect),
                        self.screen(points[i + 1], rect),
                    ),
                )
            })
            .filter(|(_, d)| *d < 12.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
    pub(super) fn start_wire_drag(&mut self, p: Pos2, rect: Rect) -> bool {
        if self.pending_pin.is_some() {
            return false;
        }
        self.router.refresh(&self.circuit.nodes);
        let hit = self
            .selected_wire
            .filter(|&i| {
                self.circuit
                    .wires
                    .get(i)
                    .and_then(|&w| self.editable_path(w, rect))
                    .is_some_and(|points| self.nearest_segment(&points, p, rect).is_some())
            })
            .or_else(|| self.wire_at(p, rect));
        let Some(index) = hit else {
            return false;
        };
        let w = self.circuit.wires[index];
        let Some(points) = self.editable_path(w, rect) else {
            return false;
        };
        let segment = self.nearest_segment(&points, p, rect).unwrap_or_else(|| {
            (1..points.len() - 2)
                .min_by(|&i, &j| {
                    segment_distance(
                        p,
                        self.screen(points[i], rect),
                        self.screen(points[i + 1], rect),
                    )
                    .total_cmp(&segment_distance(
                        p,
                        self.screen(points[j], rect),
                        self.screen(points[j + 1], rect),
                    ))
                })
                .unwrap_or(1)
        });
        self.selected = None;
        self.group.clear();
        self.selected_wire = Some(index);
        self.wire_drag = Some(Drag {
            wire: w,
            points,
            segment,
            grab: self.world(p, rect),
            checkpointed: false,
        });
        true
    }
    pub(super) fn update_wire_drag(&mut self, ctx: &egui::Context, rect: Rect) {
        let Some(mut drag) = self.wire_drag.take() else {
            return;
        };
        if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
            let delta = self.world(p, rect) - drag.grab;
            let i = drag.segment;
            let a = drag.points[i];
            let b = drag.points[i + 1];
            let horizontal = (a.y - b.y).abs() < 0.1;
            let coordinate = if horizontal {
                a.y + delta.y
            } else {
                a.x + delta.x
            };
            let coordinate = if self.snap {
                (coordinate / GRID_STEP).round() * GRID_STEP
            } else {
                coordinate
            };
            let moved = if horizontal {
                [pos2(a.x, coordinate), pos2(b.x, coordinate)]
            } else {
                [pos2(coordinate, a.y), pos2(coordinate, b.y)]
            };
            let mut points = drag.points[..i].to_vec();
            let prev = *points.last().unwrap();
            if (horizontal && (prev.y - a.y).abs() < 0.1)
                || (!horizontal && (prev.x - a.x).abs() < 0.1)
            {
                points.push(a);
            }
            points.extend(moved);
            let next = drag.points[i + 2];
            if (horizontal && (next.y - b.y).abs() < 0.1)
                || (!horizontal && (next.x - b.x).abs() < 0.1)
            {
                points.push(b);
            }
            points.extend_from_slice(&drag.points[i + 2..]);
            points.dedup();
            if points.len() >= 4
                && points.len() <= 256
                && points
                    .iter()
                    .all(|p| p.x.abs() <= 100000.0 && p.y.abs() <= 100000.0)
                && self.router.clear_path(&points, drag.wire)
            {
                if !drag.checkpointed {
                    self.checkpoint();
                    drag.checkpointed = true;
                }
                self.store_wire_path(drag.wire, points);
            } else {
                ctx.set_cursor_icon(egui::CursorIcon::NotAllowed);
            }
        }
        self.wire_drag = Some(drag);
    }
    fn store_wire_path(&mut self, wire: Wire, points: Vec<Pos2>) {
        self.changed();
        self.alu_paint_cache.get_mut().take();
        self.candidate_cache.borrow_mut().clear();
        let replacement = WirePath {
            wire,
            points: points.iter().map(|p| [p.x, p.y]).collect(),
        };
        let index = self
            .manual_index
            .get(&(wire.from, wire.to, wire.port))
            .copied()
            .filter(|&i| {
                self.circuit
                    .wire_paths
                    .get(i)
                    .is_some_and(|p| p.wire == wire)
            })
            .or_else(|| self.circuit.wire_paths.iter().position(|p| p.wire == wire));
        if let Some(i) = index {
            self.circuit.wire_paths[i] = replacement;
            if let Some(edge) = self.circuit.wires.iter().position(|w| *w == wire) {
                if !self.wire_global.contains(&edge) {
                    self.wire_global.push(edge);
                }
            }
        } else {
            self.circuit.wire_paths.push(replacement);
        }
    }
    pub(super) fn split_wire_segment(&mut self, index: usize, p: Pos2, rect: Rect) {
        let w = self.circuit.wires[index];
        let Some(mut points) = self.editable_path(w, rect) else {
            return;
        };
        if points.len() >= 250 {
            return;
        }
        let Some(i) = self.nearest_segment(&points, p, rect) else {
            return;
        };
        let q = self.world(p, rect);
        let a = points[i];
        let b = points[i + 1];
        let d = b - a;
        let t = ((q - a).dot(d) / d.length_sq()).clamp(0.1, 0.9);
        points.insert(i + 1, a + d * t);
        self.checkpoint();
        self.store_wire_path(w, points);
        self.selected = None;
        self.group.clear();
        self.selected_wire = Some(index);
    }
    pub(super) fn paint_wire_handles(&self, painter: &egui::Painter, rect: Rect) {
        let Some(w) = self
            .selected_wire
            .and_then(|i| self.circuit.wires.get(i))
            .copied()
        else {
            return;
        };
        let Some(p) = self.editable_path(w, rect) else {
            return;
        };
        // Show the orthogonal editing guide when the ordinary display still uses a curve.
        let guide: Vec<_> = p.iter().map(|p| self.screen(*p, rect)).collect();
        painter.add(egui::Shape::line(
            guide,
            Stroke::new(1.0_f32, accent().gamma_multiply(0.5)),
        ));
        for i in 1..p.len() - 2 {
            if p[i].distance(p[i + 1]) < 1.0 {
                continue;
            }
            let at = self.screen(p[i].lerp(p[i + 1], 0.5), rect);
            painter.rect(
                Rect::from_center_size(at, vec2(8.0, 8.0)),
                2.0,
                panel(),
                Stroke::new(1.5_f32, accent()),
                egui::StrokeKind::Outside,
            );
        }
    }
    pub(super) fn reset_wire_path(&mut self) {
        if let Some(w) = self
            .selected_wire
            .and_then(|i| self.circuit.wires.get(i))
            .copied()
        {
            if self.circuit.wire_paths.iter().any(|p| p.wire == w) {
                self.checkpoint();
                self.circuit.wire_paths.retain(|p| p.wire != w);
            }
        }
    }
}
