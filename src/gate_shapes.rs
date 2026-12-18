use super::*;

fn point(curve: [Pos2; 4], t: f32) -> Pos2 {
    let u = 1.0 - t;
    (curve[0].to_vec2() * u * u * u
        + curve[1].to_vec2() * 3.0 * u * u * t
        + curve[2].to_vec2() * 3.0 * u * t * t
        + curve[3].to_vec2() * t * t * t)
        .to_pos2()
}
fn curve(p: &mut Vec<Pos2>, b: Pos2, c: Pos2, d: Pos2) {
    let a = *p.last().unwrap();
    p.extend((1..=16).map(|i| point([a, b, c, d], i as f32 / 16.0)));
}
fn rounded_triangle() -> Vec<Pos2> {
    let v = [pos2(34., 19.), pos2(82., 42.), pos2(34., 65.)];
    let mut p = Vec::new();
    for i in 0..3 {
        let a = v[i] + (v[(i + 2) % 3] - v[i]).normalized() * 2.8;
        let b = v[i] + (v[(i + 1) % 3] - v[i]).normalized() * 2.8;
        p.push(a);
        curve(
            &mut p,
            a + (v[i] - a) * 2.0 / 3.0,
            b + (v[i] - b) * 2.0 / 3.0,
            b,
        );
    }
    p
}
fn outline(kind: Kind) -> Vec<Pos2> {
    if matches!(kind, Kind::Buffer | Kind::Not) {
        return rounded_triangle();
    }
    if matches!(kind, Kind::And | Kind::Nand) {
        let mut p = vec![pos2(37., 19.), pos2(59., 19.)];
        curve(&mut p, pos2(72.255, 19.), pos2(83., 29.297), pos2(83., 42.));
        curve(&mut p, pos2(83., 54.703), pos2(72.255, 65.), pos2(59., 65.));
        p.push(pos2(37., 65.));
        curve(&mut p, pos2(35.343, 65.), pos2(34., 63.657), pos2(34., 62.));
        p.push(pos2(34., 22.));
        curve(&mut p, pos2(34., 20.343), pos2(35.343, 19.), pos2(37., 19.));
        return p;
    }
    let mut p = vec![pos2(32., 19.)];
    curve(&mut p, pos2(59., 18.), pos2(78., 25.), pos2(85., 38.));
    curve(&mut p, pos2(86.7, 41.2), pos2(86.7, 42.8), pos2(85., 46.));
    curve(&mut p, pos2(78., 59.), pos2(59., 66.), pos2(32., 65.));
    curve(&mut p, pos2(29.8, 64.9), pos2(29.8, 65.2), pos2(31., 63.8));
    curve(&mut p, pos2(43., 49.), pos2(43., 35.), pos2(31., 20.2));
    curve(&mut p, pos2(29.8, 18.8), pos2(29.8, 19.1), pos2(32., 19.));
    p
}
fn left_boundary(points: &[Pos2], y: f32, closed: bool) -> f32 {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
        .take(points.len() - usize::from(!closed))
        .filter_map(|(a, b)| {
            if (a.y - b.y).abs() < 0.0001 || y < a.y.min(b.y) || y > a.y.max(b.y) {
                None
            } else {
                Some(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y))
            }
        })
        .fold(f32::INFINITY, f32::min)
}
pub(super) fn draw(painter: &egui::Painter, origin: Pos2, z: f32, kind: Kind, stroke: Stroke) {
    let at = |p: Pos2| origin + vec2(p.x, p.y - 2.0) * z;
    let body = outline(kind);
    let end = body.iter().map(|p| p.x).fold(0.0_f32, f32::max);
    let xor = matches!(kind, Kind::Xor | Kind::Xnor);
    let mut extra = vec![pos2(24., 63.8)];
    if xor {
        curve(&mut extra, pos2(36., 49.), pos2(36., 35.), pos2(24., 20.2));
    }
    for port in 0..kind.inputs() {
        let y = if kind.inputs() == 1 {
            42.0
        } else {
            22.0 + 40.0 * port as f32
        };
        let x = if xor {
            left_boundary(&extra, y, false)
        } else {
            left_boundary(&body, y, true)
        };
        painter.line_segment([at(pos2(7., y)), at(pos2(x, y))], stroke);
    }
    let inverted = matches!(kind, Kind::Not | Kind::Nand | Kind::Nor | Kind::Xnor);
    painter.line_segment(
        [
            at(pos2(end + if inverted { 10.5 } else { 0.0 }, 42.)),
            at(pos2(113., 42.)),
        ],
        stroke,
    );
    painter.add(egui::Shape::closed_line(
        body.into_iter().map(at).collect(),
        stroke,
    ));
    if inverted {
        painter.line_segment([at(pos2(end, 42.)), at(pos2(end + 2.5, 42.))], stroke);
        painter.circle_stroke(at(pos2(end + 6.5, 42.)), 4.0 * z, stroke);
    }
    if xor {
        painter.add(egui::Shape::line(
            extra.into_iter().map(at).collect(),
            stroke,
        ));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leads_meet_the_actual_outline_at_both_pins() {
        for kind in Kind::ALL.into_iter().skip(2) {
            let p = outline(kind);
            for i in 0..kind.inputs() {
                let y = if kind.inputs() == 1 {
                    42.0
                } else {
                    22.0 + 40.0 * i as f32
                };
                let x = left_boundary(&p, y, true);
                assert!(x.is_finite() && (29.0..=35.0).contains(&x), "{kind:?}: {x}");
                assert!(p
                    .iter()
                    .copied()
                    .zip(p.iter().copied().cycle().skip(1))
                    .take(p.len())
                    .any(|(a, b)| segment_distance(pos2(x, y), a, b) < 0.01));
            }
            assert!(p
                .iter()
                .all(|p| p.x >= 28.0 && p.x <= 88.0 && p.y >= 18.0 && p.y <= 66.0));
        }
    }
}
