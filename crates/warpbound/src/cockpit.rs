mod account;
mod approach;
mod loss;
mod controls;
mod deck;
mod quick_chat;
mod convoy;
mod effects;
mod mobile;
mod network;
mod storage;
#[cfg(target_arch = "wasm32")]
mod web_paste;
use controls::button;
mod english;
mod first_flight;
mod guide;
mod nav;
use crate::{orbit::Orbit, crew_deck::DeckWalk};
use egui::*;
use serde_json::{json, Value};
use winit::{event::WindowEvent, keyboard::KeyCode, window::Window};
use yorunge_core::Simulation;

const CYAN: Color32 = Color32::from_rgb(92, 225, 230);
const GOLD: Color32 = Color32::from_rgb(242, 166, 73);
const DIM: Color32 = Color32::from_rgb(137, 166, 191);
const RED: Color32 = Color32::from_rgb(255, 93, 112);
const DARK: Color32 = Color32::from_rgb(6, 13, 24);
const WHITE: Color32 = Color32::from_rgb(222, 239, 251);
fn tr<'a>(en: bool, t: &'a str, e: &'a str) -> &'a str {
    if en {
        e
    } else {
        t
    }
}
fn text(p: &Painter, at: Pos2, s: impl ToString, size: f32, color: Color32) {
    p.text(
        at,
        Align2::CENTER_CENTER,
        s.to_string(),
        FontId::monospace(size),
        color,
    );
}
fn panel() -> Frame {
    Frame::new()
        .fill(Color32::from_black_alpha(220))
        .inner_margin(7)
        .corner_radius(7)
        .stroke(Stroke::new(1_f32, Color32::from_rgb(56, 77, 104)))
}
pub struct Cockpit {
    #[cfg(target_arch = "wasm32")]
    paste: web_paste::WebPaste,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    ui: Interface,
}
struct Interface {
    net: network::Network,
    canopy: TextureHandle,
    metal: TextureHandle,
    sway: Vec2,
    en: bool,
    menu: bool,
    muted: bool,
    music_off: bool,
    tts_off: bool,
    tts_ping: Option<(&'static str, &'static str)>,
    comms: Option<crate::tts::ActiveComms>,
    action_width: f32,
    tab: usize,
    board_project: Option<String>,
    ships: std::collections::HashMap<&'static str, TextureHandle>,
    snapshot: Value,
    refresh: f64,
    toast: String,
    until: f64,
    docked: bool,
    inspect_bay: bool,
    bay_yaw: f64,
    bay_pitch: f64,
    entry: Option<f64>,
    approach_station: Option<String>,
    park_slot: Option<(String,usize)>,
    parking: Option<f64>,
    departing: Option<(f64,Value)>,
    departure_sent: Option<f64>,
    motion_time: f64,
    loss: loss::Transition,
    mouse_blocked: bool,
    last_hull: Option<f64>,
    hit_until: f64,
    hit: String,
    last_global_notice_id: i64,
    uni_banner: String,
    uni_banner_en: String,
    uni_banner_until: f64,
    touch_ui: bool,
    flight_ui_regions: [Option<Rect>; 3],
    mission_ui_region: Option<Rect>,
    flight_mouse_bottom: f32,
    pointer_in_flight_ui: bool,
    manual_cruise: bool,
    touch_fwd: f64,
    deck_walk: Option<DeckWalk>,
    walk_exit_pending: bool,
    next_convoy_shot: f64,
    touch_strafe: f64,
    touch_roll: f64,
    touch_boost: bool,
    touch_cruise: bool,
    touch_turbo: bool,
    pad_touches: mobile::PadTouches,
    touch_bay_yaw: f64,
    touch_bay_pitch: f64,
    guide_open: bool,
    quick_chat: quick_chat::QuickChat,
    first_flight: first_flight::Checklist,
    guide_section: usize,
}
impl Cockpit {
    pub fn new(window: &Window, d: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        ui.net.persistent = true;
        ui.en = storage::read(storage::LANG).as_deref() == Some("en");
        #[cfg(target_arch = "wasm32")]
        if let Some(id) = nav::board_route::from_location() {
            ui.board_project = Some(id);
            ui.menu = true;
            ui.tab = 2;
        }
        ui.guide_section = guide::first_flight_section();
        Self {
            ui,
            #[cfg(target_arch = "wasm32")]
            paste: web_paste::WebPaste::install(&ctx),
            state: egui_winit::State::new(
                ctx,
                ViewportId::ROOT,
                window,
                Some(window.scale_factor() as f32),
                None,
                None,
            ),
            renderer: egui_wgpu::Renderer::new(d, format, None, 1, false),
        }
    }
    pub fn bay_look(&self) -> (f64, f64) {
        if !self.ui.docked || self.ui.entry.is_some() {
            return (0., 0.);
        }
        (self.ui.bay_yaw, self.ui.bay_pitch)
    }
    pub fn bay_camera(&self) -> Option<(f64, f64)> {
        if !self.ui.inspect_bay || !self.ui.docked || self.ui.entry.is_some() {
            return None;
        }
        if self.ui.touch_ui {
            return Some((self.ui.touch_bay_yaw, self.ui.touch_bay_pitch));
        }
        let ctx = self.state.egui_ctx();
        Some(ctx.input(|i| {
            let r = i.screen_rect();
            let delta = (i.pointer.hover_pos().unwrap_or(r.center()) - r.center()) / r.size();
            (delta.x as f64, delta.y as f64)
        }))
    }
    pub fn bay_progress(&self) -> f64 {
        if !self.ui.docked {
            return 1.;
        }
        approach::progress(self.ui.entry, self.state.egui_ctx().input(|i| i.time))
    }
    pub fn park_slot(&self) -> Option<usize> { self.ui.park_slot.as_ref().map(|(_,slot)|*slot) }
    pub fn parking_motion(&self) -> Option<(f64,bool)> {
        let now=self.ui.motion_time;
        self.ui.departing.as_ref().map(|(start,_)|(((now-start)/approach::DEPART_DURATION).clamp(0.,1.),true))
            .or_else(||self.ui.departure_sent.map(|_|(1.,true)))
            .or_else(||self.ui.parking.map(|start|(((now-start)/(approach::PARK_DURATION-0.7)).clamp(0.,1.),false)))
    }
    pub fn entry_active(&self) -> bool {
        self.ui.entry.is_some() || self.parking_motion().is_some()
    }
    pub fn entry_phase(&self) -> u8 {
        self.ui.entry.map_or(0, |start| {
            let progress = (self.state.egui_ctx().input(|i| i.time) - start) / approach::DURATION;
            (progress.clamp(0., 1.) * 255.) as u8
        })
    }
    pub fn save(&mut self, s: &Simulation) {
        self.ui.net.save(s);
    }
    pub fn on_resume(&mut self) {
        self.ui.net.force_resync();
    }
    pub fn background_tick(&mut self, s: &mut Simulation) {
        self.ui.tick_network(s);
    }
    pub fn enable_touch(&mut self) {
        self.ui.touch_ui = true;
    }
    pub fn touch_controls(&self) -> (f64, f64, f64, bool) {
        if self.menu() {
            return (0., 0., 0., false);
        }
        (
            self.ui.touch_fwd,
            self.ui.touch_strafe,
            self.ui.touch_roll,
            self.ui.touch_boost,
        )
    }
    pub fn resolve_thrust(&mut self, s: &Simulation, requested: f64) -> f64 {
        let allowed = !self.menu() && self.ui.deck_walk.is_none()
            && manual_flight_available(s) && !self.ui.net.autopilot_pending();
        resolve_manual_thrust(&mut self.ui.manual_cruise, requested, allowed)
    }
    pub fn flight_steering_blocked(&self) -> bool {
        !self.ui.touch_ui && !self.ui.docked && self.ui.deck_walk.is_none()
            && (self.ui.mouse_blocked || self.state.egui_ctx().pointer_hover_pos()
                .is_some_and(|p| self.ui.flight_pointer_blocked(p)))
    }
    pub fn music(&self) -> bool {
        !self.ui.music_off
    }
    pub fn muted(&self) -> bool {
        self.ui.muted
    }
    pub fn tts(&self) -> bool {
        !self.ui.tts_off
    }
    pub fn en(&self) -> bool {
        self.ui.en
    }
    pub fn take_tts_ping(&mut self) -> Option<(&'static str, &'static str)> {
        self.ui.tts_ping.take()
    }
    pub fn set_active_comms(&mut self, comms: Option<crate::tts::ActiveComms>) {
        self.ui.comms = comms;
    }
    pub fn record_local_hails(
        &mut self,
        current_system_id: &str,
        hails: Vec<(crate::tts::VoiceRole, String, String, String)>,
    ) {
        self.ui.net.record_local_hails(current_system_id, hails);
    }
    pub fn take_incoming_voice(
        &mut self,
    ) -> Option<(crate::tts::VoiceRole, String, String, String)> {
        self.ui.net.incoming_voice.pop_front()
    }
    pub fn clear_incoming_voice(&mut self) {
        self.ui.net.incoming_voice.clear();
    }
    pub fn walk(&self) -> Option<&DeckWalk> { self.ui.deck_walk.as_ref() }
    pub fn walk_mut(&mut self) -> Option<&mut DeckWalk> { self.ui.deck_walk.as_mut() }
    pub fn toggle_walk(&mut self, s: &Simulation) -> bool {
        if self.ui.loss.active || s.awaiting_online_rescue { return false; }
        if self.ui.deck_walk.take().is_some() {
            self.ui.walk_exit_pending = true;
            self.ui.reset_touch_flight();
            return true;
        }
        if !self.menu() && self.ui.entry.is_none() && self.parking_motion().is_none() && DeckWalk::available(&s.pilot)
            && self.ui.docked == s.pilot.docked_station_id.is_some() {
            self.ui.reset_touch_flight();
            self.ui.inspect_bay = false;
            self.ui.deck_walk = Some(DeckWalk::new(&s.pilot));
            return true;
        }
        false
    }
    pub fn take_walk_exit(&mut self) -> bool { std::mem::take(&mut self.ui.walk_exit_pending) }
    pub fn ensure_walk_available(&mut self, s: &Simulation) -> bool {
        if self.ui.deck_walk.as_ref().is_some_and(|walk| !walk.valid_for(&s.pilot)) {
            self.ui.deck_walk = None;
            self.ui.walk_exit_pending = true;
            self.ui.reset_touch_flight();
            return false;
        }
        self.ui.deck_walk.is_some()
    }
    pub fn prepare_ship_loss(&mut self, s: &Simulation) -> bool {
        self.ui.observe_ship_loss(self.state.egui_ctx(), s);
        self.ui.loss.active
    }

    /// The simulation can finish the world-space approach before egui's
    /// frame runs. Start the parking shot before drawing that first docked
    /// frame, rather than flashing the default hangar camera for one frame.
    pub fn prepare_docking_visuals(&mut self, s: &Simulation, orbit: &mut Option<Orbit>) {
        self.ui.motion_time = s.time_sec;
        if !self.ui.loss.active { self.ui.begin_approach_parking(s, orbit); }
    }

    pub fn ship_loss_active(&self) -> bool { self.ui.loss.active }

    pub fn menu(&self) -> bool {
        self.ui.loss.active
            || self.ui.menu
            || self.ui.net.auth
            || self.ui.guide_open
            || self.ui.quick_chat.open
            || self.ui.net.session_replaced
            || self.ui.entry.is_some()
            || self.parking_motion().is_some()
    }
    pub fn guide_active(&self) -> bool {
        self.ui.guide_open || self.ui.net.session_replaced
    }
    pub fn event(&mut self, w: &Window, e: &WindowEvent) -> bool {
        let response = self.state.on_window_event(w, e);
        if matches!(
            e,
            WindowEvent::Focused(false) | WindowEvent::Occluded(true) | WindowEvent::Resized(_)
        ) {
            self.ui.reset_touch_flight();
            self.ui.manual_cruise = false;
            self.ui.pointer_in_flight_ui = false;
        }
        let touches_hud = if let WindowEvent::Touch(touch) = e {
            let pos = touch.location.to_logical::<f32>(w.scale_factor());
            self.ui
                .flight_ui_regions
                .iter()
                .flatten()
                .any(|rect| rect.contains(pos2(pos.x, pos.y)))
                || self.ui.mission_ui_region.is_some_and(|r| r.contains(pos2(pos.x,pos.y)))
        } else {
            false
        };
        let pointer_hud = match e {
            WindowEvent::CursorMoved { position, .. } => {
                let p = position.to_logical::<f32>(w.scale_factor());
                let pos = pos2(p.x, p.y);
                self.ui.pointer_in_flight_ui = !self.ui.touch_ui && !self.ui.docked
                    && self.ui.deck_walk.is_none() && self.ui.flight_pointer_blocked(pos);
                self.ui.pointer_in_flight_ui
            }
            WindowEvent::MouseInput { .. } => self.ui.pointer_in_flight_ui,
            WindowEvent::CursorLeft { .. } => { self.ui.pointer_in_flight_ui = false; false }
            _ => false,
        };
        self.menu() || response.consumed || self.ui.mouse_blocked || touches_hud || pointer_hud
    }
    pub fn repeat_fire(&mut self, s: &mut Simulation) {
        if !self.ui.try_fire_convoy(s) && !self.ui.try_fire_base(s, false) {
            let _ = s.fire_weapon();
        }
    }

    pub fn key(&mut self, k: KeyCode, s: &mut Simulation, shift: bool) {
        use KeyCode::*;
        let ui = &mut self.ui;
        if ui.loss.active || s.awaiting_online_rescue { return; }
        if ui.net.auth {
            if k == Escape {
                ui.net.auth = false;
                ui.net.password.clear();
            }
            return;
        }
        if ui.guide_open {
            if k == Escape {
                ui.guide_open = false;
            }
            return;
        }
        if ui.handle_quick_chat_key(k, self.state.egui_ctx()) {
            return;
        }
        if ui.menu && self.state.egui_ctx().wants_keyboard_input() && k != Escape {
            return;
        }
        if k == KeyJ {
            ui.music_off = !ui.music_off;
            return;
        }
        if k == KeyU {
            ui.muted = !ui.muted;
            return;
        }
        if k == KeyK {
            ui.tts_off = !ui.tts_off;
            storage::write(storage::TTS, Some(if ui.tts_off { "0" } else { "1" }));
            if !ui.tts_off && !ui.muted {
                ui.tts_ping = Some(("Sesli asistan aktif.", "Voice assistant online."));
            }
            return;
        }
        if ui.parking.is_some() || ui.departing.is_some() || ui.departure_sent.is_some() { return; }
        if ui.entry.is_some() {
            if matches!(k, Escape | KeyM) {
                ui.entry = None;
                ui.menu = k == KeyM;
            }
            return;
        }
        if k == KeyM || k == Escape {
            ui.menu = !ui.menu;
            ui.refresh = 0.;
            return;
        }
        if ui.menu { return; }
        if matches!(k, KeyS | ArrowDown) && ui.manual_cruise {
            ui.manual_cruise = false;
            ui.toast = tr(ui.en,"Sabit gaz kapalı", "Cruise off").into();
            ui.until = s.time_sec + 3.;
        }
        if k == KeyL {
            ui.command(s, json!({"cmd":"toggle_manual_cruise"}));
            return;
        }
        if k == KeyP {
            ui.quick_autopilot(s);
            return;
        }
        let cmd = match k {
            KeyF if s.pilot.docked_station_id.is_none() => "dock",
            KeyT => "start_scan",
            Space if ui.snapshot["can_mine"] == true || s.pilot.mining_active => "toggle_mining",
            Space if s.aimed_kragor_base().is_some() || s.aimed_raider().is_some() => "fire_weapon",
            ShiftLeft | ShiftRight
                if s.pilot.autopilot.as_ref().is_some_and(|ap| {
                    matches!(
                        ap.stage,
                        yorunge_core::flight::AutopilotStage::Aligning
                            | yorunge_core::flight::AutopilotStage::Cruising
                    )
                }) =>
            {
                "toggle_autopilot_turbo"
            }
            KeyR if shift => "toggle_auto_lock",
            KeyR => "cycle_raider_target",
            KeyX => "fire_weapon",
            KeyH => "hail_convoy",
            _ => return,
        };
        ui.command(s, json!({"cmd":cmd}));
    }
    pub fn frame(
        &mut self,
        w: &Window,
        d: &wgpu::Device,
        q: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        surface_size: [u32; 2],
        s: &mut Simulation,
        orbit: &mut Option<Orbit>,
        hover: (f64, f64),
    ) {
        let input = self.state.take_egui_input(w);
        let ctx = self.state.egui_ctx().clone();
        #[cfg(target_arch = "wasm32")]
        let input = self.paste.drain(&ctx, input);
        let mut out = ctx.run(input, |ctx| {
            self.ui.show(ctx, s, orbit, hover);

        });
        #[cfg(target_arch = "wasm32")]
        self.paste.sync_mobile_keyboard(&ctx, self.ui.touch_ui);
        self.state
            .handle_platform_output(w, std::mem::take(&mut out.platform_output));
        paint_output(
            &mut self.renderer,
            &ctx,
            out,
            d,
            q,
            encoder,
            view,
            surface_size,
        );
    }
}
// The keyboard toggle is a persistent normal-thrust input, not a speed
// override. Every frame uses the same simulation acceleration/fuel rules.
fn manual_flight_available(s: &Simulation) -> bool {
    s.pilot.docked_station_id.is_none() && s.pilot.autopilot.is_none()
        && s.pilot.fuel > 0. && !s.awaiting_online_rescue
}
fn resolve_manual_thrust(latched: &mut bool, requested: f64, allowed: bool) -> f64 {
    if !allowed || requested < 0. { *latched = false; }
    if *latched { 1. } else { requested }
}
fn quick_autopilot_route(s: &Simulation) -> Option<Value> {
    if s.pilot.docked_station_id.is_some() || s.awaiting_online_rescue { return None; }
    if s.pilot.autopilot.is_some() { return Some(json!({"cmd":"cancel_autopilot"})); }
    // During the first courier mission, the button and P always refer to the
    // actual delivery destination, without depending on a navigation selection.
    if let Some(m) = s.pilot.active_missions.iter().find(|m| m.id == "gorev_ilk_kurye") {
        return Some(json!({"cmd":"start_autopilot","system_id":m.target_system_id,"station_id":m.target_station_id}));
    }
    let id = s.pilot.target_id.as_deref()?;
    if let Some((sys, station)) = s.universe.find_station(id) {
        return Some(json!({"cmd":"start_autopilot","system_id":sys.id,"station_id":station.id}));
    }
    if let Some((sys, body)) = s.universe.find_body(id) {
        return Some(json!({"cmd":"start_autopilot","system_id":sys.id,"body_id":body.id}));
    }
    None
}

impl Interface {
    fn new(ctx: &Context) -> Self {
        ctx.style_mut(controls::style);
        let load = |name: &str, bytes: &[u8]| {
            let img = image::load_from_memory(bytes).unwrap().to_rgba8();
            ctx.load_texture(
                name,
                ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    &img,
                ),
                TextureOptions::LINEAR,
            )
        };
        Self {
            net: Default::default(),
            canopy: load("canopy", include_bytes!("../assets/canopy.png")),
            metal: load(
                "metal",
                include_bytes!("../../../web/assets/cockpit-dash-tex.jpg"),
            ),
            sway: Vec2::ZERO,
            en: false,
            menu: false,
            muted: false,
            music_off: false,
            tts_off: storage::read(storage::TTS).as_deref() == Some("0"),
            tts_ping: None,
            comms: None,
            action_width: 0.,
            tab: 0,
            board_project: None,
            ships: std::collections::HashMap::from([
                (
                    "mekik",
                    load(
                        "mekik",
                        include_bytes!("../../../web/assets/ship-mekik.png"),
                    ),
                ),
                (
                    "yuk_gemisi",
                    load(
                        "yuk_gemisi",
                        include_bytes!("../../../web/assets/ship-yuk_gemisi.png"),
                    ),
                ),
                (
                    "madenci",
                    load(
                        "madenci",
                        include_bytes!("../../../web/assets/ship-madenci.png"),
                    ),
                ),
                (
                    "kesif",
                    load(
                        "kesif",
                        include_bytes!("../../../web/assets/ship-kesif.png"),
                    ),
                ),
                (
                    "poyraz",
                    load(
                        "poyraz",
                        include_bytes!("../../../web/assets/ship-poyraz.png"),
                    ),
                ),
                (
                    "siper",
                    load(
                        "siper",
                        include_bytes!("../../../web/assets/ship-siper.png"),
                    ),
                ),
                (
                    "atlas",
                    load(
                        "atlas",
                        include_bytes!("../../../web/assets/ship-atlas.png"),
                    ),
                ),
            ]),
            snapshot: Value::Null,
            refresh: 0.,
            toast: String::new(),
            until: 0.,
            docked: false,
            inspect_bay: false,
            bay_yaw: 0.,
            bay_pitch: 0.,
            entry: None,
            approach_station: None,
            park_slot: None,
            parking: None,
            departing: None,
            departure_sent: None,
            motion_time: 0.,
            loss: loss::Transition::default(),
            mouse_blocked: false,
            last_hull: None,
            hit_until: 0.,
            hit: String::new(),
            last_global_notice_id: 0,
            uni_banner: String::new(),
            uni_banner_en: String::new(),
            uni_banner_until: 0.,
            touch_ui: false,
            flight_ui_regions: [None; 3],
            mission_ui_region: None,
            flight_mouse_bottom: f32::INFINITY,
            pointer_in_flight_ui: false,
            manual_cruise: false,
            touch_fwd: 0.,
            deck_walk: None,
            walk_exit_pending: false,
            next_convoy_shot: 0.,
            touch_strafe: 0.,
            touch_roll: 0.,
            touch_boost: false,
            touch_cruise: false,
            touch_turbo: false,
            pad_touches: mobile::PadTouches::default(),
            touch_bay_yaw: 0.,
            touch_bay_pitch: 0.,
            guide_open: false,
            quick_chat: quick_chat::QuickChat::default(),
            first_flight: first_flight::Checklist::default(),
            guide_section: 0,
        }
    }

    fn try_fire_base(&mut self, s: &mut Simulation, show_hint: bool) -> bool {
        let Some(base) = s.aimed_kragor_base() else { return false; };
        if !self.net.online() {
            return false;
        }
        // Same firing cadence as other weapons; the Worker still enforces it.
        if s.pilot.weapon_cd > 0. { return true; }
        let pos = base.pos;
        if self.net.queue_base_shot(s, &base.id) {
            s.paint_kragor_base_shot(pos);
        } else if show_hint {
            self.toast = tr(self.en, "Bağlantı meşgul, X tuşunu basılı tut veya tekrar dene.", "Connection busy; hold X or try again.").into();
            self.until = s.time_sec + 2.;
        }
        true
    }

    fn flight_pointer_blocked(&self, pos: Pos2) -> bool {
        pos.y < 56. || pos.y >= self.flight_mouse_bottom
            || self.flight_ui_regions.iter().flatten().any(|r| r.expand(8.).contains(pos))
            || self.mission_ui_region.is_some_and(|r| r.expand(8.).contains(pos))
    }
    fn quick_autopilot(&mut self, s: &mut Simulation) {
        if let Some(cmd) = quick_autopilot_route(s) {
            self.command(s, cmd);
        } else {
            self.toast = if s.pilot.docked_station_id.is_some() {
                tr(self.en, "Kokpit kısayolundan önce istasyondan ayrıl.", "Undock before using the cockpit shortcut.")
            } else { tr(self.en, "Önce Seyrüsefer [M] menüsünde bir hedef seç.", "Select a target in Navigation [M] first.") }.into();
            self.until = s.time_sec + 5.;
        }
    }
    fn select_park_slot(&mut self,s:&Simulation, fresh:bool) {
        let Some(id)=s.pilot.docked_station_id.as_deref() else {self.park_slot=None;return;};
        if self.park_slot.as_ref().is_some_and(|(sid,_)|sid==id) && !fresh {return;}
        let Some((_,station))=s.universe.find_station(id) else{return;};
        let cap=station.hangar_capacity() as usize;
        let occupied=s.remote_players.iter().filter(|p|p.docked_station_id.as_deref()==Some(id)
            && s.time_sec-p.last_sync_sec<45.).count();
        let saved=if fresh {None} else { storage::read("warpbound_park_slot")
            .and_then(|v|serde_json::from_str::<Value>(&v).ok())
            .filter(|v|v["station"].as_str()==Some(id))
            .and_then(|v|v["slot"].as_u64()).map(|n|n as usize).filter(|&n|n<cap) };
        let slot=saved.unwrap_or(occupied.min(cap-1));
        self.park_slot=Some((id.to_owned(),slot));
        if self.net.persistent {
            storage::write("warpbound_park_slot",Some(&json!({"station":id,"slot":slot}).to_string()));
        }
    }
    fn begin_approach_parking(&mut self, s: &Simulation, orbit: &mut Option<Orbit>) -> bool {
        if self.docked || s.pilot.docked_station_id.is_none()
            || self.approach_station.as_deref() != s.pilot.docked_station_id.as_deref() {
            return false;
        }
        self.docked = true;
        self.refresh = 0.;
        self.entry = None;
        self.select_park_slot(s, true);
        self.parking = Some(s.time_sec);
        self.menu = false;
        self.touch_cruise = false;
        self.tab = 2;
        *orbit = None;
        true
    }
    fn command(&mut self, s: &mut Simulation, cmd: Value) {
        if self.parking.is_some() || self.departing.is_some() || self.departure_sent.is_some() { return; }
        if matches!(cmd["cmd"].as_str(),Some("undock"|"start_autopilot")) && s.pilot.docked_station_id.is_some() {
            // Validate a requested onward route before leaving the berth.
            if cmd["cmd"]=="start_autopilot" {
                if let Some(id)=cmd["station_id"].as_str() {
                    if s.pilot.docked_station_id.as_deref()!=Some(id) && s.hangar_availability(id).is_some_and(|(_,free)|free==0) {
                        self.toast=tr(self.en,"Hangar dolu. Yanaşma izni verilmedi.","Hangar full. Docking clearance denied.").into();
                        self.until=s.time_sec+4.;return;
                    }
                }
            }
            self.select_park_slot(s,false);
            self.departing=Some((s.time_sec,cmd));
            self.menu=false;self.inspect_bay=false;self.manual_cruise=false;self.reset_touch_flight();
            return;
        }
        self.execute_command(s,cmd);
    }
    fn execute_command(&mut self, s: &mut Simulation, mut cmd: Value) {
        if cmd["cmd"] == "dock" {
            if s.pilot.autopilot.is_some() || self.net.autopilot_pending() { return; }
            if let Some(st) = s.nearby_docking_target() {
                cmd = json!({"cmd":"start_autopilot","system_id":st.system_id,"station_id":st.id});
            } else {
                self.toast = tr(self.en,"Yanaşma menzilinde istasyon yok.","No station in docking range.").into();
                self.until = s.time_sec+3.;
                return;
            }
        }
        if cmd["cmd"] == "quick_autopilot" { self.quick_autopilot(s); return; }
        if cmd["cmd"] == "toggle_manual_cruise" {
            if manual_flight_available(s) && !self.menu && !self.net.auth && !self.guide_open
                && self.entry.is_none() && !self.quick_chat.open && self.deck_walk.is_none()
                && !self.net.autopilot_pending() {
                self.manual_cruise = !self.manual_cruise;
                // The live status already shows cruise ON, so don't leave a
                // transient ON message behind when reversing or opening menus.
                if self.manual_cruise {
                    self.until = 0.;
                } else {
                    self.toast = tr(self.en,"Sabit gaz kapalı", "Cruise off").into();
                    self.until = s.time_sec + 3.;
                }
            }
            return;
        }
        if cmd["cmd"] == "start_autopilot" || cmd["cmd"] == "undock" || cmd["cmd"] == "dock" {
            self.manual_cruise = false;
            self.reset_touch_flight();
        }
        if cmd["cmd"] == "hail_convoy" {
            self.hail_convoy(s);
            return;
        }
        if cmd["cmd"] == "fire_weapon" {
            if self.try_fire_convoy(s) || self.try_fire_base(s, true) {
                return;
            }
            if s.aimed_raider().is_none() && s.pilot.docked_station_id.is_none() {
                if let Some(base) = s.nearby_kragor_base() {
                    let dist = base.pos.dist(s.pilot.pos);
                    let hint = if s.pilot.autopilot.is_some() {
                        tr(self.en, "Üsse ateş etmek için manuel uçuşa geç.", "Switch to manual flight to fire at the base.").to_owned()
                    } else if dist > Simulation::KRAGOR_BASE_RANGE {
                        format!("{} · {:.2} km / 1.8 km", tr(self.en, "Üs menzil dışında", "Base out of range"), dist / 1000.)
                    } else if !s.base_in_aim_zone(base.pos) {
                        tr(self.en, "Kragor üssünü nişangâha al.", "Aim at the Kragor base.").to_owned()
                    } else if !self.net.online() {
                        tr(self.en, "Üs saldırısı için pilot hesabıyla giriş yap.", "Sign in to a pilot account to attack the base.").to_owned()
                    } else {
                        tr(self.en, "Üsse giden atış hattı kapalı.", "The firing path to the base is blocked.").to_owned()
                    };
                    self.toast = hint;
                    self.until = s.time_sec + 4.;
                    return;
                }
            }
        }
        let close_nav = matches!(
            cmd["cmd"].as_str(),
            Some("start_autopilot" | "undock" | "select_target")
        );
        if cmd["cmd"] == "start_autopilot" && self.net.autopilot_pending() {
            self.toast = tr(self.en,"Otopilot isteği gönderildi · Sunucu bekleniyor", "Autopilot requested · Awaiting server").into();
            self.until = s.time_sec + 8.;
            return;
        }
        if self.net.route(s, cmd.clone()) {
            self.refresh = 0.;
            if cmd["cmd"] == "start_autopilot" {
                self.toast = tr(self.en, "Otopilot isteği gönderildi · Sunucu bekleniyor",
                    "Autopilot requested · Awaiting server").into();
                self.until = s.time_sec + 8.;
            } else {
                self.until = 0.;
            }
            if close_nav {
                self.menu = false;
            }
            return;
        }
        let prior_fuel = s.pilot.fuel;
        let res: Value =
            serde_json::from_str(&s.handle_command_json(&cmd.to_string())).unwrap_or_default();
        let ok = res["ok"] == true;
        if ok {
            if cmd["cmd"] == "refuel" && s.pilot.fuel > prior_fuel + 0.01 {
                self.first_flight.observe_refuel();
            }
            self.net.save(s);
        }
        self.toast = res[if ok { "message" } else { "error" }]
            .as_str()
            .unwrap_or_default()
            .into();
        if self.en {
            self.toast = english::message(&self.toast);
        }
        self.until = s.time_sec + 4.;
        self.refresh = 0.;
        if ok
            && matches!(
                cmd["cmd"].as_str(),
                Some("start_autopilot" | "undock" | "select_target")
            )
        {
            self.menu = false;
        }
    }
    fn tick_network(&mut self, s: &mut Simulation) {
        self.net.en = self.en;
        if !self.net.initialized && self.net.persistent {
            self.net.boot(s);
            self.docked = s.pilot.docked_station_id.is_some();
        }
        if let Some(result) = self.net.tick(s) {
            self.refresh = 0.;
            let msg = match result {
                Ok(v) => v.as_str().map(str::to_owned),
                Err(e) => Some(e),
            };
            if let Some(msg) = msg {
                self.toast = if self.en { english::message(&msg) } else { msg };
                self.until = s.time_sec + 4.;
            }
        }
    }
    fn reset_touch_flight(&mut self) {
        self.pad_touches = mobile::PadTouches::default();
        self.touch_cruise = false;
        self.touch_turbo = false;
        self.touch_boost = false;
        self.touch_fwd = 0.;
        self.touch_roll = 0.;
        self.touch_strafe = 0.;
    }

    fn observe_ship_loss(&mut self, ctx: &Context, s: &Simulation) {
        self.loss.observe(s.ship_loss_epoch, self.net.online(), s.awaiting_online_rescue,
            self.net.session_replaced);
        if self.loss.active {
            if self.deck_walk.take().is_some() { self.walk_exit_pending = true; }
            self.reset_touch_flight();
            self.entry = None;
            self.parking=None; self.departing=None;self.departure_sent=None;self.park_slot=None;
            self.menu = false;
            self.guide_open = false;
            self.inspect_bay = false;
            self.bay_yaw = 0.;
            self.bay_pitch = 0.;
            self.hit_until = 0.;
            self.last_hull = Some(s.pilot.hull);
            self.tab = 2;
            // Rescue is not ordinary docking: update the berth baseline
            // immediately so the entry cinematic never starts on reveal.
            self.docked = s.pilot.docked_station_id.is_some();
            self.refresh = 0.;
            self.flight_ui_regions.fill(None);
            self.mission_ui_region = None;
            self.manual_cruise = false;
            self.mouse_blocked = true;
            if self.quick_chat.open { self.quick_chat.close(ctx); }
        }
    }

    fn show(
        &mut self,
        ctx: &Context,
        s: &mut Simulation,
        orbit: &mut Option<Orbit>,
        hover: (f64, f64),
    ) {
        let en = self.en;
        let was_online = self.net.online();
        self.tick_network(s);
        self.motion_time=s.time_sec;
        if let Some((start,_))=&self.departing {
            if s.time_sec-*start>=approach::DEPART_DURATION {
                let (_,cmd)=self.departing.take().unwrap();
                if s.pilot.docked_station_id.is_some() {
                    self.execute_command(s,cmd);
                    if s.pilot.docked_station_id.is_some() && self.net.online() {self.departure_sent=Some(s.time_sec);}
                }
            }
        }
        if self.departure_sent.is_some_and(|start|s.pilot.docked_station_id.is_none()||s.time_sec-start>8.) {
            self.departure_sent=None;
        }
        self.first_flight.update(s, &mut self.net);
        let rect = ctx.screen_rect();
        let mobile = mobile::Layout::new(rect, self.touch_ui);
        self.observe_ship_loss(ctx, s);
        if self.loss.active {
            *orbit = None;
            s.set_aim_assist_view(None);
            let painter = ctx.layer_painter(LayerId::background());
            self.paint(&painter, rect, s, None, (0., 0.));
            let now = ctx.input(|i| i.time);
            self.loss.draw(ctx, rect, now, en, s.awaiting_online_rescue);
            return;
        }
        if self.deck_walk.as_ref().is_some_and(|walk| !walk.valid_for(&s.pilot) || self.net.session_replaced || self.net.auth) {
            self.deck_walk = None;
            self.walk_exit_pending = true;
            self.reset_touch_flight();
        }
        if self.deck_walk.is_some() {
            // No flight input or navigation controls while away from the seat;
            // the network and the simulation keep advancing normally.
            *orbit = None;
            s.set_aim_assist_view(None);
            self.flight_ui_regions.fill(None);
            self.mouse_blocked = false;
            self.pad_touches.read(ctx);
            let pilot = &s.pilot;
            let berthed = pilot.docked_station_id.is_some();
            let status = if let Some(id) = pilot.docked_station_id.as_deref() {
                s.universe.find_station(id).map(|(_, st)| {
                    if en { st.name_en.clone().unwrap_or_else(|| english::message(&st.name)) } else { st.name.clone() }
                }).unwrap_or_else(|| tr(en, "İstasyonda", "At station").into())
            } else { pilot.autopilot.as_ref().map(|ap| {
                let name=if en {english::message(&ap.target_name)}else{ap.target_name.clone()};
                format!("{name} · {:.0}s",ap.total_eta_sec)
            }).unwrap_or_else(||format!("{:.0} m/s",pilot.vel.len())) };
            let mode=if berthed {
                tr(en,"GÜVERTE · İSTASYONDA","CREW DECK · DOCKED")
            }else if pilot.autopilot.is_some() {
                tr(en,"GÜVERTE · OTOPİLOT","CREW DECK · AUTOPILOT")
            }else{
                tr(en,"GÜVERTE · SERBEST UÇUŞ","CREW DECK · FREE FLIGHT")
            };
            let exit_label = if berthed { tr(en, "Hangara dön", "Return to hangar") }
                else { tr(en, "Kokpite dön", "Return to cockpit") };
            let mut exit = false;
            let top = Area::new("walk_status".into()).anchor(Align2::CENTER_TOP, [0., 8.])
                .show(ctx, |ui| {
                    panel().show(ui, |ui| {
                        ui.set_max_width((rect.width() - 24.).min(620.));
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(CYAN, mode);
                            ui.label(&status);
                            exit = if mobile.compact || self.touch_ui {
                                mobile::label_button(ui, exit_label, 144., GOLD).clicked()
                            } else {
                                button(ui, exit_label, "B / Esc", GOLD).clicked()
                            };
                        });
                    });
                });
            self.flight_ui_regions[0] = Some(top.response.rect);
            let mut forward = 0.;
            let mut right = 0.;
            let bottom = Area::new("walk_controls".into()).anchor(Align2::CENTER_BOTTOM,[0., -10.])
                .show(ctx, |ui| {
                    panel().show(ui, |ui| {
                        ui.set_max_width((rect.width() - 24.).min(560.));
                        if mobile.compact || self.touch_ui {
                            ui.horizontal(|ui| {
                                use mobile::Icon::*;
                                let held = |ui: &mut Ui, icon, title| self.pad_touches.button(ui, icon, title, CYAN, false, false) as u8 as f64;
                                right -= held(ui, Left, tr(en, "Sola yürü", "Walk left"));
                                forward += held(ui, Forward, tr(en, "İleri yürü", "Walk forward"));
                                forward -= held(ui, Back, tr(en, "Geri yürü", "Walk backward"));
                                right += held(ui, Right, tr(en, "Sağa yürü", "Walk right"));
                            });
                            ui.label(tr(en, "Etrafa bakmak için sürükle.", "Drag to look around."));
                        } else {
                            ui.label(tr(en, "WASD / oklar · Yürü · Fareyi sürükle · Etrafa bak",
                                "WASD / arrows · Walk · Drag mouse to look"));
                        }
                    });
                });
            self.flight_ui_regions[1] = Some(bottom.response.rect);
            if let Some(walk) = &mut self.deck_walk {
                walk.touch_forward = forward;
                walk.touch_right = right;
            }
            if exit { self.deck_walk = None; self.walk_exit_pending = true; self.reset_touch_flight(); }
            return;
        }
        // Only assist in the forward cockpit. Match the target HUD's visible
        // region so a locked ship behind an instrument panel is not fireable
        // through assistance on narrow phones or short landscape windows.
        let k = (rect.width() / 1040.).min(rect.height() / 660.).clamp(0.42, 1.);
        let deck = if mobile.compact { 54. } else { 172. * k };
        s.set_aim_assist_view(if orbit.is_none() {
            effects::aim_assist_bounds(rect, deck)
        } else { None });
        self.flight_ui_regions.fill(None);
        self.mission_ui_region = None;
        let docked = s.pilot.docked_station_id.is_some();
        if !manual_flight_available(s) || !ctx.input(|i| i.focused) || self.menu || self.net.auth
            || self.guide_open || self.quick_chat.open || self.entry.is_some() || self.net.autopilot_pending() {
            self.manual_cruise = false;
        }
        let show_pad = ctx.input(|i| i.focused)
            && !self.menu
            && !self.net.auth
            && !self.guide_open
            && !self.net.session_replaced
            && !self.quick_chat.open
            && self.entry.is_none()
            && !docked
            && s.pilot.autopilot.is_none()
            && (self.touch_ui || rect.width() < 860.);
        if show_pad {
            self.pad_touches.read(ctx);
        } else {
            self.reset_touch_flight();
        }
        let pilot = &s.pilot;
        let loss = self.last_hull.replace(pilot.hull).unwrap_or(pilot.hull) - pilot.hull;
        if pilot.damage_flash > 0. && (loss > 0. || docked && !self.docked) {
            self.hit = pilot
                .last_notice
                .trim_start_matches(|c: char| !c.is_alphanumeric())
                .to_owned();
            if en {
                self.hit = english::message(&self.hit);
            }
            self.hit_until = s.time_sec + 3.;
        }
        let now = ctx.input(|i| i.time);
        if !docked {
            self.inspect_bay = false;
            self.bay_yaw = 0.;
            self.bay_pitch = 0.;
            self.touch_bay_yaw = 0.;
            self.touch_bay_pitch = 0.;
        } else if self.entry.is_none()
            && !self.menu
            && !self.net.auth
            && !self.guide_open
            && !self.quick_chat.open
            && !self.net.session_replaced
        {
            let (mut target_yaw, mut target_pitch) = if self.touch_ui {
                ctx.input(|i| {
                    if i.pointer.any_down() {
                        let r = i.screen_rect().size().max(vec2(1., 1.));
                        let d = i.pointer.delta();
                        self.touch_bay_yaw =
                            (self.touch_bay_yaw + (d.x / r.x) as f64 * 2.4).clamp(-0.92, 0.92);
                        self.touch_bay_pitch =
                            (self.touch_bay_pitch - (d.y / r.y) as f64 * 1.1).clamp(-0.28, 0.30);
                    }
                });
                (self.touch_bay_yaw, self.touch_bay_pitch)
            } else {
                ctx.input(|i| {
                    let r = i.screen_rect();
                    let delta = (i.pointer.hover_pos().unwrap_or(r.center()) - r.center())
                        / r.size().max(vec2(1., 1.));
                    let mut y = (delta.x as f64 * 1.95).clamp(-0.96, 0.96);
                    let mut p = (-delta.y as f64 * 0.72).clamp(-0.32, 0.34);
                    if i.key_down(egui::Key::A) || i.key_down(egui::Key::ArrowLeft) {
                        y = -0.92;
                    } else if i.key_down(egui::Key::D) || i.key_down(egui::Key::ArrowRight) {
                        y = 0.92;
                    }
                    if i.key_down(egui::Key::W) || i.key_down(egui::Key::ArrowUp) {
                        p = 0.30;
                    } else if i.key_down(egui::Key::S) || i.key_down(egui::Key::ArrowDown) {
                        p = -0.26;
                    }
                    (y, p)
                })
            };
            if !self.inspect_bay && !self.touch_ui {
                target_yaw = target_yaw.clamp(-0.88, 0.88);
                target_pitch = target_pitch.clamp(-0.26, 0.28);
            }
            self.bay_yaw += (target_yaw - self.bay_yaw) * 0.14;
            self.bay_pitch += (target_pitch - self.bay_pitch) * 0.14;
        } else {
            self.bay_yaw *= 0.88;
            self.bay_pitch *= 0.88;
        }
        if was_online != self.net.online() {
            self.docked = docked;
            self.entry = None;
        }
        self.begin_approach_parking(s, orbit);
        if docked != self.docked {
            self.docked = docked;
            self.refresh = 0.;
            self.entry = None;
            if docked {
                self.select_park_slot(s,true);
                self.entry = Some(now);
                self.menu = false;
                self.touch_cruise = false;
                self.tab = 2;
                *orbit = None;
            }
        }
        if docked {self.select_park_slot(s,false);} else {
            self.park_slot=None;self.parking=None;self.departing=None;self.departure_sent=None;
        }
        if self.parking.is_some_and(|start|s.time_sec-start>=approach::PARK_DURATION) {
            self.parking=None;
        }
        self.approach_station = s.pilot.autopilot.as_ref()
            .filter(|ap| ap.target_system_id == s.pilot.system_id)
            .and_then(|ap| ap.target_station_id.clone());
        if self
            .entry
            .is_some_and(|start| now - start >= approach::DURATION)
        {
            self.entry = None;
            self.menu = false;
        }
        if s.time_sec >= self.refresh {
            self.snapshot = serde_json::from_str(&s.state_json()).unwrap_or_default();
            if self.en {
                english::translate(&mut self.snapshot);
            }
            self.refresh = s.time_sec + if self.menu { 0.25 } else { 1.0 };
        }
        if self.quick_chat.open
            && (self.entry.is_some() || self.net.auth || self.guide_open || self.net.session_replaced)
        {
            self.quick_chat.close(ctx);
        }
        let pilot = &s.pilot;
        let external = orbit.is_some();
        let mut command = None;
        let painter = ctx.layer_painter(LayerId::background());
        let height = self.paint(&painter, rect, s, orbit.as_ref(), hover);
        if self.parking.is_some() || self.departing.is_some() || self.departure_sent.is_some() {
            self.mouse_blocked=true;
            let (label,p)=if let Some((start,_))=&self.departing {
                (tr(en,"PARK ALANINDAN AYRILIYOR","DEPARTING BERTH"),((s.time_sec-start)/approach::DEPART_DURATION).clamp(0.,1.))
            } else if self.departure_sent.is_some() {
                (tr(en,"KULE ONAYI BEKLENİYOR","AWAITING CLEARANCE"),1.)
            } else {
                (tr(en,"PARK ALANINA YERLEŞİYOR","MOVING TO BERTH"),((s.time_sec-self.parking.unwrap_or(s.time_sec))/approach::PARK_DURATION).clamp(0.,1.))
            };
            let at=pos2(rect.center().x,rect.bottom()-height-35.);
            let slot=self.park_slot.as_ref().map_or(1,|(_,i)|i+1);
            let box_r=Rect::from_center_size(at,vec2((rect.width()-20.).min(350.),48.));
            painter.rect_filled(box_r,6.,Color32::from_black_alpha(210));
            text(&painter,at-vec2(0.,5.),format!("{} · {}",label,slot),12.,CYAN);
            let left=box_r.left_bottom()+vec2(10.,-6.);
            painter.line_segment([left,left+vec2((box_r.width()-20.)*p as f32,0.)],Stroke::new(2_f32,GOLD));
            return;
        }
        if let Some(start) = self.entry {
            self.mouse_blocked = true;
            let t = ((now - start) / approach::DURATION) as f32;
            let station = pilot
                .docked_station_id
                .as_deref()
                .and_then(|id| s.universe.find_station(id))
                .map(|(_, st)| {
                    let name = if en {
                        st.name_en.as_deref().unwrap_or(&st.name)
                    } else {
                        &st.name
                    };
                    english::name(en, &st.id, name)
                })
                .unwrap_or_default();
            let stage = if t < 0.33 {
                tr(en, "İSTASYONA YAKLAŞMA", "STATION APPROACH")
            } else if t < 0.6 {
                tr(en, "HANGARA GİRİŞ", "ENTERING BAY")
            } else if t < 0.92 {
                tr(en, "İNİŞ", "LANDING")
            } else if nav::frontier::docked_site(s).is_some() {
                tr(en, "ŞANTİYEYE YANAŞILDI", "DOCKED AT CONSTRUCTION SITE")
            } else {
                tr(en, "BAĞLANTI KURULDU", "DOCKED")
            };
            let center = pos2(
                rect.center().x,
                rect.bottom() - height - if mobile.compact { 94. } else { 44. },
            );
            let width = (rect.width() - 20.).min(if mobile.compact { 280. } else { 380. });
            let box_r = Rect::from_center_size(center, vec2(width, 62.));
            painter.rect(
                box_r,
                6.,
                Color32::from_black_alpha(212),
                Stroke::new(1_f32, controls::EDGE),
                StrokeKind::Inside,
            );
            text(&painter, center - vec2(0., 12.), station, 14., WHITE);
            text(
                &painter,
                center + vec2(0., 8.),
                format!("{}  ·  {}", stage, tr(en, "Esc ile atla", "Esc to skip")),
                11.,
                CYAN,
            );
            let left = box_r.left_bottom() + vec2(10., -7.);
            painter.line_segment(
                [left, left + vec2((width - 20.) * t, 0.)],
                Stroke::new(2_f32, GOLD),
            );
            let skip = if mobile.compact {
                Area::new("skip-docking-cinematic".into())
                    .order(Order::Foreground)
                    .anchor(Align2::CENTER_BOTTOM, [0., -height - 8.])
                    .show(ctx, |ui| {
                        mobile::label_button(ui, tr(en, "Atla", "Skip"), 92., CYAN).clicked()
                    })
                    .inner
            } else {
                ctx.input(|i| i.pointer.any_click())
            };
            if skip {
                self.entry = None;
            }
            return;
        }
        if self.net.session_replaced {
            self.mouse_blocked = true;
            ctx.layer_painter(LayerId::background()).rect_filled(
                rect,
                0.,
                Color32::from_black_alpha(200),
            );
            let mut reclaim = false;
            let mut do_logout = false;
            egui::Window::new("SessionReplaced")
                .id(Id::new("session-replaced"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .title_bar(false)
                .resizable(false)
                .frame(
                    Frame::window(&ctx.style())
                        .fill(Color32::from_rgb(13, 19, 32))
                        .corner_radius(12.)
                        .inner_margin(20.)
                        .stroke(Stroke::new(1.5_f32, GOLD)),
                )
                .show(ctx, |ui| {
                    ui.set_width((rect.width() - 60.).clamp(240., 440.));
                    ui.spacing_mut().item_spacing.y = 12.;
                    ui.label(
                        RichText::new(tr(
                            en,
                            "⚠️ OTURUM BAŞKA SEKMEDE AÇILDI",
                            "⚠️ SESSION OPENED ELSEWHERE",
                        ))
                        .size(16.)
                        .strong()
                        .color(GOLD),
                    );
                    ui.label(
                        RichText::new(tr(
                            en,
                            "Bu pilot hesabı başka bir sekmede veya cihazda aktif edildi. Konum ve veri çakışmasını önlemek için bu sekme duraklatıldı.",
                            "This pilot account was opened in another tab or device. This tab has been paused to prevent position and data conflicts.",
                        ))
                        .size(13.)
                        .color(WHITE),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if button(
                            ui,
                            tr(en, "Bu Sekmede Devam Et", "Resume in This Tab"),
                            "",
                            CYAN,
                        )
                        .clicked()
                        {
                            reclaim = true;
                        }
                        if button(ui, tr(en, "Çıkış Yap", "Sign Out"), "", RED).clicked() {
                            do_logout = true;
                        }
                    });
                });
            if reclaim {
                self.net.reclaim_session();
            } else if do_logout {
                self.command(s, json!({"cmd":"logout"}));
            }
            return;
        }
        if self.net.auth {
            self.mouse_blocked = true;
            self.account(ctx, s);
            return;
        }
        if self.guide_open {
            self.mouse_blocked = true;
            self.guide_modal(ctx);
            return;
        }
        let has_uni_banner = !self.menu
            && !mobile.compact
            && (self.uni_banner_until > s.time_sec && !self.uni_banner.is_empty()
                || self.net.data["active_event"]["title"]
                    .as_str()
                    .is_some_and(|t| !t.is_empty()));
        let fg_damage =
            ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("damage-vignette")));
        effects::damage(
            &fg_damage,
            rect,
            s,
            en,
            if has_uni_banner { 52. } else { 0. },
        );
        // Track new Universea global notices & show live Universea event / announcement banner
        if let Some(arr) = self.net.data["global_notices"].as_array() {
            if let Some(last) = arr.last() {
                let nid = last["id"].as_i64().unwrap_or(0);
                if nid > self.last_global_notice_id {
                    let first_load = self.last_global_notice_id == 0;
                    self.last_global_notice_id = nid;
                    if !first_load {
                        let raw_tr = last["text"].as_str().unwrap_or("").trim();
                        let raw_en = last["text_en"].as_str().unwrap_or("").trim();
                        let (tr_s, en_s) = if !raw_en.is_empty() {
                            (raw_tr.to_string(), raw_en.to_string())
                        } else if let Some((a, b)) = raw_tr.split_once("  |  EN: ") {
                            (a.trim().to_string(), format!("🌌 [UNIVERSEA] {}", b.trim()))
                        } else {
                            (raw_tr.to_string(), String::new())
                        };
                        if !tr_s.is_empty() || !en_s.is_empty() {
                            self.uni_banner = tr_s;
                            self.uni_banner_en = en_s;
                            self.uni_banner_until = s.time_sec + 14.0;
                        }
                    }
                }
            }
        }
        let mut uni_shown = false;
        let mut desktop_notice_bottom: f32 = 64.;
        let mut notices_bottom: f32 = if mobile.compact { 56. } else { 65. };
        // Sky ephemeris is independent of the strategic news banner. Put its
        // compact bearing/time in the measured notice column, never over the
        // first-flight mission panel.
        let sky_notice = s.celestial_observation_status().map(|(kind,system_id,remaining)| {
            let system = s.universe.system(system_id).map(|sys|
                if en {sys.name_en.as_str()} else {sys.name.as_str()}).unwrap_or(system_id);
            let minutes=(remaining/60.).ceil().max(1.) as u64;
            let timing=if minutes>=60 {format!("{}{} {:02}{}",minutes/60,tr(en,"sa","h"),minutes%60,tr(en,"dk","m"))}
                else {format!("{}{}",minutes,tr(en,"dk","m"))};
            let direction=if system_id==pilot.system_id {
                tr(en,"Mor işareti takip et","Follow violet bearing")
            } else {tr(en,"Başka sistemde","In another system")};
            (format!("{} · {}",effects::celestial_title(kind,en),timing),
                format!("{system} · {direction}"))
        });
        let sky_card = |top:f32, compact:bool| -> f32 {
            let Some((title,detail))=sky_notice.as_ref() else { return top; };
            let color=effects::OBSERVATION_COLOR;
            let response=Area::new("sky-observation-notice".into())
                .order(Order::Foreground).interactable(false)
                .anchor(if compact {Align2::CENTER_TOP} else {Align2::RIGHT_TOP},
                    [if compact {0.} else {-14.},top])
                .show(ctx,|ui| {
                    Frame::NONE.fill(Color32::from_rgba_unmultiplied(12,18,32,224))
                        .stroke(Stroke::new(1_f32,color.gamma_multiply(0.65)))
                        .corner_radius(7.).inner_margin(Margin::symmetric(8,5))
                        .show(ui,|ui| {
                            ui.set_max_width(if compact {rect.width().min(310.)-16.} else {268.});
                            ui.label(RichText::new(title).color(color).size(12.).strong());
                            ui.label(RichText::new(detail).color(WHITE).size(10.5));
                        });
                });
            response.response.rect.bottom()-rect.top()+6.
        };
        if !self.menu && !mobile.compact {
            desktop_notice_bottom=sky_card(desktop_notice_bottom,false);
        }

        if !self.menu && !mobile.compact {
            let banner_text = if s.time_sec < self.uni_banner_until
                && (!self.uni_banner.is_empty() || !self.uni_banner_en.is_empty())
            {
                let picked = if en && !self.uni_banner_en.is_empty() {
                    self.uni_banner_en.clone()
                } else {
                    self.uni_banner.clone()
                };
                Some((CYAN, picked))
            } else if let Some(ev) = self.net.data["active_event"].as_object() {
                let title_tr = ev
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let title_en = ev
                    .get("title_en")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let summary_tr = ev
                    .get("summary")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let summary_en = ev
                    .get("summary_en")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let title = if en && !title_en.is_empty() {
                    title_en
                } else {
                    title_tr
                };
                let summary = if en && !summary_en.is_empty() {
                    summary_en
                } else {
                    summary_tr
                };
                if !title.is_empty() {
                    let msg = if summary.is_empty() {
                        format!("🌌 UNIVERSEA: {title}")
                    } else {
                        let concise: String = summary.chars().take(140).collect();
                        let more = if concise.len() < summary.len() { "…" } else { "" };
                        format!("🌌 UNIVERSEA · {title}: {concise}{more}")
                    };
                    Some((GOLD, msg))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some((col, msg)) = banner_text {
                uni_shown = true;
                let banner = Area::new("universea-event-banner".into())
                    .order(Order::Foreground)
                    .interactable(false)
                    .anchor(Align2::RIGHT_TOP, [-14., desktop_notice_bottom])
                    .show(ctx, |ui| {
                        Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(12, 18, 32, 224))
                            .stroke(Stroke::new(1_f32, col.gamma_multiply(0.75)))
                            .corner_radius(10.)
                            .inner_margin(Margin::symmetric(14, 7))
                            .show(ui, |ui| {
                                ui.set_width(268.);
                                ui.add(
                                    Label::new(RichText::new(msg).size(12.5).color(col))
                                        .wrap()
                                        .halign(Align::Center),
                                );
                            });
                    });
                desktop_notice_bottom = banner.response.rect.bottom() - rect.top() + 8.;
            }
        }
        if s.time_sec < self.hit_until {
            let mut at =
                if pilot.hazard_warning.is_some() || pilot.hull <= pilot.ship.max_hull() * 0.3 {
                    112.
                } else {
                    77.
                };
            if uni_shown {
                at += 46.;
            }
            let damage = Area::new("damage notice".into())
                .order(Order::Foreground)
                .interactable(false)
                .anchor(
                    Align2::CENTER_TOP,
                    [0., if mobile.compact { 54. } else { at }],
                )
                .show(ctx, |ui| {
                    panel().stroke(Stroke::new(1_f32, RED)).show(ui, |ui| {
                        ui.set_max_width(rect.width().min(480.) - 32.);
                        ui.colored_label(
                            RED,
                            format!(
                                "{}   ·   {} {:.0}%",
                                self.hit,
                                tr(en, "Gövde", "Hull"),
                                100. * pilot.hull / pilot.ship.max_hull()
                            ),
                        );
                    });
                });
            if mobile.compact {
                notices_bottom =
                    notices_bottom.max(damage.response.rect.bottom() - rect.top() + 6.);
            }
        }
        if !self.menu && !(mobile.short && mobile.compact) {
            if let Some(c) = &self.comms {
                if s.time_sec < c.until {
                    use crate::tts::VoiceRole;
                    let (accent, tag) = match c.role {
                        VoiceRole::Kragor => (RED, tr(en, "KRAGOR TELSİZİ", "KRAGOR COMMS")),
                        VoiceRole::Npc if matches!(c.speaker.as_str(),"Station Control"|"İstasyon Kulesi") =>
                            (CYAN,tr(en,"İSTASYON TELSİZİ","STATION COMMS")),
                        VoiceRole::Npc => (GOLD, tr(en, "KONVOY TELSİZİ", "CONVOY COMMS")),
                        VoiceRole::Pilot => (
                            Color32::from_rgb(86, 224, 152),
                            tr(en, "PİLOT TELSİZİ", "PILOT COMMS"),
                        ),
                        VoiceRole::Computer => (CYAN, tr(en, "GEMİ BİLGİSAYARI", "SHIP COMPUTER")),
                    };
                    let radio = Area::new("incoming-comms".into())
                        .order(Order::Foreground)
                        .interactable(false)
                        .anchor(
                            if mobile.compact { Align2::LEFT_TOP } else { Align2::RIGHT_TOP },
                            [
                                if mobile.compact { 8. } else { -14. },
                                if mobile.compact { notices_bottom } else { desktop_notice_bottom },
                            ],
                        )
                        .show(ctx, |ui| {
                            Frame::NONE
                                .fill(Color32::from_rgba_unmultiplied(8, 15, 28, 224))
                                .stroke(Stroke::new(1.2_f32, accent.gamma_multiply(0.85)))
                                .corner_radius(8.)
                                .inner_margin(Margin::symmetric(11, 8))
                                .show(ui, |ui| {
                                    ui.set_width(if mobile.compact { rect.width().min(330.) - 28. } else { 268. });
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.;
                                        // Animated 7-bar radio waveform
                                        let (wave_rect, _) =
                                            ui.allocate_exact_size(vec2(28., 14.), Sense::hover());
                                        let wp = ui.painter();
                                        let wt = s.time_sec as f32;
                                        for i in 0..7 {
                                            let fi = i as f32;
                                            let h = (0.28
                                                + 0.72
                                                    * ((wt * 11. + fi * 1.35).sin() * 0.5 + 0.5))
                                                * 12.;
                                            let x = wave_rect.left() + fi * 4. + 1.5;
                                            let cy = wave_rect.center().y;
                                            wp.line_segment(
                                                [pos2(x, cy - h * 0.5), pos2(x, cy + h * 0.5)],
                                                Stroke::new(2.2_f32, accent),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(format!("{tag} · {}", c.speaker))
                                                .size(10.5)
                                                .strong()
                                                .color(accent),
                                        );
                                    });
                                    ui.add_space(3.);
                                    ui.add(
                                        Label::new(RichText::new(&c.text).size(12.).color(WHITE))
                                            .wrap(),
                                    );
                                });
                        });
                    if mobile.compact {
                        notices_bottom =
                            notices_bottom.max(radio.response.rect.bottom() - rect.top() + 6.);
                    }
                }
            }
        }
        if !self.menu && mobile.compact && !mobile.short
            && notices_bottom < rect.height()*0.38 {
            notices_bottom=sky_card(notices_bottom,true);
        }
        let data = &self.snapshot;
        let bottom = rect.bottom() - height;
        self.flight_mouse_bottom = bottom;
        self.mouse_blocked = ctx.pointer_hover_pos().is_some_and(|p| p.y >= bottom);
        if !self.menu && !self.mouse_blocked && !ctx.is_pointer_over_area() {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
        let mut camera = false;
        self.touch_fwd = 0.;
        self.touch_strafe = 0.;
        self.touch_roll = 0.;
        self.touch_boost = false;
        if !self.menu && !docked && pilot.fuel <= 0.5 {
            self.mouse_blocked = true;
            Area::new("fuel-alert-card".into())
                .order(Order::Foreground)
                .anchor(Align2::CENTER_CENTER, [0., -24.])
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(54, 12, 18, 242))
                        .stroke(Stroke::new(2_f32, RED))
                        .corner_radius(14.)
                        .inner_margin(Margin::symmetric(24, 18))
                        .shadow(Shadow {
                            offset: [0, 12],
                            blur: 36,
                            spread: 4,
                            color: Color32::from_black_alpha(200),
                        })
                        .show(ui, |ui| {
                            ui.set_max_width((rect.width() - 48.).clamp(260., 440.));
                            ui.vertical_centered(|ui| {
                                ui.spacing_mut().item_spacing.y = 10.;
                                ui.label(
                                    RichText::new(tr(
                                        en,
                                        "⚠ ACİL DURUM: YAKIT TÜKENDİ!",
                                        "⚠ EMERGENCY: OUT OF FUEL!",
                                    ))
                                    .size(19.)
                                    .strong()
                                    .color(RED),
                                );
                                ui.label(
                                    RichText::new(tr(
                                        en,
                                        "Geminiz yakıtsız kaldı. Acil ikmal servisi çağırarak deponuzu %100 doldurabilirsiniz.",
                                        "Your ship is out of fuel. Call emergency refueling to refill 100% fuel.",
                                    ))
                                    .size(13.5)
                                    .color(WHITE),
                                );
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new(tr(
                                                en,
                                                "⚡ Acil İkmal Servisi Çağır",
                                                "⚡ Call Emergency Refuel",
                                            ))
                                            .strong()
                                            .size(15.)
                                            .color(WHITE),
                                        )
                                        .min_size(vec2(260., 44.))
                                        .fill(Color32::from_rgb(165, 32, 42))
                                        .stroke(Stroke::new(1.5_f32, RED)),
                                    )
                                    .clicked()
                                {
                                    command = Some(json!({"cmd":"emergency_refuel"}));
                                }
                            });
                        });
                });
        }
        if !self.menu {
            if !mobile.compact && rect.width() > 800. {
                Area::new("telemetry".into())
                    .fixed_pos(pos2(12., 10.))
                    .show(ctx, |ui| {
                        panel().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.colored_label(CYAN, RichText::new("WARPBOUND").strong());
                                if rect.width() > 1250. {
                                    ui.label(data["system_name"].as_str().unwrap_or(""));
                                    ui.separator();
                                }
                                if rect.width() > 1140. {
                                    ui.monospace(format!(
                                        "{} {:03.0}°   {} {:+.0}°",
                                        tr(en, "YÖN", "HDG"),
                                        pilot.basis.heading_deg(),
                                        tr(en, "EĞİM", "PITCH"),
                                        pilot.basis.pitch_deg()
                                    ));
                                    ui.colored_label(
                                        GOLD,
                                        if en {
                                            pilot
                                                .flight_status()
                                                .code()
                                                .replace('_', " ")
                                                .to_uppercase()
                                        } else {
                                            pilot.flight_status().label_tr().into()
                                        },
                                    );
                                }
                            });
                        });
                    });
            }
            if mobile.compact {
                let top = Area::new("mobile-controls".into())
                    .order(Order::Foreground)
                    .anchor(Align2::CENTER_TOP, [0., 4.])
                    .show(ctx, |ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        ui.horizontal(|ui| {
                            let w = ((rect.width() - 32. - 2. * mobile::TARGET) / 3.)
                                .clamp(44., 94.);
                            if mobile::label_button(ui, tr(en, "Pano", "Board"), w, WHITE).clicked()
                            {
                                account::board(en);
                            }
                            let (_, rank) = account::rank_badge(s, &self.net, en);
                            let profile = if self.net.storage_error {
                                tr(en, "Kayıt!", "Save!")
                            } else {
                                tr(en, "Pilot", "Pilot")
                            };
                            if mobile::label_button(
                                ui,
                                profile,
                                w,
                                if self.net.online() { GOLD } else { CYAN },
                            )
                            .on_hover_text(rank)
                            .clicked()
                            {
                                self.net.auth = true;
                                self.net.login = false;
                                self.until = 0.;
                            }
                            if mobile::label_button(ui, tr(en, "EN", "TR"), 44., WHITE).clicked() {
                                self.en = !en;
                                storage::write(
                                    storage::LANG,
                                    Some(if self.en { "en" } else { "tr" }),
                                );
                                self.refresh = 0.;
                            }
                            if !docked
                                && mobile::icon_button(
                                    ui,
                                    mobile::Icon::Camera,
                                    tr(en, "Kamerayı değiştir", "Switch camera"),
                                    WHITE,
                                    external,
                                )
                                .clicked()
                            {
                                camera = true;
                            }
                            if mobile::label_button(ui, tr(en, "Seyir", "Nav"), w, GOLD).clicked() {
                                self.menu = true;
                            }
                        });
                    });
                self.flight_ui_regions[0] = Some(top.response.rect);
            } else {
                // Keep Navigation outside the scrollable strip so it is
                // visible even with a long account label or a narrow window.
                let nav_width = 144.;
                let pinned = Area::new("pinned-navigation".into())
                    .anchor(Align2::RIGHT_TOP, [-8., 8.])
                    .show(ctx, |ui| {
                        if button(ui, tr(en, "Seyrüsefer", "Navigation"), "M", GOLD).clicked() {
                            self.menu = true;
                        }
                    });
                let controls = Area::new("controls".into())
                    .anchor(Align2::RIGHT_TOP, [-nav_width - 8., 8.])
                    .show(ctx, |ui| {
                        ScrollArea::horizontal()
                            .id_salt("top-controls-scroll")
                            .max_width((rect.width() - nav_width - 16.).max(120.))
                            .auto_shrink([true, true])
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().button_padding.x =
                                        if rect.width() < 880. { 5. } else { 9. };
                                    ui.spacing_mut().item_spacing.x = 5.;
                                    if button(ui, tr(en, "Pano", "Board"), "", WHITE).clicked() {
                                        account::board(en);
                                    }
                                    if rect.width() > 980.
                                        && button(ui, "GitHub", "", DIM).clicked()
                                    {
                                        account::open_url(account::GITHUB_URL);
                                    }
                                    if rect.width() > 980. {
                                        if let Some((os, url)) =
                                            account::detected_desktop_download()
                                        {
                                            if button(ui, &format!("⬇ {os}"), "", GOLD).clicked()
                                            {
                                                account::open_url(url);
                                            }
                                        }
                                    }
                                    let (r_icon, r_title) = account::rank_badge(s, &self.net, en);
                                    let label = if self.net.online() {
                                        if rect.width() >= 1120. {
                                            format!("{r_icon} {} · {r_title}", self.net.name)
                                        } else {
                                            format!("{r_icon} {r_title}")
                                        }
                                    } else if self.net.storage_error {
                                        tr(en, "Kayıt hatası", "Save error").into()
                                    } else if rect.width() < 680. {
                                        format!("{r_icon} {}", tr(en, "Hesap", "Account"))
                                    } else {
                                        format!(
                                            "{r_icon} {r_title} · {}",
                                            tr(en, "Giriş", "Sign in")
                                        )
                                    };
                                    if button(
                                        ui,
                                        &label,
                                        "",
                                        if self.net.online() { GOLD } else { CYAN },
                                    )
                                    .on_hover_text(format!(
                                        "{r_icon} {} · {r_title}",
                                        self.net.name
                                    ))
                                    .clicked()
                                    {
                                        self.net.auth = true;
                                        self.net.login = false;
                                        self.until = 0.;
                                    }
                                    if button(ui, tr(en, "EN", "TR"), "", WHITE).clicked() {
                                        self.en = !en;
                                        storage::write(
                                            storage::LANG,
                                            Some(if self.en { "en" } else { "tr" }),
                                        );
                                        self.refresh = 0.;
                                        if !self.tts_off && !self.muted {
                                            self.tts_ping = Some((
                                                "Dil Türkçe olarak ayarlandı.",
                                                "Language set to English.",
                                            ));
                                        }
                                    }
                                    if !docked && (self.touch_ui || rect.width() < 860.) {
                                        let cam_lbl = format!("📷 {}", tr(en, "Kamera", "Cam"));
                                        if button(
                                            ui,
                                            &cam_lbl,
                                            "V",
                                            if external { GOLD } else { WHITE },
                                        )
                                        .clicked()
                                        {
                                            camera = true;
                                        }
                                    }
                                });
                            });
                    });
                self.flight_ui_regions[0] = Some(pinned.response.rect.union(controls.response.rect));
            }
        }
        if show_pad {
            let pad = Area::new("touch-pad".into())
                .order(Order::Foreground)
                .anchor(
                    if mobile.split {
                        Align2::LEFT_BOTTOM
                    } else {
                        Align2::CENTER_BOTTOM
                    },
                    [if mobile.split { 8. } else { 0. }, -height - 4.],
                )
                .show(ctx, |ui| {
                    Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(10, 18, 30, 205))
                        .stroke(Stroke::new(1_f32, CYAN.gamma_multiply(0.45)))
                        .corner_radius(10.)
                        .inner_margin(Margin::same(6))
                        .show(ui, |ui| {
                            use mobile::Icon::*;
                            ui.spacing_mut().item_spacing = vec2(4., 4.);
                            let pad_btn = |ui: &mut Ui, icon, label, col| {
                                self.pad_touches.button(ui, icon, label, col, false, false)
                            };
                            ui.horizontal(|ui| {
                                if pad_btn(ui, RollLeft, tr(en, "Sola yat", "Roll left"), WHITE) {
                                    self.touch_roll -= 1.;
                                }
                                if pad_btn(ui, Forward, tr(en, "İleri", "Forward"), CYAN) {
                                    self.touch_fwd = 1.;
                                }
                                let boost_label = if self.touch_turbo {
                                    tr(en, "Turbo açık · Kapat", "Boost on · Turn off")
                                } else {
                                    tr(en, "Turbo kapalı · Aç", "Boost off · Turn on")
                                };
                                if self.pad_touches.button(
                                    ui,
                                    Boost,
                                    boost_label,
                                    CYAN,
                                    self.touch_turbo,
                                    true,
                                ) {
                                    self.touch_turbo = !self.touch_turbo;
                                }
                                if pad_btn(ui, RollRight, tr(en, "Sağa yat", "Roll right"), WHITE)
                                {
                                    self.touch_roll += 1.;
                                }
                            });
                            ui.horizontal(|ui| {
                                if pad_btn(ui, Left, tr(en, "Sola kay", "Strafe left"), WHITE) {
                                    self.touch_strafe -= 1.;
                                }
                                if pad_btn(
                                    ui,
                                    Back,
                                    tr(en, "Geri / seyri bırak", "Reverse / stop cruise"),
                                    WHITE,
                                ) {
                                    self.touch_cruise = false;
                                    self.manual_cruise = false;
                                    self.touch_turbo = false;
                                    self.touch_fwd = -1.;
                                }
                                if pad_btn(ui, Right, tr(en, "Sağa kay", "Strafe right"), WHITE) {
                                    self.touch_strafe += 1.;
                                }
                                if self.pad_touches.button(
                                    ui,
                                    Cruise,
                                    tr(en, "Sabit ileri", "Cruise"),
                                    DIM,
                                    self.touch_cruise,
                                    true,
                                ) && self.touch_fwd >= 0.
                                {
                                    self.touch_cruise = !self.touch_cruise;
                                }
                            });
                        });
                });
            self.flight_ui_regions[1] = Some(pad.response.rect);
            if self.touch_fwd >= 0. && (self.touch_cruise || self.touch_turbo) {
                self.touch_fwd = 1.;
            }
            self.touch_boost = self.touch_turbo && self.touch_fwd > 0.;
        }
        if !self.menu {
            // Missions and the checklist own the left column. Universea and
            // radio use the measured right column, never a guessed text height.
            let mission_y = if mobile.compact { notices_bottom } else { 65. };
            let mut checklist_y = mission_y;
            if let Some(m) = data["active_missions"].get(0) {
                let mission_w = if rect.width() < 560. { 195. } else { 245. };
                let mission = Area::new("mission".into())
                    .movable(false)
                    .fixed_pos(pos2(14., mission_y))
                    .show(ctx, |ui| {
                        panel().show(ui, |ui| {
                            ui.set_max_width(mission_w);
                            ui.colored_label(GOLD, tr(en, "AKTİF GÖREV", "ACTIVE MISSION"));
                            ui.add(Label::new(m["title"].as_str().unwrap_or("")).truncate());
                            if !mobile.compact || !mobile.short {
                                ui.colored_label(
                                    CYAN,
                                    format!(
                                        "{} t  ·  {} GPL  ·  {}",
                                        m["amount"],
                                        m["reward"],
                                        english::mission_time(en, m)
                                    ),
                                );
                            }
                            if !docked && !external && pilot.autopilot.is_none()
                                && m["id"] == "gorev_ilk_kurye" {
                                ui.separator();
                                let hint = if mobile.short && mobile.compact {
                                    if self.touch_ui { tr(en, "Sürükle · İleri / 🔒", "Drag · Forward / 🔒") }
                                    else { tr(en, "Fareyle dön · W veya L", "Mouse to turn · W or L") }
                                } else if self.touch_ui {
                                    tr(en, "Altın hedefe doğru sürükle. İleri'yi basılı tut veya Sabit ileri'ye dokun.",
                                        "Drag toward the gold target. Hold Forward or tap Cruise.")
                                } else {
                                    tr(en, "Fareyi altın hedefe yönelt. W’yi basılı tutarak hızlan veya L ile sabit gazı aç.",
                                        "Move the mouse toward the gold target. Hold W to accelerate, or tap L for cruise.")
                                };
                                ui.label(RichText::new(hint).size(12.).color(WHITE));
                                if self.net.autopilot_pending() {
                                    ui.colored_label(GOLD, tr(en, "Otopilot: sunucu bekleniyor", "Autopilot: awaiting server"));
                                } else if mobile.compact && mobile.short {
                                    ui.colored_label(GOLD, tr(en,"Otopilot ↓", "Autopilot ↓"));
                                } else if button(ui, tr(en, "Otopilotu başlat", "Start autopilot"), "P", GOLD).clicked() {
                                    command = Some(json!({"cmd":"quick_autopilot"}));
                                }
                                if !mobile.short { ui.label(RichText::new(tr(en,"M: Seyrüsefer", "M: Navigation")).size(11.5).color(DIM)); }
                            } else if !docked && !external && m["id"] == "gorev_ilk_kurye" {
                                if let Some(ap) = &pilot.autopilot {
                                    ui.colored_label(CYAN, tr(en,"OTOPİLOT AKTİF", "AUTOPILOT ACTIVE"));
                                    ui.label(RichText::new(if en { english::message(&ap.target_name) } else { ap.target_name.clone() }).size(12.).color(CYAN));
                                }
                            }
                        });
                    });
                self.mission_ui_region = Some(mission.response.rect);
                checklist_y = mission.response.rect.bottom() + 8.;
            }
            if !external {
                self.first_flight
                    .draw(ctx, en, checklist_y, mobile.compact && mobile.short);
            }
            let (action_center, action_w, action_bottom) = if mobile.compact || show_pad {
                mobile.action_bounds(rect, height, show_pad)
            } else {
                (rect.center().x, rect.width() - 24., height + 10.)
            };
            let actions = Area::new(Id::new((
                "actions",
                docked,
                pilot.autopilot.is_some(),
                rect.width() as u32,
            )))
            .default_width(action_w)
            .anchor(
                Align2::CENTER_BOTTOM,
                [action_center - rect.center().x, -action_bottom],
            )
            .show(ctx, |ui| {
                ui.set_width(action_w.max(1.));
                if mobile.compact {
                    ui.spacing_mut().interact_size.y = mobile::TARGET;
                    ui.spacing_mut().item_spacing = vec2(4., 4.);
                }
                ui.vertical_centered(|ui| {
                    let notice = |ui: &mut Ui, color: Color32, message: String| {
                        ui.add(
                            Label::new(
                                RichText::new(format!("  {message}  "))
                                    .color(color)
                                    .background_color(Color32::from_black_alpha(205)),
                            )
                            .wrap()
                            .halign(Align::Center),
                        );
                    };
                    if let Some(ap) = &pilot.autopilot {
                        notice(
                            ui,
                            CYAN,
                            format!(
                                "{}  ·  {}  ·  {}  ·  {:.0} s",
                                tr(en, "OTOPİLOT AKTİF", "AUTOPILOT ACTIVE"),
                                if en {
                                    english::message(&ap.target_name)
                                } else {
                                    ap.target_name.clone()
                                },
                                match ap.stage {
                                    yorunge_core::flight::AutopilotStage::Aligning => tr(en, "HİZALANIYOR", "ALIGNING"),
                                    yorunge_core::flight::AutopilotStage::Cruising => tr(en, "SEYİRDE", "CRUISING"),
                                    _ => if en {
                                        match pilot.flight_status() {
                                            yorunge_core::flight::FlightStatus::WarpCharging => "WARP CHARGING",
                                            yorunge_core::flight::FlightStatus::WarpTransit => "WARP TRANSIT",
                                            yorunge_core::flight::FlightStatus::WarpArrival => "WARP ARRIVAL",
                                            yorunge_core::flight::FlightStatus::Docking => "DOCKING",
                                            _ => "EN ROUTE",
                                        }
                                    } else { pilot.flight_status().label_tr() },
                                },
                                ap.total_eta_sec
                            ),
                        );
                    }
                    if self.net.autopilot_pending() && pilot.autopilot.is_none() {
                        notice(ui, GOLD, tr(en,"OTOPİLOT İSTEĞİ · SUNUCU BEKLENİYOR", "AUTOPILOT REQUESTED · AWAITING SERVER").into());
                    }
                    if self.manual_cruise && pilot.autopilot.is_none() && !docked {
                        notice(ui, CYAN, tr(en,"SABİT GAZ AÇIK · L / S İLE KAPAT", "CRUISE ON · L / S TO STOP").into());
                    }
                    if pilot.scan_active {
                        ui.add(
                            ProgressBar::new(pilot.scan_progress as f32)
                                .desired_width(200.)
                                .show_percentage(),
                        );
                    }
                    if s.time_sec < self.until && !(mobile.compact && mobile.short && !docked)
                        && !(pilot.autopilot.is_some() && self.toast.starts_with(tr(en,
                            "Otopilot isteği gönderildi", "Autopilot requested"))) {
                        notice(ui, GOLD, self.toast.clone());
                    }
                    if self.net.can_name_planets()
                        && button(ui, tr(en, "Gezegene Ad Ver", "Name a Planet"), "", GOLD)
                            .clicked()
                    {
                        self.tab = 5;
                        self.menu = true;
                    }
                    if docked {
                        if let Some((_,slot))=&self.park_slot {
                            notice(ui,DIM,format!("{} {}",tr(en,"PARK ALANI","BERTH"),slot+1));
                        }
                        if nav::frontier::docked_status(ui, s, &self.net, en, true) {
                            self.tab = 2;
                            self.menu = true;
                        }
                        if DeckWalk::available(pilot) && button(ui, tr(en, "Güvertede yürü", "Walk deck"), "B", CYAN).clicked() {
                            command = Some(json!({"cmd":"walk_deck"}));
                        }
                        if button(ui, tr(en, "İstasyondan Ayrıl", "Undock"), "", CYAN).clicked() {
                            command = Some(json!({"cmd":"undock"}));
                        }
                        return;
                    }
                    let flight_buttons = |ui: &mut Ui| {
                        if !mobile.compact {
                            let pad = ((action_w - self.action_width) * 0.5).max(0.);
                            ui.add_space(pad);
                        }
                        let start = ui.cursor().left();

                        ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                        if rect.width() < 760. {
                            ui.spacing_mut().button_padding.x = 6.;
                            ui.spacing_mut().item_spacing.x = 4.;
                        }
                        if !docked
                            && pilot.flight_status()
                                != yorunge_core::flight::FlightStatus::WarpTransit
                        {
                            if let Some(cmd) = convoy::controls(ui, s, &self.net, en)
                                .or_else(|| effects::target_controls(ui, s, en)) {
                                command = Some(json!({"cmd":cmd}));
                            }
                        }
                        let mut action = |label: &str, cmd: &str| {
                            let (name, key) = label.split_once("  ").unwrap_or((label, ""));
                            let tint = match cmd {
                                "cancel_autopilot" | "emergency_refuel" => RED,
                                "toggle_mining" | "toggle_autopilot_turbo" => GOLD,
                                _ => CYAN,
                            };
                            if button(ui, name, key, tint).clicked() {
                                command = Some(json!({"cmd":cmd}));
                            }
                        };
                        if DeckWalk::available(pilot) {
                            action(tr(en, "Güvertede yürü  B", "Walk deck  B"), "walk_deck");
                        }
                        if let Some(ap) = &pilot.autopilot {
                            if matches!(
                                ap.stage,
                                yorunge_core::flight::AutopilotStage::Aligning
                                    | yorunge_core::flight::AutopilotStage::Cruising
                            ) {
                                action(
                                    if ap.turbo {
                                        "Turbo ON  Shift"
                                    } else {
                                        "Turbo  Shift"
                                    },
                                    "toggle_autopilot_turbo",
                                );
                            }
                            action(
                                tr(en, "Otopilotu iptal et", "Cancel autopilot"),
                                "cancel_autopilot",
                            );
                        } else {
                            if !show_pad && !self.net.autopilot_pending() {
                                action(if self.manual_cruise { tr(en,"Sabit gazı kapat  L","Cruise off  L") }
                                    else { tr(en,"Sabit gaz  L","Cruise  L") }, "toggle_manual_cruise");
                            }
                            let starter = pilot.active_missions.iter().any(|m|m.id == "gorev_ilk_kurye");
                            if quick_autopilot_route(s).is_some() && !self.net.autopilot_pending() {
                                if starter && ((mobile.compact && mobile.short) || external) {
                                    action(tr(en,"Otopilotu başlat  P","Start autopilot  P"), "quick_autopilot");
                                } else if !starter {
                                    action(tr(en,"Hedefe otopilot  P","Autopilot to target  P"), "quick_autopilot");
                                }
                            }
                            if !data["can_dock_station"].is_null() {
                                action(tr(en, "Yanaş  F", "Dock  F"), "dock");
                            }
                            if data["can_mine"] == true || pilot.mining_active {
                                action(
                                    tr(en, "Maden lazeri  Space", "Mining laser  Space"),
                                    "toggle_mining",
                                );
                            }
                            if !data["exploration"]["can_scan_id"].is_null() {
                                action(tr(en, "Tara  T", "Scan  T"), "start_scan");
                            }
                            if pilot.fuel <= 0. {
                                action(tr(en, "Acil ikmal", "Emergency fuel"), "emergency_refuel");
                            }
                        }
                        if !mobile.compact {
                            self.action_width =
                                (ui.cursor().left() - start - ui.spacing().item_spacing.x).max(0.);
                        }
                    };
                    if mobile.compact {
                        ui.horizontal_wrapped(flight_buttons);
                    } else {
                        ScrollArea::horizontal()
                            .id_salt("flight buttons")
                            .max_width(action_w)
                            .auto_shrink([true, true])
                            .show(ui, |ui| {
                                ui.horizontal(flight_buttons);
                            });
                    }
                });
            });
            self.flight_ui_regions[2] = Some(actions.response.rect);
        } else {
            command = self.navigation(ctx, s);
        }
        if camera && !docked {
            *orbit = if external {
                None
            } else {
                Some(Orbit::default())
            };
        }
        if self.quick_chat.open {
            if self.menu || self.net.auth || self.guide_open || self.entry.is_some() {
                self.quick_chat.close(ctx);
            } else {
                self.mouse_blocked = true;
                self.reset_touch_flight();
                let toast = (self.until > s.time_sec).then_some(self.toast.as_str());
                command = self.quick_chat.draw(
                    ctx,
                    en,
                    mobile.compact,
                    &mut self.net,
                    &self.snapshot,
                    toast,
                );
            }
        }
        if let Some(cmd) = command {
            if cmd["cmd"] == "walk_deck" && self.entry.is_none() && DeckWalk::available(&s.pilot) {
                self.reset_touch_flight();
                self.inspect_bay = false;
                self.deck_walk = Some(DeckWalk::new(&s.pilot));
                *orbit = None;
            } else {
                self.command(s, cmd);
            }
        }
    }
}

fn paint_output(
    renderer: &mut egui_wgpu::Renderer,
    ctx: &Context,
    out: FullOutput,
    d: &wgpu::Device,
    q: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    size: [u32; 2],
) {
    let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
    let rect_w = ctx.screen_rect().width();
    let render_ppp = if rect_w > 0.0 && size[0] > 0 {
        size[0] as f32 / rect_w
    } else {
        out.pixels_per_point
    };
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point: render_ppp,
    };
    for (id, delta) in out.textures_delta.set {
        renderer.update_texture(d, q, id, &delta);
    }
    let buffers = renderer.update_buffers(d, q, encoder, &jobs, &screen);
    if !buffers.is_empty() {
        q.submit(buffers);
    }
    let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Cockpit"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
    for id in out.textures_delta.free {
        renderer.free_texture(&id);
    }
}
#[cfg(test)]
pub fn mining_fixture(sim: &mut Simulation) {
    use yorunge_core::{math::Vec3, universe::Asteroid};
    sim.time_sec = 1.27;
    sim.pilot.mining_active = true;
    sim.pilot.vel = Vec3::new(80., 0., 370.);
    sim.universe.system_mut("merkez").unwrap().asteroids.insert(
        0,
        Asteroid {
            id: "preview".into(),
            pos: sim.pilot.pos.add(Vec3::new(-140., 35., 410.)),
            radius: 32.,
            max_ore: 10.,
            ore_remaining: 10.,
            rot_phase: 0.,
        },
    );
}
#[cfg(test)]
pub fn render_test(
    d: &wgpu::Device,
    q: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    scene: &str,
) {
    let ctx = Context::default();
    let mut ui = Interface::new(&ctx);
    ui.net.auth = scene == "account";
    ui.menu = matches!(scene, "navigation" | "stars" | "comms");
    ui.tab = match scene {
        "stars" => 1,
        "comms" => 7,
        _ => 0,
    };
    let mut sim = Simulation::new();
    if let Some(i) = ["missions", "trade", "ships", "discovery", "services"]
        .iter()
        .position(|&n| n == scene)
    {
        ui.menu = true;
        ui.tab = 2 + i;
        if scene != "discovery" {
            ui.docked = true;
            sim.pilot.docked_station_id = Some("merkez_limani".into());
            sim.pilot.hull = 72.;
            sim.pilot.fuel = 64.;
        }
    }
    match scene {
        "mining_fx" => mining_fixture(&mut sim),
        "combat" | "offscreen" | "unlocked" => {
            sim.kragor_zones_from_server = true;
            sim.kragor_zones.push(("merkez".into(), 2, 100., 30));
            sim.step(0.016);
            sim.raiders[0].pos = sim
                .pilot
                .pos
                .add(yorunge_core::math::Vec3::new(460., 100., 1000.));
            sim.pilot.locked_raider_id = Some(sim.raiders[0].id.clone());
            if scene == "offscreen" {
                sim.raiders[0].pos = sim
                    .pilot
                    .pos
                    .add(yorunge_core::math::Vec3::new(-500., 50., -450.));
            }
            if scene == "unlocked" {
                sim.pilot.locked_raider_id = None;
            }
            sim.shield = 16.;
            sim.raiders[0].beam_timer = 0.23;
            sim.pilot.hull = 27.;
            sim.pilot.damage_flash = 0.85;
            sim.pilot.last_notice = "Gövde hasarı".into();
            ui.last_hull = Some(44.);
        }
        "transit" | "arrival" | "charging" => {
            sim.start_autopilot("kusak", None, None).unwrap();
            ui.toast = "Warp otopilotu başlatıldı: Sınır Sistemi (16.7 IY, yakıt: 59)".into();
            ui.until = 5.;
            sim.pilot.autopilot.as_mut().unwrap().stage =
                yorunge_core::flight::AutopilotStage::WarpTransit;
            sim.pilot.warp_intensity = 1.;
            if scene == "charging" {
                sim.pilot.autopilot.as_mut().unwrap().stage =
                    yorunge_core::flight::AutopilotStage::WarpCharging;
                sim.pilot.warp_intensity = 0.48;
            }
            if scene == "arrival" {
                sim.pilot.autopilot.as_mut().unwrap().stage =
                    yorunge_core::flight::AutopilotStage::WarpArrival;
                sim.pilot.warp_intensity = 0.7;
            }
            sim.time_sec = 1.785;
        }
        "opening" | "entry" | "landing" => {
            ui.docked = true;
            sim.pilot.docked_station_id = Some("merkez_limani".into());
            ui.entry = Some(
                2. - approach::DURATION
                    * match scene {
                        "opening" => 0.08,
                        "entry" => 0.37,
                        _ => 0.76,
                    },
            );
        }
        "ship_loss_title" | "ship_loss_black" | "ship_loss_return" => {
            // Simulate a committed guest rescue for the actual UI timeline.
            sim.ship_loss_epoch = 1;
            sim.pilot.docked_station_id = Some("merkez_limani".into());
            sim.pilot.hull = 35.;
            sim.pilot.credits = 950;
        }
        "hangar" | "inspect_bay" => {
            ui.inspect_bay = scene == "inspect_bay";
            ui.docked = true;
            sim.pilot.docked_station_id = Some("merkez_limani".into());
        }
        "boost" => {
            sim.input.boost = true;
            sim.input.thrust_fwd = 1.;
            sim.time_sec = 1.785;
        }
        _ => {}
    }
    let mut renderer =
        egui_wgpu::Renderer::new(d, wgpu::TextureFormat::Rgba8UnormSrgb, None, 1, false);
    let frames: &[f64] = match scene {
        "ship_loss_title" => &[0., 0.1, 0.2],
        "ship_loss_black" => &[0., 0.1, 2.2],
        "ship_loss_return" => &[0., 2.4, 3.3, 3.4],
        _ => &[0., 1., 2.],
    };
    for (i,&frame_time) in frames.iter().enumerate() {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
            time: Some(frame_time),
            ..Default::default()
        };
        let mut out = ctx.run(input, |c| ui.show(c, &mut sim, &mut None, (0., 0.)));
        if i + 1 == frames.len() {
            paint_output(&mut renderer, &ctx, out, d, q, encoder, view, [1280, 720]);
        } else {
            for (id, delta) in out.textures_delta.set.drain(..) {
                renderer.update_texture(d, q, id, &delta);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_press_cruise_obeys_normal_thrust_and_cancels_safely() {
        let mut ui = Interface::new(&Context::default());
        let mut s = Simulation::new();
        ui.command(&mut s, json!({"cmd":"toggle_manual_cruise"}));
        assert!(ui.manual_cruise);
        for _ in 0..120 {
            let thrust = resolve_manual_thrust(&mut ui.manual_cruise, 0., manual_flight_available(&s));
            s.set_input(thrust, 0., 0., 0., 0.);
            s.step(1./60.);
        }
        assert!(s.pilot.vel.len() > 100., "one tap must accelerate over multiple frames");
        assert_eq!(resolve_manual_thrust(&mut ui.manual_cruise, -1., true), -1.);
        assert!(!ui.manual_cruise);
        ui.manual_cruise = true;
        assert_eq!(resolve_manual_thrust(&mut ui.manual_cruise, 0., false), 0.);
        assert!(!ui.manual_cruise);
        ui.manual_cruise = true;
        ui.quick_autopilot(&mut s);
        assert!(!ui.manual_cruise && s.pilot.autopilot.is_some());
    }

    #[test]
    fn first_courier_autopilot_shortcut_uses_actual_destination_and_delivers() {
        let ctx=Context::default();
        let mut ui=Interface::new(&ctx);
        let mut s=Simulation::new();
        s.pilot.target_id=Some("merkez_limani".into());
        assert_eq!(quick_autopilot_route(&s).unwrap()["station_id"], "yorunge_pazari");
        ui.quick_autopilot(&mut s);
        assert_eq!(s.pilot.autopilot.as_ref().unwrap().target_station_id.as_deref(),Some("yorunge_pazari"));
        // No keyboard hold, aim alignment or other steps needed.
        for _ in 0..24000 { s.step(0.02); if s.pilot.docked_station_id.is_some() { break; } }
        assert_eq!(s.pilot.docked_station_id.as_deref(), Some("yorunge_pazari"));
        assert!(s.pilot.active_missions.iter().all(|m| m.id!="gorev_ilk_kurye"));
    }

    #[test]
    fn clicking_first_mission_and_navigation_autopilot_from_actual_layout() {
        fn centers(shape:&egui::epaint::Shape, needle:&str, out:&mut Vec<Pos2>) {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text.contains(needle) => out.push(t.pos + t.galley.rect.center().to_vec2()),
                egui::epaint::Shape::Vec(children) => children.iter().for_each(|s|centers(s,needle,out)),
                _=>{}
            }
        }
        for (menu,w,h,touch,same_frame) in [(false,1280.,720.,false,false),(true,1280.,720.,false,true),(false,390.,844.,true,true),(false,667.,270.,true,true)] {
            let ctx=Context::default(); let mut ui=Interface::new(&ctx); ui.en=true; ui.menu=menu; ui.touch_ui=touch;
            ui.net.initialized=true; let mut s=Simulation::new();
            let screen=Rect::from_min_size(Pos2::ZERO,vec2(w,h));
            let frame=|ui:&mut Interface,s:&mut Simulation,t,events| ctx.run(RawInput{screen_rect:Some(screen),time:Some(t),focused:true,events,..Default::default()},|c|ui.show(c,s,&mut None,(0.,0.)));
            let _=frame(&mut ui,&mut s,0.,vec![]); let out=frame(&mut ui,&mut s,0.03,vec![]);
            let points=|needle:&str|{ let mut result=Vec::new(); for shape in &out.shapes { let mut p=Vec::new(); centers(&shape.shape,needle,&mut p); result.extend(p.into_iter().filter(|p| screen.contains(*p)&&shape.clip_rect.contains(*p))); } result };
            let ap=points("Start autopilot");
            let click=if menu { let selected=points("Selected"); assert!(!selected.is_empty(), "Selected row not visible"); *ap.iter().min_by(|a,b| (a.y-selected[0].y).abs().total_cmp(&(b.y-selected[0].y).abs())).unwrap() }
                else { assert_eq!(ap.len(),1,"starter AP is a single direct action"); ap[0] };
            let _=frame(&mut ui,&mut s,0.06,vec![Event::PointerMoved(click)]);
            let event=|pressed|Event::PointerButton{pos:click,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
            if same_frame { let _=frame(&mut ui,&mut s,0.09,vec![event(true),event(false)]); }
            else { for (t,pressed) in [(0.09,true),(0.12,false)] { let _=frame(&mut ui,&mut s,t,vec![event(pressed)]); } }
            assert_eq!(s.pilot.autopilot.as_ref().and_then(|a|a.target_station_id.as_deref()),Some("yorunge_pazari"),"{w}x{h} menu={menu} click {click:?}");
            assert!(!ui.menu);
        }
    }

    #[test]
    fn desktop_flight_pointer_excludes_controls_and_windscreen_remains_steerable() {
        let ctx=Context::default(); let mut ui=Interface::new(&ctx); let mut s=Simulation::new();
        let screen=Rect::from_min_size(Pos2::ZERO,vec2(1280.,720.));
        for t in [0.,0.03] {let _=ctx.run(RawInput{screen_rect:Some(screen),time:Some(t),focused:true,..Default::default()},|c|ui.show(c,&mut s,&mut None,(0.,0.)));}
        let top=ui.flight_ui_regions[0].expect("desktop top controls");
        let mission=ui.mission_ui_region.expect("mission hitbox");
        assert!(ui.flight_pointer_blocked(top.center()));
        assert!(ui.flight_pointer_blocked(mission.center()));
        assert!(ui.flight_pointer_blocked(pos2(1270.,40.)));
        assert!(ui.flight_pointer_blocked(pos2(640.,710.)));
        assert!(!ui.flight_pointer_blocked(pos2(640.,360.)));
    }

    #[test]
    fn first_flight_hints_and_autopilot_feedback_survive_long_simultaneous_notices() {
        use crate::tts::{ActiveComms, VoiceRole};
        fn positions(shape: &egui::epaint::Shape, needle: &str, out: &mut Vec<Rect>) {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text.contains(needle) =>
                    out.push(t.galley.rect.translate(t.pos.to_vec2())),
                egui::epaint::Shape::Vec(children) => {
                    for child in children { positions(child, needle, out); }
                }
                _ => {}
            }
        }
        for (w,h,en) in [(1280.,720.,true),(820.,500.,false)] {
            let ctx=Context::default();
            let mut ui=Interface::new(&ctx);
            ui.en=en;
            ui.net.initialized=true;
            ui.uni_banner= "Universea duyurusu. ".repeat(14);
            ui.uni_banner_en= "Universea announcement. ".repeat(14);
            ui.uni_banner_until=100.;
            ui.comms=Some(ActiveComms {role:VoiceRole::Npc,speaker:"Convoy".into(),
                text:"Long radio message from the supply convoy. ".repeat(6),until:100.});
            let mut sim=Simulation::new();
            let screen=Rect::from_min_size(Pos2::ZERO,vec2(w,h));
            let frame=|ui:&mut Interface,sim:&mut Simulation| ctx.run(
                RawInput{screen_rect:Some(screen),focused:true,..Default::default()},
                |ctx|ui.show(ctx,sim,&mut None,(0.,0.)));
            let _=frame(&mut ui,&mut sim);
            let output=frame(&mut ui,&mut sim);
            let find=|needle:&str| {
                let mut result=Vec::new();
                for clip in &output.shapes { positions(&clip.shape,needle,&mut result); }
                result
            };
            let mission=find(tr(en,"AKTİF GÖREV","ACTIVE MISSION"));
            let hints=find(tr(en,"W’yi basılı tutarak","Hold W to accelerate"));
            let banner=find(tr(en,"Universea duyurusu","Universea announcement"));
            let radio=find(tr(en,"KONVOY TELSİZİ","CONVOY COMMS"));
            // The selected navigation cue must use the same name as the
            // localized mission and route panel, not raw Turkish metadata.
            assert!(!find(tr(en,"Yörünge Pazarı · 7.56 km","Orbital Market · 7.56 km")).is_empty());
            assert!(!mission.is_empty() && !hints.is_empty() && !banner.is_empty() && !radio.is_empty(), "{w}: missing mission, hint, banner or radio");
            assert!(mission[0].right()<banner[0].left() && hints[0].right()<radio[0].left());
            assert!(banner[0].bottom() <= radio[0].top(), "the radio must be below the measured Universea banner");
            ui.command(&mut sim,json!({"cmd":"start_autopilot","system_id":"merkez","station_id":"yorunge_pazari"}));
            assert!(sim.pilot.autopilot.is_some());
            let _=frame(&mut ui,&mut sim);
            let output=frame(&mut ui,&mut sim);
            let mut found=Vec::new();
            for clip in &output.shapes {positions(&clip.shape,tr(en,"OTOPİLOT AKTİF","AUTOPILOT ACTIVE"),&mut found);}
            assert!(!found.is_empty(), "confirmed autopilot status missing");
        }
    }

    #[test]
    fn full_and_low_shield_and_revealed_base_hull_are_visible_on_desktop_and_compact_hud() {
        use yorunge_core::math::Vec3;
        fn labels(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(t) => out.push(t.galley.job.text.trim().to_owned()),
                egui::epaint::Shape::Vec(children) => {
                    for child in children { labels(child, out); }
                }
                _ => {}
            }
        }
        for (w, h, touch, en) in [(1050., 650., false, true), (320., 568., true, false), (667., 270., true, true)] {
            let ctx = Context::default();
            let mut ui = Interface::new(&ctx);
            ui.en = en;
            ui.touch_ui = touch;
            let mut sim = Simulation::new();
            sim.pilot.system_id = "sinir".into();
            sim.pilot.pos = Vec3::ZERO;
            sim.pilot.docked_station_id = None;
            let sys = sim.universe.systems.iter_mut().find(|s| s.id == "sinir").unwrap();
            sys.bodies.clear();
            sys.stations.clear();
            let pos = sim.pilot.basis.forward.scale(1000.);
            let rear = pos.scale(-1.);
            sim.handle_command_json(&json!({"cmd":"sync_from_server","kragor_campaign":{"systems":[
                {"system_id":"sinir","bases":[
                    {"id":"visible","state":"active","pos":[pos.x,pos.y,pos.z],"hp":347,"max_hp":600},
                    {"id":"unrevealed","state":"active","hp":293,"max_hp":600},
                    {"id":"destroyed","state":"destroyed","pos":[pos.x,pos.y,pos.z],"hp":0,"max_hp":600},
                    {"id":"rear","state":"active","pos":[rear.x,rear.y,rear.z],"hp":298,"max_hp":600}
                ]},{"system_id":"kusak","bases":[{"id":"remote","state":"active","pos":[pos.x,pos.y,pos.z],"hp":299,"max_hp":600}]}]
            }}).to_string());
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w,h));
            for shield in [yorunge_core::combat::MAX_SHIELD, 16., 0.] {
                sim.shield = shield;
                let output = ctx.run(RawInput {screen_rect:Some(screen), ..Default::default()}, |ctx| {
                    ui.paint(&ctx.layer_painter(LayerId::background()), screen, &sim, None, (0.,0.));
                });
                let mut visible = Vec::new();
                for clipped in output.shapes { labels(&clipped.shape, &mut visible); }
                assert!(visible.iter().any(|t| t == tr(en,"KALKAN","SHIELD")), "{w}x{h} no shield label");
                let shield_label = format!("{shield:.0}/40");
                assert!(visible.iter().any(|t| t == &shield_label), "{w}x{h} no shield amount");
                let hull_label = format!("{} 347/600", tr(en,"GÖVDE","HULL"));
                assert!(visible.iter().any(|t| t == &hull_label), "{w}x{h} no base health");
                for hidden in ["293/600","298/600","299/600","0/600"] {
                    assert!(!visible.iter().any(|t| t.contains(hidden)), "hidden, rear or destroyed health leaked");
                }
            }
        }
    }

    #[test]
    fn docked_deck_button_opens_walk_and_returns_to_hangar_on_desktop_and_phone() {
        fn label_center(shape: &egui::epaint::Shape, needle: &str) -> Option<Pos2> {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text.contains(needle) =>
                    Some(t.pos + t.galley.rect.center().to_vec2()),
                egui::epaint::Shape::Vec(children) => children.iter().find_map(|s| label_center(s, needle)),
                _ => None
            }
        }
        for (w,h,touch) in [(1280.,720.,false),(390.,844.,true)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w,h));
            let ctx=Context::default();
            let mut ui=Interface::new(&ctx);
            ui.en=true; ui.touch_ui=touch; ui.docked=true;
            let mut sim=Simulation::new();
            sim.pilot.docked_station_id=Some("merkez_limani".into());
            let original=sim.pilot.pos;
            let frame=|ui:&mut Interface, sim:&mut Simulation, time, events| ctx.run(
                RawInput{screen_rect:Some(screen), time:Some(time), focused:true, events,..Default::default()},
                |ctx| ui.show(ctx,sim,&mut None,(0.,0.)));
            let click=|ui:&mut Interface,sim:&mut Simulation,at:Pos2,time:f64| {
                for (t,pressed) in [(time,true),(time+0.02,false)] {
                    let _=frame(ui,sim,t,vec![Event::PointerMoved(at),Event::PointerButton{
                        pos:at,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);
                }
            };
            let _=frame(&mut ui,&mut sim,0.,vec![]);
            let output=frame(&mut ui,&mut sim,0.02,vec![]);
            let at=output.shapes.iter().find_map(|s|label_center(&s.shape,"Walk deck")).expect("walk button");
            assert!(screen.contains(at));
            click(&mut ui,&mut sim,at,0.04);
            assert!(ui.deck_walk.as_ref().is_some_and(|walk| walk.valid_for(&sim.pilot)));
            let _=frame(&mut ui,&mut sim,0.08,vec![]);
            let output=frame(&mut ui,&mut sim,0.10,vec![]);
            let at=output.shapes.iter().find_map(|s|label_center(&s.shape,"Return to hangar")).expect("return button");
            assert!(output.shapes.iter().any(|s|label_center(&s.shape,"CREW DECK · DOCKED").is_some()));
            click(&mut ui,&mut sim,at,0.12);
            assert!(ui.deck_walk.is_none() && ui.walk_exit_pending);
            assert_eq!(sim.pilot.pos,original);
            assert_eq!(sim.pilot.docked_station_id.as_deref(),Some("merkez_limani"));
        }
    }

    #[test]
    fn mobile_deck_walk_holds_movement_and_automatically_returns() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(390., 844.));
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        ui.touch_ui = true;
        ui.en = true;
        let mut sim = Simulation::new();
        sim.start_autopilot("merkez", Some("yorunge_pazari"), None).unwrap();
        ui.deck_walk = Some(DeckWalk::new(&sim.pilot));
        let frame = |ui: &mut Interface, sim: &mut Simulation, time, events| {
            let _ = ctx.run(RawInput {
                screen_rect: Some(screen), time: Some(time), focused: true, events, ..Default::default()
            }, |ctx| ui.show(ctx, sim, &mut None, (0.,0.)));
        };
        for time in [0.,0.02,0.04] { frame(&mut ui,&mut sim,time,vec![]); }
        let pad = ui.flight_ui_regions[1].unwrap();
        let top = ui.flight_ui_regions[0].unwrap();
        assert!(screen.contains_rect(pad) && screen.contains_rect(top) && !pad.intersects(top));
        let point = pad.min + vec2(76.,29.);
        let touch = |phase| Event::Touch { device_id: TouchDeviceId(1), id: TouchId(1),
            phase, pos: point, force: None };
        frame(&mut ui,&mut sim,0.08,vec![touch(TouchPhase::Start)]);
        assert_eq!(ui.deck_walk.as_ref().unwrap().touch_forward,1.);
        frame(&mut ui,&mut sim,4.2,vec![]);
        assert_eq!(ui.deck_walk.as_ref().unwrap().touch_forward,1.);
        frame(&mut ui,&mut sim,4.3,vec![touch(TouchPhase::End)]);
        assert_eq!(ui.deck_walk.as_ref().unwrap().touch_forward,0.);
        sim.pilot.autopilot.as_mut().unwrap().stage = yorunge_core::flight::AutopilotStage::Docking;
        frame(&mut ui,&mut sim,4.4,vec![]);
        assert!(ui.deck_walk.is_none());
        assert!(ui.walk_exit_pending);
        assert_eq!(ui.touch_fwd,0.);
    }

    #[test]
    fn mobile_hold_survives_long_press_and_turbo_tap_latches_until_toggled_or_cancelled() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(390., 844.));
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        ui.touch_ui = true;
        let mut sim = Simulation::new();
        let frame = |ui: &mut Interface, sim: &mut Simulation, time, focused, events| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    focused,
                    events,
                    ..Default::default()
                },
                |ctx| ui.show(ctx, sim, &mut None, (0., 0.)),
            );
        };
        let touch = |id, phase, pos| Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(id),
            phase,
            pos,
            force: None,
        };
        let pointer = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        use egui::TouchPhase::{Cancel, End, Move, Start};
        for t in [0., 0.02, 0.04] {
            frame(&mut ui, &mut sim, t, true, vec![]);
        }
        let pad = ui.flight_ui_regions[1].unwrap();
        let forward = pad.min + vec2(76., 28.);
        let turbo = pad.min + vec2(124., 28.);
        let reverse = pad.min + vec2(76., 76.);
        frame(
            &mut ui,
            &mut sim,
            0.08,
            true,
            vec![
                touch(1, Start, forward),
                Event::PointerMoved(forward),
                pointer(forward, true),
            ],
        );
        assert_eq!(ui.touch_fwd, 1.);
        for time in [0.4, 0.85, 1.4, 4.2] {
            frame(&mut ui, &mut sim, time, true, vec![]);
            assert_eq!(ui.touch_fwd, 1., "forward cut off after {time}s");
        }
        // A second finger can toggle Turbo without releasing the first.
        frame(&mut ui, &mut sim, 4.3, true, vec![touch(2, Start, turbo)]);
        frame(&mut ui, &mut sim, 4.4, true, vec![touch(2, End, turbo)]);
        assert!(ui.touch_boost);
        frame(
            &mut ui,
            &mut sim,
            4.5,
            true,
            vec![
                touch(1, End, forward),
                pointer(forward, false),
                Event::PointerGone,
            ],
        );
        assert_eq!((ui.touch_fwd, ui.touch_boost), (1., true));

        frame(
            &mut ui,
            &mut sim,
            4.6,
            true,
            vec![touch(3, Start, turbo), touch(3, End, turbo)],
        );
        assert_eq!((ui.touch_fwd, ui.touch_boost), (0., false));
        frame(
            &mut ui,
            &mut sim,
            4.7,
            true,
            vec![
                touch(4, Start, turbo),
                touch(4, Move, forward),
                touch(4, End, forward),
            ],
        );
        assert!(!ui.touch_boost, "dragging away did not tap Turbo");
        frame(&mut ui, &mut sim, 4.8, true, vec![touch(5, Start, forward)]);
        assert_eq!(ui.touch_fwd, 1.);
        frame(
            &mut ui,
            &mut sim,
            4.9,
            true,
            vec![touch(5, Cancel, forward)],
        );
        assert_eq!(ui.touch_fwd, 0.);

        frame(
            &mut ui,
            &mut sim,
            5.0,
            true,
            vec![touch(6, Start, turbo), touch(6, End, turbo)],
        );
        assert!(ui.touch_boost);
        frame(&mut ui, &mut sim, 5.1, true, vec![touch(7, Start, reverse)]);
        assert_eq!((ui.touch_fwd, ui.touch_boost), (-1., false));
        frame(&mut ui, &mut sim, 5.2, true, vec![touch(7, End, reverse)]);
        assert_eq!(ui.touch_fwd, 0.);

        frame(
            &mut ui,
            &mut sim,
            5.3,
            true,
            vec![touch(8, Start, turbo), touch(8, End, turbo)],
        );
        assert!(ui.touch_boost);
        frame(&mut ui, &mut sim, 5.4, false, vec![]);
        frame(&mut ui, &mut sim, 5.5, true, vec![]);
        assert_eq!((ui.touch_fwd, ui.touch_boost), (0., false));
    }

    #[test]
    fn mobile_skip_button_ends_entry_and_keeps_pilot_docked() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(390., 844.));
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        ui.en = true;
        ui.touch_ui = true;
        ui.docked = true;
        ui.entry = Some(0.);
        let mut sim = Simulation::new();
        sim.pilot.docked_station_id = Some("merkez_limani".into());
        let input = |time, events| RawInput {
            screen_rect: Some(rect),
            time: Some(time),
            events,
            ..Default::default()
        };
        for time in [0.2, 0.3] {
            let _ = ctx.run(input(time, vec![]), |c| {
                ui.show(c, &mut sim, &mut None, (0., 0.))
            });
        }
        let region = ctx
            .memory(|m| m.area_rect(Id::new("skip-docking-cinematic")))
            .unwrap();
        assert!(region.height() >= mobile::TARGET);
        let point = region.center();
        for (time, pressed) in [(0.4, true), (0.5, false)] {
            let pointer = Event::PointerButton {
                pos: point,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let _ = ctx.run(
                input(time, vec![Event::PointerMoved(point), pointer]),
                |c| ui.show(c, &mut sim, &mut None, (0., 0.)),
            );
        }
        assert!(ui.entry.is_none(), "skip button did not end cinematic");
        assert_eq!(
            sim.pilot.docked_station_id.as_deref(),
            Some("merkez_limani")
        );
    }

    #[test]
    fn mobile_hud_keeps_primary_touch_regions_separate_after_rotation() {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        ui.touch_ui = true;
        let mut sim = Simulation::new();
        for (width, height) in [
            (320., 568.),
            (390., 844.),
            (780., 360.),
            (667., 270.),
            (390., 844.),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
            for _ in 0..3 {
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ctx| {
                        ui.show(ctx, &mut sim, &mut None, (0., 0.));
                    },
                );
            }
            let [Some(top), Some(pad), Some(actions)] = ui.flight_ui_regions else {
                panic!("missing mobile control region");
            };
            assert!(
                screen.expand(0.5).contains_rect(top),
                "{width}x{height}: {top:?}"
            );
            assert!(
                screen.expand(0.5).contains_rect(pad),
                "{width}x{height}: {pad:?}"
            );
            assert!(
                screen.expand(0.5).contains_rect(actions),
                "{width}x{height}: {actions:?}"
            );
            assert!(
                !pad.intersects(actions),
                "{width}x{height}: {pad:?} vs {actions:?}"
            );
            assert!(!top.intersects(pad));
            assert!(top.height() >= 44. && pad.height() >= 88.);
        }
    }

    #[test]
    fn navigation_stays_clickable_and_chat_opens_only_from_help_or_shortcut() {
        fn find_text(shape: &egui::epaint::Shape, label: &str) -> Option<Rect> {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text.trim().starts_with(label) => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()))
                }
                egui::epaint::Shape::Vec(children) => {
                    children.iter().find_map(|shape| find_text(shape, label))
                }
                _ => None,
            }
        }
        fn text_center(out: &FullOutput, screen: Rect, label: &str) -> Option<Pos2> {
            out.shapes.iter().find_map(|s| {
                let text = find_text(&s.shape, label)?;
                (screen.contains_rect(text) && s.clip_rect.expand(1.).contains_rect(text))
                    .then(|| text.center())
            })
        }
        for (width, height, touch, nav_label) in [
            (320., 568., true, "Nav"),
            (667., 270., true, "Nav"),
            (835., 620., false, "Navigation"),
        ] {
            let ctx = Context::default();
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
            let mut sim = Simulation::new();
            let mut ui = Interface::new(&ctx);
            ui.en = true;
            ui.touch_ui = touch;
            let input = |time, events| RawInput {
                time: Some(time),
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let frame = |ui: &mut Interface, sim: &mut Simulation, time, events| {
                ctx.run(input(time, events), |c| ui.show(c, sim, &mut None, (0., 0.)))
            };
            let click = |ui: &mut Interface, sim: &mut Simulation, at, point| {
                for (offset, pressed) in [(0., true), (0.03, false)] {
                    let event = Event::PointerButton {
                        pos: point,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    };
                    let _ = frame(ui, sim, at + offset, vec![Event::PointerMoved(point), event]);
                }
            };
            let _ = frame(&mut ui, &mut sim, 0.1, vec![]);
            let out = frame(&mut ui, &mut sim, 0.2, vec![]);
            assert!(text_center(&out, screen, "Chat").is_none(), "chat leaked into HUD");
            let nav = text_center(&out, screen, nav_label).expect("navigation not visible");
            click(&mut ui, &mut sim, 0.3, nav);
            assert!(ui.menu, "{width} px navigation button not clickable");

            ui.guide_open = true;
            let _ = frame(&mut ui, &mut sim, 0.7, vec![]);
            let out = frame(&mut ui, &mut sim, 0.8, vec![]);
            let chat = text_center(&out, screen, "Galaxy Chat [C]")
                .unwrap_or_else(|| {
                    let shapes = out.shapes.iter().filter_map(|shape| {
                        match &shape.shape {
                            egui::epaint::Shape::Text(t) => Some((t.galley.job.text.as_str(), t.pos, shape.clip_rect)),
                            _ => None,
                        }
                    }).take(25).collect::<Vec<_>>();
                    panic!("chat missing from help at {width}x{height}: {shapes:?}");
                });
            click(&mut ui, &mut sim, 0.9, chat);
            assert!(ui.quick_chat.open && !ui.menu && !ui.guide_open);
        }
    }

    #[test]
    fn a_lost_ship_reveals_hangar_directly_and_closes_deck_and_external_camera() {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        let mut sim = Simulation::new();
        ui.deck_walk = Some(DeckWalk::new(&sim.pilot));
        let mut orbit = Some(Orbit::default());
        let frame = |ui: &mut Interface, sim: &mut Simulation, orbit: &mut Option<Orbit>, time| {
            let _ = ctx.run(RawInput{
                time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(390.,844.))),
                ..Default::default()
            }, |ctx| ui.show(ctx,sim,orbit,(0.,0.)));
        };
        // The sim's guest rescue has already selected its real berth, but the
        // transition must never let docking or deck UI show in front of black.
        sim.ship_loss_epoch = 1;
        sim.pilot.docked_station_id = Some("merkez_limani".into());
        frame(&mut ui,&mut sim,&mut orbit,0.);
        assert!(ui.loss.active);
        assert!(ui.docked && ui.entry.is_none());
        assert!(ui.deck_walk.is_none() && orbit.is_none());
        frame(&mut ui,&mut sim,&mut orbit,2.4);
        assert!(ui.loss.active);
        frame(&mut ui,&mut sim,&mut orbit,3.4);
        assert!(!ui.loss.active);
        frame(&mut ui,&mut sim,&mut orbit,3.5);
        assert!(ui.docked && ui.entry.is_none());
        // Subsequent ordinary departures/arrivals still get the normal movie.
        sim.pilot.docked_station_id = None;
        frame(&mut ui,&mut sim,&mut orbit,4.);
        sim.pilot.docked_station_id = Some("merkez_limani".into());
        frame(&mut ui,&mut sim,&mut orbit,5.);
        assert!(ui.entry.is_some());
    }

    #[test]
    fn docking_reveals_terminal_then_resets() {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        let mut s = Simulation::new();
        for (time, docked, entering, menu) in [
            (0., false, false, false),
            (1., true, true, false),
            (3., true, true, false),
            (4.3, true, true, false),
            (1. + approach::DURATION + 0.1, true, false, false),
            (9., false, false, false),
            (10., true, true, false),
            (11., false, false, false),
        ] {
            s.pilot.docked_station_id = docked.then(|| "merkez_limani".into());
            if !docked {
                ui.menu = false;
            }
            let _ = ctx.run(
                RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                    ..Default::default()
                },
                |ctx| ui.show(ctx, &mut s, &mut None, (0., 0.)),
            );
            assert_eq!(ui.entry.is_some(), entering);
            assert_eq!(ui.menu, menu);
        }
    }
    #[test]
    fn approach_handoff_starts_parking_before_first_docked_render() {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        let mut sim = Simulation::new();
        let mut orbit = Some(Orbit::default());
        sim.pilot.docked_station_id = None;
        ui.approach_station = Some("yorunge_pazari".into());
        assert!(!ui.begin_approach_parking(&sim, &mut orbit));
        sim.time_sec = 20.;
        sim.pilot.docked_station_id = Some("yorunge_pazari".into());
        assert!(ui.begin_approach_parking(&sim, &mut orbit));
        assert_eq!(ui.parking, Some(20.));
        assert!(ui.park_slot.is_some() && ui.entry.is_none() && orbit.is_none());
        sim.time_sec += 1.;
        assert!(!ui.begin_approach_parking(&sim, &mut orbit));
        assert_eq!(ui.parking, Some(20.));
    }
    #[test]
    fn local_menus_and_commands() {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        let mut s = Simulation::new();
        let mut orbit = None;
        for docked in [false, true] {
            ui.docked = docked;
            if docked {
                s.pilot.docked_station_id = Some("merkez_limani".into());
            }
            for en in [false, true] {
                ui.en = en;
                ui.refresh = 0.;
                ui.menu = true;
                for tab in 0..8 {
                    ui.tab = tab;
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                        ..Default::default()
                    };
                    let out = ctx.run(input, |ctx| ui.show(ctx, &mut s, &mut orbit, (0., 0.)));
                    assert!(!out.shapes.is_empty());
                    assert_eq!(
                        ui.snapshot["system_name"],
                        tr(en, "Merkez Sistemi", "Core System")
                    );
                }
            }
        }
        let credits = s.pilot.credits;
        ui.command(
            &mut s,
            json!({"cmd":"buy_commodity","commodity":"gida","amount":1}),
        );
        assert!(s.pilot.credits < credits);
        ui.command(
            &mut s,
            json!({"cmd":"start_autopilot","system_id":"merkez","station_id":"yorunge_pazari"}),
        );
        assert!(ui.departing.is_some() && s.pilot.docked_station_id.is_some() && s.pilot.autopilot.is_none());
        let berth=ui.park_slot.clone();
        s.time_sec+=approach::DEPART_DURATION+0.1;
        let _=ctx.run(RawInput::default(),|ctx|ui.show(ctx,&mut s,&mut orbit,(0.,0.)));
        assert!(s.pilot.autopilot.is_some() && !ui.menu && s.pilot.docked_station_id.is_none());
        assert!(berth.is_some() && ui.departing.is_none());
        ui.command(&mut s, json!({"cmd":"cancel_autopilot"}));
        assert!(s.pilot.autopilot.is_none());
    }
}
