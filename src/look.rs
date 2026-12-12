// How Switch looks: colours for light and dark, the system font, and the few shapes egui doesn't have.

use eframe::egui::{self, epaint, pos2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Painter, Rect, Response, RichText, Sense, Stroke, Theme, Vec2};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Palette {
    pub win: Color32,
    pub side: Color32,
    pub bar: Color32,
    pub card: Color32,
    pub field: Color32,
    pub sel: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub ok: Color32,
    pub danger: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn palette_for(dark: bool) -> Palette {
    let c = |light: u32, night: u32| hex(if dark { night } else { light });
    Palette {
        win: c(0xffffff, 0x1e1f22),
        side: c(0xeeeef2, 0x27282d),
        bar: c(0xfbfbfd, 0x222327),
        card: c(0xffffff, 0x2a2b30),
        field: c(0xececf0, 0x303137),
        sel: c(0xdcdce3, 0x3d3f49),
        line: c(0xe2e2e7, 0x3a3b42),
        text: c(0x1d1d1f, 0xf4f4f6),
        dim: c(0x5f5f66, 0xa6a7b0),
        accent: c(0x2f52d6, 0x4c6ef5),
        ok: c(0x167a35, 0x4cd470),
        danger: c(0xc4281c, 0xff6b61),
    }
}

pub fn palette(ui: &egui::Ui) -> Palette {
    palette_for(ui.visuals().dark_mode)
}

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).size(size).family(FontFamily::Name("bold".into()))
}

/// Colours for both appearances (the system picks one) and the Mac's own font.
pub fn apply(ctx: &egui::Context) {
    for (theme, dark) in [(Theme::Light, false), (Theme::Dark, true)] {
        let p = palette_for(dark);
        let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = p.win;
        v.window_fill = p.card;
        v.extreme_bg_color = p.field;
        v.weak_text_color = Some(p.dim);
        v.selection.bg_fill = p.accent.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.5, p.accent);
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke.color = p.line;
        for (state, fill) in [(&mut w.noninteractive, p.card), (&mut w.inactive, p.field), (&mut w.hovered, p.sel), (&mut w.active, p.sel), (&mut w.open, p.sel)] {
            state.fg_stroke.color = p.text;
            state.weak_bg_fill = fill;
            state.corner_radius = CornerRadius::same(8);
        }
        ctx.set_visuals_of(theme, v);
    }
    ctx.all_styles_mut(|s| {
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
    });

    let mut fonts = FontDefinitions::default();
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    if let Ok(system) = std::fs::read("/System/Library/Fonts/SFNS.ttf") {
        for (name, weight) in [("system", 400.0), ("system-bold", 650.0)] {
            let mut data = FontData::from_owned(system.clone());
            data.tweak.coords = epaint::text::VariationCoords::new([(b"wght", weight)]);
            fonts.font_data.insert(name.into(), Arc::new(data));
        }
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system".into());
        bold.insert(0, "system-bold".into());
    }
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(fonts);
}

/// A rounded rectangle shading from left to right.
pub fn gradient(p: &Painter, rect: Rect, radius: f32, stops: [(f32, Color32); 3]) {
    let colour = |x: f32| {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let (from, to) = if t < stops[1].0 { (stops[0], stops[1]) } else { (stops[1], stops[2]) };
        from.1.lerp_to_gamma(to.1, ((t - from.0) / (to.0 - from.0)).clamp(0.0, 1.0))
    };
    // the outline, corner by corner, with an extra column of points where the middle colour sits
    let mid = rect.left() + rect.width() * stops[1].0;
    let mut outline = vec![];
    let corners = [(rect.right() - radius, rect.top() + radius, -90.0), (rect.right() - radius, rect.bottom() - radius, 0.0), (rect.left() + radius, rect.bottom() - radius, 90.0), (rect.left() + radius, rect.top() + radius, 180.0)];
    for (i, (x, y, start)) in corners.into_iter().enumerate() {
        if i == 0 {
            outline.push(pos2(mid, rect.top()));
        }
        if i == 2 {
            outline.push(pos2(mid, rect.bottom()));
        }
        for step in 0..=8 {
            let a = (start + step as f32 * 90.0 / 8.0_f32).to_radians();
            outline.push(pos2(x + radius * a.cos(), y + radius * a.sin()));
        }
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(pos2(mid, rect.center().y), colour(mid));
    for point in &outline {
        mesh.colored_vertex(*point, colour(point.x));
    }
    for i in 0..outline.len() as u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % outline.len() as u32);
    }
    p.add(mesh);
}

#[derive(Clone, Copy)]
pub enum Glyph {
    Grid,
    Bolt,
    Bottle,
    Plus,
}

fn glyph(p: &Painter, at: egui::Pos2, g: Glyph, colour: Color32) {
    let stroke = Stroke::new(1.4, colour);
    let pt = |x: f32, y: f32| at + Vec2::new(x - 8.0, y - 8.0);
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(points.iter().map(|(x, y)| pt(*x, *y)).collect(), stroke));
    };
    match g {
        Glyph::Grid => {
            for (x, y) in [(2.0, 2.0), (9.5, 2.0), (2.0, 9.5), (9.5, 9.5)] {
                p.rect_stroke(Rect::from_min_size(pt(x, y), Vec2::splat(4.5)), CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
            }
        }
        Glyph::Bolt => line(&[(9.0, 1.5), (3.5, 9.0), (8.0, 9.0), (7.0, 14.5), (12.5, 7.0), (8.0, 7.0), (9.0, 1.5)]),
        Glyph::Bottle => line(&[(6.5, 1.5), (9.5, 1.5), (9.5, 4.5), (11.5, 7.0), (11.5, 14.5), (4.5, 14.5), (4.5, 7.0), (6.5, 4.5), (6.5, 1.5)]),
        Glyph::Plus => {
            line(&[(8.0, 3.0), (8.0, 13.0)]);
            line(&[(3.0, 8.0), (13.0, 8.0)]);
        }
    }
}

/// One line of the sidebar.
pub fn nav_row(ui: &mut egui::Ui, icon: Glyph, label: &str, count: Option<usize>, on: bool) -> Response {
    let pal = palette(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, on, label));
    let p = ui.painter();
    if on {
        p.rect_filled(rect, CornerRadius::same(7), pal.sel);
    } else if resp.hovered() || resp.has_focus() {
        p.rect_filled(rect, CornerRadius::same(7), pal.sel.gamma_multiply(0.55));
    }
    glyph(p, rect.left_center() + Vec2::new(16.0, 0.0), icon, pal.text);
    let family = if on { FontFamily::Name("bold".into()) } else { FontFamily::Proportional };
    p.text(rect.left_center() + Vec2::new(33.0, 0.0), egui::Align2::LEFT_CENTER, label, egui::FontId::new(13.0, family), pal.text);
    if let Some(n) = count {
        p.text(rect.right_center() - Vec2::new(10.0, 0.0), egui::Align2::RIGHT_CENTER, n.to_string(), egui::FontId::proportional(11.0), pal.dim);
    }
    resp
}

/// A program's own icon, or a coloured letter when it has none.
pub fn app_icon(ui: &egui::Ui, rect: Rect, picture: Option<&egui::TextureHandle>, name: &str) {
    let radius = (rect.width() * 0.2) as u8;
    if let Some(picture) = picture {
        egui::Image::new(picture).corner_radius(radius).paint_at(ui, rect);
        return;
    }
    let h = name.bytes().fold(5381u32, |h, c| h.wrapping_mul(33) ^ u32::from(c));
    let colour = hex([0x2f52d6, 0x5856d6, 0xb86a00, 0x1f7a3a, 0xb4231c, 0x0a6f8c][(h % 6) as usize]);
    ui.painter().rect_filled(rect, CornerRadius::same(radius), colour);
    let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, letter, egui::FontId::new(rect.width() * 0.44, FontFamily::Name("bold".into())), Color32::WHITE);
}
