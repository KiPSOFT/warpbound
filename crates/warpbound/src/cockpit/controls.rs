use super::*;
pub const EDGE: Color32 = Color32::from_rgb(49, 67, 91);
pub fn style(s: &mut Style) {
    s.visuals.window_fill = DARK;
    s.visuals.window_stroke = Stroke::new(1_f32, EDGE);
    s.visuals.window_corner_radius = 12.into();
    s.visuals.window_shadow = Shadow {
        offset: [0, 14],
        blur: 40,
        spread: 4,
        color: Color32::from_black_alpha(185),
    };
    s.visuals.button_frame = true;
    s.visuals.interact_cursor = Some(CursorIcon::PointingHand);
    s.visuals.override_text_color = Some(WHITE);
    s.visuals.selection.bg_fill = Color32::from_rgb(25, 83, 90);
    s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, EDGE);
    for (v, bg, border) in [
        (
            &mut s.visuals.widgets.inactive,
            Color32::from_rgb(20, 32, 50),
            Color32::from_rgb(62, 82, 108),
        ),
        (
            &mut s.visuals.widgets.hovered,
            Color32::from_rgb(32, 55, 77),
            CYAN,
        ),
        (
            &mut s.visuals.widgets.active,
            Color32::from_rgb(13, 65, 75),
            CYAN,
        ),
    ] {
        v.weak_bg_fill = bg;
        v.bg_fill = bg;
        v.bg_stroke = Stroke::new(1_f32, border);
        v.corner_radius = 6.into();
        v.expansion = 0.;
    }
    s.spacing.button_padding = vec2(13., 8.);
    s.spacing.interact_size.y = 32.;
    s.spacing.item_spacing = vec2(8., 6.);
    s.text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    s.text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
}
pub fn button(ui: &mut Ui, label: &str, key: &str, tint: Color32) -> Response {
    sized_button(ui, label, key, tint, 0., true)
}
pub fn sized_button(
    ui: &mut Ui,
    label: &str,
    key: &str,
    tint: Color32,
    width: f32,
    enabled: bool,
) -> Response {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        label,
        0.,
        TextFormat {
            font_id: FontId::proportional(if width > 0. { 11.5 } else { 14. }),
            color: tint,
            ..Default::default()
        },
    );
    let narrow = ui.ctx().screen_rect().width() < 720.;
    if !key.is_empty() && !narrow {
        job.append(
            &format!(" {key} "),
            10.,
            TextFormat {
                font_id: FontId::monospace(12.),
                color: WHITE,
                background: Color32::from_black_alpha(90),
                valign: Align::Center,
                ..Default::default()
            },
        );
    }
    let mut btn = Button::new(job);
    if tint != WHITE {
        let bg = if tint == GOLD {
            Color32::from_rgb(59, 42, 27)
        } else if tint == RED {
            Color32::from_rgb(67, 24, 36)
        } else {
            Color32::from_rgb(13, 51, 61)
        };
        btn = btn
            .fill(bg)
            .stroke(Stroke::new(1_f32, tint.gamma_multiply(0.7)));
    }
    let min_h = if width > 0. {
        if narrow { 28. } else { 24. }
    } else if narrow {
        36_f32.max(ui.spacing().interact_size.y)
    } else {
        32_f32.max(ui.spacing().interact_size.y)
    };
    let response = ui
        .scope(|ui| {
            if width > 0. {
                ui.spacing_mut().button_padding = vec2(6., if narrow { 5. } else { 4. });
                ui.spacing_mut().interact_size.y = min_h;
            } else if narrow {
                ui.spacing_mut().interact_size.y = min_h;
            }
            ui.add_enabled(
                enabled,
                btn.min_size(vec2(width, min_h))
                    .wrap_mode(TextWrapMode::Extend),
            )
        })
        .inner;
    if response.hovered() || response.has_focus() || response.is_pointer_button_down_on() {
        let pressed = response.is_pointer_button_down_on();
        ui.painter().rect(
            response.rect,
            6.,
            tint.gamma_multiply(if pressed { 0.23 } else { 0.09 }),
            Stroke::new(1_f32, tint),
            StrokeKind::Inside,
        );
    }
    response
}
