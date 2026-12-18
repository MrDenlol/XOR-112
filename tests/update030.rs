use xor_112::model::{Bit, Circuit, Kind, Wire};

#[test]
fn browse_24_inputs_without_materializing_millions_of_rows() {
    let mut c = Circuit::default();
    let mut result = c.add(Kind::Input, 0., 0.).unwrap();
    for _ in 1..24 {
        let input = c.add(Kind::Input, 0., 0.).unwrap();
        let gate = c.add(Kind::Xor, 0., 0.).unwrap();
        c.connect(result, gate, 0).unwrap();
        c.connect(input, gate, 1).unwrap();
        result = gate;
    }
    let out = c.add(Kind::Output, 0., 0.).unwrap();
    c.connect(result, out, 0).unwrap();
    let before = c.clone();
    for page in [0, 1, 12345, 65535, usize::MAX] {
        let t = c.truth_table_page(page).unwrap();
        assert_eq!(t.total_rows, 1 << 24);
        assert_eq!(t.rows.len(), 256);
        assert_eq!(t.start_row, page.min(65535) * 256);
        for (i, (input, output)) in t.rows.iter().enumerate() {
            let mask = input
                .iter()
                .fold(0usize, |n, b| (n << 1) | usize::from(b.is_one()));
            assert_eq!(mask, t.start_row + i);
            assert_eq!(output, &[Bit::from_bool(mask.count_ones() % 2 == 1)]);
        }
    }
    assert_eq!(c, before);
    c.add(Kind::Input, 0., 0.).unwrap();
    assert!(
        c.truth_table().is_ok(),
        "the previous 24-input limit has been raised"
    );
    for _ in 0..24 {
        c.add(Kind::Input, 0., 0.).unwrap();
    }
    assert!(c.truth_table().is_err());
}

#[test]
fn reconnect_is_atomic_and_preserves_other_branches() {
    let mut c = Circuit::half_adder();
    let original = c.wires[0];
    let other_wires = c.wires[1..].to_vec();
    c.reconnect(
        original,
        Wire {
            from: 2,
            ..original
        },
    )
    .unwrap();
    assert_eq!(c.wires[1..], other_wires);
    let changed = c.wires[0];
    let before = c.clone();
    for replacement in [
        Wire { from: 3, ..changed },
        Wire {
            from: 99,
            ..changed
        },
        Wire { to: 4, ..changed },
    ] {
        assert!(c.reconnect(changed, replacement).is_err());
        assert_eq!(c, before);
    }
    let gate = c.add(Kind::Buffer, 0., 0.).unwrap();
    c.reconnect(
        changed,
        Wire {
            to: gate,
            ..changed
        },
    )
    .unwrap();
    assert_eq!(c.wires[0].to, gate);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("rewired.binary");
    xor_112::storage::save(&file, &c).unwrap();
    assert_eq!(xor_112::storage::load(&file).unwrap(), c);
}

#[test]
fn paged_multiplexer_matches_evaluator() {
    let mut c = Circuit::mux8();
    for page in 0..8 {
        let t = c.truth_table_page(page).unwrap();
        assert_eq!(t.total_rows, 2048);
        for (input, output) in t.rows {
            for ((id, _), value) in t.inputs.iter().zip(input) {
                c.nodes.iter_mut().find(|n| n.id == *id).unwrap().value = value;
            }
            let e = c.evaluate().unwrap();
            assert_eq!(e.values[&t.outputs[0].0], Some(output[0]));
        }
    }
}
