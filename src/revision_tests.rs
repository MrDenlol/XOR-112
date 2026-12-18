#[test]
fn frameless_group_is_highlighted_and_drags_from_labels_and_gaps() {
    for mode in [0,1,2] {
        let (mut app,ctx,mut time)=fixture();
        app.show_frames=false;app.tool=None;app.fit_next=false;app.zoom=0.8;app.pan=vec2(20.0,60.0);
        app.group=[1,2].into_iter().collect();app.selected=Some(1);
        let before=app.circuit.clone();
        let out=frame(&mut app,&ctx,&mut time,vec![]);
        for id in [1,2] {
            let r=app.node_rect(app.circuit.node(id).unwrap(),app.canvas_rect).expand(4.0);
            assert!(out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Rect(shape) if shape.rect==r && shape.fill==accent().gamma_multiply(0.20))));
        }
        let r=app.node_rect(app.circuit.node(1).unwrap(),app.canvas_rect);
        let start=match mode {
            0=>r.center(),
            1=>r.center_top()-vec2(0.0,16.0*app.zoom),
            _=>app.selection_bounds(app.canvas_rect).unwrap().center(),
        };
        let end=start+vec2(60.0,40.0)*app.zoom;
        frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(start),pointer(start,true)]);
        // Include idle frames and incremental motion, as in a real slow desktop drag.
        frame(&mut app,&ctx,&mut time,vec![]);
        frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(start+vec2(2.0,0.0))]);
        frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(end),pointer(end,false)]);
        assert_eq!(app.selection_count(),2,"mode {mode}");
        for id in [1,2] {
            let old=before.node(id).unwrap();let n=app.circuit.node(id).unwrap();
            assert_eq!((n.x,n.y),(old.x+60.0,old.y+40.0),"mode {mode}");
            assert_eq!(n.value,old.value);
        }
        assert!(app.rename.is_none());
        app.undo();assert_eq!(app.circuit,before);
    }
}

#[test]
fn selecting_a_group_leaves_component_placement_mode() {
    let (mut app,ctx,mut time)=fixture();
    app.tool=Some(Kind::And);
    app.select_all();
    assert!(app.tool.is_none());
    let before=app.circuit.clone();
    let start=app.node_rect(app.circuit.node(1).unwrap(),app.canvas_rect).center();
    let end=start+vec2(40.0,20.0)*app.zoom;
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(start),pointer(start,true)]);
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(end)]);
    frame(&mut app,&ctx,&mut time,vec![pointer(end,false)]);
    assert_eq!(app.circuit.nodes.len(),before.nodes.len());
    assert!(app.circuit.nodes.iter().zip(&before.nodes).all(|(a,b)|a.x==b.x+40.0 && a.y==b.y+20.0));
    app.tool=Some(Kind::Not);app.toggle_group(1);assert!(app.tool.is_none());
}

#[test]
fn library_management_persists_names_order_and_removes_only_managed_copy() {
    let (mut app,ctx,_)=fixture();
    let temp=tempfile::tempdir().unwrap();
    app.restore_preferences(&ctx,Some(temp.path().join("config/settings.json")));
    let source=temp.path().join("Original.binary");
    storage::save(&source,&Circuit::half_adder()).unwrap();
    for _ in 0..3 {app.import_library_file(&source).unwrap();}
    let path=app.user_library[2].1.clone();
    app.rename_library_entry(&path,"Новая схема / Custom circuit").unwrap();
    assert!(app.rename_library_entry(&path,"   ").is_err());
    app.reorder_library_entry(2,1).unwrap();app.reorder_library_entry(1,0).unwrap();
    let expected=app.user_library.clone();
    app.reload_library();assert_eq!(app.user_library,expected);
    app.delete_library_entry(&path).unwrap();
    assert!(source.exists());assert!(!path.exists());
    app.reload_library();assert_eq!(app.user_library,expected[1..]);
    assert_eq!(std::fs::read_dir(app.library_dir().unwrap().join("deleted")).unwrap().count(),1);
}

fn wire_fixture() -> (Editor,egui::Context,f64) {
    let (mut app,ctx,mut time)=fixture();
    let mut c=Circuit::default();
    let a=c.add(Kind::Input,0.0,80.0).unwrap();
    let b=c.add(Kind::Output,480.0,80.0).unwrap();
    c.connect(a,b,0).unwrap();
    app.replace(c,None);app.fit_next=false;app.zoom=0.8;app.pan=vec2(20.0,50.0);
    frame(&mut app,&ctx,&mut time,vec![]);
    (app,ctx,time)
}

#[test]
fn wire_segment_drag_roundtrips_undoes_and_copies_with_a_group() {
    let (mut app,ctx,mut time)=wire_fixture();
    let before=app.circuit.clone();
    let start=app.screen(pos2(300.0,120.0),app.canvas_rect);
    let end=app.screen(pos2(300.0,200.0),app.canvas_rect);
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(start),pointer(start,true)]);
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(end)]);
    frame(&mut app,&ctx,&mut time,vec![pointer(end,false)]);
    assert_eq!(app.circuit.wire_paths.len(),1);
    let path=&app.circuit.wire_paths[0];
    assert!(path.points.windows(2).any(|s|s[0][1]==200.0 && s[1][1]==200.0));
    assert_eq!(app.circuit.wires,before.wires);
    app.circuit.validate().unwrap();
    assert_eq!(app.undo.len(),1);
    let moved=app.circuit.clone();
    let temp=tempfile::tempdir().unwrap();let file=temp.path().join("wire.binary");
    storage::save(&file,&moved).unwrap();assert_eq!(storage::load(&file).unwrap(),moved);
    app.undo();assert_eq!(app.circuit,before);app.redo();assert_eq!(app.circuit,moved);
    app.select_all();app.copy_group();app.paste_group();
    assert_eq!(app.circuit.wire_paths.len(),2);
    let new=&app.circuit.wire_paths[1];
    assert_ne!(new.wire,moved.wires[0]);
    assert_eq!(new.points[0][0],moved.wire_paths[0].points[0][0]+40.0);
    app.delete();assert_eq!(app.circuit,moved);
    app.selected_wire=Some(0);app.reset_wire_path();assert!(app.circuit.wire_paths.is_empty());
    app.undo();assert_eq!(app.circuit,moved);
}

#[test]
fn manual_wire_cannot_be_dragged_through_an_element() {
    let (mut app,ctx,mut time)=wire_fixture();
    app.circuit.add(Kind::Buffer,240.0,200.0).unwrap();
    frame(&mut app,&ctx,&mut time,vec![]);
    let start=app.screen(pos2(300.0,120.0),app.canvas_rect);
    let end=app.screen(pos2(300.0,240.0),app.canvas_rect);
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(start),pointer(start,true)]);
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(end)]);
    frame(&mut app,&ctx,&mut time,vec![pointer(end,false)]);
    assert!(app.circuit.wire_paths.is_empty());
    assert!(app.undo.is_empty());
}

#[test]
fn splitting_a_wire_allows_moving_only_one_part() {
    let (mut app,ctx,mut time)=wire_fixture();
    let split=app.screen(pos2(300.0,120.0),app.canvas_rect);
    app.split_wire_segment(0,split,app.canvas_rect);
    let start=app.screen(pos2(220.0,120.0),app.canvas_rect);
    let end=app.screen(pos2(220.0,180.0),app.canvas_rect);
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(start),pointer(start,true)]);
    frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(end)]);
    frame(&mut app,&ctx,&mut time,vec![pointer(end,false)]);
    let p=&app.circuit.wire_paths[0].points;
    assert!(p.windows(2).any(|s|s[0][1]==180.0 && s[1][1]==180.0));
    assert!(p.windows(2).any(|s|s[0][1]==120.0 && s[1][1]==120.0 && s[1][0]>400.0));
    assert!(p.windows(2).all(|s|s[0][0]==s[1][0] || s[0][1]==s[1][1]));
}

#[test]
fn profile_full_routes_when_requested() {
 if std::env::var_os("XOR_PROFILE").is_none(){return;}
 let (mut app,ctx,mut time)=fixture();app.circuit=Circuit::alu64_example();app.saved=app.circuit.clone();
 frame(&mut app,&ctx,&mut time,vec![]);app.focus_gate(app.circuit.netlist.as_ref().unwrap().a[0]);
 for _ in 0..3 {frame(&mut app,&ctx,&mut time,vec![]);}
 let now=std::time::Instant::now();for _ in 0..10 {std::hint::black_box(app.dirty());}println!("dirty {:?}",now.elapsed()/10);
 let now=std::time::Instant::now();for _ in 0..10 {app.cached_evaluation();}println!("eval {:?}",now.elapsed()/10);
 let now=std::time::Instant::now();for _ in 0..10 {app.router.refresh(&app.circuit.nodes);}println!("obstacles {:?}",now.elapsed()/10);
 let now=std::time::Instant::now();let mut ids=vec![];for _ in 0..10 {ids=app.connection_candidates(app.canvas_rect,app.canvas_rect);}println!("candidates {} {:?}",ids.len(),now.elapsed()/10);
 let now=std::time::Instant::now();for _ in 0..10 {for &i in &ids {std::hint::black_box(app.routed(&app.circuit.wires[i],app.canvas_rect));}}println!("routes {:?}",now.elapsed()/10);
}

#[test]
fn library_width_survives_language_resize_and_restart() {
 let (mut app,ctx,mut time)=fixture();let temp=tempfile::tempdir().unwrap();app.settings_path=Some(temp.path().join("settings.json"));
 let initial=app.canvas_rect;let width=app.library_width;
 for lang in [Language::English,Language::Russian,Language::English] {
  app.language=lang;for _ in 0..3 {frame(&mut app,&ctx,&mut time,vec![]);}
  assert!((app.canvas_rect.left()-initial.left()).abs()<1.0);assert!((app.library_width-width).abs()<1.0);
 }
 let panel=egui::containers::panel::PanelState::load(&ctx,Id::new("library")).unwrap().rect;
 let from=panel.right_center();let to=from+vec2(80.0,0.0);
 frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(from),pointer(from,true)]);
 frame(&mut app,&ctx,&mut time,vec![Event::PointerMoved(to)]);
 frame(&mut app,&ctx,&mut time,vec![pointer(to,false)]);
 assert!(app.library_width>width+60.0,"{} -> {}",width,app.library_width);
 app.flush_preferences();let expected=app.library_width;
 let newctx=egui::Context::default();let mut restored=Editor::from_context(&newctx);
 restored.restore_preferences(&newctx,app.settings_path.clone());frame(&mut restored,&newctx,&mut time,vec![]);
 assert!((restored.library_width-expected).abs()<1.0);
}
#[test]
fn user_circuits_reorder_by_drag_and_drop() {
 let (mut app,ctx,mut time)=fixture();let temp=tempfile::tempdir().unwrap();app.settings_path=Some(temp.path().join("settings.json"));
 for name in ["First","Second","Third"] {let p=temp.path().join(format!("{name}.binary"));storage::save(&p,&Circuit::half_adder()).unwrap();app.import_library_file(&p).unwrap();}
 let draw=|app:&mut Editor,time:&mut f64,events| {*time+=0.1;ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(300.,500.))),time:Some(*time),events,..Default::default()},|ctx| {egui::CentralPanel::default().show(ctx,|ui|app.user_library_controls(ui));})};
 let text_position=|out:&egui::FullOutput,label:&str| out.shapes.iter().find_map(|s|match &s.shape {egui::Shape::Text(t) if t.galley.text()==label=>Some(t.pos+vec2(4.,4.)),_=>None}).unwrap();
 let out=draw(&mut app,&mut time,vec![]);let a=text_position(&out,"First");let b=text_position(&out,"Third");
 draw(&mut app,&mut time,vec![Event::PointerMoved(a),pointer(a,true)]);
 draw(&mut app,&mut time,vec![Event::PointerMoved(a+vec2(0.,10.))]);
 draw(&mut app,&mut time,vec![Event::PointerMoved(b)]);
 draw(&mut app,&mut time,vec![pointer(b,false)]);
 assert_eq!(app.user_library.iter().map(|x|x.0.as_str()).collect::<Vec<_>>(),["Second","Third","First"]);
 app.reload_library();assert_eq!(app.user_library[2].0,"First");
}
#[test]
fn generated_alu_paths_clear_every_element() {
 for width in [32,64] {let c=xor_112::netlist::build(width);let mut router=routing::Router::default();router.refresh(&c.nodes);
 for path in &c.wire_paths {let points:Vec<_>=path.points.iter().map(|p|pos2(p[0],p[1])).collect();assert!(router.clear_path(&points,path.wire),"{:?}",path.wire);}
 let mut again=c.clone();xor_112::alu_routing::arrange(&mut again);assert_eq!(again,c);}
}

#[test]
fn alu_mesh_is_reused_and_rebuilt_deterministically_after_edits() {
    let (mut app, ctx, mut time) = fixture();
    app.replace(xor_112::netlist::build(32), None);
    frame(&mut app, &ctx, &mut time, vec![]);
    let id = app.circuit.netlist.as_ref().unwrap().a[0];
    app.focus_gate(id);
    app.selected = None;
    for _ in 0..3 { frame(&mut app, &ctx, &mut time, vec![]); }
    let original = app.alu_paint_cache.borrow().as_ref().unwrap().meshes.clone();
    assert!(!original.is_empty());
    frame(&mut app, &ctx, &mut time, vec![]);
    assert!(Arc::ptr_eq(&original[0], &app.alu_paint_cache.borrow().as_ref().unwrap().meshes[0]));
    app.alu_paint_cache.get_mut().take();
    frame(&mut app, &ctx, &mut time, vec![]);
    assert_eq!(original, app.alu_paint_cache.borrow().as_ref().unwrap().meshes,
        "rebuilding unchanged overlapping routes must preserve their stacking order");
    app.drive_netlist(u32::MAX as u64, 3, Some(0));
    frame(&mut app, &ctx, &mut time, vec![]);
    let changed = app.alu_paint_cache.borrow().as_ref().unwrap().meshes.clone();
    assert_ne!(original, changed, "input changes must recolor the cached routes");
    app.pan.x += 50.0;
    let out = frame(&mut app, &ctx, &mut time, vec![]);
    assert!(Arc::ptr_eq(&changed[0], &app.alu_paint_cache.borrow().as_ref().unwrap().meshes[0]));
    let translated = changed[0].vertices[0].pos + vec2(50.0, 0.0);
    assert!(out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Mesh(m) if m.vertices.first().is_some_and(|v| v.pos == translated))));
    app.pan.x += 500.0;
    frame(&mut app, &ctx, &mut time, vec![]);
    assert_ne!(changed, app.alu_paint_cache.borrow().as_ref().unwrap().meshes);
    app.selected_wire = Some(0);
    app.reset_wire_path();
    assert!(app.alu_paint_cache.borrow().is_none());
    frame(&mut app, &ctx, &mut time, vec![]);
    app.undo();
    assert!(app.alu_paint_cache.borrow().is_none());
    frame(&mut app, &ctx, &mut time, vec![]);
    assert!(app.alu_paint_cache.borrow().is_some());
}

#[test]
fn dirty_state_tracks_edits_undo_and_save_without_rechecking_idle_frames() {
    let (mut app,ctx,mut time)=fixture();
    assert!(!app.dirty());
    app.checkpoint();
    app.circuit.nodes[0].label="Renamed".into();
    frame(&mut app,&ctx,&mut time,vec![]);
    assert!(app.dirty());
    app.undo();assert!(!app.dirty());
    app.redo();assert!(app.dirty());
    let dir=tempfile::tempdir().unwrap();
    app.path=Some(dir.path().join("saved.binary"));
    assert!(app.save(false));assert!(!app.dirty());
    app.rewire=Some(Wire { from:1, to:4, port:0 }); app.pending_pin=Some(Pin::In(4,0));
    app.connect_pin(Pin::Out(2));
    assert!(app.dirty());
    app.undo();assert!(!app.dirty());
}

#[test]
fn ribbon_scrollbar_only_appears_for_overflow_and_does_not_move_canvas() {
    for (width,full,expected) in [(1000.0,false,true),(1920.0,false,false),(1920.0,true,false)] {
        let ctx=egui::Context::default();let mut app=Editor::from_context(&ctx);
        let mut tops=vec![]; let mut out=None;
        for n in 0..8 {
            let mut input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(width,900.0))),time:Some(n as f64*0.1),..Default::default()};
            input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().fullscreen=Some(full);
            out=Some(ctx.run(input,|ctx|app.ui(ctx)));tops.push(app.canvas_rect.top());
        }
        assert_eq!(tops[2],tops[7],"scrollbar must not animate the canvas height");
        let has_bar=out.unwrap().shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Rect(r)
            if r.rect.top()>180.0 && r.rect.top()<210.0 && r.rect.height()<=8.0 && r.rect.width()>100.0 && r.fill.a()>0));
        assert_eq!(has_bar,expected,"width {width}, fullscreen {full}");
    }
}

#[test]
fn benchmark_alu_dense_animation_when_requested() {
    if std::env::var_os("XOR_BENCH").is_none(){return;}
    let (mut app,ctx,mut time)=fixture();
    app.replace(xor_112::netlist::build(64),None);
    app.drive_netlist(u64::MAX,u64::MAX,Some(0));
    frame(&mut app,&ctx,&mut time,vec![]);
    app.focus_gate(app.circuit.netlist.as_ref().unwrap().a[0]);app.selected=None;
    for _ in 0..3 {frame(&mut app,&ctx,&mut time,vec![]);}
    for pan in [false,true] {
        let start=std::time::Instant::now();
        for _ in 0..20 {
            if pan {app.pan.x+=3.0;}
            let out=frame(&mut app,&ctx,&mut time,vec![]);
            std::hint::black_box(ctx.tessellate(out.shapes,ctx.pixels_per_point()));
        }
        println!("ALU64 dense animation + tessellation, pan={pan}: {:.3} ms/frame",start.elapsed().as_secs_f64()*1000.0/20.0);
    }
}

#[test]
fn dark_mode_is_independent_of_accent_and_survives_restart() {
    for theme in [Theme::Green,Theme::Blue,Theme::Gray] {
        let (mut app,ctx,mut time)=fixture();let temp=tempfile::tempdir().unwrap();
        app.settings_path=Some(temp.path().join("settings.json"));app.theme=theme;app.dark=true;
        frame(&mut app,&ctx,&mut time,vec![]);
        assert!(ctx.style().visuals.dark_mode);assert!(paper().r()<60 && panel().g()<60);
        assert!(ink().r()>180);let dark_accent=accent();
        app.flush_preferences();let nc=egui::Context::default();let mut restored=Editor::from_context(&nc);
        restored.restore_preferences(&nc,app.settings_path.clone());frame(&mut restored,&nc,&mut time,vec![]);
        assert!(restored.dark);assert_eq!(restored.theme,theme);assert_eq!(accent(),dark_accent);
        restored.dark=false;frame(&mut restored,&nc,&mut time,vec![]);
        assert!(!nc.style().visuals.dark_mode);assert!(paper().r()>200);assert_eq!(restored.theme,theme);
    }
}
#[test]
fn ribbon_copy_only_copies_and_duplicate_creates_a_group() {
    let (mut app,ctx,mut time)=fixture();app.group=[1,2,3].into_iter().collect();app.selected=Some(1);
    let original=app.circuit.clone();
    let out=frame(&mut app,&ctx,&mut time,vec![]);
    let position=|out:&egui::FullOutput,label:&str|out.shapes.iter().find_map(|s|match &s.shape{
        egui::Shape::Text(t) if t.galley.text()==label=>Some(t.pos+vec2(4.,4.)),_=>None}).unwrap();
    click(&mut app,&ctx,&mut time,position(&out,tr("Копировать")));
    assert_eq!(app.circuit,original);assert!(app.clipboard_payload.starts_with("XOR-112 selection\n"));
    assert_eq!(app.clipboard.as_ref().unwrap().nodes.len(),3);
    let out=frame(&mut app,&ctx,&mut time,vec![]);
    click(&mut app,&ctx,&mut time,position(&out,tr("Дублировать")));
    assert_eq!(app.circuit.nodes.len(),original.nodes.len()+3);assert_eq!(app.circuit.wires.len(),original.wires.len()+2);
    app.undo();assert_eq!(app.circuit,original);
}
#[test]
fn independent_truth_tables_switch_without_changing_circuit() {
    let (mut app,ctx,mut time)=fixture();
    app.circuit.insert_template(Template::FullAdder,1000.,0.).unwrap();let original=app.circuit.clone();
    app.open_truth();assert_eq!(app.truth_parts.len(),2);assert_eq!(app.truth.as_ref().unwrap().as_ref().unwrap().rows.len(),4);
    for _ in 0..3 {frame(&mut app,&ctx,&mut time,vec![]);}
    let out=frame(&mut app,&ctx,&mut time,vec![]);
    let label=app.truth_parts[0].title.clone();
    let p=out.shapes.iter().find_map(|s|match &s.shape {egui::Shape::Text(t) if t.galley.text()==label=>Some(t.pos+vec2(4.,4.)),_=>None}).unwrap();
    click(&mut app,&ctx,&mut time,p);
    let out=frame(&mut app,&ctx,&mut time,vec![]);let label=app.truth_parts[1].title.clone();
    let p=out.shapes.iter().find_map(|s|match &s.shape {egui::Shape::Text(t) if t.galley.text()==label=>Some(t.pos+vec2(4.,4.)),_=>None}).unwrap();
    click(&mut app,&ctx,&mut time,p);
    assert_eq!(app.truth_part,1);assert_eq!(app.truth.as_ref().unwrap().as_ref().unwrap().rows.len(),8);
    assert_eq!(app.circuit,original);
}

#[test]
fn large_truth_table_keeps_only_visible_rows_and_reaches_last_page() {
    let (mut app,ctx,mut time)=fixture();let mut c=Circuit::default();
    let mut ids=vec![];
    for i in 0..48 {let id=c.add(Kind::Input,i as f32*200.,0.).unwrap();c.nodes.last_mut().unwrap().label=format!("I{i}");ids.push(id);}
    let mut sum=ids[0];
    for &id in &ids[1..] {let gate=c.add(Kind::Or,0.,200.).unwrap();c.connect(sum,gate,0).unwrap();c.connect(id,gate,1).unwrap();sum=gate;}
    let output=c.add(Kind::Output,0.,400.).unwrap();c.connect(sum,output,0).unwrap();
    app.replace(c,None);app.open_truth();assert_eq!(app.truth_parts.len(),1);
    app.truth=Some(app.truth_page(usize::MAX));
    let table=app.truth.as_ref().unwrap().as_ref().unwrap();assert_eq!(table.total_rows,1usize<<48);assert_eq!(table.rows.len(),256);
    for _ in 0..4 {frame(&mut app,&ctx,&mut time,vec![]);}
    let out=frame(&mut app,&ctx,&mut time,vec![]);
    let bits=out.shapes.iter().filter(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="0" || t.galley.text()=="1")).count();
    assert!(bits>48 && bits<3000,"rendered {bits} cells instead of the full page");
    assert!(out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==tr("Закрыть") && t.pos.y<780.0)));
}

#[test]
fn paste_accepts_copied_groups_rejects_foreign_text_and_is_between_commands() {
    let (mut app,ctx,mut time)=fixture();
    app.group=[1,2,3].into_iter().collect();app.selected=Some(1);
    app.copy_selection(&ctx);let payload=app.clipboard_payload.clone();
    let original=app.circuit.clone();
    assert!(!app.paste_payload("unrelated clipboard text"));assert_eq!(app.circuit,original);
    assert!(!app.paste_payload("XOR-112 selection\n{}"));assert_eq!(app.circuit,original);
    // Simulate copying in a different application instance.
    app.clipboard=None;app.clipboard_payload.clear();
    assert!(app.paste_payload(&payload));
    assert_eq!(app.circuit.nodes.len(),original.nodes.len()+3);
    assert_eq!(app.circuit.wires.len(),original.wires.len()+2);
    app.undo();assert_eq!(app.circuit,original);
    for language in [Language::Russian,Language::English] {
        app.language=language;xor_112::i18n::set_language(language);
        let out=frame(&mut app,&ctx,&mut time,vec![]);
        let x=|label:&str|out.shapes.iter().find_map(|s|match &s.shape {
            egui::Shape::Text(t) if t.galley.text()==label=>Some(t.pos.x),_=>None
        }).unwrap();
        let copy=x(tr("Копировать"));let paste=x(if language==Language::English {"Paste"} else {"Вставить"});let duplicate=x(tr("Дублировать"));
        assert!(copy<paste && paste<duplicate);
    }
}

#[test]
fn theme_control_can_be_clicked_beside_colors_in_both_languages() {
    for lang in [Language::Russian,Language::English] {
        let (mut app,ctx,mut time)=fixture();
        app.tab=ribbon::Tab::Settings;
        app.language=lang;
        let out=frame(&mut app,&ctx,&mut time,vec![]);
        let center=|label:&str| out.shapes.iter().find_map(|s|match &s.shape{
            egui::Shape::Text(t) if t.galley.text()==label=>Some(t.pos+t.galley.size()*0.5),_=>None,
        }).unwrap();
        let gray=center(tr("Серая"));
        let dark=center(tr("Тёмное оформление"));
        assert!(gray.x<dark.x && (gray.y-dark.y).abs()<3.);
        assert!(!out.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==tr("Параметры"))));
        click(&mut app,&ctx,&mut time,dark);
        assert!(app.dark);
        click(&mut app,&ctx,&mut time,gray);
        assert_eq!(app.theme,Theme::Gray);
        assert!(app.dark);
        click(&mut app,&ctx,&mut time,dark);
        assert!(!app.dark);
        assert_eq!(app.theme,Theme::Gray);
    }
}
