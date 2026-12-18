use crate::model::{Circuit, WirePath};
use std::collections::HashMap;

/// Channels between rows and columns; cross-block buses use the free corridor.
pub fn arrange(c: &mut Circuit) {
    let Some(layout) = &c.netlist else {
        return;
    };
    let sections = layout.sections.clone();
    let mut membership = HashMap::new();
    let origins = [
        (0., 0.),
        (3000., 0.),
        (7500., 0.),
        (0., 24000.),
        (34000., 24000.),
        (68000., 24000.),
        (13000., 0.),
        (20000., 0.),
    ];
    if sections.len() != 8 {
        return;
    }
    let columns = [4, 16, 16, 128, 128, 96, 24, 8];
    let mut counts = [0usize; 8];
    for n in &mut c.nodes {
        let i = sections.iter().rposition(|s| s.anchor <= n.id).unwrap_or(0);
        let (x, y) = origins[i];
        n.x = x + (counts[i] % columns[i]) as f32 * 240.;
        n.y = y + (counts[i] / columns[i]) as f32 * 180.;
        counts[i] += 1;
        membership.insert(n.id, i);
    }
    let nodes: HashMap<_, _> = c.nodes.iter().map(|n| (n.id, n)).collect();
    c.wire_paths = c
        .wires
        .iter()
        .map(|&w| {
            let a = nodes[&w.from];
            let b = nodes[&w.to];
            let first = [a.x + 120., a.y + 40.];
            let last = [
                b.x,
                b.y + if b.kind.inputs() == 1 {
                    40.
                } else {
                    20. + 40. * w.port as f32
                },
            ];
            let out = a.x + 152. + (w.from % 8) as f32 * 4.;
            let input = b.x - 24. - w.port as f32 * 8.;
            let sa = membership[&w.from];
            let sb = membership[&w.to];
            let points = if sa == sb {
                let y = b.y + 112. + (w.from % 8) as f32 * 4.;
                vec![
                    first,
                    [out, first[1]],
                    [out, y],
                    [input, y],
                    [input, last[1]],
                    last,
                ]
            } else {
                let ya =
                    if origins[sa].1 > 0. { 22000. } else { -100. } - (w.from % 32) as f32 * 8.;
                let yb =
                    if origins[sb].1 > 0. { 22000. } else { -100. } - (w.from % 32) as f32 * 8.;
                if (ya - yb).abs() < 0.1 {
                    vec![
                        first,
                        [out, first[1]],
                        [out, ya],
                        [input, ya],
                        [input, last[1]],
                        last,
                    ]
                } else {
                    let bus = -500. - (w.from % 64) as f32 * 8.;
                    vec![
                        first,
                        [out, first[1]],
                        [out, ya],
                        [bus, ya],
                        [bus, yb],
                        [input, yb],
                        [input, last[1]],
                        last,
                    ]
                }
            };
            WirePath { wire: w, points }
        })
        .collect();
}
