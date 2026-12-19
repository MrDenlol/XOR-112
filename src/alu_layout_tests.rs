#[test]
fn benchmark_alu_selection_layout() {
    if std::env::var_os("XOR_LAYOUT_BENCH").is_none() {
        return;
    }
    use std::time::Instant;
    for width in [32, 64] {
        let (mut app, ctx, mut time) = fixture();
        app.replace(xor_112::netlist::build(width), None);
        frame(&mut app, &ctx, &mut time, vec![]);
        let mut fanout: Vec<_> = app.outgoing.iter().map(|(id, v)| (v.len(), *id)).collect();
        fanout.sort_unstable_by(|a, b| b.cmp(a));
        let layout = app.circuit.netlist.clone().unwrap();
        let mid = app.circuit.nodes.len() / 2;
        for (case, group) in [
            ("inputs", layout.a[..8].to_vec()),
            (
                "dense",
                app.circuit.nodes[mid..mid + 8]
                    .iter()
                    .map(|n| n.id)
                    .collect(),
            ),
            ("fanout", fanout.iter().take(8).map(|p| p.1).collect()),
        ] {
            app.focus_gate(group[0]);
            app.group = group.iter().copied().collect();
            let wires: usize = group
                .iter()
                .map(|id| app.outgoing.get(id).map_or(0, Vec::len))
                .sum();
            let out = frame(&mut app, &ctx, &mut time, vec![]);
            let button = v250_label(&out, "Авторасстановка");
            frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(button)]);
            frame(&mut app, &ctx, &mut time, vec![pointer(button, true)]);
            let t = Instant::now();
            let out = frame(&mut app, &ctx, &mut time, vec![pointer(button, false)]);
            std::hint::black_box(ctx.tessellate(out.shapes, 1.));
            let elapsed = t.elapsed();
            assert_eq!(app.undo.len(), 1);
            let area = app
                .connection_candidates(app.canvas_rect.expand(160.), app.canvas_rect)
                .len();
            let t = Instant::now();
            for _ in 0..5 {
                let out = frame(&mut app, &ctx, &mut time, vec![]);
                std::hint::black_box(ctx.tessellate(out.shapes, 1.));
            }
            println!(
                "ALU{width} {case} {wires} outgoing {area} visible: click {elapsed:?}, next {:?}",
                t.elapsed() / 5
            );
            let mut lost = 0;
            let mut curved = 0;
            let mut bad = 0;
            let mut moved = 0;
            for w in &app.circuit.wires {
                if !group.contains(&w.from) && !group.contains(&w.to) {
                    continue;
                }
                moved += 1;
                let path = match app.routed(w, app.canvas_rect) {
                    routing::Route::Path(p) => p,
                    routing::Route::Curve(p) => {
                        curved += 1;
                        routing::sample_curve(p)
                    }
                    routing::Route::Blocked => {
                        lost += 1;
                        continue;
                    }
                };
                if !app.router.clear_path(
                    &path
                        .into_iter()
                        .map(|p| app.world(p, app.canvas_rect))
                        .collect::<Vec<_>>(),
                    *w,
                ) {
                    bad += 1;
                }
            }
            assert_eq!((lost, bad), (0, 0));
            println!("moved {moved} blocked {lost} curved {curved} colliding {bad} selected {:?} before {:?}",app.circuit.node(group[0]).map(|n|(n.x,n.y)),app.saved.node(group[0]).map(|n|(n.x,n.y)));
            app.undo();
            assert_eq!(app.circuit, app.saved);
            app.fit_next = true;
            frame(&mut app, &ctx, &mut time, vec![]);
        }
    }
}

#[test]
fn alu_selection_layout_preserves_links_and_index_after_repeated_edits() {
    let (mut app, ctx, mut time) = fixture();
    app.replace(Circuit::alu32_example(), None);
    frame(&mut app, &ctx, &mut time, vec![]);
    let inputs = app.circuit.netlist.as_ref().unwrap().a[..8].to_vec();
    app.focus_gate(inputs[0]);
    app.group = inputs.iter().copied().collect();
    app.auto_layout(&ctx, false);
    frame(&mut app, &ctx, &mut time, vec![]);
    assert_eq!(app.circuit.wires, app.saved.wires);
    assert_eq!(
        app.circuit.evaluate().unwrap().values,
        app.saved.evaluate().unwrap().values
    );
    for (n, old) in app.circuit.nodes.iter().zip(&app.saved.nodes) {
        if !inputs.contains(&n.id) {
            assert_eq!(n, old);
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("alu.binary");
    storage::save(&file, &app.circuit).unwrap();
    let loaded = storage::load(&file).unwrap();
    assert_eq!(loaded, app.circuit);
    app.auto_layout(&ctx, false);
    assert!(
        app.circuit == loaded,
        "applying layout twice should not cause drift"
    );
    let rect = app.canvas_rect;
    let samples = [rect, rect.expand(150.), rect.translate(vec2(0., -960.))];
    let partial = samples.map(|area| app.connection_candidates(area, rect));
    app.wire_spatial_key = None;
    app.prepare_wire_spatial();
    for (area, candidates) in samples.into_iter().zip(partial) {
        assert_eq!(app.connection_candidates(area, rect), candidates);
    }
    app.undo();
    assert!(app.circuit == app.saved);
    app.redo();
    assert!(app.circuit == loaded);
}
