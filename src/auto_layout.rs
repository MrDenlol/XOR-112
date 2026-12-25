use super::*;
use std::collections::{BTreeSet, VecDeque};

const X_STEP: f32 = 260.;
const Y_STEP: f32 = 160.;
const LIMIT: f32 = 100_000.;

// Longest-path ranks keep all gates downstream of their inputs. Repeated
// barycentre sweeps order neighbouring columns by the positions of their pins.
struct Graph {
    input: Vec<Vec<(usize, usize)>>,
    output: Vec<Vec<(usize, usize)>>,
    rank: Vec<usize>,
    order: Vec<f32>,
}
impl Graph {
    fn build(c: &Circuit, indices: &[usize]) -> Option<Self> {
        let id: HashMap<_, _> = indices
            .iter()
            .enumerate()
            .map(|(i, &n)| (c.nodes[n].id, i))
            .collect();
        let size = id.len();
        let mut g = Self {
            input: vec![vec![]; size],
            output: vec![vec![]; size],
            rank: vec![0; size],
            order: vec![0.; size],
        };
        for w in &c.wires {
            if let (Some(&a), Some(&b)) = (id.get(&w.from), id.get(&w.to)) {
                g.input[b].push((a, w.port));
                g.output[a].push((b, w.port));
            }
        }
        let mut incoming: Vec<_> = g.input.iter().map(Vec::len).collect();
        let mut q: VecDeque<_> = (0..size).filter(|&i| incoming[i] == 0).collect();
        while let Some(i) = q.pop_front() {
            for &(j, _) in &g.output[i] {
                g.rank[j] = g.rank[j].max(g.rank[i] + 1);
                incoming[j] -= 1;
                if incoming[j] == 0 {
                    q.push_back(j);
                }
            }
        }
        incoming.iter().all(|n| *n == 0).then_some(g)
    }

    fn component(&self, start: usize, seen: &mut [bool]) -> Vec<usize> {
        let mut part = vec![start];
        seen[start] = true;
        let mut k = 0;
        while k < part.len() {
            let i = part[k];
            for &(other, _) in self.input[i].iter().chain(&self.output[i]) {
                if !seen[other] {
                    seen[other] = true;
                    part.push(other);
                }
            }
            k += 1;
        }
        part
    }
    fn positions(&mut self, c: &Circuit, indices: &[usize]) -> Option<Vec<Pos2>> {
        let mut seen = vec![false; indices.len()];
        let mut result = vec![Pos2::ZERO; indices.len()];
        let mut y = 0.;
        let mut loose = vec![];
        for i in 0..indices.len() {
            if seen[i] {
                continue;
            }
            let part = self.component(i, &mut seen);
            if part.len() == 1 {
                loose.push(i);
                continue;
            }
            let last = part.iter().map(|&v| self.rank[v]).max()?;
            if last as f32 * X_STEP > 2. * LIMIT {
                return None;
            }
            let mut columns = vec![vec![]; last + 1];
            for v in part {
                let col = if c.nodes[indices[v]].kind == Kind::Output {
                    last
                } else {
                    self.rank[v]
                };
                columns[col].push(v);
            }
            let height = (columns.iter().map(Vec::len).max()? - 1) as f32 * Y_STEP;
            for col in &mut columns {
                col.sort_by_key(|&v| c.nodes[indices[v]].id);
                for (j, &v) in col.iter().enumerate() {
                    self.order[v] = j as f32 - (col.len() - 1) as f32 / 2.;
                }
            }
            for pass in 0..6 {
                let forward = pass % 2 == 0;
                for k in 0..=last {
                    let col = &mut columns[if forward { k } else { last - k }];
                    if col.len() < 2 {
                        continue;
                    }
                    col.sort_by_cached_key(|&v| {
                        let neighbours = if forward {
                            &self.input[v]
                        } else {
                            &self.output[v]
                        };
                        let score = if neighbours.is_empty() {
                            self.order[v]
                        } else {
                            neighbours
                                .iter()
                                .map(|&(u, port)| {
                                    let target = if forward { v } else { u };
                                    let offset = if c.nodes[indices[target]].kind.inputs() == 2 {
                                        (port as f32 - 0.5) * 0.25
                                    } else {
                                        0.
                                    };
                                    self.order[u] + if forward { -offset } else { offset }
                                })
                                .sum::<f32>()
                                / neighbours.len() as f32
                        };
                        (score * 10000.).round() as i64
                    });
                    for (j, &v) in col.iter().enumerate() {
                        self.order[v] = j as f32 - (col.len() - 1) as f32 / 2.;
                    }
                }
            }
            for (x, col) in columns.iter().enumerate() {
                for &v in col {
                    result[v] = pos2(x as f32 * X_STEP, y + height / 2. + self.order[v] * Y_STEP);
                }
            }
            y += height + Y_STEP + 80.;
            if y > 2. * LIMIT + Y_STEP + 80. {
                return None;
            }
        }
        let width = (loose.len() as f32).sqrt().ceil().max(1.) as usize;
        for (i, v) in loose.into_iter().enumerate() {
            result[v] = pos2((i % width) as f32 * X_STEP, y + (i / width) as f32 * Y_STEP);
        }
        Some(result)
    }
}

impl Editor {
    pub(super) fn auto_layout(&mut self, ctx: &egui::Context, whole: bool) {
        let selected = if whole {
            BTreeSet::new()
        } else {
            self.selection_ids()
        };
        let indices: Vec<_> = self
            .circuit
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| whole || selected.contains(&n.id))
            .map(|(i, _)| i)
            .collect();
        if indices.len() < 2 {
            return;
        }
        let all = indices.len() == self.circuit.nodes.len();
        if all
            && self
                .circuit
                .netlist
                .as_ref()
                .is_some_and(|l| l.sections.len() == 8)
        {
            self.checkpoint();
            xor_112::alu_routing::arrange(&mut self.circuit);
            self.manual_index.clear();
            self.wire_spatial_key = None;
            self.fit_next = true;
            return;
        }
        let Some(mut points) = Graph::build(&self.circuit, &indices)
            .and_then(|mut graph| graph.positions(&self.circuit, &indices))
        else {
            self.message(tr("Не удалось разместить элементы в пределах холста"), true);
            return;
        };
        let local_alu = !all && self.circuit.netlist.is_some();
        if local_alu {
            // Align local groups with the existing ALU's 240 x 180 channels.
            for p in &mut points {
                p.x = (p.x / X_STEP).round() * 240.;
                p.y = (p.y / Y_STEP * 2.).round() * 90.;
            }
        }
        let mut old = Rect::NOTHING;
        let mut extent = Vec2::ZERO;
        for (&idx, p) in indices.iter().zip(&points) {
            let n = &self.circuit.nodes[idx];
            old.extend_with(pos2(n.x, n.y));
            extent = extent.max(p.to_vec2());
        }
        if extent.x > LIMIT * 2. || extent.y > LIMIT * 2. {
            self.message(tr("Не удалось разместить элементы в пределах холста"), true);
            return;
        }
        let origin = snap_position(old.center() - extent * 0.5, self.snap);
        let mut offset = vec2(
            origin.x.min(LIMIT - extent.x),
            origin.y.min(LIMIT - extent.y),
        );
        // Preserve unselected nodes and free-standing annotations. Only move
        // the chosen block away if one of its new positions would overlap.
        let mut fixed: Vec<_> = self
            .circuit
            .nodes
            .iter()
            .filter(|n| !all && !selected.contains(&n.id))
            .map(|n| Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE).expand2(vec2(32., 48.)))
            .collect();
        fixed.extend(
            self.circuit
                .comments
                .iter()
                .map(|n| workspace_tools::note_rect(ctx, n).expand(32.)),
        );
        if local_alu && points.len() <= 256 {
            if let Some(p) = self.alu_slot(&fixed, offset, extent, &selected) {
                offset = p;
            }
        }
        if !fixed.is_empty() {
            let obstacles = fixed.iter().fold(Rect::NOTHING, |b, &r| b.union(r));
            let size = extent + NODE_SIZE;
            let block = Rect::from_min_size(offset.to_pos2(), size);
            let crowded = fixed.iter().any(|r| {
                r.intersects(block)
                    && (fixed.len().saturating_mul(points.len()) > 1_000_000
                        || points
                            .iter()
                            .any(|&p| r.intersects(Rect::from_min_size(p + offset, NODE_SIZE))))
            });
            if crowded {
                let candidates = [
                    vec2(offset.x, obstacles.bottom() + 40.),
                    vec2(offset.x, obstacles.top() - size.y - 40.),
                    vec2(obstacles.right() + 40., offset.y),
                    vec2(obstacles.left() - size.x - 40., offset.y),
                ];
                let Some(best) = candidates
                    .into_iter()
                    .filter(|p| {
                        p.x >= -LIMIT
                            && p.y >= -LIMIT
                            && p.x + extent.x <= LIMIT
                            && p.y + extent.y <= LIMIT
                    })
                    .min_by(|a, b| {
                        (*a - offset)
                            .length_sq()
                            .total_cmp(&(*b - offset).length_sq())
                    })
                else {
                    self.message(tr("Не удалось разместить элементы в пределах холста"), true);
                    return;
                };
                offset = snap_position(best.to_pos2(), self.snap)
                    .to_vec2()
                    .min(Vec2::splat(LIMIT) - extent);
            }
        }
        if local_alu
            && indices.iter().zip(&points).all(|(&idx, &p)| {
                let n = &self.circuit.nodes[idx];
                p + offset == pos2(n.x, n.y)
            })
            && !self
                .circuit
                .wire_paths
                .iter()
                .any(|p| selected.contains(&p.wire.from) && selected.contains(&p.wire.to))
        {
            return;
        }
        self.checkpoint();
        for (&idx, &p) in indices.iter().zip(&points) {
            let n = &mut self.circuit.nodes[idx];
            n.x = p.x + offset.x;
            n.y = p.y + offset.y;
        }
        if local_alu {
            self.adjust_alu_leads(&indices, &selected);
        }
        let count = self.circuit.wire_paths.len();
        self.circuit.wire_paths.retain(|p| {
            !all && !(selected.contains(&p.wire.from) && selected.contains(&p.wire.to))
        });
        if self.circuit.wire_paths.len() != count {
            self.manual_index.clear();
        }
        if local_alu && indices.len() <= 256 {
            self.reindex_alu_selection(&indices);
        } else {
            self.wire_spatial_key = None;
        }
        if all {
            self.fit_next = true;
        } else {
            let size = extent + NODE_SIZE + vec2(100., 120.);
            self.zoom = self
                .zoom
                .min(self.canvas_rect.width() / size.x)
                .min(self.canvas_rect.height() / size.y)
                .max(0.005);
            self.pan =
                self.canvas_rect.size() * 0.5 - (offset + (extent + NODE_SIZE) * 0.5) * self.zoom;
        }
        self.message(tr("Расположение изменено"), false);
    }
}

impl Editor {
    // Look for a free corridor near the selected nodes, before considering
    // the outer perimeter of the entire ALU. Count occupied grid intervals
    // along the two axes, including existing wire trunks.
    fn alu_slot(
        &self,
        fixed: &[Rect],
        origin: Vec2,
        extent: Vec2,
        selected: &BTreeSet<NodeId>,
    ) -> Option<Vec2> {
        const STEP: f32 = 20.;
        const MAX: usize = 10000;
        let size = extent + NODE_SIZE;
        let mut x = vec![0i32; MAX + 2];
        let mut y = vec![0i32; MAX + 2];
        let mut mark = |r: Rect| {
            let cover = |axis: usize, counts: &mut [i32]| {
                let other = 1 - axis;
                if r.max[other] < origin[other] || r.min[other] > origin[other] + size[other] {
                    return;
                }
                let low = ((r.min[axis] - size[axis] + LIMIT) / STEP).ceil().max(0.) as usize;
                let high = ((r.max[axis] + LIMIT) / STEP).floor().min(MAX as f32) as usize;
                if low <= high {
                    counts[low] += 1;
                    counts[high + 1] -= 1;
                }
            };
            cover(0, &mut x);
            cover(1, &mut y);
        };
        for &r in fixed {
            mark(r);
        }
        for path in &self.circuit.wire_paths {
            // Terminal segments follow their pins and must not push the same
            // selection further away on every subsequent click.
            let source = selected.contains(&path.wire.from);
            let sink = selected.contains(&path.wire.to);
            if source && sink {
                continue;
            }
            let n = path.points.len();
            for (j, s) in path.points.windows(2).enumerate() {
                if (source && j < 2) || (sink && j + 3 >= n) {
                    continue;
                }
                let a = pos2(s[0][0], s[0][1]);
                let b = pos2(s[1][0], s[1][1]);
                let r = Rect::from_two_pos(a, b);
                if (r.max.x < origin.x - 50. || r.min.x > origin.x + size.x + 50.)
                    && (r.max.y < origin.y - 50. || r.min.y > origin.y + size.y + 50.)
                {
                    continue;
                }
                mark(r.expand(48.));
            }
        }
        let mut best = None;
        let mut distance = f32::INFINITY;
        for (axis, counts) in [x, y].into_iter().enumerate() {
            let mut count = 0;
            for (i, d) in counts.into_iter().enumerate().take(MAX + 1) {
                count += d;
                let v = i as f32 * STEP - LIMIT;
                if count != 0 || v + extent[axis] > LIMIT {
                    continue;
                }
                let delta = (v - origin[axis]).abs();
                if delta < distance {
                    distance = delta;
                    let mut p = origin;
                    p[axis] = v;
                    best = Some(p);
                }
            }
        }
        best
    }
    // Move the terminal bends of regular orthogonal leads with their pins.
    // The middle channels and all unrelated route points stay untouched.
    fn adjust_alu_leads(&mut self, indices: &[usize], selected: &BTreeSet<NodeId>) {
        let terminals: HashMap<_, _> = indices
            .iter()
            .map(|&i| {
                let n = &self.circuit.nodes[i];
                (n.id, (pos2(n.x, n.y), n.kind.inputs()))
            })
            .collect();
        for path in &mut self.circuit.wire_paths {
            let w = path.wire;
            let source = selected.contains(&w.from);
            if source == selected.contains(&w.to) || path.points.len() < 4 {
                continue;
            }
            let id = if source { w.from } else { w.to };
            let (origin, inputs) = terminals[&id];
            let points = &mut path.points;
            let last = points.len() - 1;
            let (i, j, k) = if source {
                (0, 1, 2)
            } else {
                (last, last - 1, last - 2)
            };
            let target = origin
                + if source {
                    vec2(NODE_SIZE.x, 40.)
                } else {
                    vec2(
                        0.,
                        if inputs == 1 {
                            40.
                        } else {
                            20. + 40. * w.port as f32
                        },
                    )
                };
            let delta = target - pos2(points[i][0], points[i][1]);
            if points[i][1] != points[j][1] || points[j][0] != points[k][0] {
                continue;
            }
            // Four-point paths share the middle leg with the opposite terminal.
            // Keep that leg fixed so the far end still reaches its own pin.
            let x = points[j][0] + if points.len() == 4 { 0. } else { delta.x };
            let y = points[i][1] + delta.y;
            if x.abs() > LIMIT || y.abs() > LIMIT || (points[i][0] + delta.x).abs() > LIMIT {
                continue;
            }
            points[i] = [points[i][0] + delta.x, y];
            points[j] = [x, y];
            points[k][0] = x;
        }
    }
}

pub(super) fn generated(c: &mut Circuit) -> Result<(), String> {
    let indices: Vec<_> = (0..c.nodes.len()).collect();
    let coords = Graph::build(c, &indices)
        .and_then(|mut graph| graph.positions(c, &indices))
        .ok_or_else(|| {
            xor_112::logic::t(
                "Схема слишком велика для расстановки.",
                "Circuit too large for layout.",
            )
            .to_owned()
        })?;
    let max = coords.iter().fold(Pos2::ZERO, |m, v| m.max(*v));
    let offset = vec2(120.0_f32.min(LIMIT - max.x), 120.0_f32.min(LIMIT - max.y));
    for (n, v) in c.nodes.iter_mut().zip(coords) {
        n.x = v.x + offset.x;
        n.y = v.y + offset.y;
    }
    c.validate()
}
