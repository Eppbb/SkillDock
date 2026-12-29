use crate::Settings;
use eframe::egui::*;

pub fn fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    for (name, data) in [
        (
            "regular",
            include_bytes!("../fonts/JetBrainsMonoNL-Regular.ttf").as_slice(),
        ),
        (
            "medium",
            include_bytes!("../fonts/JetBrainsMonoNL-Medium.ttf").as_slice(),
        ),
        (
            "bold",
            include_bytes!("../fonts/JetBrainsMonoNL-Bold.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    for family in [FontFamily::Monospace, FontFamily::Proportional] {
        fonts.families.insert(family, vec!["regular".into()]);
    }
    ctx.set_fonts(fonts);
}
pub fn apply(ctx: &Context, s: &Settings) {
    let dark = if s.system {
        ctx.system_theme().unwrap_or(Theme::Dark) == Theme::Dark
    } else {
        s.dark
    };
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let (ink, paper, soft, hover) = if dark {
        (Color32::WHITE, Color32::BLACK, 34, 64)
    } else {
        (Color32::BLACK, Color32::WHITE, 238, 208)
    };
    v.panel_fill = paper;
    v.window_fill = paper;
    v.extreme_bg_color = Color32::from_gray(soft);
    v.faint_bg_color = Color32::from_gray(soft);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.window_corner_radius = 0.into();
    v.selection.bg_fill = ink;
    v.selection.stroke = Stroke::new(1_f32, paper);
    v.override_text_color = None;
    let line = Stroke::new(1_f32, Color32::from_gray(136));
    v.window_stroke = line;
    for (i, w) in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ]
    .into_iter()
    .enumerate()
    {
        w.bg_fill = Color32::from_gray(if i >= 2 { hover } else { soft });
        w.weak_bg_fill = w.bg_fill;
        w.fg_stroke = Stroke::new(1_f32, ink);
        w.bg_stroke = if i >= 2 { w.fg_stroke } else { line };
        w.corner_radius = 2.into();
        w.expansion = 0.;
    }
    ctx.style_mut(|style| {
        style.visuals = v;
        style.animation_time = if s.reduce_motion { 0. } else { 0.16 };
        style.spacing.item_spacing = vec2(8., 8.);
        style.spacing.button_padding = vec2(8., 4.);
        style.spacing.interact_size.y = 28.;
        style.wrap_mode = Some(TextWrapMode::Wrap);
        for (t, size, name) in [
            (TextStyle::Small, 12., "medium"),
            (TextStyle::Heading, 20., "bold"),
            (TextStyle::Body, 13., "regular"),
            (TextStyle::Monospace, 13., "regular"),
            (TextStyle::Button, 14., "medium"),
        ] {
            style
                .text_styles
                .insert(t, FontId::new(size, FontFamily::Name(name.into())));
        }
    });
}
pub fn primary(ui: &mut Ui, label: &str) -> bool {
    let v = ui.visuals();
    ui.add(Button::new(RichText::new(label).color(v.panel_fill)).fill(v.text_color()))
        .clicked()
}
pub fn section(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    if ui.cursor().top() > ui.min_rect().top() + 8. {
        ui.separator();
    }
    ui.add_space(4.);
    ui.vertical(body);
}
pub fn nav(ui: &mut Ui, label: &str, active: bool) -> bool {
    let v = ui.visuals();
    let (bg, fg) = if active {
        (v.text_color(), v.panel_fill)
    } else {
        (Color32::TRANSPARENT, v.text_color())
    };
    let response = ui.add(
        Button::new(RichText::new(label).color(fg))
            .fill(bg)
            .stroke(Stroke::NONE)
            .min_size(vec2(ui.available_width(), 36.))
            .corner_radius(2.),
    );
    if response.has_focus() || response.hovered() {
        ui.painter()
            .rect_stroke(response.rect, 2, Stroke::new(1_f32, fg), StrokeKind::Inside);
    }
    response.clicked()
}
pub fn transition(ui: &mut Ui, id: Id, reduce: bool) {
    if reduce {
        return;
    }
    let now = ui.input(|i| i.time);
    let start = ui.data_mut(|d| *d.get_temp_mut_or_insert_with::<f64>(id, || now));
    let t = ((now - start) / 0.16).clamp(0., 1.) as f32;
    if t < 1. {
        ui.multiply_opacity(1. - (1. - t).powi(3));
        ui.ctx().request_repaint();
    }
}

pub fn progress_fraction(ui: &Ui, completed: usize, total: usize, reduce: bool) -> f32 {
    let value = (completed as f32 / total as f32).min(1.);
    if reduce {
        return value;
    }
    let id = ui.id().with(("progress", total));
    let now = ui.input(|i| i.time);
    let (from, to, start) = ui.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with::<(f32, f32, f64)>(id, || (0., value, now));
        if state.1 != value {
            let t = ((now - state.2) / 0.16).clamp(0., 1.) as f32;
            let previous = lerp(state.0..=state.1, 1. - (1. - t).powi(3));
            *state = (previous.min(value), value, now);
        }
        *state
    });
    let t = ((now - start) / 0.16).clamp(0., 1.) as f32;
    if t < 1. {
        ui.ctx().request_repaint();
    }
    lerp(from..=to, 1. - (1. - t).powi(3))
}
