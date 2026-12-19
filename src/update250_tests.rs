fn v250_menu(app: &mut Editor, ctx: &egui::Context, t: &mut f64, p: Pos2) -> egui::FullOutput {
    frame(app, ctx, t, vec![Event::PointerMoved(p)]);
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            t,
            vec![Event::PointerButton {
                pos: p,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
        );
    }
    frame(app, ctx, t, vec![])
}
fn v250_label(out: &egui::FullOutput, label: &str) -> Pos2 {
    out.shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() / 2.),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {label}"))
}
#[test]
fn v250_wire_menu_no_accidental_deletion() {
    let (mut app, ctx, mut time) = wire_fixture();
    let at = app.screen(pos2(300., 120.), app.canvas_rect);
    let out = v250_menu(&mut app, &ctx, &mut time, at);
    assert_eq!(app.selected_wire, Some(0));
    assert_eq!(app.circuit.wires.len(), 1);
    let pos = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t)
                if t.galley.text() == "Удалить провод" && t.pos.x < app.canvas_rect.right() =>
            {
                Some(t.pos + t.galley.size() / 2.)
            }
            _ => None,
        })
        .next()
        .expect("menu button");
    click(&mut app, &ctx, &mut time, pos);
    assert!(app.circuit.wires.is_empty());
    app.undo();
    assert_eq!(app.circuit.wires.len(), 1);
}
#[test]
fn v250_comments_via_menu_drag_save_and_undo() {
    let (mut app, ctx, mut time) = wire_fixture();
    let p = app.canvas_rect.left_top() + vec2(80., 290.);
    let out = v250_menu(&mut app, &ctx, &mut time, p);
    let pos = v250_label(&out, "Добавить комментарий");
    click(&mut app, &ctx, &mut time, pos);
    assert!(app.tools.edit.is_some());
    frame(&mut app, &ctx, &mut time, vec![]);
    let out = frame(
        &mut app,
        &ctx,
        &mut time,
        vec![Event::Text("Каскад\nTest".into())],
    );
    click(&mut app, &ctx, &mut time, v250_label(&out, "Применить"));
    assert_eq!(app.circuit.comments.len(), 1);
    frame(&mut app, &ctx, &mut time, vec![]);
    let before = app.circuit.clone();
    let c = &before.comments[0];
    assert_eq!(c.text, "Каскад\nTest");
    let start = app.screen(pos2(c.x + 12., c.y + 12.), app.canvas_rect);
    let end = start + vec2(80., 32.);
    frame(
        &mut app,
        &ctx,
        &mut time,
        vec![Event::PointerMoved(start), pointer(start, true)],
    );
    frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(end)]);
    frame(&mut app, &ctx, &mut time, vec![pointer(end, false)]);
    assert_eq!(app.circuit.comments[0].x, c.x + 100.);
    assert_eq!(app.circuit.nodes, before.nodes);
    assert_eq!(app.circuit.wires, before.wires);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.binary");
    storage::save(&path, &app.circuit).unwrap();
    assert_eq!(storage::load(&path).unwrap(), app.circuit);
    let mut pasted = Circuit::default();
    pasted.insert_circuit(&before, 100., 100.).unwrap();
    assert_eq!(pasted.comments[0].x, c.x + 100.);
    app.delete();
    assert!(app.circuit.comments.is_empty());
    app.undo();
    app.undo();
    assert_eq!(app.circuit, before);
    app.undo();
    assert!(!serde_json::to_string(&app.circuit)
        .unwrap()
        .contains("comments"));
}
#[test]
fn v250_alignment_undo_and_spacing() {
    let (mut app, _, _) = fixture();
    let old = app.circuit.clone();
    app.select_all();
    app.arrange(true, false);
    assert!(app
        .circuit
        .nodes
        .iter()
        .all(|n| n.y == app.circuit.nodes[0].y));
    let mut x: Vec<_> = app.circuit.nodes.iter().map(|n| n.x).collect();
    x.sort_by(f32::total_cmp);
    assert!(x.windows(2).all(|p| p[1] - p[0] >= NODE_SIZE.x));
    assert_eq!(app.circuit.wires, old.wires);
    app.undo();
    assert_eq!(app.circuit, old);
    app.select_all();
    app.arrange(false, false);
    assert!(app
        .circuit
        .nodes
        .iter()
        .all(|n| n.x == app.circuit.nodes[0].x));
    app.circuit.nodes.last_mut().unwrap().y += 1000.;
    app.arrange(false, true);
    let mut y: Vec<_> = app.circuit.nodes.iter().map(|n| n.y).collect();
    y.sort_by(f32::total_cmp);
    assert!(y.windows(3).all(|p| (p[2] + p[0] - 2. * p[1]).abs() < 0.01));
    app.circuit.validate().unwrap();
}
#[test]
fn v250_map_click_and_drag_without_editing() {
    let (mut app, ctx, mut time) = wire_fixture();
    app.zoom = 2.;
    frame(&mut app, &ctx, &mut time, vec![]);
    let before = app.circuit.clone();
    let p = app.canvas_rect.max - vec2(102., 68.);
    click(&mut app, &ctx, &mut time, p);
    let center = app.world(app.canvas_rect.center(), app.canvas_rect);
    assert!(center.distance(pos2(300., 120.)) < 1., "{center:?}");
    let end = p + vec2(54., 0.);
    frame(&mut app, &ctx, &mut time, vec![pointer(p, true)]);
    frame(&mut app, &ctx, &mut time, vec![Event::PointerMoved(end)]);
    frame(&mut app, &ctx, &mut time, vec![pointer(end, false)]);
    assert!(app.world(app.canvas_rect.center(), app.canvas_rect).x > 400.);
    assert_eq!(app.circuit, before);
    assert!(app.undo.is_empty());
}
#[test]
fn v250_preview() {
    let Some(dir) = std::env::var_os("XOR_PREVIEW_250") else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    for settings in [false, true] {
        let ctx = egui::Context::default();
        let mut app = Editor::from_context(&ctx);
        if settings {
            app.tab = ribbon::Tab::Settings;
            app.theme = Theme::Blue;
            app.dark = true;
            app.language = Language::English;
        }
        app.zoom = 1.;
        app.pan = vec2(40., 40.);
        app.fit_next = false;
        app.circuit.comments.push(xor_112::model::Comment {
            x: 100.,
            y: 390.,
            text: "Выход XOR даёт сумму,\nAND отвечает за перенос.".into(),
        });
        app.select_all();
        let mut textures = egui::TexturesDelta::default();
        let mut out = egui::FullOutput::default();
        let mut time = 0.;
        for _ in 0..5 {
            out = frame(&mut app, &ctx, &mut time, vec![]);
            textures.append(std::mem::take(&mut out.textures_delta));
        }
        let pixels =
            png_export::rasterize(1280, 800, ctx.tessellate(out.shapes, 1.), textures).unwrap();
        image::save_buffer(
            PathBuf::from(&dir).join(if settings {
                "settings.png"
            } else {
                "workspace.png"
            }),
            &pixels,
            1280,
            800,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

#[test]
fn v250b_toggle_minimap_without_comment_or_key_repeat() {
    let (mut app, ctx, mut time) = fixture();
    let mut key = |app: &mut Editor, shift, pressed| {
        time += 0.1;
        let modifiers = Modifiers {
            command: true,
            ctrl: true,
            shift,
            ..Modifiers::NONE
        };
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                time: Some(time),
                modifiers,
                events: vec![Event::Key {
                    key: Key::M,
                    physical_key: Some(Key::M),
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            },
            |ctx| app.ui(ctx),
        );
    };
    key(&mut app, true, true);
    assert!(!app.minimap && app.tools.edit.is_none());
    assert!(!app.preferences().minimap);
    key(&mut app, true, true);
    assert!(!app.minimap);
    key(&mut app, true, false);
    key(&mut app, true, true);
    assert!(app.minimap && app.tools.edit.is_none());
    key(&mut app, true, false);
    key(&mut app, false, true);
    assert!(app.minimap && app.tools.edit.is_some());
}
#[test]
fn v250b_place_comment_from_library_in_both_languages() {
    for language in [Language::Russian, Language::English] {
        let (mut app, ctx, mut time) = fixture();
        app.language = language;
        let out = frame(&mut app, &ctx, &mut time, vec![]);
        let button = v250_label(&out, tr("Комментарий"));
        click(&mut app, &ctx, &mut time, button);
        assert!(app.tools.placing);
        let at = app.canvas_rect.min + vec2(120., 64.);
        click(&mut app, &ctx, &mut time, at);
        assert!(!app.tools.placing && app.tools.edit.is_some());
        frame(&mut app, &ctx, &mut time, vec![]);
        let out = frame(&mut app, &ctx, &mut time, vec![Event::Text("note".into())]);
        click(&mut app, &ctx, &mut time, v250_label(&out, tr("Применить")));
        assert_eq!(app.circuit.comments[0].text, "note");
        let p = snap_position(app.world(at, app.canvas_rect), true);
        assert_eq!(app.circuit.comments[0].x, p.x);
        assert_eq!(app.circuit.comments[0].y, p.y);
        assert!(app.circuit.nodes == app.saved.nodes);
    }
}
#[test]
fn v250b_layout_preserves_logic_and_separates_components() {
    let (mut app, ctx, mut time) = fixture();
    let mut c = Circuit::full_adder();
    let second = c.insert_circuit(&Circuit::majority(), 0., 0.).unwrap();
    for n in &mut c.nodes {
        n.x = 100.;
        n.y = 0.;
    }
    app.replace(c.clone(), None);
    let out = frame(&mut app, &ctx, &mut time, vec![]);
    let at = v250_label(&out, "Упорядочить схему");
    assert!(
        at.x > app.canvas_rect.right() && at.y < app.canvas_rect.bottom(),
        "{at:?}"
    );
    click(&mut app, &ctx, &mut time, at);
    assert_eq!(app.undo.len(), 1, "{at:?} {}", app.status);
    let new = &app.circuit;
    assert_eq!(new.wires, c.wires);
    assert_eq!(new.evaluate().unwrap().values, c.evaluate().unwrap().values);
    for w in &new.wires {
        assert!(
            new.node(w.from).unwrap().x < new.node(w.to).unwrap().x,
            "{:?} {:?} {:?}",
            w,
            new.node(w.from),
            new.node(w.to)
        );
    }
    for a in &new.nodes {
        for b in &new.nodes {
            if a.id == b.id {
                continue;
            }
            assert!((a.x - b.x).abs() >= 160. || (a.y - b.y).abs() >= 120.);
            if second.contains(&b.id) && !second.contains(&a.id) {
                assert!(b.y - a.y >= 160.);
            }
        }
    }
    app.undo();
    assert_eq!(app.circuit, c);
    app.group = second.iter().copied().collect();
    app.selected = Some(second[0]);
    app.auto_layout(&ctx, false);
    for n in &c.nodes {
        if !second.contains(&n.id) {
            assert_eq!(app.circuit.node(n.id).unwrap(), n);
        }
    }
    app.undo();
    assert_eq!(app.circuit, c);
}
#[test]
fn v250b_auto_layout_restores_manual_route_with_undo() {
    let (mut app, ctx, _) = wire_fixture();
    let w = app.circuit.wires[0];
    app.circuit.wire_paths.push(xor_112::model::WirePath {
        wire: w,
        points: vec![
            [120., 120.],
            [200., 120.],
            [200., 200.],
            [400., 200.],
            [400., 120.],
            [480., 120.],
        ],
    });
    let before = app.circuit.clone();
    app.select_all();
    app.auto_layout(&ctx, false);
    assert!(app.circuit.wire_paths.is_empty());
    assert_eq!(app.circuit.wires, before.wires);
    app.undo();
    assert_eq!(app.circuit, before);
}
#[test]
fn v250b_interval_buttons_outlined_and_clickable() {
    for language in [Language::Russian, Language::English] {
        let (mut app, ctx, mut time) = fixture();
        app.language = language;
        app.tab = ribbon::Tab::Settings;
        for sec in [10, 60, 30] {
            let out = frame(&mut app, &ctx, &mut time, vec![]);
            let p = v250_label(&out, &format!("{} {}", sec, tr("сек.")));
            assert!(out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Rect(r) if r.rect.contains(p) && r.rect.width()<80. && r.stroke.width>=1. && r.corner_radius.nw>0)));
            click(&mut app, &ctx, &mut time, p);
            assert_eq!(app.interval, sec);
        }
    }
}
