use super::*;
use std::cell::Cell;
thread_local! {
    static ACTIVE:Cell<Theme>=const{Cell::new(Theme::Green)};
    static DARK:Cell<bool>=const{Cell::new(false)};
}
pub(super) fn set_dark(value: bool) {
    DARK.with(|d| d.set(value));
}
pub(super) fn is_dark() -> bool {
    DARK.with(Cell::get)
}

pub(super) fn set_theme(t: Theme) {
    ACTIVE.with(|v| v.set(t));
}
pub(super) fn accent() -> Color32 {
    if is_dark() {
        return ACTIVE.with(|t| match t.get() {
            Theme::Green => Color32::from_rgb(89, 199, 144),
            Theme::Blue => Color32::from_rgb(113, 174, 250),
            Theme::Gray => Color32::from_rgb(185, 193, 203),
        });
    }

    ACTIVE.with(|t| match t.get() {
        Theme::Green => Color32::from_rgb(33, 115, 70),
        Theme::Blue => Color32::from_rgb(36, 101, 180),
        Theme::Gray => Color32::from_rgb(91, 100, 109),
    })
}
pub(super) fn tint(c: Color32) -> Color32 {
    let c = if is_dark() {
        let avg = (c.r() as f32 + c.g() as f32 + c.b() as f32) / 3.0;
        let base = 27.0 + (255.0 - avg) * 0.75;
        Color32::from_rgba_unmultiplied(
            (base + (c.r() as f32 - avg) * 0.45).clamp(0.0, 255.0) as u8,
            (base + (c.g() as f32 - avg) * 0.45).clamp(0.0, 255.0) as u8,
            (base + (c.b() as f32 - avg) * 0.45).clamp(0.0, 255.0) as u8,
            c.a(),
        )
    } else {
        c
    };

    ACTIVE.with(|t| match t.get() {
        Theme::Green => c,
        Theme::Blue => Color32::from_rgba_unmultiplied(
            c.r().saturating_sub(3),
            c.b().saturating_add(4),
            c.g().saturating_add(8),
            c.a(),
        ),
        Theme::Gray => {
            let v = ((c.r() as u16 + c.g() as u16 + c.b() as u16) / 3) as u8;
            Color32::from_rgba_unmultiplied(v, v, v, c.a())
        }
    })
}
pub(super) fn ink() -> Color32 {
    if is_dark() {
        return dark_color(224, 232, 228);
    }
    tint(Color32::from_rgb(39, 57, 48))
}
pub(super) fn muted() -> Color32 {
    if is_dark() {
        return dark_color(154, 168, 161);
    }
    tint(Color32::from_rgb(107, 119, 112))
}
pub(super) fn paper() -> Color32 {
    if is_dark() {
        return dark_color(22, 28, 26);
    }
    tint(Color32::from_rgb(251, 252, 251))
}
pub(super) fn panel() -> Color32 {
    if is_dark() {
        return dark_color(31, 39, 35);
    }
    tint(Color32::from_rgb(254, 255, 254))
}
pub(super) fn border() -> Color32 {
    if is_dark() {
        return dark_color(66, 81, 73);
    }
    tint(Color32::from_rgb(220, 230, 223))
}
pub(super) fn high() -> Color32 {
    if is_dark() {
        return accent();
    }
    ACTIVE.with(|t| match t.get() {
        Theme::Blue => Color32::from_rgb(36, 101, 180),
        _ => Color32::from_rgb(42, 142, 113),
    })
}
pub(super) fn low() -> Color32 {
    if is_dark() {
        return dark_color(124, 144, 134);
    }
    ACTIVE.with(|t| match t.get() {
        Theme::Blue => Color32::from_rgb(142, 153, 169),
        _ => Color32::from_rgb(142, 159, 148),
    })
}
pub(super) fn error() -> Color32 {
    if is_dark() {
        return Color32::from_rgb(245, 169, 123);
    }
    Color32::from_rgb(183, 106, 58)
}
pub(super) fn workspace() -> Color32 {
    if is_dark() {
        return dark_color(17, 23, 20);
    }
    tint(Color32::from_rgb(243, 246, 244))
}
pub(super) fn soft_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 2],
        blur: 8,
        spread: 0,
        color: Color32::from_black_alpha(10),
    }
}
pub(super) fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(panel())
        .stroke(Stroke::new(1.0_f32, border()))
        .corner_radius(13)
        .inner_margin(14.)
        .outer_margin(egui::Margin::symmetric(6, 6))
        .shadow(soft_shadow())
}
pub(super) fn apply(ctx: &egui::Context, t: Theme) {
    set_theme(t);
    let mut style = (*ctx.style()).clone();
    style.visuals = if is_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    style.visuals.extreme_bg_color = paper();
    style.visuals.window_corner_radius = egui::CornerRadius::same(14);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(10);

    style.visuals.override_text_color = Some(ink());
    style.visuals.panel_fill = workspace();
    style.visuals.window_fill = panel();
    style.visuals.faint_bg_color = paper();
    style.visuals.selection.bg_fill = tint(Color32::from_rgb(216, 237, 223));
    style.visuals.selection.stroke = Stroke::new(1.0_f32, accent());
    style.visuals.widgets.inactive.bg_fill = tint(Color32::from_rgb(239, 245, 241));
    style.visuals.widgets.inactive.weak_bg_fill = tint(Color32::from_rgb(239, 245, 241));
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border());
    style.visuals.widgets.hovered.bg_fill = tint(Color32::from_rgb(221, 239, 227));
    style.visuals.widgets.hovered.weak_bg_fill = style.visuals.widgets.hovered.bg_fill;
    style.visuals.widgets.active.bg_fill = tint(Color32::from_rgb(211, 231, 219));
    style.visuals.widgets.active.weak_bg_fill = style.visuals.widgets.active.bg_fill;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent());
    // Scrollbars and panel resize feedback use foreground strokes.
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, accent().gamma_multiply(0.65));
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, accent().gamma_multiply(0.85));
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, accent());
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating_width = 4.0;
    style.spacing.scroll.floating_allocated_width = 8.0;
    style.spacing.scroll.handle_min_length = 36.0;
    style.spacing.scroll.dormant_handle_opacity = 0.45;
    style.spacing.scroll.active_handle_opacity = 0.75;
    style.spacing.button_padding = vec2(10., 6.);
    style.spacing.item_spacing = vec2(7., 4.);
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(14.));
    for widgets in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
        &mut style.visuals.widgets.noninteractive,
    ] {
        widgets.corner_radius = egui::CornerRadius::same(7);
    }
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(Arc::new(
        icons::app_icon_colored(accent()),
    ))));
}

fn dark_color(r: u8, g: u8, b: u8) -> Color32 {
    ACTIVE.with(|t| match t.get() {
        Theme::Green => Color32::from_rgb(r, g, b),
        Theme::Blue => Color32::from_rgb(r, b, g.saturating_add(5)),
        Theme::Gray => {
            let x = ((r as u16 + g as u16 + b as u16) / 3) as u8;
            Color32::from_rgb(x, x, x)
        }
    })
}
