use super::*;
use std::collections::{BTreeMap, HashSet};

pub(super) struct PaintCache {
    pub key: u64,
    pub meshes: Vec<Arc<egui::epaint::Mesh>>,
    pan: Vec2,
    coverage: Rect,
    pulses: Vec<([Pos2; 2], NodeId)>,
    fallback: Vec<usize>,
}

impl Editor {
    // Presentation only: the saved netlist and every editable wire stay intact.
    pub(super) fn compact_connection(&self, w: &Wire) -> bool {
        let _ = w;
        false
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

    fn stub_endpoint(&self, pin: Pos2, output: bool, owner: NodeId, rect: Rect) -> Pos2 {
        let a = self.world(pin, rect);
        self.screen(
            self.router
                .stub_end(a, a + vec2(if output { 32.0 } else { -32.0 }, 0.0), owner),
            rect,
        )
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
                if (p - a).length_sq() > (180. * self.zoom + 40.).powi(2) {
                    return None;
                }
                let hit = self.stub_label_rect(a, true).contains(p)
                    || segment_distance(
                        p,
                        a + vec2(10.0, 0.0) * self.zoom,
                        self.stub_endpoint(a, true, n.id, rect),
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

    // A group layout changes geometry, not wire identities. Keep the existing
    // tile lists as a conservative superset, and always consider incident wires.
    // The usual intersection filter discards stale coverage. Rebuild when edits
    // have accumulated, topology changed or there was no valid index.
    pub(super) fn reindex_alu_selection(&mut self, indices: &[usize]) {
        let Some((old, eval)) = self.wire_spatial_key.take() else {
            return;
        };
        if old != self.router.fingerprint || self.evaluation.as_ref().map(|e| e.0) != Some(eval) {
            return;
        }
        let mut delta = vec![];
        for &idx in indices {
            let id = self.circuit.nodes[idx].id;
            delta.extend(self.incoming.get(&id).into_iter().flatten().copied());
            delta.extend(self.outgoing.get(&id).into_iter().flatten().copied());
        }
        if self.wire_global.len() + delta.len() > 8192 {
            return;
        }
        self.wire_global.extend(delta);
        self.wire_global.sort_unstable();
        self.wire_global.dedup();
        self.candidate_cache.get_mut().clear();
        self.router.refresh(&self.circuit.nodes);
        self.wire_spatial_key = Some((self.router.fingerprint, eval));
        self.refresh_path_index();
    }
    pub(super) fn prepare_wire_spatial(&mut self) {
        let key = (
            self.router.fingerprint,
            self.evaluation.as_ref().map_or(0, |e| e.0),
        );
        if self.wire_spatial_key == Some(key) {
            return;
        }
        for bucket in self.wire_cells.values_mut() {
            bucket.clear();
        }
        self.candidate_cache.borrow_mut().clear();
        self.wire_global.clear();
        for (i, w) in self.circuit.wires.iter().enumerate() {
            if let Some(path) = self
                .manual_index
                .get(&(w.from, w.to, w.port))
                .and_then(|&j| self.circuit.wire_paths.get(j))
            {
                for segment in path.points.windows(2) {
                    let r = Rect::from_two_pos(
                        pos2(segment[0][0], segment[0][1]),
                        pos2(segment[1][0], segment[1][1]),
                    )
                    .expand(40.0);
                    for x in (r.left() / 2048.).floor() as i32..=(r.right() / 2048.).floor() as i32
                    {
                        for y in
                            (r.top() / 2048.).floor() as i32..=(r.bottom() / 2048.).floor() as i32
                        {
                            // Wires are processed consecutively. Repeated cells on
                            // the same wire always have this index at the tail.
                            let bucket = self.wire_cells.entry((x, y)).or_default();
                            if bucket.last() != Some(&i) {
                                bucket.push(i);
                            }
                        }
                    }
                }
            } else {
                self.wire_global.push(i);
            }
        }
        self.wire_cells.retain(|_, v| !v.is_empty());
        self.wire_spatial_key = Some(key);
    }
    pub(super) fn connection_candidates(&self, area: Rect, canvas: Rect) -> Vec<usize> {
        let world = Rect::from_two_pos(self.world(area.min, canvas), self.world(area.max, canvas))
            .expand(20.0);
        let key = [
            world.min.x.to_bits(),
            world.min.y.to_bits(),
            world.max.x.to_bits(),
            world.max.y.to_bits(),
        ];
        if self.drag_origin.is_none() {
            if let Some(cached) = self.candidate_cache.borrow().get(&key) {
                let mut out = cached.clone();
                if let Some(i) = self.selected_wire {
                    if !out.contains(&i) {
                        out.push(i);
                    }
                }
                return out;
            }
        }
        let mut candidates = HashSet::new();
        if self.wire_spatial_key.is_none() {
            candidates.extend(0..self.circuit.wires.len());
        } else {
            candidates.extend(self.wire_global.iter().copied());
            for x in (world.left() / 2048.).floor() as i32..=(world.right() / 2048.).floor() as i32
            {
                for y in
                    (world.top() / 2048.).floor() as i32..=(world.bottom() / 2048.).floor() as i32
                {
                    if let Some(v) = self.wire_cells.get(&(x, y)) {
                        candidates.extend(v.iter().copied());
                    }
                }
            }
            // Live movement may move a pin away from its saved route.
            for n in self
                .circuit
                .nodes
                .iter()
                .filter(|n| world.expand(120.0).contains(pos2(n.x, n.y)))
            {
                candidates.extend(self.incoming.get(&n.id).into_iter().flatten().copied());
                candidates.extend(self.outgoing.get(&n.id).into_iter().flatten().copied());
            }
        }
        candidates.extend(self.selected_wire);
        let mut result: Vec<_> = candidates
            .into_iter()
            .filter(|&i| {
                let Some(w) = self.circuit.wires.get(i) else {
                    return false;
                };
                if self.selected_wire == Some(i) {
                    return true;
                }
                let a = self.indexed_node(w.from).unwrap();
                let b = self.indexed_node(w.to).unwrap();
                if world.contains(pos2(a.x + 120., a.y + 40.))
                    || world.contains(pos2(b.x, b.y + 40.))
                {
                    return true;
                }
                if let Some(path) = self
                    .manual_index
                    .get(&(w.from, w.to, w.port))
                    .and_then(|&j| self.circuit.wire_paths.get(j))
                {
                    path.points.windows(2).any(|s| {
                        Rect::from_two_pos(pos2(s[0][0], s[0][1]), pos2(s[1][0], s[1][1]))
                            .intersects(world)
                    })
                } else {
                    Rect::from_two_pos(pos2(a.x, a.y), pos2(b.x + 120., b.y + 80.))
                        .expand(100.0)
                        .intersects(world)
                }
            })
            .collect();
        result.sort_unstable();
        let mut cache = self.candidate_cache.borrow_mut();
        if cache.len() > 8 {
            cache.clear();
        }
        cache.insert(key, result.clone());
        result
    }

    pub(super) fn connection_hit(&self, i: usize, p: Pos2, rect: Rect) -> bool {
        let Some(w) = self.circuit.wires.get(i) else {
            return false;
        };
        let (Some(_a), Some(b)) = (
            self.pin_pos(Pin::Out(w.from), rect),
            self.pin_pos(Pin::In(w.to, w.port), rect),
        ) else {
            return false;
        };
        if self.compact_connection(w) && self.selected_wire != Some(i) {
            return (self.zoom >= 0.6 && self.stub_label_rect(b, false).contains(p))
                || segment_distance(p, self.stub_endpoint(b, false, w.to, rect), b) < 6.0;
        }
        match self.routed(w, rect) {
            routing::Route::Curve(points) => routing::sample_curve(points)
                .windows(2)
                .any(|s| segment_distance(p, s[0], s[1]) < 7.0),
            routing::Route::Path(points) => points
                .windows(2)
                .any(|s| segment_distance(p, s[0], s[1]) < 7.0),
            routing::Route::Blocked => {
                p.distance(b) < 10.0 || p.distance(b - vec2(12.0, 12.0) * self.zoom) < 10.0
            }
        }
    }

    pub(super) fn routed(&self, w: &Wire, rect: Rect) -> routing::Route {
        let a = self.pin_pos(Pin::Out(w.from), rect).unwrap();
        let b = self.pin_pos(Pin::In(w.to, w.port), rect).unwrap();
        if let Some(p) = self.manual_wire_path(*w, self.world(a, rect), self.world(b, rect)) {
            return routing::Route::Path(p.into_iter().map(|p| self.screen(p, rect)).collect());
        }
        match self.router.route(
            *w,
            self.world(a, rect),
            self.world(b, rect),
            self.orthogonal,
        ) {
            routing::Route::Curve(p) => routing::Route::Curve(p.map(|p| self.screen(p, rect))),
            routing::Route::Path(p) => {
                routing::Route::Path(p.into_iter().map(|p| self.screen(p, rect)).collect())
            }
            other => other,
        }
    }
    fn paint_routed(
        &self,
        painter: &egui::Painter,
        w: &Wire,
        rect: Rect,
        stroke: Stroke,
        animated: bool,
        time: f64,
    ) {
        match self.routed(w, rect) {
            routing::Route::Curve(p) => {
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    p,
                    false,
                    Color32::TRANSPARENT,
                    stroke,
                ));
                // Sample the transformed control points, preserving world-space routing at every zoom.
                if animated {
                    wire_animation::draw_pulses(
                        painter,
                        &routing::sample_curve(p),
                        stroke,
                        time,
                        w.from as f64,
                    );
                }
            }
            routing::Route::Path(points) => wire_animation::draw_signal_path(
                painter,
                &points,
                stroke,
                animated,
                time,
                w.from as f64,
            ),
            routing::Route::Blocked => {
                if let Some(b) = self.pin_pos(Pin::In(w.to, w.port), rect) {
                    painter.text(
                        b - vec2(12.0, 12.0) * self.zoom,
                        Align2::CENTER_CENTER,
                        "!",
                        FontId::proportional(14.0 * self.zoom),
                        error(),
                    );
                }
            }
        }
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
            if ui
                .add_sized([ui.available_width(), 32.0], egui::Button::new(label))
                .clicked()
            {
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
        if self.circuit.netlist.is_some() {
            self.paint_alu_full(painter, rect, eval, time);
        }
        for i in if self.circuit.netlist.is_some() {
            vec![]
        } else {
            self.connection_candidates(rect, rect)
        } {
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
            let mut color = signal_color(value);
            if self.selected_wire.is_some()
                || self.selected.is_some_and(|id| id != w.from && id != w.to)
            {
                color = color.gamma_multiply(0.28);
            }
            let stroke = Stroke::new(2.6 * z, color);
            if self.compact_connection(w) {
                if rect.expand(60.0 * z).contains(a) && sources.insert(w.from) {
                    let end = self.stub_endpoint(a, true, w.from, rect);
                    wire_animation::draw_signal_path(
                        painter,
                        &[a, end],
                        stroke,
                        self.animate_wires && value == Some(Bit::One),
                        time,
                        w.from as f64,
                    );
                    if a.distance(end) > 8.0 * z {
                        painter.line_segment([end - vec2(5.0, 4.0) * z, end], stroke);
                        painter.line_segment([end - vec2(5.0, -4.0) * z, end], stroke);
                    }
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
                    let start = self.stub_endpoint(b, false, w.to, rect);
                    wire_animation::draw_signal_path(
                        painter,
                        &[start, b],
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
            } else {
                self.paint_routed(
                    painter,
                    w,
                    rect,
                    stroke,
                    self.animate_wires && value == Some(Bit::One),
                    time,
                );
            }
        }

        if self.orthogonal && self.circuit.netlist.is_none() {
            self.paint_junctions(painter, rect, eval);
        }
        // Draw one selected connection last, on top of the rest.
        if let Some(w) = self.selected_wire.and_then(|i| self.circuit.wires.get(i)) {
            if let (Some(a), Some(b)) = (
                self.pin_pos(Pin::Out(w.from), rect),
                self.pin_pos(Pin::In(w.to, w.port), rect),
            ) {
                let _ = (a, b);
                self.paint_routed(painter, w, rect, Stroke::new(7.0 * z, panel()), false, time);
                self.paint_routed(
                    painter,
                    w,
                    rect,
                    Stroke::new(3.5 * z, accent()),
                    self.animate_wires && eval.values.get(&w.from) == Some(&Some(Bit::One)),
                    time,
                );
            }
        }
    }
    pub(super) fn paint_alu_full(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        eval: &Evaluation,
        time: f64,
    ) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.router.fingerprint.hash(&mut h);
        self.evaluation.as_ref().map(|e| e.0).hash(&mut h);
        self.circuit.wire_paths.len().hash(&mut h);
        self.selected.hash(&mut h);
        self.selected_wire.hash(&mut h);
        self.orthogonal.hash(&mut h);
        accent().hash(&mut h);
        high().hash(&mut h);
        for v in [
            rect.min.x,
            rect.min.y,
            rect.max.x,
            rect.max.y,
            self.zoom,
            painter.ctx().pixels_per_point(),
        ] {
            v.to_bits().hash(&mut h);
        }
        let key = h.finish();
        let mut cache = self.alu_paint_cache.borrow_mut();
        if cache.as_ref().is_none_or(|c| {
            c.key != key || !c.coverage.translate(self.pan - c.pan).contains_rect(rect)
        }) {
            *cache = Some(self.build_alu_paint(painter, rect, eval, key));
        }
        let cache = cache.as_ref().unwrap();
        let shift = self.pan - cache.pan;
        // Reuse already tessellated geometry. Only the light pulses change each frame.
        for mesh in &cache.meshes {
            if shift == Vec2::ZERO {
                painter.add(egui::Shape::Mesh(mesh.clone()));
            } else {
                // A small pan only translates the retained mesh, without rerouting
                // or merging thousands of wires again. Rebuild past the overscan.
                let mut moved = (**mesh).clone();
                for v in &mut moved.vertices {
                    v.pos += shift;
                }
                painter.add(egui::Shape::mesh(moved));
            }
        }
        for &i in &cache.fallback {
            let w = &self.circuit.wires[i];
            self.paint_routed(
                painter,
                w,
                rect,
                Stroke::new(
                    1.5_f32,
                    signal_color(eval.values.get(&w.from).copied().flatten()),
                ),
                false,
                time,
            );
        }
        if self.animate_wires {
            let mut mesh = egui::epaint::Mesh::default();
            for &(points, source) in &cache.pulses {
                let a = points[0] + shift;
                let b = points[1] + shift;
                if let Some((lo, hi)) = wire_animation::clip_segment(a, b, rect) {
                    wire_animation::append_alu_pulses(
                        &mut mesh,
                        [a + (b - a) * lo, a + (b - a) * hi],
                        self.zoom,
                        time,
                        source,
                    );
                }
            }
            if !mesh.is_empty() {
                painter.add(egui::Shape::mesh(mesh));
                painter
                    .ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
    }

    fn build_alu_paint(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        eval: &Evaluation,
        key: u64,
    ) -> PaintCache {
        let coverage = rect.expand(160.0);
        // BTreeMap is intentional: HashMap iteration changed the stacking order on
        // every repaint, making different signals on overlapping routes flicker.
        let mut segments: BTreeMap<(bool, NodeId, bool, i32, bool), Vec<(f32, f32)>> =
            BTreeMap::new();
        let mut shapes = Vec::new();
        let mut pulses = Vec::new();
        let mut fallback = Vec::new();
        for i in self.connection_candidates(coverage, rect) {
            if self.selected_wire == Some(i) {
                continue;
            }
            let w = self.circuit.wires[i];
            let routing::Route::Path(p) = self.routed(&w, rect) else {
                fallback.push(i);
                continue;
            };
            let dim = self.selected_wire.is_some()
                || self.selected.is_some_and(|id| id != w.from && id != w.to);
            for s in p.windows(2) {
                let a = s[0];
                let b = s[1];
                let Some((lo, hi)) = wire_animation::clip_segment(a, b, coverage) else {
                    continue;
                };
                let aa = a + (b - a) * lo;
                let bb = a + (b - a) * hi;
                if (aa.x - bb.x).abs() > 0.1 && (aa.y - bb.y).abs() > 0.1 {
                    shapes.push(egui::Shape::line_segment(
                        [aa, bb],
                        Stroke::new(
                            2.0 * self.zoom,
                            signal_color(eval.values.get(&w.from).copied().flatten())
                                .gamma_multiply(if dim { 0.25 } else { 1.0 }),
                        ),
                    ));
                    continue;
                }
                let vertical = (aa.x - bb.x).abs() < 0.1;
                let coord = if vertical { aa.x } else { aa.y };
                let (u, v) = if vertical { (aa.y, bb.y) } else { (aa.x, bb.x) };
                if (u - v).abs() > 0.05 {
                    segments
                        .entry((
                            !dim,
                            w.from,
                            vertical,
                            (coord * 100.0).round() as i32,
                            u <= v,
                        ))
                        .or_default()
                        .push((u.min(v), u.max(v)));
                }
            }
        }
        for ((bright, source, vertical, coord, forward), mut ranges) in segments {
            ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
            let value = eval.values.get(&source).copied().flatten();
            let color = signal_color(value).gamma_multiply(if bright { 1.0 } else { 0.25 });
            let mut merged: Vec<(f32, f32)> = vec![];
            for (a, b) in ranges {
                if let Some(last) = merged.last_mut().filter(|last| a <= last.1 + 0.1) {
                    last.1 = last.1.max(b);
                } else {
                    merged.push((a, b));
                }
            }
            for (a, b) in merged {
                let coord = coord as f32 / 100.0;
                let mut points = if vertical {
                    [pos2(coord, a), pos2(coord, b)]
                } else {
                    [pos2(a, coord), pos2(b, coord)]
                };
                if !forward {
                    points.reverse();
                }
                shapes.push(egui::Shape::line_segment(
                    points,
                    Stroke::new(2.0 * self.zoom, color),
                ));
                if bright && value == Some(Bit::One) {
                    pulses.push((points, source));
                }
            }
        }
        let meshes = painter
            .ctx()
            .tessellate(
                shapes
                    .into_iter()
                    .map(|shape| egui::epaint::ClippedShape {
                        clip_rect: coverage,
                        shape,
                    })
                    .collect(),
                painter.ctx().pixels_per_point(),
            )
            .into_iter()
            .filter_map(|p| match p.primitive {
                egui::epaint::Primitive::Mesh(m) => Some(Arc::new(m)),
                _ => None,
            })
            .collect();
        PaintCache {
            key,
            meshes,
            pan: self.pan,
            coverage,
            pulses,
            fallback,
        }
    }
    fn paint_junctions(&self, painter: &egui::Painter, rect: Rect, eval: &Evaluation) {
        let mut nets: HashMap<NodeId, Vec<Vec<Pos2>>> = HashMap::new();
        for i in self.connection_candidates(rect, rect) {
            let w = &self.circuit.wires[i];
            if self.compact_connection(w) && self.selected_wire != Some(i) {
                continue;
            }
            if let routing::Route::Path(p) = self.routed(w, rect) {
                nets.entry(w.from).or_default().push(p);
            }
        }
        for (source, paths) in nets {
            if paths.len() < 2 || paths.len() > 200 {
                continue;
            }
            let mut seen = HashSet::new();
            for p in paths.iter().flatten().copied() {
                if !rect.contains(p)
                    || !seen.insert(((p.x * 10.0).round() as i32, (p.y * 10.0).round() as i32))
                {
                    continue;
                }
                let mut dirs = 0_u8;
                for segment in paths.iter().flat_map(|p| p.windows(2)) {
                    if segment_distance(p, segment[0], segment[1]) > 0.1 {
                        continue;
                    }
                    for end in segment {
                        if end.x < p.x - 0.1 {
                            dirs |= 1;
                        }
                        if end.x > p.x + 0.1 {
                            dirs |= 2;
                        }
                        if end.y < p.y - 0.1 {
                            dirs |= 4;
                        }
                        if end.y > p.y + 0.1 {
                            dirs |= 8;
                        }
                    }
                }
                if dirs.count_ones() >= 3 {
                    painter.circle_filled(
                        p,
                        3.8 * self.zoom,
                        signal_color(eval.values.get(&source).copied().flatten()),
                    );
                }
            }
        }
    }
}
