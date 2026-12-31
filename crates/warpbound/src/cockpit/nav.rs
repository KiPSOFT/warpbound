use super::*;
pub(super) mod board_route;
pub(super) mod frontier;
mod galaxy;
pub(super) mod kragor_campaign;
mod piracy;
pub(super) mod services;
use controls::EDGE;

const NAV_TOUCH: f32 = 44.;

fn tight_screen(screen: Rect) -> bool {
    screen.width() < 720. || screen.height() < 480.
}

fn touch_panel(ui: &Ui) -> bool {
    ui.spacing().interact_size.y >= NAV_TOUCH || tight_screen(ui.ctx().screen_rect())
}

pub(super) fn panel_button(ui: &mut Ui, label: &str, key: &str, tint: Color32,
    width: f32, enabled: bool) -> Response {
    if !touch_panel(ui) {
        return controls::sized_button(ui, label, key, tint, width, enabled);
    }
    let bg = if tint == GOLD { Color32::from_rgb(59, 42, 27) }
        else if tint == RED { Color32::from_rgb(67, 24, 36) }
        else { Color32::from_rgb(13, 42, 53) };
    ui.add_enabled(enabled, Button::new(RichText::new(label).size(13.).color(tint))
        .fill(bg)
        .stroke(Stroke::new(1_f32, tint.gamma_multiply(0.7)))
        .min_size(vec2(width.max(NAV_TOUCH).min(ui.max_rect().width().max(NAV_TOUCH)), NAV_TOUCH))
        .wrap_mode(TextWrapMode::Wrap))
}

#[derive(Clone, Copy)]
enum NavIcon {
    Close,
    Guide,
    Sound(bool),
    Music(bool),
    Voice(bool),
    Undock,
}

fn nav_icon_button(ui: &mut Ui, icon: NavIcon, tint: Color32, tip: &str, touch: bool) -> bool {
    let size = if touch { Vec2::splat(NAV_TOUCH) } else { vec2(34.,32.) };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button,true,tip));
    let hovered = resp.hovered() || resp.has_focus() || resp.is_pointer_button_down_on();
    let bg = if hovered {
        tint.gamma_multiply(0.22)
    } else {
        Color32::from_rgb(14, 24, 38)
    };
    let border = if hovered {
        tint
    } else {
        tint.gamma_multiply(0.62)
    };
    let p = ui.painter();
    p.rect(rect, 7., bg, Stroke::new(1.2_f32, border), StrokeKind::Inside);
    let c = rect.center();
    let st = Stroke::new(1.85_f32, tint);
    match icon {
        NavIcon::Close => {
            let d = 5.2;
            p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], st);
            p.line_segment([c + vec2(d, -d), c + vec2(-d, d)], st);
        }
        NavIcon::Guide => {
            let body = Rect::from_center_size(c, vec2(12.,14.));
            p.rect_stroke(body, 2.2, st, StrokeKind::Inside);
            p.vline(c.x - 2.3, (c.y - 5.)..=(c.y + 5.), st);
            for dy in [-2.6, 0.7, 3.5] {
                p.line_segment([c + vec2(0.3,dy),c + vec2(3.4,dy)],st);
            }
        }
        NavIcon::Sound(on) => {
            let spk = vec![
                c + vec2(-6.5, -2.5),
                c + vec2(-3.2, -2.5),
                c + vec2(0.8, -6.2),
                c + vec2(0.8, 6.2),
                c + vec2(-3.2, 2.5),
                c + vec2(-6.5, 2.5),
            ];
            p.add(Shape::convex_polygon(spk, tint, Stroke::NONE));
            if on {
                p.line_segment([c + vec2(3.4, -3.2), c + vec2(4.6, 0.)], st);
                p.line_segment([c + vec2(4.6, 0.), c + vec2(3.4, 3.2)], st);
                p.line_segment([c + vec2(5.8, -5.4), c + vec2(7.4, 0.)], st);
                p.line_segment([c + vec2(7.4, 0.), c + vec2(5.8, 5.4)], st);
            } else {
                p.line_segment(
                    [c + vec2(-7., 6.5), c + vec2(7., -6.5)],
                    Stroke::new(2.0_f32, RED),
                );
            }
        }
        NavIcon::Music(on) => {
            p.circle_filled(c + vec2(-3.8, 4.2), 2.5, tint);
            p.circle_filled(c + vec2(3.2, 2.8), 2.5, tint);
            p.line_segment([c + vec2(-1.6, 4.2), c + vec2(-1.6, -4.8)], st);
            p.line_segment([c + vec2(5.4, 2.8), c + vec2(5.4, -6.2)], st);
            p.line_segment(
                [c + vec2(-1.6, -4.8), c + vec2(5.4, -6.2)],
                Stroke::new(2.4_f32, tint),
            );
            if !on {
                p.line_segment(
                    [c + vec2(-7., 6.5), c + vec2(7., -6.5)],
                    Stroke::new(2.0_f32, RED),
                );
            }
        }
        NavIcon::Voice(on) => {
            for (dx, h) in [(-5.4_f32, 4.5_f32), (-1.8, 9.5), (1.8, 12.0), (5.4, 6.5)] {
                p.line_segment(
                    [c + vec2(dx, -h * 0.5), c + vec2(dx, h * 0.5)],
                    Stroke::new(2.1_f32, tint),
                );
            }
            if !on {
                p.line_segment(
                    [c + vec2(-7., 6.5), c + vec2(7., -6.5)],
                    Stroke::new(2.0_f32, RED),
                );
            }
        }
        NavIcon::Undock => {
            p.line_segment([c + vec2(0., 5.2), c + vec2(0., -5.6)], st);
            p.line_segment([c + vec2(-4.4, -1.2), c + vec2(0., -5.8)], st);
            p.line_segment([c + vec2(4.4, -1.2), c + vec2(0., -5.8)], st);
            p.line_segment([c + vec2(-6.2, 6.4), c + vec2(6.2, 6.4)], st);
        }
    }
    resp.on_hover_text(tip).clicked()
}
fn compact_tabs(ui: &mut Ui, current: &mut usize, en: bool) {
    const LABELS: [(&str,&str);8] = [
        ("Sistem", "System"), ("Yıldız", "Stars"), ("Görevler", "Missions"),
        ("Ticaret", "Trade"), ("Tersane", "Shipyard"), ("Keşif", "Explore"),
        ("İkmal", "Services"), ("İletişim", "Comms"),
    ];
    let gap = 4.;
    let cols = if ui.available_width() >= 620. { 8 } else { 4 };
    let width = ((ui.available_width() - (cols - 1) as f32 * gap) / cols as f32).floor();
    for (row, labels) in LABELS.chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.spacing_mut().button_padding = vec2(1.,4.);
            for (column, (tr_label,en_label)) in labels.iter().enumerate() {
                let index = row * cols + column;
                let selected = index == *current;
                let button = Button::new(RichText::new(tr(en,tr_label,en_label)).strong()
                    .size(12.).color(if selected { GOLD } else { WHITE }))
                    .fill(if selected { Color32::from_rgb(64,42,16) } else { Color32::from_rgb(15,28,43) })
                    .stroke(Stroke::new(1_f32,if selected { GOLD } else { EDGE }))
                    .corner_radius(7.)
                    .wrap_mode(TextWrapMode::Wrap);
                let response = ui.add_sized([width,NAV_TOUCH],button);
                if response.clicked() { *current = index; }
            }
        });
    }
}

fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn name(v: &Value) -> &str {
    v["name"].as_str().unwrap_or("—")
}
fn name_localized(v: &Value, en: bool) -> &str {
    if en {
        v["name_en"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| v["name"].as_str())
            .unwrap_or("—")
    } else {
        v["name"].as_str().unwrap_or("—")
    }
}
impl Interface {
    pub(super) fn navigation(&mut self, ctx: &Context, s: &Simulation) -> Option<Value> {
        let en = self.en;
        let d = &self.snapshot;
        let mut command = None;
        let mut close = false;
        let screen = ctx.screen_rect();
        let compact = self.touch_ui || tight_screen(screen);
        // fixed_size is the inner rectangle. Leave space for the frame on both
        // sides as well as a bezel, otherwise the modal clips on small phones.
        let margin_vec = if compact { vec2(30., 26.) } else { vec2(48., 56.) };
        let size = (screen.size() - margin_vec)
            .min(vec2(1100., 760.))
            .max(if compact { Vec2::ZERO } else { vec2(280.,220.) });
        ctx.layer_painter(LayerId::background()).rect_filled(
            screen,
            0.,
            Color32::from_black_alpha(192),
        );
        let docked = s.pilot.docked_station_id.is_some();
        let at_site = frontier::docked_site(s).is_some();
        let window = egui::Window::new("Warpbound")
            .id("nav".into())
            .fixed_size(size)
            .movable(!compact)
            .title_bar(false)
            .resizable(false)
            .frame(
                Frame::window(&ctx.style())
                    .fill(Color32::from_rgba_unmultiplied(7, 12, 23, 250))
                    .corner_radius(14.)
                    .inner_margin(if compact {
                        Margin::symmetric(9, 8)
                    } else {
                        Margin::symmetric(22, 18)
                    })
                    .stroke(Stroke::new(1.2_f32, Color32::from_rgb(42, 68, 98))),
            );
        let window = if compact {
            window.fixed_pos(screen.min + vec2(5.,4.))
        } else {
            window.anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        };
        window.show(ctx, |ui| {
            ui.set_min_size(size);
            if compact && !tight_screen(screen) {
                // For a touch tablet even a roomy viewport still uses panel targets.
                ui.spacing_mut().interact_size.y = NAV_TOUCH;
            }
            let top = ui.cursor().top();
            let pill = |ui: &mut Ui, txt: String, col: Color32, bg: Color32| {
                Frame::NONE
                    .fill(bg)
                    .stroke(Stroke::new(1_f32, col.gamma_multiply(0.42)))
                    .corner_radius(6.)
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new(txt).size(11.5).strong().color(col));
                    });
            };
            let mut actions = |ui: &mut Ui, close: &mut bool| {
                ui.spacing_mut().item_spacing.x = 6.;
                if (!compact || size.x >= 520.) && nav_icon_button(
                    ui, NavIcon::Close, WHITE,
                    tr(en, "Kokpite Dön (Esc)", "Back to Cockpit (Esc)"), compact,
                ) { *close = true; }
                if nav_icon_button(
                    ui,
                    NavIcon::Guide,
                    GOLD,
                    tr(en, "Nasıl Oynanır / Pilot El Kitabı", "How to Play / Pilot Handbook"),
                    compact,
                ) {
                    self.guide_open = true;
                }
                let sound_tip = if self.muted {
                    tr(en, "Ses: Kapalı — Açmak için tıkla (U)", "Sound: Off — Click to unmute (U)")
                } else {
                    tr(en, "Ses: Açık — Kapatmak için tıkla (U)", "Sound: On — Click to mute (U)")
                };
                if nav_icon_button(
                    ui,
                    NavIcon::Sound(!self.muted),
                    if self.muted { RED } else { CYAN },
                    sound_tip,
                    compact,
                ) {
                    self.muted = !self.muted;
                }
                let music_tip = if self.music_off {
                    tr(en, "Müzik: Kapalı — Açmak için tıkla (J)", "Music: Off — Click to enable (J)")
                } else {
                    tr(en, "Müzik: Açık — Kapatmak için tıkla (J)", "Music: On — Click to mute (J)")
                };
                if nav_icon_button(
                    ui,
                    NavIcon::Music(!self.music_off),
                    if self.music_off { DIM } else { CYAN },
                    music_tip,
                    compact,
                ) {
                    self.music_off = !self.music_off;
                }
                let tts_tip = if self.tts_off {
                    tr(
                        en,
                        "Sesli Asistan: Kapalı — Açmak için tıkla (K)",
                        "Voice Assistant: Off — Click to enable (K)",
                    )
                } else {
                    tr(
                        en,
                        "Sesli Asistan: Açık — Kapatmak için tıkla (K)",
                        "Voice Assistant: On — Click to disable (K)",
                    )
                };
                if nav_icon_button(
                    ui,
                    NavIcon::Voice(!self.tts_off),
                    if self.tts_off { DIM } else { CYAN },
                    tts_tip,
                    compact,
                ) {
                    self.tts_off = !self.tts_off;
                    storage::write(storage::TTS, Some(if self.tts_off { "0" } else { "1" }));
                    if !self.tts_off && !self.muted {
                        self.tts_ping =
                            Some(("Sesli asistan aktif.", "Voice assistant online."));
                    }
                }
                if docked
                    && nav_icon_button(
                        ui,
                        NavIcon::Undock,
                        Color32::from_rgb(86, 224, 152),
                        tr(en, "İstasyondan Ayrıl", "Undock from Station"),
                        compact,
                    )
                {
                    command = Some(json!({"cmd":"undock"}));
                }
            };
            if size.x >= 520. {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr(en, "SEYRÜSEFER MERKEZİ", "NAVIGATION CENTER"))
                            .size(if compact { 16. } else { 18.5 })
                            .extra_letter_spacing(if compact { 0.8 } else { 2.4 })
                            .strong()
                            .color(WHITE),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| actions(ui, &mut close));
                });
            } else if compact {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr(en,"SEYRÜSEFER","NAVIGATION"))
                            .size(16.).strong().color(WHITE));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if nav_icon_button(ui, NavIcon::Close, WHITE,
                                tr(en,"Kokpite Dön","Back to Cockpit"), true) { close = true; }
                        });
                    });
                });
                ui.horizontal_wrapped(|ui| actions(ui, &mut close));
            } else {
                ui.label(RichText::new(tr(en, "SEYRÜSEFER MERKEZİ", "NAVIGATION CENTER"))
                    .size(17.).extra_letter_spacing(2.0).strong().color(WHITE));
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| actions(ui, &mut close));
            }
            ui.add_space(6.);
            if !compact { ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6., 6.);
                pill(
                    ui,
                    d["system_name"].as_str().unwrap_or("—").to_string(),
                    CYAN,
                    Color32::from_rgb(13, 35, 48),
                );
                pill(
                    ui,
                    if docked {
                        if at_site {
                            tr(en, "ŞANTİYEDE", "AT CONSTRUCTION SITE").into()
                        } else {
                            tr(en, "LİMANDA", "DOCKED").into()
                        }
                    } else {
                        tr(en, "SERBEST UÇUŞ", "FREE FLIGHT").into()
                    },
                    if at_site {
                        GOLD
                    } else if docked {
                        Color32::from_rgb(86, 224, 152)
                    } else {
                        GOLD
                    },
                    Color32::from_rgb(18, 28, 42),
                );
                pill(
                    ui,
                    format!(
                        "{} {:.0}/{:.0}",
                        tr(en, "Yakıt", "Fuel"),
                        s.pilot.fuel,
                        d["max_fuel"].as_f64().unwrap_or_default()
                    ),
                    WHITE,
                    Color32::from_rgb(18, 28, 42),
                );
                pill(
                    ui,
                    format!(
                        "Warp {:.1} {}",
                        d["warp_range"].as_f64().unwrap_or_default(),
                        tr(en, "IY", "LY")
                    ),
                    Color32::from_rgb(168, 198, 240),
                    Color32::from_rgb(18, 28, 42),
                );
                pill(
                    ui,
                    services::money(s.pilot.credits),
                    GOLD,
                    Color32::from_rgb(42, 31, 16),
                );
                let (r_icon, r_title) = account::rank_badge(s, &self.net, en);
                pill(
                    ui,
                    format!("{r_icon} {r_title}"),
                    Color32::from_rgb(206, 172, 255),
                    Color32::from_rgb(38, 22, 62),
                );
            }); }
            ui.add_space(if compact { 5. } else { 10. });
            Frame::NONE
                .fill(Color32::from_rgb(11, 18, 31))
                .stroke(Stroke::new(1_f32, Color32::from_rgb(31, 51, 77)))
                .corner_radius(10.)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if compact {
                        compact_tabs(ui, &mut self.tab, en);
                        return;
                    }
                    let render_tabs = |ui: &mut Ui| {
                        ui.spacing_mut().item_spacing = vec2(6., 6.);
                        ui.spacing_mut().button_padding = vec2(12., 7.);
                        for (i, (t, e)) in [
                            ("Sistem Haritası", "System Map"),
                            ("Yıldız Haritası", "Star Map"),
                            ("Görevler", "Missions"),
                            ("Ticaret", "Trade"),
                            ("Tersane", "Shipyard"),
                            ("Keşif", "Exploration"),
                            ("İkmal", "Services"),
                            ("İletişim & Evren", "Comms & Galaxy"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            let title = tr(en, t, e);
                            let selected = self.tab == i;
                            let resp = ui.add(
                                Button::new(
                                    RichText::new(title)
                                        .size(13.)
                                        .strong()
                                        .color(if selected { GOLD } else { Color32::from_rgb(164, 186, 212) }),
                                )
                                .fill(if selected {
                                    Color32::from_rgba_unmultiplied(64, 42, 16, 235)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(if selected {
                                    Stroke::new(1.2_f32, GOLD)
                                } else {
                                    Stroke::new(1_f32, Color32::TRANSPARENT)
                                })
                                .corner_radius(7.),
                            );
                            if resp.hovered() && !selected {
                                ui.painter()
                                    .rect_filled(resp.rect, 7., CYAN.gamma_multiply(0.12));
                            }
                            if resp.clicked() {
                                self.tab = i;
                            }
                        }
                    };
                    if size.x < 720. {
                        ScrollArea::horizontal()
                            .id_salt("nav-tabs-scroll")
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.horizontal(render_tabs);
                            });
                    } else {
                        ui.horizontal_wrapped(render_tabs);
                    }
                });
            ui.add_space(8.);
            if self.until > s.time_sec && !self.toast.is_empty() {
                Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(18, 36, 52, 230))
                    .stroke(Stroke::new(1_f32, GOLD.gamma_multiply(0.8)))
                    .corner_radius(8.)
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width()).max(1.));
                        ui.colored_label(GOLD, &self.toast);
                    });
                ui.add_space(6.);
            }
            let height = (size.y - (ui.cursor().top() - top) - 4.).max(if compact { 26. } else { 80. });
            let kragor_campaign = self.net.data["kragor_campaign"].clone();
            let split = !compact && self.tab <= 1 && size.x >= 780. && height >= 300.;
            let stars = self.tab == 1;
            let mut list = |ui: &mut Ui| {
                let scroll = ScrollArea::vertical()
                    .id_salt(self.tab)
                    .auto_shrink([false, false])
                    .max_height(height);
                scroll.show(ui, |ui| {
                    ui.set_width((ui.available_width() - if compact { 5. } else { 13. }).max(150.));
                    ui.spacing_mut().item_spacing = vec2(8., 8.);
                    if compact {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                        let state = if at_site { tr(en,"Şantiyede","Construction site") }
                            else if docked { tr(en,"Limanda","Docked") }
                            else { tr(en,"Serbest uçuş","Free flight") };
                        ui.label(RichText::new(format!("{} · {state} · {} {:.0}/{:.0}",
                            d["system_name"].as_str().unwrap_or("—"),tr(en,"Yakıt","Fuel"),
                            s.pilot.fuel,d["max_fuel"].as_f64().unwrap_or_default()))
                            .color(DIM).size(12.));
                    }
                    if frontier::docked_status(ui, s, &self.net, en, self.tab != 2) {
                        self.tab = 2;
                    }
                    if self.tab == 2 && !at_site {
                        if let Some(id) = self.board_project.as_deref() {
                            let mut dismiss = false;
                            let route = board_route::card(
                                ui, s, &self.net.data["station_projects"], id, en,
                                self.net.online(), &mut dismiss,
                            );
                            if dismiss {
                                self.board_project = None;
                            }
                            if route.is_some() {
                                command = route;
                                return;
                            }
                        }
                    }
                    if let Some(cmd) = tab_contents(
                        ui,
                        s,
                        d,
                        self.tab,
                        en,
                        &self.ships,
                        &mut close,
                        split,
                        &mut self.net,
                    ) {
                        command = Some(cmd);
                    }
                });
            };
            if split {
                ui.horizontal_top(|ui| {
                    let width = (size.x * 0.51).round();
                    ui.allocate_ui_with_layout(
                        vec2(width, height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            chart(ui, d, &kragor_campaign, stars, vec2(width, height), en);
                        },
                    );
                    ui.add_space(12.);
                    ui.vertical(&mut list);
                });
            } else {
                list(ui);
            }
        });
        if close {
            self.menu = false;
        }
        command
    }
}
fn tab_contents(
    ui: &mut Ui,
    s: &Simulation,
    d: &Value,
    tab: usize,
    en: bool,
    ships: &std::collections::HashMap<&'static str, TextureHandle>,
    close: &mut bool,
    split: bool,
    net: &mut network::Network,
) -> Option<Value> {
    let mut command = None;
    match tab {
        0 | 1 => {
            let Some(sys) = rows(&d["systems"])
                .iter()
                .find(|v| v["id"] == d["system_id"])
            else {
                return None;
            };
            let stars = tab == 1;
            let objects = chart_objects(d, sys, stars);
            if !split {
                let h = if touch_panel(ui) && ui.ctx().screen_rect().height() < 480. {
                    (ui.ctx().screen_rect().height() * 0.40).clamp(125.,190.)
                } else { 230. };
                chart(ui, d, &net.data["kragor_campaign"], stars, vec2(ui.available_width(), h), en);
            }
            services::card(ui, |ui| {
                services::title(
                    ui,
                    if stars {
                        tr(en, "YILDIZ SİSTEMLERİ", "STAR SYSTEMS")
                    } else {
                        tr(en, "SİSTEM HEDEFLERİ", "SYSTEM TARGETS")
                    },
                );
                for (v, kind) in objects {
                    if stars && v["id"] == d["system_id"] {
                        continue;
                    }
                    let selected = v["id"] == d["target_id"];
                    let site = v["under_construction"] == true;
                    services::row(
                        ui,
                        if stars { 98. } else { 166. },
                        |ui| {
                            let name = name_localized(v, en);
                            ui.label(RichText::new(name.strip_prefix("🏗️ ").unwrap_or(name)).size(13.).strong().color(if stars {
                                object_color(v)
                            } else if selected || site {
                                GOLD
                            } else {
                                WHITE
                            }));
                            let detail = if stars {
                                format!(
                                    "{:.1} {} {}",
                                    v["distance_ly"].as_f64().unwrap_or_default(),
                                    tr(en, "IY", "LY"),
                                    if v["distance_ly"].as_f64() > d["warp_range"].as_f64() {
                                        tr(en, "· Menzil Dışı", "· Out of range")
                                    } else {
                                        ""
                                    }
                                )
                            } else {
                                format!(
                                    "{:.2} km  {}",
                                    v["dist_m"].as_f64().unwrap_or_default() / 1000.,
                                    if site {
                                        tr(en, "· Şantiye", "· Construction site")
                                    } else if en {
                                        ""
                                    } else {
                                        v["desc"].as_str().unwrap_or("")
                                    }
                                )
                            };
                            ui.label(RichText::new(detail).size(12.).color(DIM));
                            if kind=="stations" {
                                if let Some((cap,free))=v["id"].as_str().and_then(|id|s.hangar_availability(id)) {
                                    let label=if free==0 {
                                        tr(en,"Hangar dolu","Hangar full").to_owned()
                                    } else {
                                        format!("{}: {free}/{cap}",tr(en,"Boş hangar yeri","Free berths"))
                                    };
                                    ui.label(RichText::new(label).size(12.).color(if free==0 {RED} else {CYAN}));
                                }
                            }
                        },
                        |ui| {
                            if !stars
                                && panel_button(
                                    ui,
                                    if selected {
                                        tr(en, "Seçili", "Selected")
                                    } else {
                                        tr(en, "Kilitle", "Lock")
                                    },
                                    "",
                                    if selected { GOLD } else { WHITE },
                                    64.,
                                    true,
                                )
                                .clicked()
                            {
                                command = Some(json!({"cmd":"select_target","id":v["id"]}));
                            }
                            if stars && v["unlocked"] != true {
                                ui.colored_label(RED, tr(en, "Kilitli", "Locked"));
                                return;
                            }
                            let mut route =
                                json!({"cmd":"start_autopilot","system_id":d["system_id"]});
                            if stars {
                                route["system_id"] = v["id"].clone();
                            } else {
                                route[if kind == "stations" {
                                    "station_id"
                                } else {
                                    "body_id"
                                }] = v["id"].clone();
                            }
                            let preview = yorunge_core::flight::preview_route(
                                &s.universe,
                                &s.pilot.system_id,
                                s.pilot.pos,
                                &s.pilot.ship,
                                s.pilot.fuel,
                                route["system_id"].as_str().unwrap_or_default(),
                                route["station_id"].as_str(),
                                route["body_id"].as_str(),
                            );

                            let hint = if let Some(err) = preview.error {
                                if en {
                                    english::message(&err)
                                } else {
                                    err
                                }
                            } else {
                                format!(
                                    "{:.0} s · {:.1} {}",
                                    preview.estimated_sec,
                                    preview.fuel_cost,
                                    tr(en, "yakıt", "fuel")
                                )
                            };
                            if selected && !preview.can_start {
                                ui.add(Label::new(RichText::new(&hint).size(11.).color(RED)).wrap());
                            }
                            if panel_button(
                                ui,
                                if stars {
                                    tr(en, "Warp Rotası", "Warp Route")
                                } else {
                                    tr(en, "Otopilotu başlat", "Start autopilot")
                                },
                                "",
                                GOLD,
                                if stars { 98. } else { 95. },
                                preview.can_start && !net.autopilot_pending(),
                            )
                            .on_hover_text(&hint)
                            .on_disabled_hover_text(hint)
                            .clicked()
                            {
                                command = Some(route);
                            }
                        },
                    );
                }
            });
        }
        2 => {
            let project_command = frontier::projects(ui, s, net, en);
            if frontier::docked_site(s).is_some() {
                return project_command;
            }
            let history: Vec<_> = rows(&net.data["completed_missions"])
                .iter()
                .rev()
                .map(|v| {
                    (
                        format!(
                            "{} · {}",
                            v["pilot_name"].as_str().unwrap_or_default(),
                            v["title"].as_str().unwrap_or_default()
                        ),
                        v["reward"].as_i64().unwrap_or_default(),
                    )
                })
                .collect();
            command = services::missions(
                ui,
                d,
                en,
                if net.online() {
                    &history
                } else {
                    &s.completed_missions
                },
            ).or(project_command);
        }
        3 => command = services::trade(ui, s, d, en),
        4 => command = services::shipyard(ui, s, d, en, ships),
        5 => {
            let campaign_command = kragor_campaign::show(ui, s, net, en);
            piracy::contacts(ui, s, net, en);
            let naming_command = frontier::name_planets(ui, d, net, en);
            command = services::explore(
                ui,
                s,
                d,
                en,
                close,
                &net.data["pending_system_proposals"],
                net.delivering(),
            ).or(naming_command).or(campaign_command)
        }
        6 => command = services::refuel(ui, s, d, en, frontier::founder_perk(net, s)),
        _ => command = services::comms(ui, d, en, net),
    }
    command
}

fn object_color(v: &Value) -> Color32 {
    v["sun_color"]
        .as_str()
        .or(v["color"].as_str())
        .and_then(|c| Color32::from_hex(c).ok())
        .unwrap_or(DIM)
}
// Feed both the drawn map and its navigation target list from the same
// filtered objects (including the calculation of orbit rings and map bounds).
fn chart_objects<'a>(d: &'a Value, sys: &'a Value, stars: bool) -> Vec<(&'a Value, &'static str)> {
    if stars {
        return rows(&d["systems"]).iter().map(|v| (v, "system")).collect();
    }
    ["stations", "bodies"]
        .into_iter()
        .flat_map(|kind| {
            rows(&sys[kind])
                .iter()
                .filter(move |v| kind != "bodies" || v["hidden_from_chart"] != true)
                .map(move |v| (v, kind))
        })
        .collect()
}

fn chart(ui: &mut Ui, d: &Value, campaign: &Value, stars: bool, size: Vec2, en: bool) {
    if stars {
        galaxy::draw(ui, d, campaign, size, en);
        return;
    }
    let Some(sys) = rows(&d["systems"])
        .iter()
        .find(|v| v["id"] == d["system_id"])
    else {
        return;
    };

    let objects = chart_objects(d, sys, false);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 8., Color32::from_rgb(9, 13, 18));
    p.rect_stroke(r, 8., Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let grid = Stroke::new(1_f32, CYAN.gamma_multiply(0.075));
    for i in 1..(r.width() / 42.).ceil() as i32 {
        p.vline(r.left() + 42. * i as f32, r.y_range(), grid);
    }
    for i in 1..(r.height() / 42.).ceil() as i32 {
        p.hline(r.x_range(), r.top() + 42. * i as f32, grid);
    }
    let r = r.shrink2(vec2(10., 22.));
    let coords = |v: &Value| {
        vec2(
            v["x"].as_f64().unwrap_or_default() as f32,
            -v["z"].as_f64().unwrap_or_default() as f32,
        )
    };
    let ship = vec2(
        d["pos"][0].as_f64().unwrap_or_default() as f32,
        -d["pos"][2].as_f64().unwrap_or_default() as f32,
    );
    let mut bounds = Rect::NOTHING;
    for (v, _) in &objects {
        bounds.extend_with(coords(v).to_pos2());
    }
    bounds.extend_with(ship.to_pos2());
    let scale =
        0.78 * (r.width() / bounds.width().max(1.)).min(r.height() / bounds.height().max(1.));
    let project = |a: Vec2| r.center() + (a - bounds.center().to_vec2()) * scale;
    let point = |v: &Value| project(coords(v));
    let mut labels = vec![];
    // Draw concentric orbital rings centered on the system's star(s) barycenter
    let star_pts: Vec<Vec2> = objects
        .iter()
        .filter(|(v, k)| *k == "bodies" && v["kind"] == "star")
        .map(|(v, _)| coords(v))
        .collect();
    if !star_pts.is_empty() {
        let bary = star_pts
            .iter()
            .copied()
            .fold(Vec2::ZERO, |acc, v| acc + v)
            / (star_pts.len() as f32);
        let bary_px = project(bary);
        for (v, k) in &objects {
            if *k != "bodies" {
                continue;
            }
            let bk = v["kind"].as_str().unwrap_or("");
            if matches!(bk, "planet" | "asteroid_belt") {
                let r_px = (coords(v) - bary).length() * scale;
                if r_px > 6. {
                    let col = if bk == "asteroid_belt" {
                        GOLD.gamma_multiply(0.18)
                    } else {
                        CYAN.gamma_multiply(0.16)
                    };
                    p.circle_stroke(bary_px, r_px, Stroke::new(1_f32, col));
                }
            }
        }
    }
    let at = project(ship);
    p.circle_filled(at, 5., CYAN);
    let label = p.text(
        at + vec2(0., 10.),
        Align2::CENTER_TOP,
        tr(en, "GEMİNİZ", "YOUR SHIP"),
        FontId::proportional(12.),
        CYAN,
    );
    labels.push(label.expand(3.));

    for (v, kind) in &objects {
        let at = point(v);
        let color = if *kind == "stations" {
            GOLD
        } else {
            object_color(v)
        };
        if v["id"] == d["target_id"] || v["id"] == d["system_id"] {
            p.circle_stroke(at, 10., Stroke::new(1_f32, GOLD));
        }
        if *kind == "stations" {
            let x = vec2(7., 0.);
            let y = x.rot90();
            p.add(Shape::convex_polygon(
                vec![at + x, at + y, at - x, at - y],
                GOLD.gamma_multiply(0.32),
                Stroke::new(1.6_f32, GOLD),
            ));
        } else {
            p.circle_filled(at, 5., color);
        }
        let galley = p.layout_no_wrap(name_localized(v, en).to_owned(), FontId::monospace(11.), color);
        let size = galley.size();
        for y in [-16., 16., -32., 32., -48., 48., -64., 64.] {
            let mut label = at + vec2(0., y);
            label.x = label.x.clamp(
                r.left() + size.x.min(r.width()) / 2.,
                r.right() - size.x.min(r.width()) / 2.,
            );
            let bounds = Rect::from_center_size(label, size);
            if r.contains_rect(bounds)
                && !objects
                    .iter()
                    .any(|(v, _)| bounds.expand(6.).contains(point(v)))
                && !labels.iter().any(|b| b.intersects(bounds))
            {
                p.galley(bounds.min, galley, color);
                labels.push(bounds.expand(2.));
                break;
            }
        }
    }

    p.text(
        r.left_top(),
        Align2::LEFT_BOTTOM,
        d["system_name"].as_str().unwrap_or_default(),
        FontId::monospace(12.),
        CYAN,
    );
    p.text(
        r.left_bottom(),
        Align2::LEFT_TOP,
        tr(en, "İstasyonlar ve gök cisimleri", "Stations and celestial bodies"),
        FontId::proportional(11.),
        DIM,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_navigation_fits_phone_and_all_tabs_are_tappable() {
        fn rectangles(shape: &egui::epaint::Shape, out: &mut Vec<(Color32,Rect)>) {
            match shape {
                Shape::Rect(r) => out.push((r.fill,r.rect)),
                Shape::Vec(children) => {
                    for child in children { rectangles(child,out); }
                }
                _ => {}
            }
        }
        for size in [vec2(320.,568.),vec2(390.,844.),vec2(430.,740.),vec2(780.,360.)] {
            let screen = Rect::from_min_size(Pos2::ZERO,size);
            let ctx = Context::default();
            let mut ui = Interface::new(&ctx);
            ui.touch_ui = true;
            ui.en = true;
            ui.menu = true;
            let mut s = Simulation::new();
            s.pilot.docked_station_id = Some("merkez_limani".into());
            ui.snapshot = serde_json::from_str(&s.state_json()).unwrap();
            let time = std::cell::Cell::new(0.0);
            let frame = |ui: &mut Interface, events: Vec<Event>| {
                time.set(time.get() + 0.2);
                ctx.run(
                RawInput{screen_rect:Some(screen),time:Some(time.get()),events,..Default::default()},
                |ctx| { ui.navigation(ctx, &s); },
            )};
            let _ = frame(&mut ui,vec![]);
            let out = frame(&mut ui,vec![]);
            let bounds = ctx.memory(|m| m.area_rect(Id::new("nav"))).unwrap();
            assert!(screen.expand(0.5).contains_rect(bounds),"{size:?}: bounds {bounds:?}");
            let mut shapes = Vec::new();
            for shape in &out.shapes { rectangles(&shape.shape,&mut shapes); }
            let mut tabs: Vec<_> = shapes.iter().filter_map(|(col,r)|
                (*col == Color32::from_rgb(15,28,43) || *col == Color32::from_rgb(64,42,16)).then_some(*r)).collect();
            assert_eq!(tabs.len(),8,"{size:?}: {tabs:?}");
            assert!(tabs.iter().all(|r| r.width() >= 44. && r.height() >= 44.
                && screen.expand(0.5).contains_rect(*r)),"{size:?}: {tabs:?}");
            tabs.sort_by(|a,b| a.top().total_cmp(&b.top()).then_with(||a.left().total_cmp(&b.left())));
            let pos = tabs[6].center();
            let _ = frame(&mut ui,vec![Event::PointerMoved(pos)]);
            let _ = frame(&mut ui,vec![Event::PointerButton {
                pos,button:PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE
            }]);
            let _ = frame(&mut ui,vec![Event::PointerButton{
                pos,button:PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE
            }]);
            assert_eq!(ui.tab,6,"{size:?}: touch did not activate Services");
            for tab in 1..8 {
                ui.tab = tab;
                let _ = frame(&mut ui,vec![]);
                let bounds = ctx.memory(|m| m.area_rect(Id::new("nav"))).unwrap();
                assert!(screen.expand(0.5).contains_rect(bounds),"{size:?}, tab {tab}: modal clipped {bounds:?}");
            }
            let icons = shapes.iter().filter_map(|(c,r)|(*c == Color32::from_rgb(14,24,38)).then_some(*r));
            assert_eq!(icons.filter(|r| screen.contains_rect(*r) && r.size() == vec2(44.,44.)).count(),6,
                "{size:?}: close, guide, sound, music, voice and undock should be in bounds");
        }
    }


    #[test]
    fn missions_tab_scopes_offers_to_origin_and_keeps_site_deliveries_separate() {
        const PORT: &str = "merkez_limani";
        const ELSEWHERE: &str = "kusak_rafinerisi";
        let mut sim = Simulation::new();
        let system = sim.pilot.system_id.clone();
        let mut net = network::Network::default();
        net.data = json!({"station_projects": [
            {"id":PORT,"system_id":system,"name":"Fixture Project","status":"active","requirements":{"metal":8}},
            {"id":ELSEWHERE,"system_id":system,"name":"Other Project","status":"active","requirements":{"metal":5}}
        ]});
        let state: Value = serde_json::from_str(&sim.state_json()).unwrap();
        assert!(rows(&state["board_missions"]).iter().any(|m| m["origin_station_id"] == PORT));
        let render = |sim: &Simulation, net: &mut network::Network, en: bool| {
            let mut d = json!({
                "docked_station_id":sim.pilot.docked_station_id,
                "board_missions":[
                    {"id":"from_here","title":"Local offer","origin_station_id":PORT,"target_station_id":ELSEWHERE,"reward":780},
                    {"id":"from_other","title":"Remote offer","origin_station_id":ELSEWHERE,"target_station_id":"another","reward":1240},
                    {"id":"to_here","title":"Incoming offer","origin_station_id":ELSEWHERE,"target_station_id":PORT,"reward":2200}
                ],
                "active_missions":[
                    {"id":"delivery_here","title":"Local delivery","target_station_id":PORT,
                     "target_station_name":"Merkez Limanı","target_system_id":"merkez","amount":1,"commodity":"gida"},
                    {"id":"gorev_ilk_warp","title":"İlk Warp Teslimatı","target_station_id":ELSEWHERE,
                     "target_station_name":"Kuşak Rafinerisi","target_system_id":"kusak","amount":2,
                     "commodity":"gida","commodity_name":"Gıda","time_remaining":1200,"reward":360,"kind":"kurye"}
                ],
                "cargo":[{"id":"gida","amount":2}],
                "systems":[{"id":"merkez","name":"Merkez Sistemi"},{"id":"kusak","name":"Kuşak Sistemi"}]
            });
            if en { english::translate(&mut d); }
            let frame = Context::default().run(RawInput::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    tab_contents(ui, sim, &d, 2, en, &Default::default(), &mut false, false, net);
                });
            });
            fn labels(shape: &egui::epaint::Shape, output: &mut String) {
                match shape {
                    egui::epaint::Shape::Vec(children) => {
                        for child in children {
                            labels(child, output);
                        }
                    }
                    egui::epaint::Shape::Text(text) => {
                        output.push_str(&text.galley.job.text);
                        output.push('\n');
                    }
                    _ => {}
                }
            }
            let mut output = String::new();
            for clip in frame.shapes {
                labels(&clip.shape, &mut output);
            }
            output
        };

        sim.pilot.docked_station_id = Some(PORT.into());
        net.data["station_projects"][0]["status"] = json!("completed");
        let port = render(&sim, &mut net, true);
        assert!(port.contains("Local offer") && port.contains("780 GPL"), "{port}");
        assert!(port.contains("Local delivery") && port.contains("First Warp Delivery"), "{port}");
        assert!(port.contains("Belt Refinery (Belt System)") && port.contains("No time limit"), "{port}");
        assert_eq!(port.lines().filter(|label| *label == "Deliver").count(), 1, "{port}");
        assert_eq!(port.lines().filter(|label| *label == "Autopilot").count(), 1, "{port}");
        for hidden in ["Remote offer", "Incoming offer", "İlk Warp Teslimatı", "Other Project"] {
            assert!(!port.contains(hidden), "{port}");
        }
        let tr = render(&sim, &mut net, false);
        assert!(tr.contains("İlk Warp Teslimatı") && tr.contains("Kuşak Rafinerisi (Kuşak Sistemi)")
            && tr.contains("Süresiz") && tr.contains("Otopilot"), "{tr}");

        sim.pilot.docked_station_id = Some(ELSEWHERE.into());
        let elsewhere = render(&sim, &mut net, true);
        assert!(elsewhere.contains("Remote offer") && !elsewhere.contains("Local offer"), "{elsewhere}");
        assert!(elsewhere.contains("First Warp Delivery") && elsewhere.contains("Local delivery"), "{elsewhere}");
        assert_eq!(elsewhere.lines().filter(|label| *label == "Deliver").count(), 1, "{elsewhere}");

        sim.pilot.docked_station_id = Some(PORT.into());
        sim.universe.systems[0].stations[0].under_construction = true;
        net.data["station_projects"][0]["status"] = json!("active");
        let site = render(&sim, &mut net, true);
        assert!(site.contains("Fixture Project"), "{site}");
        for hidden in ["Other Project", "MISSION BOARD", "Local offer", "Local delivery", "GPL"] {
            assert!(!site.contains(hidden), "{site}");
        }

        sim.pilot.docked_station_id = None;
        let flight = render(&sim, &mut net, true);
        assert!(flight.contains("Local delivery") && flight.contains("First Warp Delivery"), "{flight}");
        assert_eq!(flight.lines().filter(|label| *label == "Deliver").count(), 0, "{flight}");
        assert!(!flight.contains("Local offer") && !flight.contains("Remote offer"), "{flight}");
    }

    #[test]
    fn unnamed_worlds_are_not_map_targets_until_globally_named() {
        let mut sim = Simulation::new();
        sim.pilot.system_id = "fixture_system".into();
        for named in [false, true] {
            let planet = if named {
                json!({"id":"fixture_planet","kind":"planet","name":"Atlas Prime","namable":false,"named_by":"Pilot"})
            } else {
                json!({"id":"fixture_planet","kind":"planet","name":"S-1","namable":true,"named_by":null})
            };
            let payload = json!({"cmd":"sync_from_server","dynamic_systems":[{
                "id":"fixture_system","name":"Fixture","bodies":[
                    {"id":"fixture_star","kind":"star","name":"Fixture Star"},
                    planet,
                    {"id":"fixture_moon","kind":"moon","name":"S-1m","namable":true},
                    {"id":"fixture_anomaly","kind":"anomaly","name":"Warp Signature"}
                ]
            }]});
            sim.handle_command_json(&payload.to_string());
            let d: Value = serde_json::from_str(&sim.state_json()).unwrap();
            let system = rows(&d["systems"]).iter().find(|v| v["id"] == "fixture_system").unwrap();
            assert!(rows(&system["bodies"]).iter().any(|b| b["id"] == "fixture_planet"),
                "world should remain available to the scanner and the exploration UI");
            let ids: Vec<_> = chart_objects(&d, system, false).into_iter()
                .filter_map(|(v, _)| v["id"].as_str()).collect();
            assert_eq!(ids.contains(&"fixture_planet"), named);
            assert!(!ids.contains(&"fixture_moon"));
            assert!(ids.contains(&"fixture_star"));
            assert!(ids.contains(&"fixture_anomaly"));
        }
    }
}
