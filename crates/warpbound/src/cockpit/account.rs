use super::*;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_URL: &str = "https://github.com/KiPSOFT/warpbound";
pub const RELEASES_URL: &str = "https://github.com/KiPSOFT/warpbound/releases/latest";
pub const DOWNLOAD_MACOS: &str =
    "https://github.com/KiPSOFT/warpbound/releases/latest/download/warpbound-macos.dmg";
pub const DOWNLOAD_WINDOWS: &str =
    "https://github.com/KiPSOFT/warpbound/releases/latest/download/warpbound-windows.msi";
pub const DOWNLOAD_LINUX: &str =
    "https://github.com/KiPSOFT/warpbound/releases/latest/download/warpbound-linux.AppImage";

pub fn open_url(url: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target_and_features(url, "_blank", "noopener");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        #[cfg(target_os = "macos")]
        let mut open = std::process::Command::new("open");
        #[cfg(target_os = "windows")]
        let mut open = {
            let mut c = std::process::Command::new("rundll32.exe");
            c.arg("url.dll,FileProtocolHandler");
            c
        };
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut open = std::process::Command::new("xdg-open");
        let _ = open.arg(url).spawn();
    }
}

pub fn board() {
    open_url(&format!("{}/pano.html", network::server()));
}

pub fn rank_badge(s: &Simulation, net: &network::Network, en: bool) -> (String, String) {
    let srv = &net.data["pilot"]["rank"];
    if let (Some(icon), Some(title_tr)) = (srv["icon"].as_str(), srv["title"].as_str()) {
        let title = if en {
            srv["title_en"].as_str().filter(|v| !v.is_empty()).unwrap_or(title_tr)
        } else {
            title_tr
        };
        return (icon.to_string(), title.to_string());
    }
    let cr = s.pilot.credits;
    let scanned = s.pilot.exploration.scanned_bodies.len();
    let completed = s.completed_missions.len();
    let (icon, tr_t, en_t) = if cr >= 50000 || scanned >= 28 {
        ("👑", "Galaktik Amiral", "Galactic Admiral")
    } else if cr >= 25000 || scanned >= 18 {
        ("⭐", "Yıldız Komutanı", "Star Commander")
    } else if cr >= 12000 || scanned >= 10 {
        ("🧭", "Sınır Kaşifi", "Frontier Explorer")
    } else if cr >= 5000 || completed >= 5 {
        ("🚢", "Kervan Kaptanı", "Caravan Captain")
    } else if cr >= 2000 || completed >= 2 {
        ("⚡", "Uzay Kuryesi", "Space Courier")
    } else {
        ("🚀", "Acemi Pilot", "Rookie Pilot")
    };
    (icon.into(), if en { en_t } else { tr_t }.into())
}

pub fn detected_desktop_download() -> Option<(&'static str, &'static str)> {
    #[cfg(target_arch = "wasm32")]
    {
        let ua = web_sys::window()?
            .navigator()
            .user_agent()
            .ok()?
            .to_lowercase();
        if ua.contains("iphone") || ua.contains("ipad") || ua.contains("android") {
            return None;
        }
        if ua.contains("mac") {
            Some(("macOS", DOWNLOAD_MACOS))
        } else if ua.contains("win") {
            Some(("Windows", DOWNLOAD_WINDOWS))
        } else if ua.contains("linux") {
            Some(("Linux", DOWNLOAD_LINUX))
        } else {
            Some(("App", RELEASES_URL))
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}
impl Interface {
    pub(super) fn account(&mut self, ctx: &Context, s: &mut Simulation) {
        let en = self.en;
        let n = &mut self.net;
        let screen_w = ctx.screen_rect().width();
        let width = (screen_w - 24.).clamp(240., 412.);
        let mut cmd = None;
        ctx.layer_painter(LayerId::background()).rect_filled(
            ctx.screen_rect(),
            0.,
            Color32::from_black_alpha(174),
        );
        let window = egui::Window::new("Pilot")
            .id(Id::new("account"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .title_bar(false)
            .resizable(false)
            .frame(
                Frame::window(&ctx.style())
                    .inner_margin(if screen_w < 460. { 10 } else { 18 })
                    .fill(Color32::from_rgb(12, 16, 25)),
            );
        window.show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 10.;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(en, "PİLOT HESABI", "PILOT ACCOUNT"))
                        .size(17.)
                        .extra_letter_spacing(2.)
                        .color(GOLD),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(ui, "×", "Esc", WHITE).clicked() {
                        n.auth = false;
                    }
                });
            });
            let live=network::server()==network::LIVE;
            let target=if live{"Universea"}else{tr(en,"Test sunucusu","Test server")};
            let state=if n.connected{tr(en,"Bağlı","Connected")}else if n.busy(){tr(en,"Bağlanıyor","Connecting")}else{tr(en,"Bağlantı bekleniyor","Waiting for connection")};
            ui.colored_label(if n.connected{CYAN}else{DIM},format!("{target} · {state}"));
            if live{ui.small(tr(en,"Canlı sunucu · Hesap işlemleri ve oyun ilerlemesi gerçek hesaba kaydedilir.","Live server · Account changes and signed-in progress are saved to your real account."));}
            ui.separator();
            let available = (ctx.screen_rect().height() - 192.).max(95.);
            let list = ScrollArea::vertical()
                .id_salt(("pilot-form",n.online(),n.login))
                .min_scrolled_height(available)
                .max_height(available);
            list.show(ui, |ui| {
                ui.set_width(width - 12.);
                ui.spacing_mut().interact_size.y=38.;
                ui.spacing_mut().button_padding=vec2(14., 9.);
                if n.online() {
                    let (r_icon, r_title) = rank_badge(s, n, en);
                    ui.colored_label(CYAN, format!("{r_icon} {} · {r_title}", n.name));
                    ui.label(&n.email);
                    let status = tr(
                        en,
                        "Veritabanı aktif · İlerleme hesaba kaydediliyor.",
                        "Database active · Progress saves to this account.",
                    );
                    if n.connected {ui.label(status);}
                    if button(
                        ui,
                        tr(
                            en,
                            "Çıkış Yap (Misafir Moduna Dön)",
                            "Sign out (return to guest)",
                        ),
                        "",
                        RED,
                    )
                    .clicked()
                    {
                        cmd = Some("logout");
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (login, label) in [
                            (false, tr(en, "Kayıt Ol", "Register")),
                            (true, tr(en, "Giriş Yap", "Sign in")),
                        ] {
                            if button(ui, label, "", if n.login == login { GOLD } else { DIM })
                                .clicked()
                            {
                                n.login = login;
                                n.password.clear();
                                self.until = 0.;
                            }
                        }
                    });
                    if !n.login {
                        ui.label(tr(en, "İsim (Pilot Adı)", "Pilot name"));
                        ui.add(
                            TextEdit::singleline(&mut n.name)
                            .id(Id::new("account-name"))
                            .font(FontId::proportional(16.))
                            .margin(Margin::symmetric(11,10))
                                .char_limit(24)
                                .desired_width(f32::INFINITY)
                                .hint_text(tr(en, "Örn. Kaptan Kaya", "Captain Nova")),
                        );
                    }
                    ui.label(tr(en, "E-posta", "Email"));
                    ui.add(
                        TextEdit::singleline(&mut n.email)
                            .id(Id::new("account-email"))
                            .font(FontId::proportional(16.))
                            .margin(Margin::symmetric(11,10))
                            .char_limit(96)
                            .desired_width(f32::INFINITY)
                            .hint_text("pilot@example.com"),
                    );
                    ui.label(tr(en, "Şifre", "Password"));
                    let password = ui.add(
                        TextEdit::singleline(&mut n.password)
                            .id(Id::new("account-password"))
                            .font(FontId::proportional(16.))
                            .margin(Margin::symmetric(11,10))
                            .password(true)
                            .char_limit(64)
                            .desired_width(f32::INFINITY)
                            .hint_text(tr(en, "En az 6 karakter", "At least 6 characters")),
                    );
                    if !n.login {
                        let message=tr(en,
"Kayıt olduğunuzda yerel misafir ilerlemeniz yeni hesabınıza aktarılır.",
"Your local guest progress transfers to your new account.");
                        ui.colored_label(DIM, message);
                    }
                    let ready = !n.busy()
                        && n.password.len() >= 6
                        && !n.email.trim().is_empty()
                        && (n.login || n.name.trim().len() >= 2);
                    let submit = if n.login {
                        tr(en, "Giriş Yap", "Sign in")
                    } else {
                        tr(
                            en,
                            "Kayıt Ol ve İlerlemeyi Aktar",
                            "Register and transfer progress",
                        )
                    };
                    if ui.add_enabled(ready,Button::new(RichText::new(submit).strong().size(15.).color(GOLD))
                            .min_size(vec2(ui.available_width(),44.))
                            .fill(Color32::from_rgb(59,42,27)).stroke(Stroke::new(1_f32,GOLD)))
                        .clicked()
                        || ready && password.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        cmd = Some(if n.login { "login" } else { "register" });
                    }
                    if n.busy() {
                        ui.spinner();
                    }
                    if button(
                        ui,
                        tr(
                            en,
                            "Misafir Olarak Devam Et (Yerel Kayıt)",
                            "Continue as guest (local save)",
                        ),
                        "",
                        CYAN,
                    )
                    .clicked()
                    {
                        n.auth = false;
                    }
                }
                if n.storage_error {
                    ui.colored_label(
                        RED,
                        tr(en, "Yerel kayıt kullanılamıyor.", "Local save unavailable."),
                    );
                }
                if s.time_sec < self.until {
                    ui.colored_label(GOLD, &self.toast);
                }
            });
        });
        if !n.auth {
            n.password.clear();
        }
        if let Some(action) = cmd {
            self.command(s, json!({"cmd":action}));
        }
    }
}

#[test]
fn password_accepts_paste_in_both_forms() {
    let ctx = Context::default();
    let mut ui = Interface::new(&ctx);
    let mut sim = Simulation::new();
    ui.net.auth = true;
    for login in [false, true] {
        ui.net.login = login;
        ui.net.password.clear();
        let field = Id::new("account-password");
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
        for i in 0..3 {
            let mut input = RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            if i == 2 {
                ctx.memory_mut(|m| m.request_focus(field));
                input.events.push(Event::Paste("örnek-A9!".into()));
            }
            let _ = ctx.run(input, |ctx| ui.account(ctx, &mut sim));
        }
        assert_eq!(ui.net.password, "örnek-A9!");
        assert!(ui.net.email.is_empty());
        assert!(!ui.net.busy());
    }
}
