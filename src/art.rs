use eframe::egui::{self, *};
pub const BG: Color32 = Color32::from_rgb(0, 0, 0);
pub const PANEL: Color32 = Color32::from_rgb(15, 19, 22);
pub const FG: Color32 = Color32::from_rgb(240, 245, 246);
pub const GREY: Color32 = Color32::from_rgb(151, 165, 173);
pub const LINE: Color32 = Color32::from_rgb(40, 49, 53);
pub const TEAL: Color32 = Color32::from_rgb(104, 234, 201);
pub const DEEP: Color32 = Color32::from_rgb(19, 47, 44);
pub const RED: Color32 = Color32::from_rgb(255, 141, 139);
pub const AMBER: Color32 = Color32::from_rgb(245, 193, 114);
pub fn bold(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("Bold".into()))
}
pub fn title(t: &str, s: f32) -> RichText {
    RichText::new(t).font(bold(s)).color(FG)
}
pub fn sub(t: impl Into<String>) -> RichText {
    RichText::new(t).size(13.).color(GREY)
}
pub fn theme(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let mut b = f.families[&FontFamily::Proportional].clone();
    for (name, data) in [
        (
            "Inter",
            include_bytes!("../assets/Inter_400Regular.ttf").as_slice(),
        ),
        (
            "Bold",
            include_bytes!("../assets/Inter_700Bold.ttf").as_slice(),
        ),
    ] {
        f.font_data
            .insert(name.into(), FontData::from_static(data).into());
    }
    b.insert(0, "Bold".into());
    f.families.insert(FontFamily::Name("Bold".into()), b);
    f.families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Inter".into());
    ctx.set_fonts(f);
    let mut s = Style::default();
    s.visuals = Visuals::dark();
    s.visuals.panel_fill = BG;
    s.visuals.extreme_bg_color = Color32::from_rgb(6, 9, 12);
    s.visuals.override_text_color = Some(FG);
    s.visuals.selection.bg_fill = DEEP;
    s.visuals.selection.stroke = Stroke::new(1.6, TEAL);
    s.visuals.widgets.inactive.corner_radius = 7.into();
    s.visuals.widgets.hovered.corner_radius = 7.into();
    s.visuals.widgets.active.corner_radius = 7.into();
    s.visuals.widgets.inactive.bg_fill = PANEL;
    s.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(23, 29, 33);
    s.visuals.widgets.inactive.bg_stroke = Stroke::new(1., LINE);
    s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., TEAL);
    s.visuals.widgets.active.bg_stroke = Stroke::new(1., TEAL);
    s.visuals.hyperlink_color = TEAL;
    s.visuals.window_fill = PANEL;
    s.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(30, 41, 44);
    s.visuals.widgets.active.weak_bg_fill = DEEP;
    s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
    s.spacing.item_spacing = vec2(10., 9.);
    s.spacing.button_padding = vec2(14., 9.);
    s.spacing.interact_size.y = 30.;
    s.text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    s.text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    s.text_styles
        .insert(TextStyle::Monospace, FontId::monospace(14.));
    s.animation_time = 0.08;
    ctx.set_style(s);
}
pub fn icon() -> IconData {
    let im = image::load_from_memory(include_bytes!("../assets/zen.png"))
        .unwrap()
        .into_rgba8();
    IconData {
        width: im.width(),
        height: im.height(),
        rgba: im.into_raw(),
    }
}
pub fn logo(ctx: &Context) -> TextureHandle {
    let d = icon();
    ctx.load_texture(
        "ZenMC",
        ColorImage::from_rgba_unmultiplied([d.width as usize, d.height as usize], &d.rgba),
        TextureOptions::LINEAR,
    )
}
pub fn landscape(ctx: &Context) -> TextureHandle {
    // A small pixel landscape, generated once. No shaders or animation loop.
    let (w, h) = (660usize, 112usize);
    let mut im = ColorImage::new([w, h], BG);
    let mut seed = 973u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as usize
    };
    let rgb = Color32::from_rgb;
    for x in 0..w {
        for y in 0..h {
            let dx = x as f32 - 497.;
            let dy = y as f32 - 36.;
            let r = (dx * dx + dy * dy).sqrt();
            let glow = (-r / 56.).exp();
            let t = y as f32 / 110.;
            im[(x, y)] = if r < 14. {
                if (x / 5 + y / 3) % 5 == 0 {
                    rgb(185, 246, 216)
                } else {
                    rgb(218, 255, 225)
                }
            } else {
                rgb(
                    (6. + glow * 65. + t * 8.) as u8,
                    (18. + glow * 133. + t * 70.) as u8,
                    (26. + glow * 100. + t * 52.) as u8,
                )
            };
        }
    }
    for _ in 0..114 {
        let x = rand() % w;
        let y = rand() % 61;
        im[(x, y)] = rgb(112, 189, 180);
        if rand() % 9 == 0 && y > 0 {
            im[(x, y - 1)] = TEAL;
        }
    }
    for layer in 0..3 {
        let col = [rgb(31, 82, 82), rgb(16, 61, 66), rgb(10, 40, 47)][layer];
        let mut last = 0;
        for x in 0..w {
            let f = x as f32;
            if x % 4 == 0 {
                last = (58.
                    + (layer * 10) as f32
                    + ((f + layer as f32 * 55.) / 31.).sin() * 10.
                    + (f / 12.).cos() * 4.
                    + ((f + layer as f32 * 21.) / 7.).sin() * 3.) as usize
            }
            for y in last..88 {
                im[(x, y)] = col
            }
        }
    }
    for x in 0..w {
        for y in 88..h {
            let dx = (x as i32 - 497).abs() as usize;
            let shimmer = dx < rand() % 32 + 3 && rand() % 4 == 0;
            im[(x, y)] = if shimmer {
                rgb(97, 179, 162)
            } else if (x / 7 + y * 5) % 19 == 0 {
                rgb(31, 89, 90)
            } else {
                rgb(14, 59, 66)
            }
        }
    }
    for layer in 0..3 {
        let col = [rgb(13, 55, 55), rgb(7, 34, 37), rgb(5, 22, 28)][layer];
        for x in 0..w {
            let d = (x as i32 - 497).unsigned_abs() as usize;
            if d < 38 + 38 * layer {
                continue;
            }
            let y0 = (89 + layer * 12)
                .saturating_sub((d - 38 - layer * 38) / 5)
                .max(37 + layer * 5)
                .min(h - 1);
            for y in y0..h {
                im[(x, y)] = col
            }
            if x % 9 == 0 {
                let high = 9 + rand() % (19 + layer * 12);
                for i in 0..high {
                    let rad = (i * 7 / high).saturating_sub(if i % 8 < 2 { 2 } else { 0 });
                    for u in x.saturating_sub(rad)..(x + rad + 1).min(w) {
                        im[(u, y0.saturating_sub(high - i))] = col
                    }
                }
            }
        }
    }
    for x in 0..w {
        let a = ((x as f32 - 120.) / 320.).clamp(0., 1.);
        for y in 0..h {
            let c = im[(x, y)];
            let mix = |v: u8, b: f32| (v as f32 * a + b * (1. - a)) as u8;
            im[(x, y)] = rgb(mix(c.r(), 10.), mix(c.g(), 21.), mix(c.b(), 25.))
        }
    }
    ctx.load_texture("Valley", im, TextureOptions::NEAREST)
}
pub fn picture(ui: &mut Ui, id: TextureId, size: f32) {
    ui.add(egui::Image::new((id, vec2(size, size))).corner_radius((size / 4.) as u8));
}
pub fn panel() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(19, 24, 28, 212))
        .corner_radius(14)
        .inner_margin(20)
        .stroke(Stroke::new(1., LINE))
}
pub fn button(ui: &mut Ui, t: &str, primary: bool) -> bool {
    let b = Button::new(RichText::new(t).font(bold(13.)).color(if primary {
        Color32::from_rgb(3, 31, 26)
    } else {
        FG
    }))
    .corner_radius(8)
    .min_size(vec2(0., 36.));
    ui.add(if primary {
        b.fill(TEAL).stroke(Stroke::NONE)
    } else {
        b
    })
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}
pub fn field(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    ui.add(
        TextEdit::singleline(text)
            .desired_width(f32::INFINITY)
            .hint_text(hint)
            .margin(Margin::symmetric(12, 10)),
    )
}
pub fn chip(ui: &mut Ui, t: &str, selected: bool) -> bool {
    let b = Button::new(
        RichText::new(t)
            .size(13.)
            .color(if selected { TEAL } else { FG }),
    )
    .corner_radius(8)
    .fill(if selected {
        DEEP
    } else {
        Color32::from_rgb(22, 27, 31)
    })
    .stroke(Stroke::new(
        1.,
        if selected {
            Color32::from_rgb(46, 108, 95)
        } else {
            LINE
        },
    ));
    ui.add(b)
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}
pub fn cube(p: &Painter, pos: Pos2, color: Color32) {
    let a = pos + vec2(0., -14.);
    let b = pos + vec2(14., -7.);
    let c = pos + vec2(0., 0.);
    let d = pos + vec2(-14., -7.);
    let (e, f, g) = (b + vec2(0., 15.), c + vec2(0., 15.), d + vec2(0., 15.));
    for (v, t) in [
        (vec![a, b, c, d], 1.),
        (vec![d, c, f, g], 0.75),
        (vec![c, b, e, f], 0.48),
    ] {
        p.add(Shape::convex_polygon(
            v,
            color.gamma_multiply(t),
            Stroke::new(1., PANEL),
        ));
    }
}
pub fn bar(ui: &mut Ui, ratio: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.), Sense::hover());
    ui.painter().rect_filled(r, 3, LINE);
    let mut fill = r;
    fill.set_width(r.width() * ratio.clamp(0., 1.));
    ui.painter().rect_filled(fill, 3, color);
}
