// Client-side multilingual (TR + EN) Ship Computer TTS.
// Browser (WASM): Web Speech API (`window.speechSynthesis`).
// Native: macOS `say`, Windows `System.Speech`, Linux `spd-say` / `espeak-ng` / `espeak`.
use yorunge_core::{flight::FlightStatus, Simulation};

#[derive(Default)]
pub struct Tts {
    backend: Backend,
    initialized: bool,
    was_docked: bool,
    last_status: Option<FlightStatus>,
    was_autopilot: bool,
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
    was_enabled: bool,
}

impl Tts {
    pub fn silence(&mut self) {
        self.backend.stop();
    }

    pub fn update(&mut self, s: &Simulation, muted: bool, enabled: bool, en: bool) {
        let active = enabled && !muted;
        let a = &s.pilot;
        let docked = a.docked_station_id.is_some();
        let status = a.flight_status();
        let ap = a.autopilot.is_some();
        let hull_crit = a.hull / a.ship.max_hull().max(1.) <= 0.30;
        let fuel_crit = !docked && a.fuel / a.ship.max_fuel().max(1.) <= 0.15;
        let cargo_used = a.cargo_used();
        let drops = s.drops.len();
        let kills = s.combat_events[2];
        let now = s.time_sec;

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

        if !active {
            if self.was_enabled {
                self.backend.stop();
            }
            self.was_enabled = false;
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
            return;
        }
        self.was_enabled = true;

        let mut phrase: Option<(&'static str, &'static str, bool)> = None;

        // 1. Docking / Undocking
        if docked != self.was_docked {
            phrase = Some(if docked {
                ("İstasyona yanaşıldı.", "Docking complete.", true)
            } else {
                (
                    "İstasyondan ayrılındı. Uçuş sistemleri aktif.",
                    "Undocked. Flight systems online.",
                    true,
                )
            });
        }
        // 2. Warp transitions
        else if self.last_status != Some(status) {
            phrase = match status {
                FlightStatus::WarpCharging => Some((
                    "Warp çekirdeği yükleniyor.",
                    "Warp core charging.",
                    true,
                )),
                FlightStatus::WarpTransit => Some((
                    "Warp atlayışı başladı.",
                    "Warp drive engaged.",
                    true,
                )),
                FlightStatus::WarpArrival => Some((
                    "Sisteme varıldı.",
                    "System arrival complete.",
                    true,
                )),
                _ => None,
            };
        }
        // 3. Combat kill
        else if kills != self.last_kills {
            phrase = Some(("Hedef imha edildi.", "Target destroyed.", true));
        }
        // 4. Loot pickup
        else if !docked && drops < self.last_drops && cargo_used > self.last_cargo_used {
            phrase = Some(("Ganimet toplandı.", "Loot collected.", false));
        }
        // 5. Shields depleted
        else if !docked && self.last_shield > 1.0 && s.shield <= 0.1 && now >= self.next_shield_warn {
            self.next_shield_warn = now + 12.;
            phrase = Some(("Kalkanlar düştü!", "Shields depleted!", true));
        }
        // 6. Hull critical
        else if !docked && hull_crit && !self.was_hull_critical && now >= self.next_hull_warn {
            self.next_hull_warn = now + 18.;
            phrase = Some((
                "Uyarı! Gövde kritik seviyede.",
                "Warning! Hull critical.",
                true,
            ));
        }
        // 7. Fuel critical
        else if !docked && fuel_crit && !self.was_fuel_critical && now >= self.next_fuel_warn {
            self.next_fuel_warn = now + 25.;
            phrase = Some((
                "Uyarı! Yakıt kritik seviyede.",
                "Warning! Fuel critical.",
                true,
            ));
        }
        // 8. Sector hazard entered
        else if !docked
            && a.hazard_warning.is_some()
            && self.last_hazard.is_none()
            && now >= self.next_hazard_warn
        {
            self.next_hazard_warn = now + 20.;
            phrase = Some((
                "Uyarı! Çevresel tehlike bölgesi.",
                "Warning! Environmental hazard detected.",
                true,
            ));
        }
        // 9. Autopilot engaged
        else if !docked && ap && !self.was_autopilot {
            phrase = Some(("Otopilot devrede.", "Autopilot engaged.", false));
        }

        if let Some((tr_text, en_text, urgent)) = phrase {
            if urgent || now >= self.next_global {
                self.next_global = now + 1.5;
                self.backend.speak(if en { en_text } else { tr_text }, en);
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

    pub fn speak_now(&mut self, tr_text: &str, en_text: &str, en: bool) {
        self.backend.speak(if en { en_text } else { tr_text }, en);
    }
}

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
struct Backend;

#[cfg(target_arch = "wasm32")]
impl Backend {
    fn speak(&mut self, text: &str, en: bool) {
        use wasm_bindgen::JsCast;
        let Some(synth) = web_sys::window().and_then(|w| w.speech_synthesis().ok()) else {
            return;
        };
        synth.cancel();
        let Ok(u) = web_sys::SpeechSynthesisUtterance::new_with_text(text) else {
            return;
        };
        let target = if en { "en" } else { "tr" };
        u.set_lang(if en { "en-US" } else { "tr-TR" });
        u.set_rate(1.06);
        u.set_pitch(0.96);
        u.set_volume(0.85);
        let voices = synth.get_voices();
        let mut fallback: Option<web_sys::SpeechSynthesisVoice> = None;
        for i in 0..voices.length() {
            let Ok(v) = voices.get(i).dyn_into::<web_sys::SpeechSynthesisVoice>() else {
                continue;
            };
            let lang = v.lang().to_ascii_lowercase();
            if lang == if en { "en-us" } else { "tr-tr" } {
                u.set_voice(Some(&v));
                fallback = None;
                break;
            }
            if fallback.is_none() && lang.starts_with(target) {
                fallback = Some(v);
            }
        }
        if let Some(v) = fallback {
            u.set_voice(Some(&v));
        }
        synth.speak(&u);
    }

    fn stop(&mut self) {
        if let Some(synth) = web_sys::window().and_then(|w| w.speech_synthesis().ok()) {
            synth.cancel();
        }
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
            // Format: "Yelda               tr_TR    # Merhaba..."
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

    fn speak(&mut self, text: &str, en: bool) {
        self.stop();
        self.probe_voices();
        let mut cmd = std::process::Command::new("/usr/bin/say");
        cmd.arg("-r").arg("195");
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
    fn speak(&mut self, text: &str, en: bool) {
        use std::os::windows::process::CommandExt;
        self.stop();
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "Add-Type -AssemblyName System.Speech; \
            $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
            try { $s.SelectVoiceByHints(0,0,0,[Globalization.CultureInfo]::GetCultureInfo($env:WARPBOUND_TTS_LANG)) } catch {}; \
            $s.Rate = 1; $s.Volume = 85; $s.Speak($env:WARPBOUND_TTS_TEXT)";
        self.child = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
            .env("WARPBOUND_TTS_TEXT", text)
            .env("WARPBOUND_TTS_LANG", if en { "en-US" } else { "tr-TR" })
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
    fn speak(&mut self, text: &str, en: bool) {
        self.stop();
        let lang = if en { "en" } else { "tr" };
        let try_spawn = |bin: &str, args: &[&str]| {
            std::process::Command::new(bin)
                .args(args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .ok()
        };
        self.child = try_spawn("spd-say", &["-l", lang, "--", text])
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
