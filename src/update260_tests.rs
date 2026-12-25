fn press260(app: &mut Editor, ctx: &egui::Context, time: &mut f64, label: &str) {
    for _ in 0..3 {
        frame(app, ctx, time, vec![]);
    }
    let out = frame(app, ctx, time, vec![]);
    let p = if label == "NOR" {
        out.shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.pos.x > 260. && t.galley.text() == label => {
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
            .unwrap()
    } else {
        v250_label(&out, label)
    };
    click(app, ctx, time, p);
}
#[test]
fn v260_basis_undo_redo_and_formulas() {
    let (mut app, ctx, mut time) = fixture();
    let before = app.circuit.clone();
    press260(&mut app, &ctx, &mut time, "Логика");
    for (command, label) in [
        ("СДНФ / СКНФ", "Копировать формулу"),
        ("Законы", "Законы булевой алгебры"),
        ("Упростить", "Упрощение схемы"),
    ] {
        press260(&mut app, &ctx, &mut time, command);
        assert!(app.lab.is_some());
        for _ in 0..3 {
            frame(&mut app, &ctx, &mut time, vec![]);
        }
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        v250_label(&out, label);
        press260(&mut app, &ctx, &mut time, "Закрыть");
        assert!(app.lab.is_none());
    }
    press260(&mut app, &ctx, &mut time, "NAND / NOR");
    press260(&mut app, &ctx, &mut time, "NOR");
    press260(&mut app, &ctx, &mut time, "Применить");
    assert!(app.lab.is_none());
    assert!(app
        .circuit
        .nodes
        .iter()
        .all(|n| matches!(n.kind, Kind::Input | Kind::Output | Kind::Nor)));
    let rebuilt = app.circuit.clone();
    assert!(xor_112::logic::compare(&before, &rebuilt)
        .unwrap()
        .differences
        .is_empty());
    assert!(rebuilt.nodes.iter().all(|n| n.x > 0. && n.y > 0.));
    app.undo();
    assert_eq!(app.circuit, before);
    app.redo();
    assert_eq!(app.circuit, rebuilt);
}
#[test]
fn v260_table_insert_and_replace() {
    let (mut app, ctx, mut time) = fixture();
    let before = app.circuit.clone();
    press260(&mut app, &ctx, &mut time, "Логика");
    press260(&mut app, &ctx, &mut time, "По таблице");
    for _ in 0..3 {
        frame(&mut app, &ctx, &mut time, vec![]);
    }
    let out = frame(&mut app, &ctx, &mut time, vec![]);
    let positions = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "0" && t.pos.x > 400. && t.pos.x < 640. => {
                Some(t.pos + t.galley.size() / 2.)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(positions.len() >= 4);
    let p = positions[1];
    click(&mut app, &ctx, &mut time, p);
    press260(&mut app, &ctx, &mut time, "Вставить на холст");
    let source = app.custom_template.clone().unwrap();
    let table = xor_112::logic::table(&source).unwrap();
    assert_eq!((0..4).filter(|&i| table.at(i, 0)).count(), 1);
    assert_eq!(app.circuit, before);
    let at = app.canvas_rect.center();
    click(&mut app, &ctx, &mut time, at);
    assert!(app.circuit.nodes.len() > before.nodes.len());
    app.undo();
    assert_eq!(app.circuit, before);
    press260(&mut app, &ctx, &mut time, "По таблице");
    press260(&mut app, &ctx, &mut time, "Заменить схему");
    assert_eq!(app.circuit.truth_table().unwrap().outputs.len(), 1);
    app.undo();
    assert_eq!(app.circuit, before);
}
#[test]
fn v260_compare_on_canvas_english() {
    let (mut app, ctx, mut time) = fixture();
    app.language = Language::English;
    app.circuit
        .insert_circuit(&Circuit::half_adder(), 1250., 0.)
        .unwrap();
    app.changed();
    press260(&mut app, &ctx, &mut time, "Logic");
    press260(&mut app, &ctx, &mut time, "Compare");
    for _ in 0..3 {
        frame(&mut app, &ctx, &mut time, vec![]);
    }
    let out = frame(&mut app, &ctx, &mut time, vec![]);
    v250_label(&out, "Equivalent circuits. Combinations checked  4");
    press260(&mut app, &ctx, &mut time, "Close");
    app.circuit.nodes[2].kind = Kind::Or;
    app.changed();
    press260(&mut app, &ctx, &mut time, "Compare");
    for _ in 0..3 {
        frame(&mut app, &ctx, &mut time, vec![]);
    }
    let out = frame(&mut app, &ctx, &mut time, vec![]);
    assert!(app.lab.is_some());
    v250_label(&out, "Circuits differ. Mismatches   1 / 4");
    v250_label(&out, "11");
}

#[test]
fn alu_table_open_navigate_apply_undo() {
    let (mut app, ctx, mut time) = fixture();
    app.replace(xor_112::netlist::build(4), None);
    let initial = app.circuit.clone();
    press260(&mut app, &ctx, &mut time, "Таблица");
    assert!(matches!(app.alu_truth, Some(Ok(_))));
    press260(&mut app, &ctx, &mut time, "Начало");
    for back in [false, true, false] {
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        assert!(!out.shapes.iter().any(
            |s| matches!(&s.shape,egui::Shape::Text(txt) if matches!(txt.galley.text(),"←"|"→"))
        ));
        let p = ctx
            .data(|d| d.get_temp::<Pos2>(Id::new(("page_arrow", back))))
            .unwrap();
        click(&mut app, &ctx, &mut time, p);
    }
    press260(&mut app, &ctx, &mut time, "Применить к АЛУ");
    assert!(app.alu_truth.is_none());
    let engine = xor_112::alu_table::Engine::new(&app.circuit).unwrap();
    assert_eq!(
        (engine.current.a, engine.current.b, engine.current.op),
        (0, 8, 0)
    );
    app.undo();
    assert_eq!(app.circuit, initial);
    app.language = Language::English;
    app.dark = true;
    press260(&mut app, &ctx, &mut time, "Table");
    press260(&mut app, &ctx, &mut time, "Last");
    press260(&mut app, &ctx, &mut time, "All bits");
    press260(&mut app, &ctx, &mut time, "Close");
    assert!(app.alu_truth.is_none());
    assert_eq!(app.circuit, initial);
}

#[test]
fn bin_save_retains_format_on_ctrl_s() {
    let (mut app, _, _) = fixture();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ALU.bin");
    app.path = Some(path.clone());
    app.circuit.title = "Двоичная схема".into();
    assert!(app.save(false));
    assert!(std::fs::read(&path).unwrap().starts_with(b"XOR112\0"));
    assert_eq!(storage::load(&path).unwrap(), app.circuit);
    assert!(!app.dirty());
}
