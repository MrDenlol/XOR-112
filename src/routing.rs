use super::*;
use std::{
    cell::RefCell,
    cmp::Reverse,
    collections::{BinaryHeap, HashSet},
};

#[derive(Clone, Debug)]
pub(super) enum Route {
    Curve([Pos2; 4]),
    Path(Vec<Pos2>),
    Blocked,
}
#[derive(Default)]
pub(super) struct Router {
    pub(super) fingerprint: u64,
    manual_clear: RefCell<HashMap<(NodeId, NodeId, usize, u64), bool>>,
    obstacles: Vec<(NodeId, Rect)>,
    horizontal: HashMap<i32, Vec<(f32, usize)>>,
    vertical: HashMap<i32, Vec<(f32, usize)>>,
    cells: HashMap<(i32, i32), Vec<usize>>,
    cache: RefCell<HashMap<(NodeId, NodeId, usize, bool), Route>>,
}
fn lane(v: f32) -> i32 {
    (v / 32.).floor() as i32
}
fn cell(v: f32) -> i32 {
    (v / 256.0).floor() as i32
}
fn intersects(a: Pos2, b: Pos2, r: Rect) -> bool {
    let d = b - a;
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    for (p, v, min, max) in [
        (a.x, d.x, r.left(), r.right()),
        (a.y, d.y, r.top(), r.bottom()),
    ] {
        if v.abs() < 0.00001 {
            if p < min || p > max {
                return false;
            }
        } else {
            let u = (min - p) / v;
            let w = (max - p) / v;
            lo = lo.max(u.min(w));
            hi = hi.min(u.max(w));
        }
    }
    lo <= hi
}
impl Router {
    pub(super) fn refresh(&mut self, nodes: &[Node]) {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for n in nodes {
            n.id.hash(&mut h);
            n.kind.hash(&mut h);
            n.x.to_bits().hash(&mut h);
            n.y.to_bits().hash(&mut h);
        }
        let key = h.finish();
        if self.fingerprint == key {
            return;
        }
        self.fingerprint = key;
        self.obstacles.clear();
        for v in self.cells.values_mut() {
            v.clear();
        }
        for v in self
            .horizontal
            .values_mut()
            .chain(self.vertical.values_mut())
        {
            v.clear();
        }
        self.cache.get_mut().clear();
        self.manual_clear.get_mut().clear();
        for n in nodes {
            let r = Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE);
            let i = self.obstacles.len();
            self.obstacles.push((n.id, r));
            for y in lane(r.top() - 28.)..=lane(r.bottom() + 8.) {
                self.horizontal.entry(y).or_default().push((n.x, i));
            }
            for x in lane(r.left() - 8.)..=lane(r.right() + 8.) {
                self.vertical.entry(x).or_default().push((n.y, i));
            }
            let padded = r.expand(40.0);
            for x in cell(padded.left())..=cell(padded.right()) {
                for y in cell(padded.top())..=cell(padded.bottom()) {
                    self.cells.entry((x, y)).or_default().push(i);
                }
            }
        }
        self.cells.retain(|_, v| !v.is_empty());
        for v in self
            .horizontal
            .values_mut()
            .chain(self.vertical.values_mut())
        {
            if !v.is_sorted_by(|a, b| a.0 <= b.0) {
                v.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            }
        }
    }
    // A* is only used for sparse regions. Stop gathering as soon as we know
    // the local graph would exceed its limit, even on a cross-ALU connection.
    fn local_obstacles(&self, r: Rect) -> Option<Vec<usize>> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut visit = |i: usize| {
            if self.obstacles[i].1.expand(40.).intersects(r) && seen.insert(i) {
                out.push(i);
                if out.len() > 256 {
                    return None;
                }
            }
            Some(())
        };
        let (x0, x1, y0, y1) = (
            cell(r.left()),
            cell(r.right()),
            cell(r.top()),
            cell(r.bottom()),
        );
        if (x1 - x0 + 1) as i64 * (y1 - y0 + 1) as i64 > 4096 {
            for i in 0..self.obstacles.len() {
                visit(i)?;
            }
        } else {
            for x in x0..=x1 {
                for y in y0..=y1 {
                    if let Some(v) = self.cells.get(&(x, y)) {
                        for &i in v {
                            visit(i)?;
                        }
                    }
                }
            }
        }
        Some(out)
    }
    fn clear(&self, a: Pos2, b: Pos2, from: NodeId, to: NodeId) -> bool {
        let bbox = Rect::from_two_pos(a, b).expand(0.1);
        let free = |i: usize| {
            let (id, r) = self.obstacles[i];
            let padded = if id == from || id == to {
                r.shrink(0.1)
            } else {
                Rect::from_min_max(r.min - vec2(8., 28.), r.max + vec2(8., 8.))
            };
            !intersects(a, b, padded)
        };
        // Most ALU paths run along long, shared, horizontal/vertical lanes.
        // Query a sorted strip instead of materialising a set of every gate
        // in every tile along the segment. Stop at the first obstruction.
        if a.x == b.x || a.y == b.y {
            let vertical = a.x == b.x;
            let (strips, axis, lo, hi) = if vertical {
                (
                    &self.vertical,
                    a.x,
                    bbox.top() - NODE_SIZE.y - 8.,
                    bbox.bottom() + 28.,
                )
            } else {
                (
                    &self.horizontal,
                    a.y,
                    bbox.left() - NODE_SIZE.x - 8.,
                    bbox.right() + 8.,
                )
            };
            let Some(strip) = strips.get(&lane(axis)) else {
                return true;
            };
            let start = strip.partition_point(|&(v, _)| v < lo);
            for &(v, i) in &strip[start..] {
                if v > hi {
                    break;
                }
                if !free(i) {
                    return false;
                }
            }
            return true;
        }
        // Short curve samples need no de-duplication or allocation.
        let (x0, x1, y0, y1) = (
            cell(bbox.left()),
            cell(bbox.right()),
            cell(bbox.top()),
            cell(bbox.bottom()),
        );
        if (x1 - x0 + 1) as i64 * (y1 - y0 + 1) as i64 > 4096 {
            return (0..self.obstacles.len()).all(free);
        }
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(bucket) = self.cells.get(&(x, y)) {
                    if !bucket.iter().copied().all(free) {
                        return false;
                    }
                }
            }
        }
        true
    }
    pub(super) fn stub_end(&self, pin: Pos2, desired: Pos2, owner: NodeId) -> Pos2 {
        if self.clear(pin, desired, owner, owner) {
            return desired;
        }
        let mut lo = 0.0;
        let mut hi = 1.0;
        for _ in 0..12 {
            let t = (lo + hi) * 0.5;
            if self.clear(pin, pin + (desired - pin) * t, owner, owner) {
                lo = t;
            } else {
                hi = t;
            }
        }
        pin + (desired - pin) * lo
    }
    pub(super) fn clear_path(&self, p: &[Pos2], w: Wire) -> bool {
        p.windows(2).all(|s| self.clear(s[0], s[1], w.from, w.to))
    }
    pub(super) fn checked_manual(&self, p: &[Pos2], w: Wire) -> bool {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in p {
            p.x.to_bits().hash(&mut h);
            p.y.to_bits().hash(&mut h);
        }
        let key = (w.from, w.to, w.port, h.finish());
        if let Some(ok) = self.manual_clear.borrow().get(&key) {
            return *ok;
        }
        let ok = self.clear_path(p, w);
        let mut cache = self.manual_clear.borrow_mut();
        if cache.len() > 200000 {
            cache.clear();
        }
        cache.insert(key, ok);
        ok
    }
    pub(super) fn route(&self, w: Wire, a: Pos2, b: Pos2, orthogonal: bool) -> Route {
        let key = (w.from, w.to, w.port, orthogonal);
        if let Some(r) = self.cache.borrow().get(&key) {
            return r.clone();
        }
        let result = if !orthogonal && self.clear_path(&wire_points(a, b), w) {
            Route::Curve(wire_controls(a, b))
        } else {
            self.orthogonal(w, a, b, orthogonal)
                .map(|p| Route::Path(if orthogonal { p } else { rounded(&p) }))
                .unwrap_or(Route::Blocked)
        };
        // Panning a large ALU must not grow the cache without a bound.
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 12000 {
            cache.clear();
        }
        cache.insert(key, result.clone());
        result
    }
    fn orthogonal(&self, w: Wire, a: Pos2, b: Pos2, book: bool) -> Option<Vec<Pos2>> {
        let start = [
            24.0 + if book { (w.from % 5) as f32 * 6.0 } else { 0.0 },
            24.0,
            12.0,
            4.0,
            1.0,
        ]
        .into_iter()
        .map(|d| a + vec2(d, 0.0))
        .find(|&p| self.clear(a, p, w.from, w.to))?;
        let end = [24.0, 12.0, 4.0, 1.0]
            .into_iter()
            .map(|d| b - vec2(d, 0.0))
            .find(|&p| self.clear(p, b, w.from, w.to))?;
        let lanes = if book {
            [start.x, (start.x + end.x) * 0.5, end.x]
        } else {
            [(start.x + end.x) * 0.5, start.x, end.x]
        };
        for x in lanes {
            let p = clean(vec![a, start, pos2(x, start.y), pos2(x, end.y), end, b]);
            if self.clear_path(&p, w) {
                return Some(p);
            }
        }
        let bounds = Rect::from_two_pos(start, end).expand(160.0);
        if let Some(obstacles) = self.local_obstacles(bounds) {
            let mut xs = vec![start.x, end.x, bounds.left(), bounds.right()];
            let mut ys = vec![start.y, end.y, bounds.top(), bounds.bottom()];
            for i in obstacles {
                let body = self.obstacles[i].1;
                let r =
                    Rect::from_min_max(body.min - vec2(12.0, 40.0), body.max + vec2(12.0, 12.0));
                xs.extend([r.left(), r.right()]);
                ys.extend([r.top(), r.bottom()]);
            }
            xs.sort_by(f32::total_cmp);
            ys.sort_by(f32::total_cmp);
            xs.dedup();
            ys.dedup();
            let nx = xs.len();
            let count = nx * ys.len();
            let index = |p: Pos2| {
                ys.binary_search_by(|y| y.total_cmp(&p.y)).unwrap() * nx
                    + xs.binary_search_by(|x| x.total_cmp(&p.x)).unwrap()
            };
            let point = |i: usize| pos2(xs[i % nx], ys[i / nx]);
            let first = index(start);
            let last = index(end);
            let mut cost = vec![f32::INFINITY; count];
            let mut prev = vec![usize::MAX; count];
            let mut queue = BinaryHeap::new();
            cost[first] = 0.0;
            queue.push(Reverse((0_i64, first)));
            let mut visits = 0;
            while let Some(Reverse((_, i))) = queue.pop() {
                visits += 1;
                if visits > 40000 {
                    break;
                }
                if i == last {
                    let mut path = vec![b, end];
                    let mut k = i;
                    while k != first {
                        k = prev[k];
                        path.push(point(k));
                    }
                    path.push(a);
                    path.reverse();
                    return Some(clean(path));
                }
                let p = point(i);
                let ix = i % nx;
                let iy = i / nx;
                for j in [
                    if ix > 0 { Some(i - 1) } else { None },
                    if ix + 1 < nx { Some(i + 1) } else { None },
                    if iy > 0 { Some(i - nx) } else { None },
                    if iy + 1 < ys.len() {
                        Some(i + nx)
                    } else {
                        None
                    },
                ]
                .into_iter()
                .flatten()
                {
                    let q = point(j);
                    let c = cost[i] + (q.x - p.x).abs() + (q.y - p.y).abs();
                    if c + 0.001 < cost[j] && self.clear(p, q, w.from, w.to) {
                        cost[j] = c;
                        prev[j] = i;
                        let f = c + (q.x - end.x).abs() + (q.y - end.y).abs();
                        queue.push(Reverse(((f * 100.0) as i64, j)));
                    }
                }
            }
        }
        // Sparse escape lanes keep tracing very long ALU connections bounded.
        for margin in [160.0, 480.0, 1600.0, 4800.0] {
            for y in [a.y.min(b.y) - margin, a.y.max(b.y) + margin] {
                let p = clean(vec![a, start, pos2(start.x, y), pos2(end.x, y), end, b]);
                if self.clear_path(&p, w) {
                    return Some(p);
                }
            }
        }
        None
    }
}
fn clean(points: Vec<Pos2>) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = Vec::new();
    for p in points {
        if out.last() == Some(&p) {
            continue;
        }
        while out.len() >= 2 {
            let a = out[out.len() - 2];
            let b = out[out.len() - 1];
            let u = b - a;
            let v = p - b;
            if (u.x * v.y - u.y * v.x).abs() < 0.001 && u.dot(v) >= 0.0 {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}
fn rounded(p: &[Pos2]) -> Vec<Pos2> {
    let mut out = vec![p[0]];
    for i in 1..p.len() - 1 {
        let b = p[i];
        let u = (p[i - 1] - b).normalized();
        let v = (p[i + 1] - b).normalized();
        let radius = 8.0_f32
            .min(b.distance(p[i - 1]) * 0.4)
            .min(b.distance(p[i + 1]) * 0.4);
        let a = b + u * radius;
        let c = b + v * radius;
        out.push(a);
        for step in 1..=6 {
            let t = step as f32 / 6.0;
            out.push(
                (a.to_vec2() * (1.0 - t).powi(2)
                    + b.to_vec2() * 2.0 * t * (1.0 - t)
                    + c.to_vec2() * t * t)
                    .to_pos2(),
            );
        }
    }
    out.push(*p.last().unwrap());
    out
}

pub(super) fn sample_curve(p: [Pos2; 4]) -> Vec<Pos2> {
    (0..=40)
        .map(|i| {
            let t = i as f32 / 40.0;
            let u = 1.0 - t;
            (p[0].to_vec2() * u * u * u
                + p[1].to_vec2() * 3.0 * u * u * t
                + p[2].to_vec2() * 3.0 * u * t * t
                + p[3].to_vec2() * t * t * t)
                .to_pos2()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn points(route: Route) -> Vec<Pos2> {
        match route {
            Route::Path(p) => p,
            Route::Curve(p) => sample_curve(p),
            Route::Blocked => panic!("reachable route blocked"),
        }
    }
    #[test]
    fn routes_avoid_obstacles_and_refresh_after_moving() {
        let mut c = Circuit::default();
        let a = c.add(Kind::Input, 0.0, 100.0).unwrap();
        let b = c.add(Kind::Output, 600.0, 100.0).unwrap();
        let block = c.add(Kind::And, 280.0, 100.0).unwrap();
        let wire = Wire {
            from: a,
            to: b,
            port: 0,
        };
        let mut router = Router::default();
        router.refresh(&c.nodes);
        for orth in [false, true] {
            let p = points(router.route(wire, pos2(120.0, 140.0), pos2(600.0, 140.0), orth));
            let obstacle = Rect::from_min_size(pos2(280.0, 100.0), NODE_SIZE);
            assert!(p.windows(2).all(|s| !intersects(s[0], s[1], obstacle)));
            if orth {
                assert!(p
                    .windows(2)
                    .all(|s| (s[0].x - s[1].x).abs() < 0.001 || (s[0].y - s[1].y).abs() < 0.001));
            }
            assert_eq!(p[0], pos2(120.0, 140.0));
            assert_eq!(*p.last().unwrap(), pos2(600.0, 140.0));
        }
        c.nodes.iter_mut().find(|n| n.id == block).unwrap().y = 500.0;
        router.refresh(&c.nodes);
        assert!(matches!(
            router.route(wire, pos2(120.0, 140.0), pos2(600.0, 140.0), false),
            Route::Curve(_)
        ));
    }
    #[test]
    fn compact_stubs_stop_before_an_adjacent_element() {
        let mut c = Circuit::default();
        let a = c.add(Kind::Input, 0.0, 0.0).unwrap();
        c.add(Kind::And, 145.0, 0.0).unwrap();
        let mut router = Router::default();
        router.refresh(&c.nodes);
        let end = router.stub_end(pos2(120.0, 40.0), pos2(152.0, 40.0), a);
        assert!(end.x > 120.0 && end.x < 145.0);
    }
    #[test]
    fn backward_and_dense_routes_do_not_cross_any_gate() {
        let mut c = Circuit::default();
        let a = c.add(Kind::Input, 600.0, 180.0).unwrap();
        let b = c.add(Kind::Output, 0.0, 180.0).unwrap();
        for x in [180.0, 360.0] {
            for y in [0.0, 140.0, 280.0, 420.0] {
                c.add(Kind::And, x, y).unwrap();
            }
        }
        let mut router = Router::default();
        router.refresh(&c.nodes);
        for orth in [false, true] {
            let p = points(router.route(
                Wire {
                    from: a,
                    to: b,
                    port: 0,
                },
                pos2(720.0, 220.0),
                pos2(0.0, 220.0),
                orth,
            ));
            for n in &c.nodes {
                let obstacle = Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE).shrink(0.1);
                assert!(
                    p.windows(2).all(|s| !intersects(s[0], s[1], obstacle)),
                    "crossed {}",
                    n.id
                );
            }
        }
    }
}

#[cfg(test)]
mod strip_tests {
    use super::*;
    #[test]
    fn strip_index_agrees_with_direct_collision_checks() {
        let mut c = Circuit::default();
        for row in -5..=5 {
            for col in -5..=5 {
                c.add(Kind::And, col as f32 * 181.25, row as f32 * 139.75)
                    .unwrap();
            }
        }
        let mut router = Router::default();
        router.refresh(&c.nodes);
        for i in -1200..=1200 {
            let u = i as f32;
            for (a, b) in [
                (pos2(u, -1800.), pos2(u, 1900.)),
                (pos2(1700., u), pos2(-1400., u)),
                (pos2(u, -200.), pos2(u + 55., -220.)),
                (pos2(10., u), pos2(88., u)),
            ] {
                let direct = router.obstacles.iter().all(|&(id, r)| {
                    let r = if id == 1 || id == 61 {
                        r.shrink(0.1)
                    } else {
                        Rect::from_min_max(r.min - vec2(8., 28.), r.max + vec2(8., 8.))
                    };
                    !intersects(a, b, r)
                });
                assert_eq!(router.clear(a, b, 1, 61), direct, "{a:?} {b:?}");
            }
        }
    }
}
