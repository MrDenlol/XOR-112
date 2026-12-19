//! Render the same circuit geometry offscreen, without capturing editor controls.
use super::*;
use image::ImageEncoder;
use std::path::Path;

const MAX_SIDE: f32 = 4096.0;

impl Editor {
    pub(super) fn export_png(&mut self, whole: bool) {
        let name: String = self
            .circuit
            .title
            .chars()
            .map(|c| {
                if c.is_control() || "<>:\"/\\|?*".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let Some(mut path) = rfd::FileDialog::new()
            .set_title(tr("Сохранить схему как PNG"))
            .add_filter("PNG", &["png"])
            .set_file_name(format!(
                "{}.png",
                if name.trim().is_empty() {
                    "circuit"
                } else {
                    &name
                }
            ))
            .save_file()
        else {
            return;
        };
        path.set_extension("png");
        match self.write_png(&path, whole) {
            Ok(()) => self.message(format!("{} {}", tr("PNG сохранён:"), path.display()), false),
            Err(error) => {
                self.message(format!("{} {error}", tr("Не удалось сохранить PNG:")), true)
            }
        }
    }

    fn write_png(&mut self, path: &Path, whole: bool) -> Result<(), String> {
        let (width, height, pixels) = self.render_png(whole)?;
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
        image::codecs::png::PngEncoder::new(file.as_file_mut())
            .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
            .map_err(|e| e.to_string())?;
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(path).map_err(|e| e.error.to_string())?;
        Ok(())
    }

    fn export_bounds(&self) -> Rect {
        if self.circuit.alu64.is_some() {
            return Rect::from_min_max(pos2(-30., -30.), pos2(1030., 640.));
        }
        let mut bounds = Rect::NOTHING;
        if !self.circuit.comments.is_empty() {
            let _ = egui::Context::default()
                .run(Default::default(), |ctx| bounds = self.comment_bounds(ctx));
        }
        for n in &self.circuit.nodes {
            bounds = bounds.union(Rect::from_min_size(pos2(n.x, n.y), NODE_SIZE).expand(40.));
        }
        for path in &self.circuit.wire_paths {
            for p in &path.points {
                bounds.extend_with(pos2(p[0], p[1]));
            }
        }
        // Include detours, even when they extend beyond every element.
        for w in &self.circuit.wires {
            match self.routed(w, Rect::ZERO) {
                routing::Route::Path(points) => {
                    for p in points {
                        bounds.extend_with(self.world(p, Rect::ZERO));
                    }
                }
                routing::Route::Curve(points) => {
                    for p in points {
                        bounds.extend_with(self.world(p, Rect::ZERO));
                    }
                }
                routing::Route::Blocked => {}
            }
        }
        if bounds.is_finite() {
            bounds.expand(20.)
        } else {
            Rect::from_min_size(Pos2::ZERO, vec2(800., 500.))
        }
    }

    fn render_png(&mut self, whole: bool) -> Result<(u32, u32, Vec<u8>), String> {
        let eval = self.cached_evaluation();
        self.router.refresh(&self.circuit.nodes);
        self.prepare_wire_spatial();
        let (size, zoom, pan) = if whole {
            let bounds = self.export_bounds();
            let zoom = 2.0_f32
                .min((MAX_SIDE - 48.0) / bounds.width())
                .min((MAX_SIDE - 48.0) / bounds.height());
            // Fixed pixel margin also protects overview labels at very small zoom.
            (
                bounds.size() * zoom + vec2(48., 48.),
                zoom,
                vec2(24., 24.) - bounds.min.to_vec2() * zoom,
            )
        } else {
            let size = self.canvas_rect.size().max(vec2(1., 1.));
            let scale = 2.0_f32.min(MAX_SIDE / size.x).min(MAX_SIDE / size.y);
            (size * scale, self.zoom * scale, self.pan * scale)
        };
        let width = size.x.ceil().clamp(1., MAX_SIDE) as u32;
        let height = size.y.ceil().clamp(1., MAX_SIDE) as u32;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(width as f32, height as f32));
        let saved = (
            self.zoom,
            self.pan,
            self.canvas_rect,
            self.fit_next,
            self.selected,
            self.selected_wire,
            self.animate_wires,
        );
        let group = std::mem::take(&mut self.group);
        let paint_cache = self.alu_paint_cache.borrow_mut().take();
        self.zoom = zoom;
        self.pan = pan;
        self.canvas_rect = rect;
        self.fit_next = false;
        self.selected = None;
        self.selected_wire = None;
        self.animate_wires = false;
        let ctx = egui::Context::default();
        appearance::apply(&ctx, self.theme);
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                if self.circuit.alu64.is_some() {
                    self.alu_canvas(ctx);
                    return;
                }
                let painter = ctx
                    .layer_painter(egui::LayerId::background())
                    .with_clip_rect(rect);
                painter.rect_filled(rect, 0., paper());
                if self.grid {
                    let mut step = GRID_STEP * self.zoom;
                    while step < 8. {
                        step *= 5.;
                    }
                    for vertical in [true, false] {
                        let (end, offset) = if vertical {
                            (rect.width(), self.pan.x)
                        } else {
                            (rect.height(), self.pan.y)
                        };
                        for i in ((-offset / step).floor() as i32)
                            ..=((end - offset) / step).ceil() as i32
                        {
                            let at = offset + i as f32 * step;
                            let major = i.rem_euclid(5) == 0;
                            let color = tint(if major {
                                Color32::from_rgb(222, 229, 225)
                            } else {
                                Color32::from_rgb(239, 243, 241)
                            });
                            let points = if vertical {
                                [pos2(at, 0.), pos2(at, rect.height())]
                            } else {
                                [pos2(0., at), pos2(rect.width(), at)]
                            };
                            painter.line_segment(
                                points,
                                Stroke::new(if major { 1.0_f32 } else { 0.6 }, color),
                            );
                        }
                    }
                }
                if self.zoom < 0.12 && self.circuit.netlist.is_some() {
                    // Export keeps the full connections even at overview scale.
                    self.paint_alu_full(&painter, rect, &eval, 0.);
                } else if self.zoom < 0.12 {
                    for wire in &self.circuit.wires {
                        let stroke = Stroke::new(
                            (2.6 * self.zoom).max(0.35),
                            signal_color(eval.values.get(&wire.from).copied().flatten()),
                        );
                        match self.routed(wire, rect) {
                            routing::Route::Path(points) => {
                                painter.add(egui::Shape::line(points, stroke));
                            }
                            routing::Route::Curve(points) => {
                                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                                    points,
                                    false,
                                    Color32::TRANSPARENT,
                                    stroke,
                                ));
                            }
                            routing::Route::Blocked => {}
                        }
                    }
                } else {
                    self.paint_connections(&painter, rect, &eval);
                }
                for n in &self.circuit.nodes {
                    self.paint_node(&painter, n, rect, &eval, None);
                }
                self.paint_comments(&painter, rect, false);
                if self.zoom < 0.12 {
                    if let Some(layout) = &self.circuit.netlist {
                        for section in &layout.sections {
                            if let Some(n) = self.indexed_node(section.anchor) {
                                painter.text(
                                    self.screen(pos2(n.x, n.y), rect) - vec2(0., 8.),
                                    Align2::LEFT_BOTTOM,
                                    tr(&section.name),
                                    FontId::proportional(13.),
                                    ink(),
                                );
                            }
                        }
                    }
                }
            },
        );
        (
            self.zoom,
            self.pan,
            self.canvas_rect,
            self.fit_next,
            self.selected,
            self.selected_wire,
            self.animate_wires,
        ) = saved;
        self.group = group;
        *self.alu_paint_cache.borrow_mut() = paint_cache;
        self.candidate_cache.borrow_mut().clear();
        let primitives = ctx.tessellate(output.shapes, 1.0);
        rasterize(width, height, primitives, output.textures_delta)
            .map(|pixels| (width, height, pixels))
    }
}

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
}
impl Texture {
    fn sample(&self, uv: Pos2) -> [f32; 4] {
        let x = (uv.x * self.size[0] as f32 - 0.5).clamp(0., (self.size[0] - 1) as f32);
        let y = (uv.y * self.size[1] as f32 - 0.5).clamp(0., (self.size[1] - 1) as f32);
        let ix = x as usize;
        let iy = y as usize;
        let fx = x - ix as f32;
        let fy = y - iy as f32;
        let mut out = [0.; 4];
        for (dx, dy, weight) in [
            (0, 0, (1. - fx) * (1. - fy)),
            (1, 0, fx * (1. - fy)),
            (0, 1, (1. - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let c = self.pixels
                [(iy + dy).min(self.size[1] - 1) * self.size[0] + (ix + dx).min(self.size[0] - 1)]
            .to_array();
            for k in 0..4 {
                out[k] += c[k] as f32 * weight / 255.;
            }
        }
        out
    }
}

fn edge(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}
fn top_left(a: Pos2, b: Pos2) -> bool {
    b.y < a.y || (b.y == a.y && b.x > a.x)
}

pub(super) fn rasterize(
    width: u32,
    height: u32,
    primitives: Vec<egui::ClippedPrimitive>,
    delta: egui::TexturesDelta,
) -> Result<Vec<u8>, String> {
    let mut textures = HashMap::new();
    for (id, update) in delta.set {
        let size = update.image.size();
        let pixels: Vec<Color32> = match update.image {
            egui::ImageData::Color(c) => c.pixels.clone(),
            egui::ImageData::Font(f) => f.srgba_pixels(None).collect(),
        };
        if let Some([x, y]) = update.pos {
            let texture: &mut Texture = textures.get_mut(&id).ok_or("Missing PNG texture")?;
            for row in 0..size[1] {
                let start = (y + row) * texture.size[0] + x;
                texture.pixels[start..start + size[0]]
                    .copy_from_slice(&pixels[row * size[0]..(row + 1) * size[0]]);
            }
        } else {
            textures.insert(id, Texture { size, pixels });
        }
    }
    // Opaque background makes the exported image portable across image viewers.
    let mut pixels = paper().to_array().repeat(width as usize * height as usize);
    let image_rect = Rect::from_min_size(Pos2::ZERO, vec2(width as f32, height as f32));
    for primitive in primitives {
        let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive else {
            return Err("Unsupported PNG primitive".into());
        };
        let texture = textures
            .get(&mesh.texture_id)
            .ok_or("Missing PNG texture")?;
        let clip = primitive.clip_rect.intersect(image_rect);
        for indices in mesh.indices.chunks_exact(3) {
            let mut v = [
                mesh.vertices[indices[0] as usize],
                mesh.vertices[indices[1] as usize],
                mesh.vertices[indices[2] as usize],
            ];
            let mut area = edge(v[0].pos, v[1].pos, v[2].pos);
            if area.abs() < 1e-8 {
                continue;
            }
            if area < 0. {
                v.swap(1, 2);
                area = -area;
            }
            let bounds = Rect::from_points(&v.map(|p| p.pos)).intersect(clip);
            if !bounds.is_positive() {
                continue;
            }
            let x0 = bounds.min.x.floor().max(0.) as u32;
            let y0 = bounds.min.y.floor().max(0.) as u32;
            let x1 = bounds.max.x.ceil().min(width as f32) as u32;
            let y1 = bounds.max.y.ceil().min(height as f32) as u32;
            let tl = [
                top_left(v[1].pos, v[2].pos),
                top_left(v[2].pos, v[0].pos),
                top_left(v[0].pos, v[1].pos),
            ];
            let colors = v.map(|p| p.color.to_array());
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                    if !clip.contains(p) {
                        continue;
                    }
                    let edges = [
                        edge(v[1].pos, v[2].pos, p),
                        edge(v[2].pos, v[0].pos, p),
                        edge(v[0].pos, v[1].pos, p),
                    ];
                    // Half-open edges: shared triangle edges are blended exactly once.
                    if (0..3).any(|i| edges[i] < 0. || (edges[i] == 0. && !tl[i])) {
                        continue;
                    }
                    let weights = edges.map(|e| e / area);
                    let uv = (v[0].uv.to_vec2() * weights[0]
                        + v[1].uv.to_vec2() * weights[1]
                        + v[2].uv.to_vec2() * weights[2])
                        .to_pos2();
                    let tex = texture.sample(uv);
                    let mut src = [0.; 4];
                    for k in 0..4 {
                        src[k] = (0..3)
                            .map(|i| colors[i][k] as f32 * weights[i])
                            .sum::<f32>()
                            * tex[k];
                    }
                    let offset = (y as usize * width as usize + x as usize) * 4;
                    for k in 0..3 {
                        pixels[offset + k] = (src[k]
                            + pixels[offset + k] as f32 * (1. - src[3] / 255.))
                            .round()
                            .clamp(0., 255.) as u8;
                    }
                }
            }
        }
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v250_png_includes_notes_but_not_minimap_or_selection() {
        let ctx = egui::Context::default();
        let mut app = Editor::from_context(&ctx);
        let before = app.export_bounds();
        app.circuit.comments.push(xor_112::model::Comment {
            x: before.right() + 60.,
            y: 100.,
            text: "Проверка заметок".into(),
        });
        let after = app.export_bounds();
        assert!(after.right() > before.right() + 150.);
        let first = app.render_png(true).unwrap();
        app.minimap = false;
        app.tools.selected = Some(0);
        assert_eq!(first, app.render_png(true).unwrap());
    }
    #[test]
    fn ribbon_indicators_render_cleanly_at_windows_scales() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for (name, settings, frames, dark) in [
                ("off", false, false, false),
                ("on", false, true, false),
                ("dark-off", false, false, true),
                ("theme", true, false, false),
                ("english", true, false, true),
            ] {
                let ctx = egui::Context::default();
                let mut app = Editor::from_context(&ctx);
                app.show_frames = frames;
                app.dark = dark;
                if name == "english" {
                    app.language = Language::English;
                    app.theme = Theme::Blue;
                }
                if settings {
                    app.tab = ribbon::Tab::Settings;
                }
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1560., 220.))),
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&egui::ViewportId::ROOT)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                let mut textures = egui::TexturesDelta::default();
                let mut out = egui::FullOutput::default();
                // Let the horizontal scroll area measure the ribbon before inspecting it.
                for pass in 0..4 {
                    input.time = Some(0.1 * pass as f64);
                    out = ctx.run(input.clone(), |ctx| {
                        app.prepare_preferences(ctx);
                        app.toolbar(ctx);
                    });
                    textures.append(std::mem::take(&mut out.textures_delta));
                }
                assert_eq!(out.pixels_per_point, scale);
                let label = if settings {
                    tr("Тёмное оформление")
                } else {
                    tr("Рамки элементов")
                };
                let text = out
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == label => Some(t),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing label {label}, {scale}, {name}"));
                let center = text.pos
                    + vec2(
                        -ctx.style().spacing.icon_spacing - ctx.style().spacing.icon_width * 0.5,
                        text.galley.size().y * 0.5,
                    );
                let mut meshes = ctx.tessellate(out.shapes, scale);
                for mesh in &mut meshes {
                    mesh.clip_rect =
                        Rect::from_min_max(mesh.clip_rect.min * scale, mesh.clip_rect.max * scale);
                    if let egui::epaint::Primitive::Mesh(m) = &mut mesh.primitive {
                        for v in &mut m.vertices {
                            v.pos = v.pos * scale;
                        }
                    }
                }
                let width = (1560. * scale) as u32;
                let height = (220. * scale) as u32;
                let pixels = rasterize(width, height, meshes, textures).unwrap();
                let mut lo = 255;
                let mut hi = 0;
                for y in -3..=3 {
                    for x in -3..=3 {
                        let px = (center.x * scale) as i32 + x;
                        let py = (center.y * scale) as i32 + y;
                        let red = pixels[((py * width as i32 + px) * 4) as usize];
                        lo = lo.min(red);
                        hi = hi.max(red);
                    }
                }
                let checked = if settings { dark } else { frames };
                if checked {
                    assert!(hi - lo > 20, "missing check mark {scale} {name}");
                } else {
                    assert!(
                        hi - lo < 5,
                        "stripe in empty indicator {scale} {name}: {lo}..{hi}"
                    );
                }
                if scale == 1.25 {
                    if let Some(dir) = std::env::var_os("XOR_RIBBON_PREVIEW") {
                        std::fs::create_dir_all(&dir).unwrap();
                        let path = PathBuf::from(dir).join(format!("{name}.png"));
                        image::save_buffer(path, &pixels, width, height, image::ColorType::Rgba8)
                            .unwrap();
                    }
                }
            }
        }
    }

    #[test]
    fn export_samples_when_requested() {
        let Some(dir) = std::env::var_os("XOR_PNG_SAMPLES") else {
            return;
        };
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ctx = egui::Context::default();
        let mut app = Editor::from_context(&ctx);
        app.canvas_rect = Rect::from_min_size(Pos2::ZERO, vec2(900., 600.));
        app.write_png(&dir.join("half-adder.png"), true).unwrap();
        let mut c = Circuit::default();
        for (i, k) in Kind::ALL.into_iter().skip(2).enumerate() {
            c.add(k, (i % 4) as f32 * 200., (i / 4) as f32 * 180.)
                .unwrap();
        }
        app.replace(c, None);
        app.show_frames = false;
        app.write_png(&dir.join("gates.png"), true).unwrap();
        app.dark = true;
        app.theme = Theme::Blue;
        appearance::set_dark(true);
        appearance::apply(&ctx, app.theme);
        app.write_png(&dir.join("gates-dark.png"), true).unwrap();
        appearance::set_dark(false);
        app.dark = false;
        app.theme = Theme::Green;
        appearance::apply(&ctx, app.theme);
        app.perform(Action::Alu32);
        app.write_png(&dir.join("alu32.png"), true).unwrap();
    }
    #[test]
    fn png_is_decodable_and_export_preserves_editor_state() {
        let ctx = egui::Context::default();
        let mut app = Editor::from_context(&ctx);
        app.canvas_rect = Rect::from_min_size(pos2(280., 220.), vec2(640., 400.));
        app.zoom = 1.3;
        app.pan = vec2(47., 39.);
        app.selected = Some(3);
        app.group = [1, 3].into_iter().collect();
        app.selected_wire = Some(0);
        let before = app.circuit.clone();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Схема.png");
        app.write_png(&path, false).unwrap();
        let image = image::open(&path).unwrap().to_rgba8();
        assert_eq!(image.dimensions(), (1280, 800));
        assert!(image.pixels().any(|p| p[1] > p[0] + 20 && p[1] > p[2]));
        assert_eq!(app.circuit, before);
        assert_eq!(app.selected, Some(3));
        assert_eq!(app.group.len(), 2);
        assert_eq!(app.selected_wire, Some(0));
        assert_eq!(app.zoom, 1.3);
        assert_eq!(app.pan, vec2(47., 39.));
        assert!(app.animate_wires);
        app.write_png(&path, true).unwrap();
        let whole = image::open(path).unwrap();
        assert_ne!((whole.width(), whole.height()), image.dimensions());
    }
    #[test]
    fn png_bounds_include_manual_detours_and_dark_theme() {
        let ctx = egui::Context::default();
        let mut app = Editor::from_context(&ctx);
        let w = app.circuit.wires[0];
        app.circuit.wire_paths.push(xor_112::model::WirePath {
            wire: w,
            points: vec![[220., 140.], [240., -600.], [320., -600.], [340., 140.]],
        });
        app.cached_evaluation();
        app.router.refresh(&app.circuit.nodes);
        app.prepare_wire_spatial();
        // Explicit control points are included even if a route later needs repair.
        let baseline = app.export_bounds();
        assert!(baseline.min.y <= -620.);
        app.dark = true;
        app.theme = Theme::Blue;
        appearance::set_dark(true);
        appearance::apply(&ctx, app.theme);
        app.grid = false;
        let (w, h, pixels) = app.render_png(true).unwrap();
        assert!(w <= 4096 && h <= 4096);
        assert!(pixels[0] < 80 && pixels[1] < 80 && pixels[2] < 80);
        appearance::set_dark(false);
    }
}
