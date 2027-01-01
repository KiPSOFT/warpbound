use super::*;
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver},
    time::Duration,
};
use yorunge_core::economy::Commodity;

pub const LIVE: &str = "https://warpbound.online";

pub fn server() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok(url) = std::env::var("WARPBOUND_SERVER") {
        return url.trim_end_matches('/').to_owned();
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(origin) = web_sys::window().and_then(|w| w.location().origin().ok()) {
        if origin.starts_with("https://") {
            return origin.trim_end_matches('/').to_owned();
        }
    }
    LIVE.into()
}

type Reply = Result<Value, String>;
fn request(path: &'static str, body: Value) -> Receiver<Reply> {
    let (tx, rx) = mpsc::channel();
    let timeout = Duration::from_secs(if body["cmd"] == "deliver_discoveries" {
        45
    } else {
        12
    });
    // Only receipt-capable servers get a delivery ID; never automatically retry
    // any other gameplay mutation, including deliveries on older servers.
    let receipt = path == "action" && body["delivery_id"].is_string();
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        let base = server();
        let send = || reqwest::blocking::Client::builder()
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .and_then(|c| {
                let response = c.post(format!("{base}/api/{path}")).json(&body).send()?;
                if response.status() == 401 && path == "sync" {
                    return Ok(json!({"ok":false,"_unauthorized":true,"error":"Oturum geçersiz"}));
                }
                response.json()
            });
        let mut result = send();
        if receipt && needs_delivery_retry(&result) {
            std::thread::sleep(Duration::from_millis(350));
            result = send();
        }
        let _ = tx.send(result.map_err(|_| "Sunucuya erişilemiyor".into()));
    });
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        let base = server();
        let send = || async {
            let response = reqwest::Client::new()
                .post(format!("{base}/api/{path}"))
                .timeout(timeout)
                .json(&body)
                .send()
                .await?;
            if response.status() == 401 && path == "sync" {
                return Ok(json!({"ok":false,"_unauthorized":true,"error":"Oturum geçersiz"}));
            }
            response.json::<Value>().await
        };
        let mut result = send().await;
        if receipt && needs_delivery_retry(&result) {
            result = send().await;
        }
        let _ = tx.send(result.map_err(|_| "Sunucuya erişilemiyor".into()));
    });
    rx
}

fn needs_delivery_retry(result: &Result<Value, reqwest::Error>) -> bool {
    match result {
        Ok(response) => response["retryable"] == true,
        Err(_) => true,
    }
}

#[derive(Clone, Copy)]
enum FrontierAction {
    Contribution,
    Naming,
}

impl FrontierAction {
    fn from_body(body: &Value) -> Option<Self> {
        match body["cmd"].as_str()? {
            "contribute_station" => Some(Self::Contribution),
            "name_planet" => Some(Self::Naming),
            _ => None,
        }
    }

    fn success_en(self, sync: &Value) -> &'static str {
        match self {
            Self::Contribution => {
                let site_id = &sync["pilot"]["docked_station_id"];
                let completed = sync["station_projects"].as_array().is_some_and(|projects| {
                    projects.iter().any(|p| p["id"] == *site_id && p["status"] == "completed")
                });
                if completed {
                    "Materials delivered. The station is now operational."
                } else {
                    "Construction materials delivered."
                }
            }
            Self::Naming => "Planet name registered.",
        }
    }

}

fn registration_email_fields(body: &mut Value, opt_in: bool, en: bool) {
    body["newsletter_opt_in"] = json!(opt_in);
    body["locale"] = json!(if en { "en" } else { "tr" });
}

#[derive(Default)]
pub(super) struct Network {
    pub email: String,
    pub password: String,
    pub name: String,
    pub target: String,
    pub messages: [String; 3],
    sent_chat: Option<(usize, String)>,
    pub data: Value,
    token: String,
    session_id: String,
    pub session_replaced: bool,
    pub auth: bool,
    pub login: bool,
    pub registration_newsletter_opt_in: bool,
    pub persistent: bool,
    pub initialized: bool,
    pub storage_error: bool,
    pub connected: bool,
    pub en: bool,
    guest: Option<(String, String)>,
    save_at: f64,

    backup: Option<Box<Simulation>>,
    pending: Option<(&'static str, Receiver<Reply>)>,
    queue: VecDeque<(&'static str, Value)>,
    next: f64,
    ore: u32,
    scan: Option<String>,
    delivering_in_flight: bool,
    frontier_in_flight: Option<FrontierAction>,
    delivery_retry: Option<Value>,
    pub planet_names: std::collections::HashMap<String, String>,
    pub local_comms: VecDeque<Value>,
    local_comms_seq: u64,
    last_galaxy_sys: Option<String>,
    last_galaxy_id: Option<i64>,
    last_station_chat: Option<(String, i64)>,
    last_dm_id: Option<i64>,
    pub(super) first_flight_registered: bool,
    pub(super) first_flight_refueled: bool,
    refuel_in_flight: bool,
    autopilot_in_flight: bool,
    last_full_sync: f64,
    // Reuse one opaque id for every retry of a particular lost ship.
    rescue_id: Option<String>,
    pub incoming_voice: VecDeque<(crate::tts::VoiceRole, String, String, String)>,
}
impl Network {
    fn my_handle(&self, s: &Simulation) -> String {
        if self.online() && !self.name.is_empty() {
            self.name.clone()
        } else if let Some(gs) = self.data["self_name"].as_str().filter(|v| !v.is_empty()) {
            gs.to_string()
        } else {
            s.pilot.pilot_name.clone()
        }
    }

    fn split_bilingual(raw: &str) -> (String, String) {
        if let Some((tr_part, en_part)) = raw.split_once("  |  EN: ") {
            (tr_part.trim().to_string(), en_part.trim().to_string())
        } else {
            let clean = raw.trim().to_string();
            (clean.clone(), clean)
        }
    }

    fn push_incoming_voice(
        &mut self,
        role: crate::tts::VoiceRole,
        speaker: String,
        tr_txt: String,
        en_txt: String,
    ) {
        if tr_txt.is_empty() && en_txt.is_empty() {
            return;
        }
        while self.incoming_voice.len() >= 3 {
            self.incoming_voice.pop_front();
        }
        self.incoming_voice.push_back((role, speaker, tr_txt, en_txt));
    }

    pub fn record_local_hails(
        &mut self,
        current_system_id: &str,
        hails: Vec<(crate::tts::VoiceRole, String, String, String)>,
    ) {
        let after_id = self.data["galaxy_chat"]
            .as_array()
            .and_then(|a| a.iter().filter_map(|v| v["id"].as_i64()).max())
            .or(self.last_galaxy_id)
            .unwrap_or(0);
        for (role, speaker, tr_s, en_s) in hails {
            if tr_s.is_empty() && en_s.is_empty() {
                continue;
            }
            let role_str = match role {
                crate::tts::VoiceRole::Kragor => "kragor",
                crate::tts::VoiceRole::Npc => "npc",
                _ => continue,
            };
            if let Some(last) = self.local_comms.back() {
                if last["pilot_name"].as_str() == Some(&speaker)
                    && last["text_tr"].as_str() == Some(&tr_s)
                    && last["system_id"].as_str() == Some(current_system_id)
                {
                    continue;
                }
            }
            self.local_comms_seq += 1;
            if self.local_comms.len() >= 40 {
                self.local_comms.pop_front();
            }
            self.local_comms.push_back(json!({
                "local": true,
                "role": role_str,
                "pilot_name": speaker,
                "text_tr": tr_s,
                "text_en": en_s,
                "system_id": current_system_id,
                "after_id": after_id,
                "seq": self.local_comms_seq,
            }));
        }
    }

    fn process_incoming_chat(&mut self, s: &Simulation) {
        use crate::tts::VoiceRole;
        let me = self.my_handle(s);
        let role_for = |ship: Option<&str>| match ship {
            Some("__kragor__") => VoiceRole::Kragor,
            Some("__npc__") => VoiceRole::Npc,
            _ => VoiceRole::Pilot,
        };

        if let Some(msgs) = self.data["galaxy_chat"].as_array().cloned() {
            let max_id = msgs.iter().filter_map(|v| v["id"].as_i64()).max().unwrap_or(0);
            if self.last_galaxy_sys.as_deref() != Some(s.pilot.system_id.as_str()) {
                self.last_galaxy_sys = Some(s.pilot.system_id.clone());
                self.last_galaxy_id = Some(self.last_galaxy_id.unwrap_or(0).max(max_id));
            } else if let Some(prev) = self.last_galaxy_id {
                for v in &msgs {
                    let id = v["id"].as_i64().unwrap_or(0);
                    if id <= prev {
                        continue;
                    }
                    let sender = v["pilot_name"].as_str().unwrap_or_default().trim();
                    if sender.is_empty() || sender.eq_ignore_ascii_case(&me) {
                        continue;
                    }
                    let role = role_for(v["ship_name"].as_str());
                    let speaker = if role == VoiceRole::Pilot {
                        let sys_id = v["system_id"]
                            .as_str()
                            .filter(|x| !x.is_empty())
                            .or_else(|| v["ship_name"].as_str().and_then(|s| s.strip_prefix("__sys__:")));
                        if let Some(sid) = sys_id.filter(|x| !x.is_empty()) {
                            let sys_tr = v["system_name"].as_str().filter(|x| !x.is_empty()).unwrap_or(sid);
                            let sys_disp = if self.en {
                                v["system_name_en"]
                                    .as_str()
                                    .filter(|x| !x.is_empty())
                                    .unwrap_or_else(|| english::name(true, sid, sys_tr))
                            } else {
                                sys_tr
                            };
                            format!("[{sys_disp}] {sender}")
                        } else {
                            sender.to_string()
                        }
                    } else {
                        sender.to_string()
                    };
                    let (tr_txt, en_txt) = Self::split_bilingual(v["text"].as_str().unwrap_or(""));
                    self.push_incoming_voice(role, speaker, tr_txt, en_txt);
                }
                self.last_galaxy_id = Some(prev.max(max_id));
            } else {
                self.last_galaxy_id = Some(max_id);
            }
        }

        if let Some(st_id) = s.pilot.docked_station_id.as_deref() {
            if let Some(msgs) = self.data["station_chat"].as_array().cloned() {
                let max_id = msgs.iter().filter_map(|v| v["id"].as_i64()).max().unwrap_or(0);
                let prev_id = match &self.last_station_chat {
                    Some((prev_st, id)) if prev_st == st_id => Some(*id),
                    _ => None,
                };
                if let Some(prev) = prev_id {
                    for v in &msgs {
                        let id = v["id"].as_i64().unwrap_or(0);
                        if id <= prev {
                            continue;
                        }
                        let sender = v["pilot_name"].as_str().unwrap_or_default().trim();
                        if sender.is_empty() || sender.eq_ignore_ascii_case(&me) {
                            continue;
                        }
                        let role = role_for(v["ship_name"].as_str());
                        let (tr_txt, en_txt) =
                            Self::split_bilingual(v["text"].as_str().unwrap_or(""));
                        self.push_incoming_voice(role, sender.to_string(), tr_txt, en_txt);
                    }
                    self.last_station_chat = Some((st_id.to_string(), prev.max(max_id)));
                } else {
                    self.last_station_chat = Some((st_id.to_string(), max_id));
                }
            }
        } else {
            self.last_station_chat = None;
        }

        if let Some(msgs) = self.data["direct_messages"].as_array().cloned() {
            let max_id = msgs.iter().filter_map(|v| v["id"].as_i64()).max().unwrap_or(0);
            if let Some(prev) = self.last_dm_id {
                for v in &msgs {
                    let id = v["id"].as_i64().unwrap_or(0);
                    if id <= prev {
                        continue;
                    }
                    let sender = v["from"].as_str().unwrap_or_default().trim();
                    if sender.is_empty() || sender.eq_ignore_ascii_case(&me) {
                        continue;
                    }
                    let (tr_txt, en_txt) = Self::split_bilingual(v["text"].as_str().unwrap_or(""));
                    self.push_incoming_voice(VoiceRole::Pilot, sender.to_string(), tr_txt, en_txt);
                }
                self.last_dm_id = Some(prev.max(max_id));
            } else {
                self.last_dm_id = Some(max_id);
            }
        }
    }
    fn sid(&mut self) -> String {
        if self.session_id.is_empty() {
            self.session_id = storage::random_session_id();
        }
        self.session_id.clone()
    }
    pub fn boot(&mut self, s: &mut Simulation) {
        if !self.persistent || self.initialized {
            return;
        }
        self.initialized = true;
        let sid = self.sid();
        self.guest = storage::guest();
        if let Some(raw) = storage::read(storage::SAVE) {
            if !serde_json::from_str(&raw).is_ok_and(|v| storage::restore(s, &v)) {
                self.storage_error = true;
            }
        }
        if let Some(token) = storage::read(storage::TOKEN).filter(|s| !s.is_empty()) {
            self.token = token;
            self.email = storage::read(storage::EMAIL).unwrap_or_default();
            self.pending = Some((
                "resume",
                request("sync", json!({"token":self.token,"initial":true,"client_session_id":sid})),
            ));
        }
    }
    pub fn save(&mut self, s: &Simulation) {
        if !self.initialized
            || self.online()
            || self.storage_error
            || self.pending.as_ref().is_some_and(|(p, _)| *p == "resume")
        {
            return;
        }
        self.save_at = s.time_sec + 1.5;
        self.storage_error = !storage::snapshot(s)
            .is_some_and(|v| storage::write(storage::SAVE, Some(&v.to_string())));
    }
    pub fn can_chat(&self) -> bool {
        self.online() || self.data["remote_players"].is_array()
    }
    pub(super) fn resuming(&self) -> bool {
        self.pending.as_ref().is_some_and(|(path, _)| *path == "resume")
    }
    pub fn autopilot_pending(&self) -> bool {
        self.autopilot_in_flight || self.queue.iter().any(|(path, body)|
            *path == "action" && body["cmd"] == "start_autopilot")
    }
    pub fn online(&self) -> bool {
        self.backup.is_some()
    }
    pub fn force_resync(&mut self) {
        if self.session_replaced {
            return;
        }
        self.next = 0.;
        // Never replace an in-flight rescue with an ordinary resume poll.
        if self.rescue_id.is_some() { return; }
        if self.online()
            && !self.token.is_empty()
            && !self.pending.as_ref().is_some_and(|(p, _)| *p != "sync")
        {
            let sid = self.sid();
            self.pending = Some((
                "sync",
                request("sync", json!({"token":self.token,"initial":false,"resuming":true,"client_session_id":sid})),
            ));
        }
    }
    pub fn reclaim_session(&mut self) {
        self.session_replaced = false;
        self.next = 0.;
        if self.online() && !self.token.is_empty() {
            let sid = self.sid();
            self.pending = Some((
                "sync",
                request("sync", json!({"token":self.token,"initial":true,"client_session_id":sid})),
            ));
        }
    }
    pub fn sending(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(path, _)| path.starts_with("chat/"))
            || !self.queue.is_empty()
    }
    pub(super) fn queue_base_shot(&mut self, s: &Simulation, id: &str) -> bool {
        self.queue_flight_action(s, json!({"cmd":"strike_kragor_base","base_id":id}))
    }
    pub(super) fn queue_flight_action(&mut self, s: &Simulation, action: Value) -> bool {
        if !self.online() || self.session_replaced || !self.queue.is_empty()
            || self.pending.as_ref().is_some_and(|(path, _)| *path != "sync")
        {
            return false;
        }
        // The Worker validates the synchronized pilot position, not a position
        // sent with the strike. Sync it first to avoid the normal poll lag.
        let p = &s.pilot;
        self.queue.push_back(("sync", json!({
            "pos":[p.pos.x,p.pos.y,p.pos.z], "fuel":p.fuel, "hull":p.hull,
        })));
        self.queue.push_back(("action", action));
        true
    }

    pub fn busy(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|(p, _)| *p != "guest_sync")
            || !self.queue.is_empty()
    }
    #[cfg(test)]
    pub(super) fn queued_galaxy_messages(&self) -> Vec<&str> {
        self.queue.iter().filter_map(|(path, body)| {
            (*path == "chat/galaxy").then(|| body["text"].as_str()).flatten()
        }).collect()
    }

    pub fn delivering(&self) -> bool {
        self.delivering_in_flight
            || self
                .queue
                .iter()
                .any(|(_, v)| v["cmd"] == "deliver_discoveries")
    }
    pub fn frontier_busy(&self) -> bool {
        self.frontier_in_flight.is_some()
            || self.queue.iter().any(|(_, body)| FrontierAction::from_body(body).is_some())
    }
    pub fn can_name_planets(&self) -> bool {
        self.online()
            && self.data["exploration"]["namable_bodies"]
                .as_array()
                .is_some_and(|bodies| !bodies.is_empty())
    }
    pub fn route(&mut self, s: &mut Simulation, mut cmd: Value) -> bool {
        let path = match cmd["cmd"].as_str().unwrap_or_default() {
            "login" | "register" => {
                if self.busy() || self.online() {
                    return true;
                }
                let path = if cmd["cmd"] == "login" {
                    "login"
                } else {
                    "register"
                };
                self.save(s);
                let sid = self.sid();
                let mut body = json!({"email":self.email.trim(),"password":std::mem::take(&mut self.password),"pilot_name":self.name.trim(),"client_session_id":sid});
                if path == "register" {
                    let Some(save) = storage::snapshot(s) else {
                        return true;
                    };
                    body["guest_save"] = save;
                    registration_email_fields(&mut body, self.registration_newsletter_opt_in, self.en);
                    self.registration_newsletter_opt_in = false;
                }
                self.pending = Some((path, request(path, body)));
                return true;
            }
            "logout" => {
                if !self.token.is_empty() {
                    let sid = self.sid();
                    let _ = request("leave", json!({"token": self.token, "client_session_id": sid}));
                }
                if let Some(local) = self.backup.take() {
                    *s = *local;
                }
                if self.persistent {
                    for k in [storage::TOKEN, storage::PILOT, storage::EMAIL] {
                        storage::write(k, None);
                    }
                }
                *self = Self {
                    persistent: self.persistent,
                    initialized: self.initialized,
                    guest: self.guest.take(),
                    storage_error: self.storage_error,
                    en: self.en,
                    ..Self::default()
                };
                return true;
            }
            "account" => {
                self.auth = true;
                self.login = false;
                self.registration_newsletter_opt_in = false;
                return true;
            }
            _ if !self.online() && !matches!(cmd["cmd"].as_str(), Some("station" | "direct" | "galaxy")) => {
                return false
            }
            "station" => "chat/station",
            "galaxy" => "chat/galaxy",
            "direct" => "chat/direct",
            "dock" => {
                let p = s.pilot.pos;
                cmd["pos"] = json!([p.x, p.y, p.z]);
                "action"
            }
            "undock"
            | "refuel"
            | "repair_hull"
            | "emergency_refuel"
            | "start_autopilot"
            | "cancel_autopilot"
            | "toggle_autopilot_turbo"
            | "accept_mission"
            | "deliver_mission"
            | "buy_commodity"
            | "sell_commodity"
            | "buy_upgrade"
            | "buy_ship"
            | "complete_scan"
            | "deliver_discoveries"
            | "contribute_station"
            | "name_planet"
            | "raid_convoy"
            | "mine_ore"
            | "scan_kragor_base"
            | "strike_kragor_base"
            | "claim_bounty"
            | "email_preferences"
            | "resend_verification" => {
                if (cmd["cmd"] == "start_autopilot" && self.autopilot_pending())
                    || (cmd["cmd"] == "deliver_discoveries" && self.delivering())
                    || (FrontierAction::from_body(&cmd).is_some() && self.frontier_busy())
                {
                    return true;
                }
                if cmd["cmd"] == "start_autopilot" {
                    let p = s.pilot.pos;
                    cmd["pos"] = json!([p.x,p.y,p.z]);
                }
                "action"
            }
            _ => return false,
        };
        if cmd["cmd"] == "contribute_station" && self.data["station_delivery_receipts"] == true {
            let previous = self.delivery_retry.as_ref().filter(|prev| {
                ["project_id", "commodity_id", "amount"].iter().all(|key| prev[*key] == cmd[*key])
            });
            let id = previous
                .and_then(|prev| prev["delivery_id"].as_str().map(str::to_owned))
                .or_else(storage::new_delivery_id);
            if let Some(id) = id {
                cmd["delivery_id"] = json!(id);
                self.delivery_retry = Some(cmd.clone());
            }
        }
        if path.starts_with("chat/") {
            if !self.can_chat() || self.sending() {
                return true;
            }
            let Some(text) = cmd["text"].as_str().map(str::trim).filter(|m| !m.is_empty()) else {
                return true;
            };
            let idx = match path { "chat/direct" => 1, "chat/galaxy" => 2, _ => 0 };
            self.sent_chat = Some((idx, text.to_owned()));
        }
        self.queue.push_back((path, cmd));
        true
    }
    pub fn tick(&mut self, s: &mut Simulation) -> Option<Reply> {
        if !self.online() && self.initialized && s.time_sec >= self.save_at {
            self.save(s);
        }
        if self.online() && s.awaiting_online_rescue && self.rescue_id.is_none() {
            // This id has no authority by itself; only the authenticated
            // zero-hull report can request recovery. Crypto normally provides
            // the opaque id, with a session/time fallback for unusual clients.
            self.rescue_id = Some(storage::new_delivery_id().unwrap_or_else(|| {
                use std::hash::{Hash, Hasher};
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                self.sid().hash(&mut hash);
                s.ship_loss_epoch.hash(&mut hash);
                s.time_sec.to_bits().hash(&mut hash);
                format!("{:016x}{:016x}", hash.finish(), s.time_sec.to_bits())
            }));
            self.next = 0.;
            // Do not replay unsent flight commands or pre-loss poses from the
            // destroyed ship after the Worker moves it into the rescue berth.
            self.queue.retain(|(path, body)| *path != "sync" && !matches!(
                body["cmd"].as_str(),
                Some("dock" | "undock" | "start_autopilot" | "toggle_autopilot_turbo"
                    | "cancel_autopilot" | "strike_kragor_base" | "scan_kragor_base" | "raid_convoy")
            ));
        }
        if self.online() && !s.awaiting_online_rescue {
            let ore = s.pilot.cargo_qty(Commodity::Cevher);
            if ore > self.ore {
                self.queue
                    .push_back(("action", json!({"cmd":"mine_ore","amount":ore-self.ore})));
            }
            self.ore = ore;
            if let Some(id) = self.scan.take() {
                if !s.pilot.scan_active && s.pilot.exploration.scanned_bodies.contains(&id) {
                    self.queue
                        .push_back(("action", json!({"cmd":"complete_scan","body_id":id})));
                }
            }
            self.scan = s.pilot.scan_target_id.clone();
            for (id, name, reward, drop_id, pos) in s.pilot.pending_bounties.drain(..) {
                self.queue.push_back((
                    "action",
                    json!({"cmd":"claim_bounty","raider_id":id,"raider_name":name,"bounty":reward,"drop_id":drop_id,"pos":[pos.x,pos.y,pos.z]}),
                ));
            }
            for (id, pos) in s.pickups.drain(..) {
                self.queue.push_back(("action", json!({"cmd":"collect_loot","drop_id":id,"pos":[pos.x,pos.y,pos.z]})));
            }
        }
        if let Some((path, rx)) = &self.pending {
            let path = *path;
            let reply = match rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(_) => Err("Bağlantı kesildi".into()),
            };
            self.pending = None;
            self.autopilot_in_flight = false;
            let refuel = std::mem::take(&mut self.refuel_in_flight);
            let prior_fuel = s.pilot.fuel;
            self.delivering_in_flight = false;
            let frontier_action = self.frontier_in_flight.take();
            // Keep this receipt for a manual retry in the same cockpit after ambiguous failures.
            if matches!(frontier_action, Some(FrontierAction::Contribution))
                && matches!(&reply, Ok(value) if value["retryable"] != true)
            {
                self.delivery_retry = None;
            }
            self.next = s.time_sec + if path=="guest_sync" {4.0}else{2.0};
            self.connected = reply.is_ok();
            let sent_chat = if path.starts_with("chat/") { self.sent_chat.take() } else { None };
            let mut data = match reply {
                Ok(v) if v["ok"] == true => v,
                Ok(v) => {
                    let msg = v["error"].as_str().unwrap_or("İşlem başarısız");
                    if v["conflict"] == true {
                        self.next = 0.;
                    }
                    if v["_session_replaced"] == true {
                        self.session_replaced = true;
                        self.queue.clear();
                        return Some(Err(msg.into()));
                    }
                    if matches!(path, "resume" | "sync")
                        && (v["_unauthorized"] == true || msg.contains("Oturum geçersiz"))
                    {
                        self.route(s, json!({"cmd":"logout"}));
                    }
                    if self.en {
                        if let Some(msg) = v["error_en"].as_str() {
                            return Some(Err(msg.into()));
                        }
                    }
                    return Some(Err(msg.into()));
                }
                Err(e) => {
                    self.next += 5.;
                    if path == "guest_sync" {
                        self.data = Value::Null;
                        return None;
                    }
                    return Some(Err(e));
                }
            };
            if path == "guest_sync" {
                let mut update = json!({
                    "cmd": "sync_from_server",
                    "remote_players": data["remote_players"],
                    "hangars": data["hangars"],
                    "server_unix": data["server_unix"],
                    "active_event": data["active_event"],
                    "active_hazards": data["active_hazards"],
                    "kragor_zones": data["kragor_zones"],
                    "npc_convoys": data["npc_convoys"],
                });
                if let Some(observation) = data.get("sky_observation") {
                    update["sky_observation"] = observation.clone();
                }
                for field in ["dynamic_systems", "dynamic_stations"] {
                    if data[field].is_array() && self.data[field] != data[field] {
                        update[field] = data[field].clone();
                    }
                }
                s.handle_command_json(&update.to_string());
                self.data = data;
                self.process_incoming_chat(s);
                return None;
            }
            if path == "resume" {
                data = json!({"sync":data,"token":self.token,"email":self.email});
            }
            if matches!(path, "login" | "register" | "resume") {
                let token = data["token"].as_str().filter(|t| !t.is_empty())?;
                if data["sync"]["ok"] != true {
                    return Some(Err("Eksik oturum verisi".into()));
                }
                self.first_flight_registered = path == "register" && data["migrated"] == true;
                self.token = token.into();
                self.backup = Some(Box::new(std::mem::replace(s, Simulation::new())));
                self.data = Value::Null;
                self.last_galaxy_sys = None;
                self.last_galaxy_id = None;
                self.last_station_chat = None;
                self.last_dm_id = None;
                self.incoming_voice.clear();
                s.online_cargo = true;
                self.auth = false;
                self.email = data["email"].as_str().unwrap_or(&self.email).to_owned();
                self.name = data["sync"]["pilot"]["pilot_name"]
                    .as_str()
                    .unwrap_or_default()
                    .into();
                if self.persistent {
                    let ok = storage::write(storage::TOKEN, Some(&self.token))
                        && storage::write(storage::PILOT, Some(&self.name))
                        && storage::write(storage::EMAIL, Some(&self.email));
                    self.storage_error |= !ok;
                    if path == "register"
                        && data["migrated"] == true
                        && ok
                        && storage::write(storage::SAVE, None)
                    {
                        self.backup = Some(Box::new(Simulation::new()));
                    }
                }
                self.next = 1.5;
            }
            let mut sync = if path == "sync" {
                data.take()
            } else {
                data["sync"].take()
            };
            if sync["ok"] == true {
                let partial=sync["partial_sync"]==true;
                if !partial {self.last_full_sync=s.time_sec;}
                if partial && sync["pilot"]["rank"].is_null() {
                    sync["pilot"]["rank"]=self.data["pilot"]["rank"].clone();
                }
                let rescue_confirmed = s.awaiting_online_rescue && self.rescue_id.as_deref()
                    .is_some_and(|id| sync["rescue_id"].as_str() == Some(id));
                let stale_for_rescue = s.awaiting_online_rescue && !rescue_confirmed;
                sync["cmd"] = json!("sync_from_server");
                // Avoid rebuilding unchanged Universea systems or serializing UI-only chat/notice arrays into yorunge-core on every poll.
                let mut update = sync.clone();
                if let Some(obj) = update.as_object_mut() {
                    // A pre-loss request can finish after destruction. Its
                    // pilot snapshot must not restore nonzero hull, flight
                    // motion, or the old route while rescue is outstanding.
                    if stale_for_rescue { obj.remove("pilot"); }
                    for field in ["dynamic_systems", "dynamic_stations"] {
                        if self.data[field] == sync[field] {
                            obj.remove(field);
                        }
                    }
                    for ui_only in [
                        "global_notices",
                        "station_chat",
                        "galaxy_chat",
                        "direct_messages",
                        "credits_leaderboard",
                        "completed_missions",
                        "docked_pilots",
                        "pending_system_proposals",
                        "station_projects",
                        "email_preferences",
                    ] {
                        obj.remove(ui_only);
                    }
                }
                if let Some(exploration) = update["exploration"].as_object_mut() {
                    exploration.remove("namable_bodies");
                }
                s.handle_command_json(&update.to_string());
                if rescue_confirmed {
                    s.complete_online_rescue();
                    self.rescue_id = None;
                } else if stale_for_rescue {
                    self.next = 0.;
                }
                self.first_flight_refueled |= refuel && s.pilot.fuel > prior_fuel + 0.01;
                if let Some(namable) = sync["exploration"]["namable_bodies"].as_array() {
                    self.planet_names.retain(|id, _| namable.iter().any(|body| body["body_id"] == *id));
                }
                // Do not replay an older snapshot while a kill or pickup is queued.
                if let Some(drops) = sync["kragor_drops"].as_array().filter(|_| {
                    !self.queue.iter().any(|(_, v)| v["drop_id"].is_string())
                }) {
                    s.drops = drops.iter().filter_map(|d| {
                        let pos = &d["pos"];
                        Some(yorunge_core::combat::Drop {
                            id: d["id"].as_str()?.into(),
                            system: d["system"].as_str()?.into(),
                            pos: yorunge_core::math::Vec3::new(pos[0].as_f64()?, pos[1].as_f64()?, pos[2].as_f64()?),
                            item: Commodity::from_id(d["loot"].as_str()?)?,
                            tons: d["tons"].as_u64()?.clamp(1, 3) as u32,
                            ttl: d["ttl"].as_f64()?,
                        })
                    }).collect();
                }
                self.ore = s.pilot.cargo_qty(Commodity::Cevher);
                if partial {
                    if let Some(fields)=sync.as_object() {
                        for (k,v) in fields {
                            if k=="exploration" {
                                if let Some(exp)=v.as_object(){for (ek,ev) in exp{self.data["exploration"][ek]=ev.clone();}}
                            } else {self.data[k]=v.clone();}
                        }
                    }
                } else {self.data=sync;}
                self.process_incoming_chat(s);
            }
            if path.starts_with("chat/") {
                self.next = 0.;
                if let Some((idx, text)) = sent_chat {
                    if self.messages[idx].trim() == text {
                        self.messages[idx].clear();
                    }
                }
            }
            if self.en {
                if let Some(action) = frontier_action {
                    return Some(Ok(json!(action.success_en(&self.data))));
                }
                if data["message_en"].is_string() {
                    return Some(Ok(data["message_en"].take()));
                }
            }
            return Some(Ok(data["message"].take()));
        }
        if !self.online() {
            if let Some((id, secret)) = &self.guest {
                if let Some((path, mut body)) = self.queue.pop_front() {
                    body["guest_id"] = json!(id);
                    body["guest_secret"] = json!(secret);
                    self.pending = Some((path, request(path, body)));
                } else if s.time_sec >= self.next {
                    let p = &s.pilot;
                    self.pending = Some((
                        "guest_sync",
                        request(
                            "guest_sync",
                            json!({"guest_id":id,"guest_secret":secret,"pos":[p.pos.x,p.pos.y,p.pos.z],"system_id":p.system_id,"ship_name":p.ship.spec().name,"docked_station_id":p.docked_station_id}),
                        ),
                    ));
                }
            }
        } else {
            if self.session_replaced {
                return None;
            }
            let (path, mut body) = if s.awaiting_online_rescue {
                if s.time_sec < self.next { return None; }
                let Some(id) = self.rescue_id.as_ref() else { return None; };
                ("sync", json!({"hull":0.0,"rescue_id":id}))
            } else if let Some(job) = self.queue.pop_front() {
                job
            } else if s.time_sec >= self.next {
                let p = &s.pilot;
                let compact=self.data["pilot"].is_object() && s.time_sec-self.last_full_sync<10.;
                (
                    "sync",
                    json!({"pos":[p.pos.x,p.pos.y,p.pos.z],"fuel":p.fuel,"hull":p.hull,
                        "compact_sync":compact,"snapshot_system_id":p.system_id,"snapshot_docked_station_id":p.docked_station_id}),
                )
            } else {
                return None;
            };
            body["token"] = json!(self.token);
            body["client_session_id"] = json!(self.sid());
            self.delivering_in_flight = body["cmd"] == "deliver_discoveries";
            self.frontier_in_flight = FrontierAction::from_body(&body);
            self.refuel_in_flight = body["cmd"] == "refuel";
            self.autopilot_in_flight = body["cmd"] == "start_autopilot";
            self.pending = Some((path, request(path, body)));
        }
        None
    }
}

#[cfg(test)]
#[test]
fn autopilot_pending_survives_unrelated_sync_and_rejects_duplicate_start() {
    let mut net=Network::default(); net.backup=Some(Box::new(Simulation::new()));
    let mut s=Simulation::new(); let route=json!({"cmd":"start_autopilot","system_id":"merkez","station_id":"yorunge_pazari"});
    assert!(net.route(&mut s,route.clone())); assert!(net.autopilot_pending());
    assert!(net.route(&mut s,route.clone())); assert_eq!(net.queue.len(),1);
    let (tx,rx)=mpsc::channel(); tx.send(Ok(json!({"ok":true}))).unwrap(); net.pending=Some(("sync",rx));
    let _=net.tick(&mut s); assert!(net.autopilot_pending());
    let _=net.queue.pop_front(); net.autopilot_in_flight=true;
    let (tx,rx)=mpsc::channel(); tx.send(Ok(json!({"ok":false,"error":"Rota başlatılamadı."}))).unwrap(); net.pending=Some(("action",rx));
    assert!(net.tick(&mut s).is_some_and(|r|r.is_err()));
    assert!(!net.autopilot_pending()); assert!(s.pilot.autopilot.is_none());
}

#[cfg(test)]
#[test]
fn pre_loss_sync_cannot_release_dead_pilot_but_matching_receipt_can() {
    let mut net = Network::default();
    net.backup = Some(Box::new(Simulation::new()));
    let mut sim = Simulation::new();
    sim.online_cargo = true;
    sim.ship_loss_epoch = 1;
    sim.awaiting_online_rescue = true;
    sim.pilot.hull = 0.;
    let id = "0123456789abcdef0123456789abcdef";
    net.rescue_id = Some(id.into());
    let reply = |net: &mut Network, body| {
        let (tx,rx) = mpsc::channel();
        tx.send(Ok(body)).unwrap();
        net.pending = Some(("sync",rx));
    };
    reply(&mut net, json!({"ok":true,"pilot":{"hull":99,"credits":1200,"autopilot":null}}));
    assert!(net.tick(&mut sim).is_some());
    assert!(sim.awaiting_online_rescue);
    assert_eq!(sim.pilot.hull,0.);
    assert_eq!(net.rescue_id.as_deref(),Some(id));
    assert_eq!(net.next,0.);
    reply(&mut net, json!({"ok":true,"rescue_id":id,"force_pose":true,"pilot":{
        "system_id":"merkez","pos":[0,0,2200],"hull":35,"credits":950,
        "docked_station_id":"merkez_limani","autopilot":null
    }}));
    assert!(net.tick(&mut sim).is_some());
    assert!(!sim.awaiting_online_rescue);
    assert_eq!(sim.pilot.hull,35.);
    assert_eq!(sim.pilot.credits,950);
    assert_eq!(sim.pilot.docked_station_id.as_deref(),Some("merkez_limani"));
    assert!(net.rescue_id.is_none());
    assert_eq!(sim.ship_loss_epoch,1);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
#[ignore = "requires a disposable local yorunge-server and WARPBOUND_SERVER"]
fn local_session() {
    let url = std::env::var("WARPBOUND_SERVER").unwrap();
    assert!(url.starts_with("http://127.0.0.1:"));
    fn wait(n: &mut Network, s: &mut Simulation) {
        for _ in 0..500 {
            if let Some(reply) = n.tick(s) {
                reply.unwrap();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no server response");
    }
    let mut n = Network::default();
    let mut s = Simulation::new();
    let old = s.pilot.pilot_name.clone();
    let name = format!("Preview{}", std::process::id());
    s.pilot.credits = 321;
    s.pilot.owned_ships.push("madenci".into());
    s.pilot
        .ship_locations
        .insert("madenci".into(), "kusak_rafinerisi".into());
    s.complete_scan("sinir_anomali").unwrap();
    n.persistent = true;
    n.boot(&mut s);
    n.save(&s);
    s = Simulation::new();
    n = Network {
        persistent: true,
        ..Default::default()
    };
    n.boot(&mut s);
    assert_eq!(s.pilot.credits, 321);
    for action in ["register", "login"] {
        n.name = name.clone();
        n.email = format!("{name}@example.invalid");
        n.password = "local-test-only".into();
        n.route(&mut s, json!({"cmd":action}));
        wait(&mut n, &mut s);
        assert_eq!(s.pilot.pilot_name, name);
        s.time_sec = 3.;
        wait(&mut n, &mut s);
        assert_eq!(s.pilot.credits, 321);
        assert!(s.pilot.owned_ships.iter().any(|id| id == "madenci"));
        assert_eq!(s.pilot.ship_locations["madenci"], "kusak_rafinerisi");
        assert!(s
            .pilot
            .exploration
            .pending_data
            .iter()
            .any(|v| v.id == "route:sinir_karanlik"));
        if action == "register" {
            let mut peer = Network::default();
            let mut other = Simulation::new();
            peer.name = format!("Peer{}", std::process::id());
            peer.email = format!("{}@example.invalid", peer.name);
            peer.password = "local-test-only".into();
            peer.route(&mut other, json!({"cmd":"register"}));
            wait(&mut peer, &mut other);
            n.route(
                &mut s,
                json!({"cmd":"direct","target_pilot":peer.name,"text":"Yörünge testi"}),
            );
            wait(&mut n, &mut s);
            other.time_sec = 4.;
            wait(&mut peer, &mut other);
            assert!(peer.data["direct_messages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["text"] == "Yörünge testi"));
            assert!(other.remote_players.iter().any(|v| v.pilot_name == name));
            let mission = s
                .economy
                .board_missions
                .iter()
                .find(|m| !m.cargo_provided || m.amount <= s.pilot.cargo_free())
                .unwrap()
                .id
                .clone();
            n.route(&mut s, json!({"cmd":"accept_mission","id":mission}));
            wait(&mut n, &mut s);
            assert!(s.pilot.active_missions.iter().any(|m| m.id == mission));
        }
        if action == "register" {
            assert!(storage::read(storage::SAVE).is_none());
        }
        n = Network {
            persistent: true,
            ..Default::default()
        };
        s = Simulation::new();
        n.boot(&mut s);
        wait(&mut n, &mut s);
        assert!(n.online());
        assert_eq!(s.pilot.pilot_name, name);
        n.route(&mut s, json!({"cmd":"logout"}));
        assert!(storage::read(storage::TOKEN).is_none());
        assert_eq!(s.pilot.pilot_name, old);
        if action == "register" {
            assert_eq!(s.pilot.credits, Simulation::new().pilot.credits);
            s.pilot.credits = 987;
        } else {
            assert_eq!(s.pilot.credits, 987);
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
#[ignore = "read-only live service check"]
fn live_universea() {
    assert_eq!(server(), LIVE);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .unwrap();
    let get = |path: &str| {
        client
            .get(format!("{LIVE}/api/{path}"))
            .send()
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<Value>()
            .unwrap()
    };
    let health = get("health");
    assert_eq!(health["online"], true);
    assert_eq!(health["universea"], true);
    let board = get("pano");
    assert_eq!(board["ok"], true);
    assert_eq!(
        board["stats"]["dynamic_systems_count"],
        board["dynamic_systems"].as_array().unwrap().len()
    );
}


#[test]
fn registration_mail_consent_is_explicit_and_defaults_to_off() {
    let mut body = json!({"email": "fixture@example.invalid"});
    registration_email_fields(&mut body, Network::default().registration_newsletter_opt_in, false);
    assert_eq!(body["newsletter_opt_in"], false);
    assert_eq!(body["locale"], "tr");
    registration_email_fields(&mut body, true, true);
    assert_eq!(body["newsletter_opt_in"], true);
    assert_eq!(body["locale"], "en");
}


#[test]
fn pilot_email_actions_queue_only_for_an_authenticated_account() {
    let mut network = Network::default();
    let mut sim = Simulation::new();
    let choice = json!({"cmd":"email_preferences","newsletter_opt_in":false,"locale":"en"});
    assert!(!network.route(&mut sim, choice.clone()));
    assert!(network.queue.is_empty());
    network.backup = Some(Box::new(Simulation::new()));
    assert!(network.route(&mut sim, choice.clone()));
    let resend = json!({"cmd":"resend_verification","locale":"en"});
    assert!(network.route(&mut sim, resend.clone()));
    assert_eq!(network.queue.pop_front(), Some(("action", choice)));
    assert_eq!(network.queue.pop_front(), Some(("action", resend)));
}

#[test]
fn galaxy_chat_keeps_draft_on_failure_or_if_the_pilot_types_a_new_one() {
    let mut sim = Simulation::new();
    for (ok, draft, expected) in [
        (false, "İlk mesaj", "İlk mesaj"),
        (true, "Sıradaki mesaj", "Sıradaki mesaj"),
        (true, "  İlk mesaj  ", ""),
    ] {
        let mut net = Network::default();
        net.data = json!({"remote_players":[]});
        assert!(net.route(&mut sim, json!({"cmd":"galaxy","text":"İlk mesaj"})));
        assert!(net.route(&mut sim, json!({"cmd":"galaxy","text":"Tekrar"})));
        assert_eq!(net.queued_galaxy_messages(),["İlk mesaj"]);
        let (path, _) = net.queue.pop_front().unwrap();
        let (tx, rx) = mpsc::channel();
        tx.send(Ok(json!({"ok":ok,"error":"No connection","message":"Sent"}))).unwrap();
        net.pending = Some((path,rx));
        net.messages[2] = draft.into();
        assert_eq!(net.tick(&mut sim).unwrap().is_ok(),ok);
        assert_eq!(net.messages[2],expected);
        assert!(!net.sending());
    }
}


#[test]
fn regular_cockpit_fire_queues_a_single_authoritative_base_strike() {
    let mut sim = Simulation::new();
    sim.pilot.system_id = "sinir".into();
    sim.pilot.docked_station_id = None;
    sim.pilot.pos = yorunge_core::math::Vec3::ZERO;
    let position = sim.pilot.basis.forward.scale(1000.);
    let system = sim.universe.systems.iter_mut().find(|s| s.id == "sinir").unwrap();
    system.bodies.clear();
    system.stations.clear();
    sim.kragor_bases.push(yorunge_core::KragorBaseVisual {
        id: "fixture".into(), system_id: "sinir".into(), pos: position,
        hp: 120., max_hp: 120., guard_count: 2, constructing: false,
    });
    let mut ui = Interface::new(&Context::default());
    ui.net.backup = Some(Box::new(Simulation::new()));
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert_eq!(ui.net.queue.len(), 2);
    assert_eq!(ui.net.queue.pop_front().unwrap().0, "sync");
    assert_eq!(ui.net.queue.pop_front().unwrap(), ("action", json!({"cmd":"strike_kragor_base","base_id":"fixture"})));
    assert_eq!(sim.pilot.player_beam_target, Some(position));
    assert_eq!(sim.kragor_bases[0].hp, 120., "only a server reply updates shared hull");
    assert_eq!(sim.pilot.weapon_cd, sim.pilot.ship.weapon_cooldown());
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty(), "holding fire cannot bypass weapon cooldown");
    // Only the normal ship cooldown remains; another valid shot before three
    // seconds must queue, but a pending sync/action must never flood the queue.
    sim.time_sec = sim.pilot.ship.weapon_cooldown();
    sim.pilot.weapon_cd = 0.;
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert_eq!(ui.net.queue.len(), 2);
    sim.pilot.weapon_cd = 0.;
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert_eq!(ui.net.queue.len(), 2);
    ui.net.queue.clear();
    // An authoritative action response updates the target health.
    let (tx, rx) = mpsc::channel();
    tx.send(Ok(json!({"ok":true, "sync":{"ok":true,"kragor_campaign":{"systems":[
        {"system_id":"sinir","bases":[{"id":"fixture","state":"active","pos":[position.x,position.y,position.z],
        "hp":119,"max_hp":120}]}]}}}))).unwrap();
    ui.net.pending = Some(("action", rx));
    assert!(ui.net.tick(&mut sim).unwrap().is_ok());
    assert_eq!(sim.kragor_bases[0].hp, 119.);
    sim.pilot.basis.yaw(std::f64::consts::PI);
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty(), "cannot hit a base behind the player");
}

#[test]
fn base_edge_is_fireable_but_out_of_range_or_behind_is_not() {
    let mut sim = Simulation::new();
    sim.pilot.system_id = "sinir".into();
    sim.pilot.docked_station_id = None;
    sim.pilot.pos = yorunge_core::math::Vec3::ZERO;
    let system = sim.universe.systems.iter_mut().find(|s| s.id == "sinir").unwrap();
    system.bodies.clear();
    system.stations.clear();
    let forward = sim.pilot.basis.forward;
    let right = sim.pilot.basis.right;
    let edge = forward.scale(400.).add(right.scale(130.));
    assert!(!sim.centered(edge));
    sim.kragor_bases.push(yorunge_core::KragorBaseVisual {
        id: "edge".into(), system_id: "sinir".into(), pos: edge,
        hp: 600., max_hp: 600., guard_count: 2, constructing: false,
    });
    let mut ui = Interface::new(&Context::default());
    ui.net.backup = Some(Box::new(Simulation::new()));
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert_eq!(ui.net.queue.pop_front().unwrap().0, "sync");
    assert_eq!(ui.net.queue.pop_front().unwrap().1["base_id"], "edge");
    assert_eq!(sim.kragor_bases[0].hp, 600.);
    sim.pilot.weapon_cd = 0.;
    sim.time_sec = 4.;
    sim.kragor_bases[0].pos = forward.scale(2000.);
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty());
    assert!(ui.toast.contains("menzil") || ui.toast.contains("range"));
    sim.kragor_bases[0].pos = forward.scale(-400.);
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty());
}

#[test]
fn revealed_base_assist_respects_view_and_range_and_queues_only_a_valid_shot() {
    let mut sim = Simulation::new();
    sim.pilot.system_id = "sinir".into();
    sim.pilot.docked_station_id = None;
    sim.pilot.pos = yorunge_core::math::Vec3::ZERO;
    let system = sim.universe.systems.iter_mut().find(|s| s.id == "sinir").unwrap();
    system.bodies.clear();
    system.stations.clear();
    let forward = sim.pilot.basis.forward;
    let right = sim.pilot.basis.right;
    let at = forward.scale(1000.).add(right.scale(220.));
    assert!(!sim.base_in_reticle(at));
    sim.kragor_bases.push(yorunge_core::KragorBaseVisual {
        id: "assist".into(), system_id: "sinir".into(), pos: at,
        hp: 600., max_hp: 600., guard_count: 2, constructing: false,
    });
    let mut ui = Interface::new(&Context::default());
    ui.net.backup = Some(Box::new(Simulation::new()));
    sim.set_aim_assist_view(Some([-0.1, 0.1, -1., 1.]));
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty());
    sim.set_aim_assist_view(Some([-1.,1.,-1.,1.]));
    sim.kragor_bases[0].pos = forward.scale(1000.).add(right.scale(350.));
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty());
    sim.kragor_bases[0].pos = at;
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert_eq!(ui.net.queue.pop_front().unwrap().0, "sync");
    assert_eq!(ui.net.queue.pop_front().unwrap().1["base_id"], "assist");
    assert_eq!(sim.pilot.player_beam_target, Some(at));
    assert_eq!(sim.kragor_bases[0].hp, 600.);
}

#[test]
fn cockpit_hail_and_followup_fire_use_the_same_authoritative_contact() {
    let mut sim = Simulation::new();
    sim.pilot.system_id = "sinir".into();
    sim.pilot.docked_station_id = None;
    sim.pilot.pos = yorunge_core::math::Vec3::ZERO;
    let system = sim.universe.systems.iter_mut().find(|s| s.id == "sinir").unwrap();
    system.bodies.clear();
    system.stations.truncate(1);
    let at = sim.pilot.basis.forward.scale(1000.);
    let point = [at.x, at.y, at.z];
    let mut row = json!({
        "id":"uni_npc_sinir_fixture","system_id":"sinir","raid_key":"fixture",
        "pos":point,"origin_pos":point,"target_pos":point,
        // Current actionable Worker contacts always provide a safe orbit.
        "orbit":{"center":[at.x - 1000.,at.y,at.z],"radius":1000.,"phase":0.,"angular_speed":0.1},
    });
    sim.handle_command_json(&json!({"cmd":"sync_from_server","npc_convoys":[row.clone()]}).to_string());
    let mut ui = Interface::new(&Context::default());
    ui.net.backup = Some(Box::new(Simulation::new()));
    ui.net.data = json!({"piracy":{"raid_range":1800,"hail_range":3600},"npc_convoys":[row.clone()]});
    ui.command(&mut sim, json!({"cmd":"hail_convoy"}));
    assert_eq!(ui.net.queue.pop_front().unwrap().0, "sync");
    assert_eq!(ui.net.queue.pop_front().unwrap(), ("action",json!({"cmd":"raid_convoy","raid_key":"fixture","confirm":true})));
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty(), "a convoy must first refuse");
    sim.pilot.weapon_cd = 0.;
    row["refused"] = json!(true);
    ui.net.data["npc_convoys"] = json!([row]);
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert_eq!(ui.net.queue.pop_front().unwrap().0, "sync");
    assert_eq!(ui.net.queue.pop_front().unwrap(), ("action",json!({"cmd":"fire_convoy","raid_key":"fixture"})));
    assert_eq!(sim.pilot.player_beam_target, Some(at));
    sim.pilot.weapon_cd = 0.;
    ui.command(&mut sim, json!({"cmd":"fire_weapon"}));
    assert!(ui.net.queue.is_empty(), "cannot rapid-fire a convoy");
}

#[cfg(test)]
#[test]
fn compact_sync_updates_pilot_without_erasing_galaxy_or_board() {
    let mut net=Network::default();
    net.backup=Some(Box::new(Simulation::new()));
    let mut s=Simulation::new();
    let receive=|net:&mut Network, body| {
        let (tx,rx)=mpsc::channel();tx.send(Ok(body)).unwrap();net.pending=Some(("sync",rx));
    };
    receive(&mut net,json!({"ok":true,"pilot":{"system_id":"merkez","credits":1200,"fuel":100,"hull":100,"rank":{"title":"Rookie"}},
        "global_notices":[{"id":1,"text":"test"}],"board_missions":[],
        "exploration":{"visited_systems":["merkez"],"shared_records":[{"id":"test-body","name":"Test","kind":"planet","first_discoverer":"Other"}]}}));
    assert!(net.tick(&mut s).is_some());
    assert_eq!(s.shared_exploration.records.len(),1);
    s.time_sec=2.;
    receive(&mut net,json!({"ok":true,"partial_sync":true,"pilot":{"system_id":"merkez","credits":1760,"fuel":93,"hull":99},"remote_players":[],
        "exploration":{"visited_systems":["merkez"],"scanned_bodies":[],"charted_routes":[],"pending_data":[]}}));
    assert!(net.tick(&mut s).is_some());
    assert_eq!(s.pilot.credits,1760);
    assert_eq!(s.pilot.hull,99.);
    assert_eq!(net.data["pilot"]["rank"]["title"],"Rookie");
    assert_eq!(net.data["global_notices"][0]["text"],"test");
    assert!(net.data["board_missions"].is_array());
    assert_eq!(s.shared_exploration.records.len(),1);
    assert_eq!(net.last_full_sync,0.);
}
