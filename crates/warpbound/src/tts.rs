// Client-side multilingual (TR + EN) Neural TTS & Radio Comms Director.
// Browser (WASM): Piper ONNX (`web/piper-tts.js` + WebAudio Radio DSP) with Web Speech fallback.
// Native: Local Piper ONNX (`~/.warpbound/voices/`) when present, else OS TTS (macOS/Windows/Linux).
use std::collections::HashMap;
use yorunge_core::{flight::FlightStatus, Simulation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceRole {
    Computer,
    Kragor,
    Npc,
    Pilot,
}

impl VoiceRole {
    #[cfg(target_arch = "wasm32")]
    fn as_str(self) -> &'static str {
        match self {
            Self::Computer => "computer",
            Self::Kragor => "kragor",
            Self::Npc | Self::Pilot => "npc",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActiveComms {
    pub role: VoiceRole,
    pub speaker: String,
    pub text: String,
    pub until: f64,
}

#[derive(Default)]
pub struct Tts {
    backend: Backend,
    initialized: bool,
    was_docked: bool,
    pending_dock_announcement: Option<String>,
    last_status: Option<FlightStatus>,
    was_autopilot: bool,
    tower_target: Option<String>,
    last_shield: f64,
    was_hull_critical: bool,
    was_fuel_critical: bool,
    last_hazard: Option<String>,
    last_kills: u8,
    last_cargo_used: u32,
    last_drops: usize,
    next_global: f64,
    next_shield_warn: f64,
    next_hull_warn: f64,
    next_fuel_warn: f64,
    next_hazard_warn: f64,
    next_hail: f64,
    hail_cooldowns: HashMap<String, f64>,
    active_comms: Option<ActiveComms>,
    recorded_hails: Vec<(VoiceRole, String, String, String)>,
    was_enabled: bool,
    preloaded_lang: Option<bool>,
}

fn sanitize_speech(raw: &str, max_chars: usize) -> String {
    let clean: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max_chars {
        return clean;
    }
    let mut out: String = clean.chars().take(max_chars.saturating_sub(1)).collect();
    if let Some(idx) = out.rfind(' ') {
        if idx > max_chars / 2 {
            out.truncate(idx);
        }
    }
    let trimmed = out.trim_end_matches([',', ';', ':', '-', ' ']);
    format!("{trimmed}…")
}

impl Tts {
    pub fn silence(&mut self) {
        self.backend.stop();
        self.active_comms = None;
        self.pending_dock_announcement = None;
    }

    pub fn active_comms(&self, now: f64) -> Option<ActiveComms> {
        self.active_comms.as_ref().filter(|c| now < c.until).cloned()
    }

    pub fn drain_recorded_hails(&mut self) -> Vec<(VoiceRole, String, String, String)> {
        std::mem::take(&mut self.recorded_hails)
    }

    fn emit(&mut self, role: VoiceRole, speaker: String, text: String, en: bool, now: f64) {
        let dur = (2.6 + (text.chars().count() as f64) * 0.068).clamp(3.2, 8.5);
        self.active_comms = Some(ActiveComms {
            role,
            speaker,
            text: text.clone(),
            until: now + dur,
        });
        if !cfg!(test) {
            self.backend.speak(&text, en, role);
        }
    }

    pub fn update(&mut self, s: &Simulation, muted: bool, enabled: bool, en: bool) {
        let active = enabled && !muted;
        let a = &s.pilot;
        let docked = a.docked_station_id.is_some();
        let status = a.flight_status();
        let ap = a.autopilot.is_some();
        let tower_target = a.autopilot.as_ref()
            .filter(|route| !docked && route.target_system_id==a.system_id
                && matches!(status,FlightStatus::Autopilot|FlightStatus::Docking))
            .and_then(|route| route.target_station_id.clone());
        let tower_changed = tower_target.is_some() && tower_target != self.tower_target;
        self.tower_target = tower_target;
        let hull_crit = a.hull / a.ship.max_hull().max(1.) <= 0.30;
        let fuel_crit = !docked && a.fuel / a.ship.max_fuel().max(1.) <= 0.15;
        let cargo_used = a.cargo_used();
        let drops = s.drops.len();
        let kills = s.combat_events[2];
        let now = s.time_sec;

        if self.active_comms.as_ref().is_some_and(|c| now >= c.until) {
            self.active_comms = None;
        }

        if !self.initialized {
            self.initialized = true;
            self.was_docked = docked;
            self.last_status = Some(status);
            self.was_autopilot = ap;
            self.last_shield = s.shield;
            self.was_hull_critical = hull_crit;
            self.was_fuel_critical = fuel_crit;
            self.last_hazard = a.hazard_warning.clone();
            self.last_kills = kills;
            self.last_cargo_used = cargo_used;
            self.last_drops = drops;
            self.was_enabled = active;
            return;
        }

        let mut phrase: Option<(VoiceRole, String, String, bool)> = None;
        if !active {
            self.pending_dock_announcement = None;
            if self.was_enabled {
                self.backend.stop();
                self.active_comms = None;
            }
            self.was_enabled = false;
        } else {
            self.was_enabled = true;

            if self.preloaded_lang != Some(en) {
                self.preloaded_lang = Some(en);
                self.backend.preload(en);
            }

            let comp = if en { "Ship Computer" } else { "Gemi Bilgisayarı" };

            // A local station's clearance is an NPC radio transmission, not
            // the generic ship computer. It fires once on accepted autopilot,
            // never on a rejected button press or a distant warp target.
            if tower_changed {
                let speaker = if en { "Station Control" } else { "İstasyon Kulesi" };
                let tr_line = "Yanaşma izni verildi. Hangar girişine yönelin.";
                let en_line = "Docking clearance granted. Proceed to the hangar entrance.";
                self.recorded_hails.push((VoiceRole::Npc,speaker.into(),tr_line.into(),en_line.into()));
                phrase = Some((VoiceRole::Npc,speaker.into(),if en {en_line} else {tr_line}.into(),true));
            }
            // 1. Docking / Undocking
            else if docked != self.was_docked {
                if docked {
                    self.pending_dock_announcement = a.docked_station_id.clone();
                } else {
                    self.pending_dock_announcement = None;
                    let line = if en {
                        "Undocked. Flight systems online."
                    } else {
                        "İstasyondan ayrılındı. Uçuş sistemleri aktif."
                    };
                    phrase = Some((VoiceRole::Computer, comp.into(), line.into(), true));
                }
            }
            // 2. Warp transitions
            else if self.last_status != Some(status) {
                let line = match status {
                    FlightStatus::WarpCharging => Some(if en {
                        "Warp core charging."
                    } else {
                        "Warp çekirdeği yükleniyor."
                    }),
                    FlightStatus::WarpTransit => Some(if en {
                        "Warp drive engaged."
                    } else {
                        "Warp atlayışı başladı."
                    }),
                    FlightStatus::WarpArrival => Some(if en {
                        "System arrival complete."
                    } else {
                        "Sisteme varıldı."
                    }),
                    _ => None,
                };
                if let Some(l) = line {
                    phrase = Some((VoiceRole::Computer, comp.into(), l.into(), true));
                }
            }
            // 3. Combat kill
            else if kills != self.last_kills {
                let line = if en { "Target destroyed." } else { "Hedef imha edildi." };
                phrase = Some((VoiceRole::Computer, comp.into(), line.into(), true));
            }
            // 4. Loot pickup
            else if !docked && drops < self.last_drops && cargo_used > self.last_cargo_used {
                let line = if en { "Loot collected." } else { "Ganimet toplandı." };
                phrase = Some((VoiceRole::Computer, comp.into(), line.into(), false));
            }
            // 5. Shields depleted
            else if !docked && self.last_shield > 1.0 && s.shield <= 0.1 && now >= self.next_shield_warn {
                self.next_shield_warn = now + 12.;
                let line = if en { "Shields depleted!" } else { "Kalkanlar düştü!" };
                phrase = Some((VoiceRole::Computer, comp.into(), line.into(), true));
            }
            // 6. Hull critical
            else if !docked && hull_crit && !self.was_hull_critical && now >= self.next_hull_warn {
                self.next_hull_warn = now + 18.;
                let line = if en {
                    "Warning! Hull critical."
                } else {
                    "Uyarı! Gövde kritik seviyede."
                };
                phrase = Some((VoiceRole::Computer, comp.into(), line.into(), true));
            }
            // 7. Fuel critical
            else if !docked && fuel_crit && !self.was_fuel_critical && now >= self.next_fuel_warn {
                self.next_fuel_warn = now + 25.;
                let line = if en {
                    "Warning! Fuel critical."
                } else {
                    "Uyarı! Yakıt kritik seviyede."
                };
                phrase = Some((VoiceRole::Computer, comp.into(), line.into(), true));
            }
            // 8. Sector hazard entered
            else if !docked
                && a.hazard_warning.is_some()
                && self.last_hazard.is_none()
                && now >= self.next_hazard_warn
            {
                self.next_hazard_warn = now + 20.;
                let line = if en {
                    "Warning! Environmental hazard detected."
                } else {
                    "Uyarı! Çevresel tehlike bölgesi."
                };
                phrase = Some((VoiceRole::Computer, comp.into(), line.into(), true));
            }
            // 9. Autopilot engaged
            else if !docked && ap && !self.was_autopilot {
                let line = if en { "Autopilot engaged." } else { "Otopilot devrede." };
                phrase = Some((VoiceRole::Computer, comp.into(), line.into(), false));
            }
        }

        // 10. Dynamic Universea Kragor & NPC Radio Hails when flying in space
        // Always record into Comms stream even when audio/TTS is muted; only speak when active.
        if phrase.is_none()
            && !docked
            && !matches!(
                status,
                FlightStatus::WarpCharging | FlightStatus::WarpTransit | FlightStatus::WarpArrival
            )
            && now >= self.next_hail
            && (!active || self.active_comms.is_none())
        {
            // Priority A: nearby Kragor Raider threat hail (within 2,800m)
            if let Some(enemy) = s.raiders.iter().find(|r| {
                r.system_id == a.system_id
                    && r.respawn_timer <= 0.
                    && r.pos.dist(a.pos) <= 2800.
                    && self.hail_cooldowns.get(&r.id).copied().unwrap_or(0.) <= now
            }) {
                let text = if en { &enemy.hail_en } else { &enemy.hail_tr };
                if !enemy.hail_tr.is_empty() || !enemy.hail_en.is_empty() {
                    self.hail_cooldowns.insert(enemy.id.clone(), now + 90.);
                    self.next_hail = now + 14.;
                    self.recorded_hails.push((
                        VoiceRole::Kragor,
                        enemy.name.clone(),
                        enemy.hail_tr.clone(),
                        enemy.hail_en.clone(),
                    ));
                    if active && !text.is_empty() {
                        phrase = Some((
                            VoiceRole::Kragor,
                            enemy.name.clone(),
                            text.clone(),
                            false,
                        ));
                    }
                }
            }
            // Priority B: nearby NPC Convoy friendly hail (within 2,400m)
            else if let Some(npc) = s.economy.npcs.iter().find(|n| {
                n.system_id == a.system_id
                    && n.pos.dist(a.pos) <= 2400.
                    && self.hail_cooldowns.get(&n.id).copied().unwrap_or(0.) <= now
            }) {
                let text = if en { &npc.hail_en } else { &npc.hail_tr };
                if !npc.hail_tr.is_empty() || !npc.hail_en.is_empty() {
                    self.hail_cooldowns.insert(npc.id.clone(), now + 120.);
                    self.next_hail = now + 16.;
                    self.recorded_hails.push((
                        VoiceRole::Npc,
                        npc.name.clone(),
                        npc.hail_tr.clone(),
                        npc.hail_en.clone(),
                    ));
                    if active && !text.is_empty() {
                        phrase = Some((VoiceRole::Npc, npc.name.clone(), text.clone(), false));
                    }
                }
            }
        }

        if active {
            if let Some((role, speaker, text, urgent)) = phrase {
                if urgent || now >= self.next_global {
                    self.next_global = now + 1.5;
                    self.emit(role, speaker, text, en, now);
                }
            }
        }

        self.was_docked = docked;
        self.last_status = Some(status);
        self.was_autopilot = ap;
        self.last_shield = s.shield;
        self.was_hull_critical = hull_crit;
        self.was_fuel_critical = fuel_crit;
        self.last_hazard = a.hazard_warning.clone();
        self.last_kills = kills;
        self.last_cargo_used = cargo_used;
        self.last_drops = drops;
    }

    /// Called after presenting the frame; the cockpit may start or finish its
    /// hangar entry during drawing (notably when a server update confirms docking).
    pub fn finish_dock_announcement(
        &mut self,
        s: &Simulation,
        entry_active: bool,
        active: bool,
        en: bool,
    ) {
        if !active || self.pending_dock_announcement != s.pilot.docked_station_id {
            self.pending_dock_announcement = None;
            return;
        }
        if !entry_active && self.pending_dock_announcement.take().is_some() {
            self.next_global = s.time_sec + 1.5;
            self.speak_now("İstasyona yanaşıldı.", "Docking complete.", en, s.time_sec);
        }
    }

    pub fn speak_now(&mut self, tr_text: &str, en_text: &str, en: bool, now: f64) {
        let speaker = if en { "Ship Computer" } else { "Gemi Bilgisayarı" }.into();
        let text = if en { en_text } else { tr_text }.into();
        self.emit(VoiceRole::Computer, speaker, text, en, now);
    }

    pub fn speak_external(
        &mut self,
        role: VoiceRole,
        speaker: String,
        text: String,
        en: bool,
        now: f64,
    ) {
        let spoken_text = sanitize_speech(&text, 160);
        if spoken_text.is_empty() {
            return;
        }
        if self.preloaded_lang != Some(en) {
            self.preloaded_lang = Some(en);
            self.backend.preload(en);
        }
        self.next_global = now + 1.5;
        self.emit(role, speaker, spoken_text, en, now);
    }
}

#[cfg(target_arch = "wasm32")]
mod js_tts {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = ["window", "warpboundTts"], js_name = preload, catch)]
        pub fn preload(en: bool) -> Result<(), JsValue>;

        #[wasm_bindgen(js_namespace = ["window", "warpboundTts"], js_name = speak, catch)]
        pub fn speak(text: &str, en: bool, role: &str) -> Result<(), JsValue>;

        #[wasm_bindgen(js_namespace = ["window", "warpboundTts"], js_name = stop, catch)]
        pub fn stop() -> Result<(), JsValue>;
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct Backend;

#[cfg(target_arch = "wasm32")]
impl Backend {
    fn preload(&mut self, en: bool) {
        let _ = js_tts::preload(en);
    }

    fn speak(&mut self, text: &str, en: bool, role: VoiceRole) {
        if js_tts::speak(text, en, role.as_str()).is_ok() {
            return;
        }
        // Direct Web Speech fallback if piper-tts.js bridge is not loaded
        let Some(synth) = web_sys::window().and_then(|w| w.speech_synthesis().ok()) else {
            return;
        };
        synth.cancel();
        let Ok(u) = web_sys::SpeechSynthesisUtterance::new_with_text(text) else {
            return;
        };
        u.set_lang(if en { "en-US" } else { "tr-TR" });
        match role {
            VoiceRole::Kragor => {
                u.set_rate(0.90);
                u.set_pitch(0.65);
            }
            VoiceRole::Npc | VoiceRole::Pilot => {
                u.set_rate(1.02);
                u.set_pitch(0.96);
            }
            VoiceRole::Computer => {
                u.set_rate(1.06);
                u.set_pitch(1.02);
            }
        }
        u.set_volume(0.85);
        synth.speak(&u);
    }

    fn stop(&mut self) {
        if js_tts::stop().is_ok() {
            return;
        }
        if let Some(synth) = web_sys::window().and_then(|w| w.speech_synthesis().ok()) {
            synth.cancel();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn find_local_piper(en: bool) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    let home = std::env::home_dir()?;
    let model_name = if en {
        "en_US-lessac-medium.onnx"
    } else {
        "tr_TR-fettah-medium.onnx"
    };
    let model = home.join(".warpbound").join("voices").join(model_name);
    if !model.is_file() {
        return None;
    }
    let bin_name = if cfg!(target_os = "windows") { "piper.exe" } else { "piper" };
    let local_bin = home.join(".warpbound").join("piper").join(bin_name);
    if local_bin.is_file() {
        return Some((local_bin, model));
    }
    Some((std::path::PathBuf::from(bin_name), model))
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_local_piper(text: &str, en: bool, role: VoiceRole) -> Option<std::process::Child> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let (bin, model) = find_local_piper(en)?;
    let wav = std::env::temp_dir().join(format!("warpbound_tts_{}.wav", std::process::id()));
    let length_scale = match role {
        VoiceRole::Kragor => "1.14",
        VoiceRole::Npc | VoiceRole::Pilot => "1.0",
        VoiceRole::Computer => "0.94",
    };
    let mut piper = Command::new(bin)
        .arg("--model")
        .arg(&model)
        .arg("--length_scale")
        .arg(length_scale)
        .arg("--output_file")
        .arg(&wav)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = piper.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    if !piper.wait().ok()?.success() {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        let rate = match role {
            VoiceRole::Kragor => "0.86",
            VoiceRole::Npc | VoiceRole::Pilot => "1.0",
            VoiceRole::Computer => "1.04",
        };
        Command::new("/usr/bin/afplay")
            .arg("-r")
            .arg(rate)
            .arg(&wav)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "(New-Object Media.SoundPlayer $env:WARPBOUND_TTS_WAV).PlaySync()",
            ])
            .env("WARPBOUND_TTS_WAV", wav)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        Command::new("paplay")
            .arg(&wav)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .or_else(|_| {
                Command::new("aplay")
                    .arg("-q")
                    .arg(&wav)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            })
            .ok()
    }
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "macos"))]
#[derive(Default)]
struct Backend {
    child: Option<std::process::Child>,
    probed: bool,
    tr_voice: Option<String>,
    en_voice: Option<String>,
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "macos"))]
impl Backend {
    fn preload(&mut self, _en: bool) {}

    fn probe_voices(&mut self) {
        if self.probed {
            return;
        }
        self.probed = true;
        let Ok(out) = std::process::Command::new("/usr/bin/say")
            .arg("-v")
            .arg("?")
            .output()
        else {
            return;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let before_hash = trimmed.split('#').next().unwrap_or("").trim_end();
            let Some((raw_name, locale)) = before_hash.rsplit_once(char::is_whitespace) else {
                continue;
            };
            let name = raw_name.trim();
            if name.is_empty() {
                continue;
            }
            if locale.eq_ignore_ascii_case("tr_TR") {
                if name.eq_ignore_ascii_case("Yelda") || self.tr_voice.is_none() {
                    self.tr_voice = Some(name.to_string());
                }
            } else if locale.eq_ignore_ascii_case("en_US")
                && (name.eq_ignore_ascii_case("Samantha") || self.en_voice.is_none())
            {
                self.en_voice = Some(name.to_string());
            }
        }
    }

    fn speak(&mut self, text: &str, en: bool, role: VoiceRole) {
        self.stop();
        if let Some(child) = spawn_local_piper(text, en, role) {
            self.child = Some(child);
            return;
        }
        self.probe_voices();
        let rate = match role {
            VoiceRole::Kragor => "168",
            VoiceRole::Npc | VoiceRole::Pilot => "190",
            VoiceRole::Computer => "202",
        };
        let mut cmd = std::process::Command::new("/usr/bin/say");
        cmd.arg("-r").arg(rate);
        if let Some(voice) = if en { &self.en_voice } else { &self.tr_voice } {
            cmd.arg("-v").arg(voice);
        }
        cmd.arg("--").arg(text);
        self.child = cmd
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
    }

    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
#[derive(Default)]
struct Backend {
    child: Option<std::process::Child>,
}

#[cfg(all(not(target_arch = "wasm32"), target_os = "windows"))]
impl Backend {
    fn preload(&mut self, _en: bool) {}

    fn speak(&mut self, text: &str, en: bool, role: VoiceRole) {
        use std::os::windows::process::CommandExt;
        self.stop();
        if let Some(child) = spawn_local_piper(text, en, role) {
            self.child = Some(child);
            return;
        }
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let rate = match role {
            VoiceRole::Kragor => "-1",
            VoiceRole::Npc | VoiceRole::Pilot => "0",
            VoiceRole::Computer => "1",
        };
        let script = "Add-Type -AssemblyName System.Speech; \
            $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
            try { $s.SelectVoiceByHints(0,0,0,[Globalization.CultureInfo]::GetCultureInfo($env:WARPBOUND_TTS_LANG)) } catch {}; \
            $s.Rate = [int]$env:WARPBOUND_TTS_RATE; $s.Volume = 85; $s.Speak($env:WARPBOUND_TTS_TEXT)";
        self.child = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
            .env("WARPBOUND_TTS_TEXT", text)
            .env("WARPBOUND_TTS_LANG", if en { "en-US" } else { "tr-TR" })
            .env("WARPBOUND_TTS_RATE", rate)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok();
    }

    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "macos"),
    not(target_os = "windows")
))]
#[derive(Default)]
struct Backend {
    child: Option<std::process::Child>,
}

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "macos"),
    not(target_os = "windows")
))]
impl Backend {
    fn preload(&mut self, _en: bool) {}

    fn speak(&mut self, text: &str, en: bool, role: VoiceRole) {
        self.stop();
        if let Some(child) = spawn_local_piper(text, en, role) {
            self.child = Some(child);
            return;
        }
        let lang = if en { "en" } else { "tr" };
        let pitch = match role {
            VoiceRole::Kragor => "-50",
            VoiceRole::Npc | VoiceRole::Pilot => "0",
            VoiceRole::Computer => "10",
        };
        let try_spawn = |bin: &str, args: &[&str]| {
            std::process::Command::new(bin)
                .args(args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .ok()
        };
        self.child = try_spawn("spd-say", &["-l", lang, "-p", pitch, "--", text])
            .or_else(|| try_spawn("espeak-ng", &["-v", lang, "--", text]))
            .or_else(|| try_spawn("espeak", &["-v", lang, "--", text]));
    }

    fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Backend {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tower_grants_clearance_once_for_local_station_autopilot() {
        for en in [false,true] {
            let mut sim=Simulation::new();
            let mut tts=Tts::default();
            tts.update(&sim,false,true,en);
            sim.start_autopilot("merkez",Some("yorunge_pazari"),None).unwrap();
            tts.update(&sim,false,true,en);
            let comm=tts.active_comms.as_ref().unwrap();
            assert_eq!(comm.role,VoiceRole::Npc);
            assert_eq!(comm.speaker,if en {"Station Control"} else {"İstasyon Kulesi"});
            assert!(comm.text.contains(if en {"Docking clearance"} else {"Yanaşma izni"}));
            assert_eq!(tts.drain_recorded_hails().len(),1);
            tts.update(&sim,false,true,en);
            assert!(tts.drain_recorded_hails().is_empty());
        }
    }

    #[test]
    fn docking_confirmation_waits_for_hangar_entry_or_skip_in_both_languages() {
        for en in [false, true] {
            let mut sim = Simulation::new();
            sim.pilot.docked_station_id = None;
            let mut tts = Tts::default();
            tts.update(&sim, false, true, en);
            sim.pilot.docked_station_id = Some("yorunge_pazari".into());
            tts.update(&sim, false, true, en);

            tts.finish_dock_announcement(&sim, true, true, en);
            assert!(tts.active_comms.is_none());
            tts.finish_dock_announcement(&sim, false, true, en);
            let text = if en { "Docking complete." } else { "İstasyona yanaşıldı." };
            assert_eq!(tts.active_comms.as_ref().unwrap().text, text);
            tts.active_comms = None;
            tts.finish_dock_announcement(&sim, false, true, en);
            assert!(tts.active_comms.is_none());
        }
    }

    #[test]
    fn docking_confirmation_does_not_play_after_muting_or_leaving() {
        for muted in [false, true] {
            let mut sim = Simulation::new();
            sim.pilot.docked_station_id = None;
            let mut tts = Tts::default();
            tts.update(&sim, false, true, true);
            sim.pilot.docked_station_id = Some("yorunge_pazari".into());
            tts.update(&sim, false, true, true);
            if !muted {
                sim.pilot.docked_station_id = None;
            }
            tts.finish_dock_announcement(&sim, false, !muted, true);
            assert!(tts.active_comms.is_none());
            assert!(tts.pending_dock_announcement.is_none());
        }
    }
}
