use super::*;
use std::sync::OnceLock;

const GUIDE_JSON: &str = include_str!("../../../../web/guide.json");

fn guide_data() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(GUIDE_JSON).unwrap_or(Value::Null))
}

/// The modal uses zero for "All" and one-based section indices.
pub(super) fn first_flight_section() -> usize {
    guide_data()["sections"]
        .as_array()
        .and_then(|sections| {
            sections
                .iter()
                .position(|section| section["id"] == "first-flight")
        })
        .map_or(0, |index| index + 1)
}

fn accent_color(name: &str) -> Color32 {
    match name {
        "gold" => GOLD,
        "red" => RED,
        "purple" => Color32::from_rgb(183, 148, 244),
        _ => CYAN,
    }
}

impl Interface {
    pub(super) fn guide_modal(&mut self, ctx: &Context) {
        let en = self.en;
        let data = guide_data();
        let screen = ctx.screen_rect();
        let narrow = screen.width() < 640.;
        let margin_vec = if narrow { vec2(12., 16.) } else { vec2(44., 52.) };
        let size = (screen.size() - margin_vec)
            .min(vec2(980., 700.))
            .max(vec2(280., 260.));

        ctx.layer_painter(LayerId::background()).rect_filled(
            screen,
            0.,
            Color32::from_black_alpha(200),
        );

        let mut close = false;
        let window = egui::Window::new("Pilot Handbook")
            .id(Id::new("guide_modal"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(size)
            .title_bar(false)
            .resizable(false)
            .frame(
                Frame::window(&ctx.style())
                    .fill(Color32::from_rgba_unmultiplied(7, 12, 23, 252))
                    .corner_radius(14.)
                    .inner_margin(if narrow {
                        Margin::symmetric(10, 10)
                    } else {
                        Margin::symmetric(22, 18)
                    })
                    .stroke(Stroke::new(1.2_f32, Color32::from_rgb(50, 88, 122))),
            );

        window.show(ctx, |ui| {
            ui.set_min_size(size);
            let top = ui.cursor().top();

            // Header
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.;
                    let title = data[if en { "title_en" } else { "title_tr" }]
                        .as_str()
                        .unwrap_or("WARPBOUND");
                    let sub = data[if en { "subtitle_en" } else { "subtitle_tr" }]
                        .as_str()
                        .unwrap_or("");
                    ui.label(
                        RichText::new(title)
                            .size(18.)
                            .extra_letter_spacing(1.8)
                            .strong()
                            .color(CYAN),
                    );
                    if !sub.is_empty() {
                        ui.label(RichText::new(sub).size(12.5).color(DIM));
                    }
                });
                let mut header_right = |ui: &mut Ui| {
                    if button(ui, tr(en, "Kapat", "Close"), "Esc", WHITE).clicked() {
                        close = true;
                    }
                    if button(ui, tr(en, "EN", "TR"), "", WHITE).clicked() {
                        self.en = !self.en;
                        self.refresh = 0.;
                    }
                };
                if size.x > 560. {
                    ui.with_layout(Layout::right_to_left(Align::Center), &mut header_right);
                } else {
                    header_right(ui);
                }
            });

            ui.add_space(10.);

            let sections = data["sections"].as_array().map(Vec::as_slice).unwrap_or(&[]);

            // Section filter pill strip
            Frame::NONE
                .fill(Color32::from_rgb(11, 18, 31))
                .stroke(Stroke::new(1_f32, Color32::from_rgb(31, 51, 77)))
                .corner_radius(10.)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let render_pills = |ui: &mut Ui| {
                        ui.spacing_mut().item_spacing = vec2(6., 6.);
                        ui.spacing_mut().button_padding = vec2(10., 6.);
                        let all_sel = self.guide_section == 0;
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(tr(en, "Tümü", "All"))
                                        .size(12.5)
                                        .strong()
                                        .color(if all_sel { GOLD } else { Color32::from_rgb(164, 186, 212) }),
                                )
                                .fill(if all_sel {
                                    Color32::from_rgba_unmultiplied(64, 42, 16, 235)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if all_sel {
                                    Stroke::new(1.2_f32, GOLD)
                                } else {
                                    Stroke::new(1_f32, Color32::TRANSPARENT)
                                })
                                .corner_radius(7.),
                            )
                            .clicked()
                        {
                            self.guide_section = 0;
                        }
                        for (idx, sec) in sections.iter().enumerate() {
                            let s_idx = idx + 1;
                            let sel = self.guide_section == s_idx;
                            let col = accent_color(sec["accent"].as_str().unwrap_or("cyan"));
                            let lbl = sec[if en { "title_en" } else { "title_tr" }]
                                .as_str()
                                .unwrap_or("");
                            let short = lbl.split(['&', ':']).next().unwrap_or(lbl).trim();
                            if ui
                                .add(
                                    Button::new(
                                        RichText::new(short)
                                            .size(12.5)
                                            .strong()
                                            .color(if sel { col } else { Color32::from_rgb(164, 186, 212) }),
                                    )
                                    .fill(if sel {
                                        col.gamma_multiply(0.18)
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(if sel {
                                        Stroke::new(1.2_f32, col)
                                    } else {
                                        Stroke::new(1_f32, Color32::TRANSPARENT)
                                    })
                                    .corner_radius(7.),
                                )
                                .clicked()
                            {
                                self.guide_section = s_idx;
                            }
                        }
                    };
                    if size.x < 720. {
                        ScrollArea::horizontal()
                            .id_salt("guide-pills-scroll")
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.horizontal(render_pills);
                            });
                    } else {
                        ui.horizontal_wrapped(render_pills);
                    }
                });

            ui.add_space(10.);

            // Scrollable guide body (leaving space for footer)
            let footer_h = 54.;
            let scroll_h = (size.y - (ui.cursor().top() - top) - footer_h).max(110.);
            ScrollArea::vertical()
                .id_salt(("guide-scroll", self.guide_section))
                .auto_shrink([false, false])
                .max_height(scroll_h)
                .show(ui, |ui| {
                    ui.set_width((ui.available_width() - 12.).max(180.));
                    ui.spacing_mut().item_spacing.y = 12.;
                    for (idx, sec) in sections.iter().enumerate() {
                        if self.guide_section != 0 && self.guide_section != idx + 1 {
                            continue;
                        }
                        let col = accent_color(sec["accent"].as_str().unwrap_or("cyan"));
                        let title = sec[if en { "title_en" } else { "title_tr" }]
                            .as_str()
                            .unwrap_or("");
                        let intro = sec[if en { "intro_en" } else { "intro_tr" }]
                            .as_str()
                            .unwrap_or("");
                        Frame::NONE
                            .fill(Color32::from_rgb(11, 18, 30))
                            .stroke(Stroke::new(1_f32, col.gamma_multiply(0.38)))
                            .corner_radius(10.)
                            .inner_margin(14)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 7.;
                                ui.label(
                                    RichText::new(title)
                                        .size(15.)
                                        .strong()
                                        .color(col),
                                );
                                if !intro.is_empty() {
                                    ui.label(RichText::new(intro).size(12.5).color(DIM));
                                }
                                ui.add_space(2.);
                                if let Some(items) = sec["items"].as_array() {
                                    for item in items {
                                        let k = if en { item["key_en"].as_str() } else { None }
                                            .or_else(|| item["key"].as_str())
                                            .unwrap_or("");
                                        let desc = item[if en { "en" } else { "tr" }]
                                            .as_str()
                                            .unwrap_or("");
                                        if sec["id"] == "what-you-can-do" {
                                            let mut line = egui::text::LayoutJob::default();
                                            line.append(&format!("•  {k}. "), 0., TextFormat {
                                                font_id: FontId::proportional(13.),
                                                color: col,
                                                ..Default::default()
                                            });
                                            line.append(desc, 0., TextFormat {
                                                font_id: FontId::proportional(13.),
                                                color: WHITE,
                                                ..Default::default()
                                            });
                                            ui.label(line);
                                            continue;
                                        }
                                        Frame::NONE
                                            .fill(Color32::from_rgb(16, 25, 40))
                                            .stroke(Stroke::new(1_f32, Color32::from_rgb(35, 53, 78)))
                                            .corner_radius(7.)
                                            .inner_margin(Margin::symmetric(10, 7))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 10.;
                                                    Frame::NONE
                                                        .fill(col.gamma_multiply(0.16))
                                                        .stroke(Stroke::new(1_f32, col.gamma_multiply(0.55)))
                                                        .corner_radius(5.)
                                                        .inner_margin(Margin::symmetric(8, 3))
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new(k)
                                                                    .monospace()
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(col),
                                                            );
                                                        });
                                                    ui.label(RichText::new(desc).size(13.).color(WHITE));
                                                });
                                            });
                                    }
                                }
                            });
                    }
                });

            ui.add_space(8.);
            ui.separator();
            ui.add_space(4.);

            // Footer: "Don't show again" checkbox + Start Flying button
            ui.horizontal_wrapped(|ui| {
                let mut hide = self.guide_dont_show;
                if ui
                    .checkbox(
                        &mut hide,
                        RichText::new(tr(
                            en,
                            "Bu ekranı girişte bir daha gösterme",
                            "Don't show this guide on startup again",
                        ))
                        .size(13.)
                        .color(Color32::from_rgb(188, 206, 228)),
                    )
                    .changed()
                {
                    self.guide_dont_show = hide;
                    if self.net.persistent {
                        storage::write(storage::HIDE_GUIDE, hide.then_some("1"));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            Button::new(
                                RichText::new(tr(en, "Uçuşa Başla ↗", "Start Flying ↗"))
                                    .size(14.)
                                    .strong()
                                    .color(GOLD),
                            )
                            .min_size(vec2(150., 36.))
                            .fill(Color32::from_rgb(59, 42, 27))
                            .stroke(Stroke::new(1.2_f32, GOLD))
                            .corner_radius(8.),
                        )
                        .clicked()
                    {
                        close = true;
                    }
                });
            });
        });

        if close {
            self.guide_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_flight_modal_draws_action_steps_in_each_language() {
        fn collect(shape: &egui::epaint::Shape, labels: &mut String) {
            match shape {
                egui::epaint::Shape::Vec(children) => {
                    for child in children {
                        collect(child, labels);
                    }
                }
                egui::epaint::Shape::Text(text) => {
                    labels.push_str(&text.galley.job.text);
                    labels.push('\n');
                }
                _ => {}
            }
        }

        for (en, delivery, refuel) in [
            (false, "1. İlk yükü teslim et", "5. Yakıt ikmali yap"),
            (true, "1. Deliver your first cargo", "5. Refuel at the station"),
        ] {
            let ctx = Context::default();
            let mut interface = Interface::new(&ctx);
            interface.en = en;
            interface.guide_section = first_flight_section();
            assert_ne!(interface.guide_section, 0);

            let input = || RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
                ..Default::default()
            };
            let _ = ctx.run(input(), |ctx| interface.guide_modal(ctx));
            let frame = ctx.run(input(), |ctx| interface.guide_modal(ctx));
            let mut labels = String::new();
            for clip in frame.shapes {
                collect(&clip.shape, &mut labels);
            }
            assert!(labels.contains(delivery) && labels.contains(refuel), "{labels}");
        }
    }
}
