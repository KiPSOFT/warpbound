mod db;

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use db::{BoardMissionRow, CompletedMissionRow, Db, PilotRow};

use yorunge_core::economy::{Commodity, EconomyState, Mission};
use yorunge_core::exploration::{
    deliver_pending_discoveries, make_discovery_for_body, PendingDiscovery, SharedDiscoveryRecord,
    SharedExploration,
};
use yorunge_core::flight::{preview_route, AutopilotStage, AutopilotState};
use yorunge_core::json::{escape_json, parse_json, Json};
use yorunge_core::math::{Basis, Vec3};
use yorunge_core::ships::ShipClass;
use yorunge_core::universe::Universe;
use yorunge_core::{parse_mission_json, step_autopilot_for_pilot, PilotState};

#[derive(Clone, Debug)]
struct ChatMsg {
    pilot_name: String,
    ship_name: String,
    text: String,
    ts_unix: u64,
}

#[derive(Clone, Debug)]
struct DirectMsg {
    from: String,
    to: String,
    text: String,
    ts_unix: u64,
}

#[derive(Clone, Debug)]
struct PilotAccount {
    pilot_name: String,
    email: String,
    pass_hash: String,
    token: String,
    pilot: PilotState,
    last_seen_unix: u64,
}

#[derive(Clone, Debug)]
struct GlobalNotice {
    id: u64,
    kind: String, // "penalty" | "mission" | "info"
    text: String,
    ts_unix: u64,
}

#[derive(Clone, Debug)]
struct GuestPresence {
    guest_id: String,
    system_id: String,
    pos: Vec3,
    ship_name: String,
    docked_station_id: Option<String>,
    last_seen_unix: u64,
}

struct ServerWorld {
    db: Db,
    universe: Universe,
    economy: EconomyState,
    shared_exploration: SharedExploration,
    accounts: BTreeMap<String, PilotAccount>,
    guests: BTreeMap<String, GuestPresence>,
    station_chat: BTreeMap<String, Vec<ChatMsg>>,
    direct_messages: Vec<DirectMsg>,
    completed_missions: Vec<CompletedMissionRow>,
    global_notices: Vec<GlobalNotice>,
    next_notice_id: u64,
    dirty: bool,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fnv1a_hex(input: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

fn hash_pass(name: &str, pass: &str) -> String {
    fnv1a_hex(&format!("yorunge-v1:{}:{}", name.to_lowercase(), pass))
}

fn make_token(name: &str) -> String {
    fnv1a_hex(&format!("tok:{}:{}:{}", name, now_unix(), 0x51a7_9921u64))
}

impl ServerWorld {
    fn new(db_path: PathBuf) -> Self {
        let db = Db::open(&db_path).expect("SQLite veritabanı açılamadı");
        let universe = Universe::new();
        let economy = EconomyState::new(&universe);
        let mut world = Self {
            db,
            universe,
            economy,
            shared_exploration: SharedExploration::default(),
            accounts: BTreeMap::new(),
            guests: BTreeMap::new(),
            station_chat: BTreeMap::new(),
            direct_messages: Vec::new(),
            completed_missions: Vec::new(),
            global_notices: Vec::new(),
            next_notice_id: 1,
            dirty: false,
        };
        world.load_from_db();
        world
    }

    fn push_global_notice(&mut self, kind: &str, text: String) {
        let id = self.next_notice_id;
        self.next_notice_id += 1;
        self.global_notices.push(GlobalNotice {
            id,
            kind: kind.to_string(),
            text,
            ts_unix: now_unix(),
        });
        if self.global_notices.len() > 25 {
            let drop_n = self.global_notices.len() - 25;
            self.global_notices.drain(0..drop_n);
        }
    }

    fn step(&mut self, dt: f64) {
        self.economy.step(&self.universe, dt);

        // Advance active missions (with timeout penalty + global broadcast) & offline/online autopilot!
        let mut pending_notices: Vec<(&'static str, String)> = Vec::new();
        for acc in self.accounts.values_mut() {
            let mut expired = Vec::new();
            for m in &mut acc.pilot.active_missions {
                m.time_remaining = (m.time_remaining - dt).max(0.0);
                if m.time_remaining <= 0.0 {
                    expired.push(m.clone());
                }
            }
            if !expired.is_empty() {
                acc.pilot.active_missions.retain(|m| m.time_remaining > 0.0);
                for em in expired {
                    let penalty = ((em.reward as f64) * 0.25).round().max(50.0) as i64;
                    acc.pilot.credits = (acc.pilot.credits - penalty).max(0);
                    if em.cargo_provided {
                        let reclaim = acc.pilot.cargo_qty(em.commodity).min(em.amount);
                        if reclaim > 0 {
                            acc.pilot.remove_cargo(em.commodity, reclaim);
                        }
                    }
                    acc.pilot.last_notice = format!(
                        "Sözleşme süresi doldu: {} (-{} Kr ceza)!",
                        em.title, penalty
                    );
                    pending_notices.push((
                        "penalty",
                        format!(
                            "{} pilotunun '{}' sözleşmesi zaman aşımına uğradı (-{} Kr ceza)!",
                            acc.pilot.pilot_name, em.title, penalty
                        ),
                    ));
                }
                self.dirty = true;
            }

            if acc.pilot.autopilot.is_some() {
                let was_docked = acc.pilot.docked_station_id.is_some();
                step_autopilot_for_pilot(&self.universe, &mut acc.pilot, dt);
                if !was_docked && acc.pilot.docked_station_id.is_some() {
                    auto_deliver_for_pilot(
                        &self.db,
                        &mut self.completed_missions,
                        &mut self.economy,
                        &mut acc.pilot,
                    );
                    self.dirty = true;
                }
            }
        }
        for (kind, text) in pending_notices {
            self.push_global_notice(kind, text);
        }
    }

    fn find_pilot_by_token(&self, token: &str) -> Option<String> {
        self.accounts
            .values()
            .find(|a| a.token == token)
            .map(|a| a.pilot_name.clone())
    }

    fn save_to_disk(&mut self) {
        let _ = self.db.exec("BEGIN TRANSACTION;");
        let _ = self.db.set_meta("last_tick_unix", &now_unix().to_string());

        for (st_id, mk) in &self.economy.markets {
            for sl in &mk.slots {
                let _ = self.db.upsert_market(st_id, sl.commodity.id(), sl.stock);
            }
        }
        for l in &self.universe.warp_lanes {
            let _ = self.db.upsert_warp_lane(&l.id, l.discovered, l.discovered_by.as_deref());
        }
        for rec in self.shared_exploration.records.values() {
            let _ = self.db.upsert_discovery(&rec.id, &rec.name, &rec.kind, &rec.first_discoverer);
        }
        for acc in self.accounts.values() {
            let row = account_to_row(acc);
            let _ = self.db.upsert_pilot(&row);
        }
        let board_rows: Vec<BoardMissionRow> = self
            .economy
            .board_missions
            .iter()
            .map(|m| BoardMissionRow {
                id: m.id.clone(),
                title: m.title.clone(),
                kind: m.kind.clone(),
                origin_station_id: m.origin_station_id.clone(),
                target_station_id: m.target_station_id.clone(),
                target_system_id: m.target_system_id.clone(),
                target_station_name: m.target_station_name.clone(),
                commodity_id: m.commodity.id().to_string(),
                amount: m.amount,
                reward: m.reward,
                time_remaining: m.time_remaining,
                cargo_provided: m.cargo_provided,
            })
            .collect();
        let _ = self.db.replace_board_missions(&board_rows);

        let _ = self.db.exec("COMMIT;");
        self.dirty = false;
    }

    fn load_from_db(&mut self) {
        // 1. Load station markets from SQLite
        for mr in self.db.load_markets() {
            if let (Some(mk), Some(c)) = (
                self.economy.markets.get_mut(&mr.station_id),
                Commodity::from_id(&mr.commodity_id),
            ) {
                if let Some(sl) = mk.slot_mut(c) {
                    sl.stock = mr.stock;
                }
            }
        }

        // 1.5 Load persistent global board missions & completed missions history
        let saved_board = self.db.load_board_missions();
        if !saved_board.is_empty() {
            let mut restored = Vec::new();
            for bm in saved_board {
                if let Some(c) = Commodity::from_id(&bm.commodity_id) {
                    restored.push(Mission {
                        id: bm.id,
                        title: bm.title,
                        kind: bm.kind,
                        origin_station_id: bm.origin_station_id,
                        target_station_id: bm.target_station_id,
                        target_system_id: bm.target_system_id,
                        target_station_name: bm.target_station_name,
                        commodity: c,
                        amount: bm.amount,
                        reward: bm.reward,
                        time_remaining: bm.time_remaining.max(60.0),
                        age_unclaimed: 0.0,
                        cargo_provided: bm.cargo_provided,
                    });
                }
            }
            if !restored.is_empty() {
                self.economy.board_missions = restored;
            }
        }
        self.completed_missions = self.db.load_completed_missions();

        // 2. Load warp lanes & unlock discovered systems
        let mut to_unlock = Vec::new();
        for lr in self.db.load_warp_lanes() {
            if let Some(wl) = self.universe.warp_lanes.iter_mut().find(|x| x.id == lr.lane_id) {
                wl.discovered = lr.discovered;
                wl.discovered_by = lr.discovered_by;
                if wl.discovered {
                    to_unlock.push(wl.to_system.clone());
                }
            }
        }
        for sys_id in to_unlock {
            if let Some(sys) = self.universe.system_mut(&sys_id) {
                sys.unlocked = true;
            }
        }

        // 3. Load shared discovery records
        for dr in self.db.load_discoveries() {
            self.shared_exploration.records.insert(
                dr.id.clone(),
                SharedDiscoveryRecord {
                    id: dr.id,
                    name: dr.name,
                    kind: dr.kind,
                    first_discoverer: dr.first_discoverer,
                },
            );
        }

        // 4. Load station chat & direct messages from SQLite
        for cm in self.db.load_station_chat() {
            self.station_chat.entry(cm.station_id).or_default().push(ChatMsg {
                pilot_name: cm.pilot_name,
                ship_name: cm.ship_name,
                text: cm.text,
                ts_unix: cm.ts_unix,
            });
        }
        for dm in self.db.load_direct_msgs() {
            self.direct_messages.push(DirectMsg {
                from: dm.from_pilot,
                to: dm.to_pilot,
                text: dm.text,
                ts_unix: dm.ts_unix,
            });
        }

        // 5. Load all pilot accounts from SQLite
        for row in self.db.load_pilots() {
            let mut pilot = PilotState::new(row.pilot_name.clone());
            pilot.active_missions.clear();
            pilot.cargo.clear();
            pilot.system_id = row.system_id;
            pilot.pos = Vec3::new(row.pos_x, row.pos_y, row.pos_z);
            pilot.credits = row.credits;
            pilot.fuel = row.fuel;
            if let Some(cls) = ShipClass::from_id(&row.ship_id) {
                pilot.ship.class = cls;
            }
            pilot.ship.upgrades.cargo_level = row.cargo_level;
            pilot.ship.upgrades.fuel_level = row.fuel_level;
            pilot.ship.upgrades.warp_level = row.warp_level;
            pilot.docked_station_id = row.docked_station_id;

            if let Ok(cargo_val) = parse_json(&row.cargo_json) {
                if let Some(arr) = cargo_val.as_arr() {
                    for item in arr {
                        if let (Some(cid), Some(amt)) = (
                            item.get("id").and_then(|v| v.as_str()),
                            item.get("amount").and_then(|v| v.as_u64()),
                        ) {
                            if let Some(c) = Commodity::from_id(cid) {
                                pilot.add_cargo(c, amt as u32);
                            }
                        }
                    }
                }
            }
            if let Ok(m_val) = parse_json(&row.active_missions_json) {
                if let Some(arr) = m_val.as_arr() {
                    for m in arr {
                        if let Some(pm) = parse_mission_json(m) {
                            pilot.active_missions.push(pm);
                        }
                    }
                }
            }
            if let Some(ap_str) = &row.autopilot_json {
                if let Ok(ap) = parse_json(ap_str) {
                    if ap.as_obj().is_some() {
                        let stage_code = ap.get("stage_code").and_then(|v| v.as_str()).unwrap_or("cruising");
                        let stage = match stage_code {
                            "aligning" => AutopilotStage::Aligning,
                            "warp_charging" => AutopilotStage::WarpCharging,
                            "warp_transit" => AutopilotStage::WarpTransit,
                            "warp_arrival" => AutopilotStage::WarpArrival,
                            "docking" => AutopilotStage::Docking,
                            _ => AutopilotStage::Cruising,
                        };
                        let hops = ap
                            .get("remaining_hops")
                            .and_then(|v| v.as_arr())
                            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                            .unwrap_or_default();
                        pilot.autopilot = Some(AutopilotState {
                            target_system_id: ap.get("target_system_id").and_then(|v| v.as_str()).unwrap_or("merkez").into(),
                            target_station_id: ap.get("target_station_id").and_then(|v| v.as_str()).map(str::to_string),
                            target_body_id: ap.get("target_body_id").and_then(|v| v.as_str()).map(str::to_string),
                            target_name: ap.get("target_name").and_then(|v| v.as_str()).unwrap_or("").into(),
                            remaining_hops: hops,
                            stage,
                            stage_timer: ap.get("stage_timer").and_then(|v| v.as_f64()).unwrap_or(0.0),
                            stage_duration: ap.get("stage_duration").and_then(|v| v.as_f64()).unwrap_or(2.0),
                            total_eta_sec: ap.get("eta_sec").and_then(|v| v.as_f64()).unwrap_or(10.0),
                            fuel_cost: 0.0,
                            fuel_paid: true,
                            warp_distance_ly: 0.0,
                            turbo: false,
                        });
                    }
                }
            }
            if let Ok(exp) = parse_json(&row.exploration_json) {
                if let Some(vis) = exp.get("visited_systems").and_then(|v| v.as_arr()) {
                    for s in vis {
                        if let Some(id) = s.as_str() {
                            pilot.exploration.visited_systems.insert(id.to_string());
                        }
                    }
                }
                if let Some(sc) = exp.get("scanned_bodies").and_then(|v| v.as_arr()) {
                    for s in sc {
                        if let Some(id) = s.as_str() {
                            pilot.exploration.scanned_bodies.insert(id.to_string());
                        }
                    }
                }
                if let Some(cr) = exp.get("charted_routes").and_then(|v| v.as_arr()) {
                    for s in cr {
                        if let Some(id) = s.as_str() {
                            pilot.exploration.charted_routes.insert(id.to_string());
                        }
                    }
                }
                if let Some(pd) = exp.get("pending_data").and_then(|v| v.as_arr()) {
                    for item in pd {
                        if let (Some(id), Some(name), Some(kind), Some(reward)) = (
                            item.get("id").and_then(|v| v.as_str()),
                            item.get("name").and_then(|v| v.as_str()),
                            item.get("kind").and_then(|v| v.as_str()),
                            item.get("reward").and_then(|v| v.as_i64()),
                        ) {
                            pilot.exploration.pending_data.push(PendingDiscovery {
                                id: id.into(),
                                name: name.into(),
                                kind: kind.into(),
                                reward,
                                lane_id: item.get("lane_id").and_then(|v| v.as_str()).map(str::to_string),
                            });
                        }
                    }
                }
            }

            self.accounts.insert(
                row.pilot_name.clone(),
                PilotAccount {
                    pilot_name: row.pilot_name,
                    email: row.email,
                    pass_hash: row.pass_hash,
                    token: row.token,
                    pilot,
                    last_seen_unix: row.last_seen_unix,
                },
            );
        }

        // 6. Fast-forward arbitrary offline elapsed wall-clock time (supports 1-hour+ multi-hop autopilots!)
        let saved_at: u64 = self
            .db
            .get_meta("last_tick_unix")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let now = now_unix();
        if saved_at > 0 && now > saved_at {
            let elapsed = (now - saved_at).min(86_400); // Up to 24 hours offline progression!
            // Advance economy smoothly
            let eco_secs = elapsed.min(3600);
            for _ in 0..eco_secs {
                self.economy.step(&self.universe, 1.0);
            }
            // Advance every pilot's active multi-hop autopilot across full elapsed offline time!
            for acc in self.accounts.values_mut() {
                if acc.pilot.autopilot.is_some() {
                    let mut rem = elapsed as f64;
                    while rem > 0.0 && acc.pilot.autopilot.is_some() {
                        let dt = rem.min(0.5);
                        rem -= dt;
                        let was_docked = acc.pilot.docked_station_id.is_some();
                        step_autopilot_for_pilot(&self.universe, &mut acc.pilot, dt);
                        if !was_docked && acc.pilot.docked_station_id.is_some() {
                            auto_deliver_for_pilot(
                                &self.db,
                                &mut self.completed_missions,
                                &mut self.economy,
                                &mut acc.pilot,
                            );
                        }
                    }
                }
            }
            self.save_to_disk();
        }
    }

    fn serialize_persistence(&self) -> String {
        let mut out = String::with_capacity(16384);
        out.push_str(&format!("{{\"saved_at_unix\":{},\"markets\":{{", now_unix()));
        for (i, (st_id, mk)) in self.economy.markets.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:[", escape_json(st_id)));
            for (j, sl) in mk.slots.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                out.push_str(&format!(
                    "{{\"id\":{},\"stock\":{:.2}}}",
                    escape_json(sl.commodity.id()),
                    sl.stock
                ));
            }
            out.push(']');
        }
        out.push_str("},\"warp_lanes\":[");
        for (i, l) in self.universe.warp_lanes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"discovered\":{},\"discovered_by\":{}}}",
                escape_json(&l.id),
                if l.discovered { "true" } else { "false" },
                l.discovered_by.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            ));
        }
        out.push_str("],\"shared_records\":[");
        for (i, rec) in self.shared_exploration.records.values().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"kind\":{},\"first_discoverer\":{}}}",
                escape_json(&rec.id),
                escape_json(&rec.name),
                escape_json(&rec.kind),
                escape_json(&rec.first_discoverer),
            ));
        }
        out.push_str("],\"accounts\":[");
        for (i, acc) in self.accounts.values().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let p = &acc.pilot;
            out.push_str(&format!(
                "{{\"pilot_name\":{},\"pass_hash\":{},\"token\":{},\"last_seen_unix\":{},\"system_id\":{},\"pos\":[{:.1},{:.1},{:.1}],\"credits\":{},\"fuel\":{:.2},\"ship_id\":{},\"upgrades\":{{\"cargo_level\":{},\"fuel_level\":{},\"warp_level\":{}}},\"docked_station_id\":{},",
                escape_json(&acc.pilot_name),
                escape_json(&acc.pass_hash),
                escape_json(&acc.token),
                acc.last_seen_unix,
                escape_json(&p.system_id),
                p.pos.x,
                p.pos.y,
                p.pos.z,
                p.credits,
                p.fuel,
                escape_json(p.ship.spec().id),
                p.ship.upgrades.cargo_level,
                p.ship.upgrades.fuel_level,
                p.ship.upgrades.warp_level,
                p.docked_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            ));
            out.push_str("\"cargo\":[");
            for (j, (c, amt)) in p.cargo.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                out.push_str(&format!("{{\"id\":{},\"amount\":{}}}", escape_json(c.id()), amt));
            }
            out.push_str("],\"active_missions\":[");
            for (j, m) in p.active_missions.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                write_mission_json(&mut out, m);
            }
            out.push_str("],\"autopilot\":");
            if let Some(ap) = &p.autopilot {
                out.push_str(&format!(
                    "{{\"target_system_id\":{},\"target_station_id\":{},\"target_body_id\":{},\"target_name\":{},\"stage_code\":{},\"stage_timer\":{:.2},\"stage_duration\":{:.2},\"eta_sec\":{:.1}}}",
                    escape_json(&ap.target_system_id),
                    ap.target_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    ap.target_body_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    escape_json(&ap.target_name),
                    escape_json(stage_to_code(ap.stage)),
                    ap.stage_timer,
                    ap.stage_duration,
                    ap.total_eta_sec,
                ));
            } else {
                out.push_str("null");
            }
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    fn build_sync_payload(&self, pilot_name: &str, force_pose: bool) -> String {
        let acc = match self.accounts.get(pilot_name) {
            Some(a) => a,
            None => return "{\"ok\":false,\"error\":\"Pilot bulunamadı.\"}".into(),
        };
        let p = &acc.pilot;
        let sensor_range = p.ship.spec().sensor_range;

        let mut out = String::with_capacity(12288);
        out.push_str(&format!(
            "{{\"ok\":true,\"cmd\":\"sync_from_server\",\"force_pose\":{},\"npc_count\":{},\"pilot\":{{\"pilot_name\":{},\"system_id\":{},\"pos\":[{:.1},{:.1},{:.1}],\"credits\":{},\"fuel\":{:.1},\"ship_id\":{},\"ship_name\":{},\"upgrades\":{{\"cargo_level\":{},\"fuel_level\":{},\"warp_level\":{}}},\"docked_station_id\":{},\"notice\":{},",
            if force_pose { "true" } else { "false" },
            self.economy.npcs.len(),
            escape_json(&p.pilot_name),
            escape_json(&p.system_id),
            p.pos.x,
            p.pos.y,
            p.pos.z,
            p.credits,
            p.fuel,
            escape_json(p.ship.spec().id),
            escape_json(p.ship.spec().name),
            p.ship.upgrades.cargo_level,
            p.ship.upgrades.fuel_level,
            p.ship.upgrades.warp_level,
            p.docked_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            escape_json(&p.last_notice),
        ));

        // Cargo
        out.push_str("\"cargo\":[");
        for (i, (c, amt)) in p.cargo.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"amount\":{}}}",
                escape_json(c.id()),
                escape_json(c.name_tr()),
                amt
            ));
        }
        out.push_str("],\"active_missions\":[");
        for (i, m) in p.active_missions.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            write_mission_json(&mut out, m);
        }
        out.push_str("],\"autopilot\":");
        if let Some(ap) = &p.autopilot {
            let mut hops_json = String::from("[");
            for (i, h) in ap.remaining_hops.iter().enumerate() {
                if i > 0 { hops_json.push(','); }
                hops_json.push_str(&escape_json(h));
            }
            hops_json.push(']');
            out.push_str(&format!(
                "{{\"target_system_id\":{},\"target_station_id\":{},\"target_body_id\":{},\"target_name\":{},\"remaining_hops\":{},\"stage_code\":{},\"eta_sec\":{:.1}}}",
                escape_json(&ap.target_system_id),
                ap.target_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                ap.target_body_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                escape_json(&ap.target_name),
                hops_json,
                escape_json(stage_to_code(ap.stage)),
                ap.total_eta_sec,
            ));
        } else {
            out.push_str("null");
        }
        out.push_str("},");

        // Board missions
        out.push_str("\"board_missions\":[");
        for (i, m) in self.economy.board_missions.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            write_mission_json(&mut out, m);
        }
        out.push_str("],");

        // Global completed missions history (most recent 30)
        out.push_str("\"completed_missions\":[");
        for (i, cm) in self.completed_missions.iter().take(30).enumerate() {
            if i > 0 {
                out.push(',');
            }
            let cname = Commodity::from_id(&cm.commodity_id)
                .map(|c| c.name_tr())
                .unwrap_or(&cm.commodity_id);
            out.push_str(&format!(
                "{{\"mission_id\":{},\"pilot_name\":{},\"title\":{},\"kind\":{},\"target_station_id\":{},\"target_station_name\":{},\"commodity\":{},\"commodity_name\":{},\"amount\":{},\"reward\":{},\"completed_unix\":{}}}",
                escape_json(&cm.mission_id),
                escape_json(&cm.pilot_name),
                escape_json(&cm.title),
                escape_json(&cm.kind),
                escape_json(&cm.target_station_id),
                escape_json(&cm.target_station_name),
                escape_json(&cm.commodity_id),
                escape_json(cname),
                cm.amount,
                cm.reward,
                cm.completed_unix
            ));
        }
        out.push_str("],");

        // Global universe notifications (mission expirations, penalties, completions)
        out.push_str("\"global_notices\":[");
        let g_start = self.global_notices.len().saturating_sub(10);
        for (i, gn) in self.global_notices[g_start..].iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"kind\":{},\"text\":{},\"ts\":{}}}",
                gn.id,
                escape_json(&gn.kind),
                escape_json(&gn.text),
                gn.ts_unix
            ));
        }
        out.push_str("],");

        // Market if docked
        out.push_str("\"market\":");
        if let Some(st_id) = &p.docked_station_id {
            if let Some(mk) = self.economy.markets.get(st_id) {
                out.push('[');
                for (i, sl) in mk.slots.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!(
                        "{{\"id\":{},\"stock\":{:.1}}}",
                        escape_json(sl.commodity.id()),
                        sl.stock
                    ));
                }
                out.push_str("],");
            } else {
                out.push_str("null,");
            }
        } else {
            out.push_str("null,");
        }

        // Remote players in same system (active registered pilots + ephemeral in-memory guests)
        let now = now_unix();
        out.push_str("\"remote_players\":[");
        let mut rfirst = true;
        for other in self.accounts.values() {
            if other.pilot_name == pilot_name {
                continue;
            }
            let is_active = now.saturating_sub(other.last_seen_unix) <= 45 || other.pilot.autopilot.is_some();
            if !is_active {
                continue;
            }
            if other.pilot.system_id == p.system_id {
                if !rfirst {
                    out.push(',');
                }
                rfirst = false;
                let dist = p.pos.dist(other.pilot.pos);
                out.push_str(&format!(
                    "{{\"pilot_name\":{},\"ship_name\":{},\"system_id\":{},\"pos\":[{:.1},{:.1},{:.1}],\"docked_station_id\":{},\"dist_m\":{:.0},\"in_sensor_range\":{}}}",
                    escape_json(&other.pilot_name),
                    escape_json(other.pilot.ship.spec().name),
                    escape_json(&other.pilot.system_id),
                    other.pilot.pos.x,
                    other.pilot.pos.y,
                    other.pilot.pos.z,
                    other.pilot.docked_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    dist,
                    if dist <= sensor_range { "true" } else { "false" }
                ));
            }
        }
        for g in self.guests.values() {
            if now.saturating_sub(g.last_seen_unix) > 30 || g.system_id != p.system_id {
                continue;
            }
            if !rfirst {
                out.push(',');
            }
            rfirst = false;
            let dist = p.pos.dist(g.pos);
            out.push_str(&format!(
                "{{\"pilot_name\":{},\"ship_name\":{},\"system_id\":{},\"pos\":[{:.1},{:.1},{:.1}],\"docked_station_id\":{},\"dist_m\":{:.0},\"in_sensor_range\":{}}}",
                escape_json(&g.guest_id),
                escape_json(&g.ship_name),
                escape_json(&g.system_id),
                g.pos.x,
                g.pos.y,
                g.pos.z,
                g.docked_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                dist,
                if dist <= sensor_range { "true" } else { "false" }
            ));
        }
        out.push_str("],");

        // Docked pilots at the SAME station (including self)
        out.push_str("\"docked_pilots\":[");
        if let Some(st_id) = &p.docked_station_id {
            let mut dfirst = true;
            for other in self.accounts.values() {
                if other.pilot.docked_station_id.as_deref() == Some(st_id.as_str()) {
                    if !dfirst {
                        out.push(',');
                    }
                    dfirst = false;
                    out.push_str(&format!(
                        "{{\"pilot_name\":{},\"ship_name\":{}}}",
                        escape_json(&other.pilot_name),
                        escape_json(other.pilot.ship.spec().name),
                    ));
                }
            }
        }
        out.push_str("],");

        // Station chat (only if docked)
        out.push_str("\"station_chat\":[");
        if let Some(st_id) = &p.docked_station_id {
            if let Some(msgs) = self.station_chat.get(st_id) {
                for (i, m) in msgs.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!(
                        "{{\"pilot_name\":{},\"ship_name\":{},\"text\":{},\"ts\":{}}}",
                        escape_json(&m.pilot_name),
                        escape_json(&m.ship_name),
                        escape_json(&m.text),
                        m.ts_unix
                    ));
                }
            }
        }
        out.push_str("],");

        // Direct messages involving this pilot
        out.push_str("\"direct_messages\":[");
        let mut dm_first = true;
        for dm in &self.direct_messages {
            if dm.from == pilot_name || dm.to == pilot_name {
                if !dm_first {
                    out.push(',');
                }
                dm_first = false;
                out.push_str(&format!(
                    "{{\"from\":{},\"to\":{},\"text\":{},\"ts\":{}}}",
                    escape_json(&dm.from),
                    escape_json(&dm.to),
                    escape_json(&dm.text),
                    dm.ts_unix
                ));
            }
        }
        out.push_str("],");

        // Warp lanes
        out.push_str("\"warp_lanes\":[");
        for (i, l) in self.universe.warp_lanes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"discovered\":{},\"discovered_by\":{}}}",
                escape_json(&l.id),
                if l.discovered { "true" } else { "false" },
                l.discovered_by.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            ));
        }
        out.push_str("],\"exploration\":{\"visited_systems\":[");
        for (i, s) in p.exploration.visited_systems.iter().enumerate() {
            if i > 0 { out.push(','); }
            out.push_str(&escape_json(s));
        }
        out.push_str("],\"scanned_bodies\":[");
        for (i, s) in p.exploration.scanned_bodies.iter().enumerate() {
            if i > 0 { out.push(','); }
            out.push_str(&escape_json(s));
        }
        out.push_str("],\"charted_routes\":[");
        for (i, s) in p.exploration.charted_routes.iter().enumerate() {
            if i > 0 { out.push(','); }
            out.push_str(&escape_json(s));
        }
        out.push_str("],\"pending_data\":[");
        for (i, pd) in p.exploration.pending_data.iter().enumerate() {
            if i > 0 { out.push(','); }
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"kind\":{},\"reward\":{},\"lane_id\":{}}}",
                escape_json(&pd.id),
                escape_json(&pd.name),
                escape_json(&pd.kind),
                pd.reward,
                pd.lane_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            ));
        }
        out.push_str("],\"shared_records\":[");
        for (i, rec) in self.shared_exploration.records.values().enumerate() {
            if i > 0 { out.push(','); }
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"kind\":{},\"first_discoverer\":{}}}",
                escape_json(&rec.id),
                escape_json(&rec.name),
                escape_json(&rec.kind),
                escape_json(&rec.first_discoverer),
            ));
        }
        out.push_str("]}}");
        out
    }

    fn execute_action(&mut self, pilot_name: &str, body: &Json) -> Result<String, String> {
        let cmd = body.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
        let db = &self.db;
        let completed_missions = &mut self.completed_missions;
        let universe = &mut self.universe;
        let economy = &mut self.economy;
        let shared_exp = &mut self.shared_exploration;
        let acc = self
            .accounts
            .get_mut(pilot_name)
            .ok_or_else(|| "Pilot hesabı bulunamadı.".to_string())?;
        acc.last_seen_unix = now_unix();
        let pilot = &mut acc.pilot;

        let res = match cmd {
            "dock" => {
                if let Some(st_id) = &pilot.docked_station_id {
                    Ok(format!("Zaten {} istasyonundasınız.", st_id))
                } else {
                    let sys = universe.system(&pilot.system_id).ok_or("Sistem bulunamadı.")?;
                    let mut docked_name = None;
                    for st in &sys.stations {
                        if pilot.pos.dist(st.pos) <= st.dock_radius + 150.0 {
                            pilot.docked_station_id = Some(st.id.clone());
                            pilot.pos = st.pos;
                            pilot.vel = Vec3::ZERO;
                            pilot.autopilot = None;
                            docked_name = Some(st.name.clone());
                            break;
                        }
                    }
                    if let Some(name) = docked_name {
                        pilot.last_notice = format!("{} istasyonuna yanaşıldı.", name);
                        auto_deliver_for_pilot(db, completed_missions, economy, pilot);
                        Ok(pilot.last_notice.clone())
                    } else {
                        Err("Yanaşma menzilinde istasyon yok.".into())
                    }
                }
            }
            "undock" => {
                if let Some(st_id) = pilot.docked_station_id.take() {
                    if let Some((_sys, st)) = universe.find_station(&st_id) {
                        pilot.pos = st.pos.add(Vec3::new(0.0, 20.0, -(st.dock_radius + 140.0)));
                        pilot.basis = Basis::from_forward(Vec3::new(0.0, 0.0, 1.0));
                        pilot.vel = Vec3::ZERO;
                        pilot.last_notice = format!("{} istasyonundan ayrılındı.", st.name);
                    }
                }
                Ok("İstasyondan ayrılındı.".into())
            }
            "start_autopilot" => {
                let sys_id = body.get("system_id").and_then(|v| v.as_str()).unwrap_or(&pilot.system_id);
                let st_id = body.get("station_id").and_then(|v| v.as_str());
                let b_id = body.get("body_id").and_then(|v| v.as_str());
                let preview = preview_route(universe, &pilot.system_id, pilot.pos, &pilot.ship, pilot.fuel, sys_id, st_id, b_id);
                if !preview.can_start {
                    return Err(preview.error.unwrap_or_else(|| "Rota başlatılamadı.".into()));
                }
                if let Some(old_st) = pilot.docked_station_id.take() {
                    if let Some((_, st)) = universe.find_station(&old_st) {
                        pilot.pos = st.pos.add(Vec3::new(0.0, 20.0, -(st.dock_radius + 140.0)));
                    }
                }
                pilot.fuel = (pilot.fuel - preview.fuel_cost).max(0.0);
                pilot.autopilot = Some(AutopilotState {
                    target_system_id: preview.target_system_id,
                    target_station_id: preview.target_station_id,
                    target_body_id: preview.target_body_id,
                    target_name: preview.target_name.clone(),
                    remaining_hops: preview.hops,
                    stage: AutopilotStage::Aligning,
                    stage_timer: 0.0,
                    stage_duration: 1.4,
                    total_eta_sec: preview.estimated_sec,
                    fuel_cost: preview.fuel_cost,
                    fuel_paid: true,
                    warp_distance_ly: preview.distance_ly,
                    turbo: false,
                });
                pilot.last_notice = format!("Otopilot sunucuda başlatıldı: {}", preview.target_name);
                Ok(pilot.last_notice.clone())
            }
            "cancel_autopilot" => {
                pilot.autopilot = None;
                pilot.last_notice = "Otopilot iptal edildi.".into();
                Ok(pilot.last_notice.clone())
            }
            "refuel" => {
                let st_id = pilot.docked_station_id.clone().ok_or("İstasyona yanaşın.")?;
                let (_, st) = universe.find_station(&st_id).ok_or("İstasyon bulunamadı.")?;
                let max_fuel = pilot.ship.max_fuel();
                let missing = (max_fuel - pilot.fuel).max(0.0);
                if missing < 0.5 {
                    return Ok("Yakıt deposu zaten dolu.".into());
                }
                let cost = (missing * st.fuel_price_per_unit).ceil() as i64;
                // Only fuel refuel is allowed to go negative (debt)
                pilot.credits -= cost;
                pilot.fuel = max_fuel;
                pilot.last_notice = format!("Yakıt dolduruldu (-{} GPL).", cost);
                Ok(pilot.last_notice.clone())
            }
            "emergency_refuel" => {
                let max_fuel = pilot.ship.max_fuel();
                let missing = (max_fuel - pilot.fuel).max(0.0);
                if missing < 0.5 {
                    return Ok("Yakıt deposu zaten dolu.".into());
                }
                let cost = (missing * 2.2).ceil() as i64;
                pilot.credits -= cost;
                pilot.fuel = max_fuel;
                pilot.last_notice = format!(
                    "Acil ikmal servisi tamamlandı (+{:.0} yakıt, -{} GPL).",
                    missing, cost
                );
                Ok(pilot.last_notice.clone())
            }
            "accept_mission" => {
                let mid = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let idx = economy.board_missions.iter().position(|m| m.id == mid).ok_or("Görev bulunamadı.")?;
                let m = economy.board_missions[idx].clone();
                if m.cargo_provided && pilot.cargo_free() < m.amount {
                    return Err("Ambar kapasitesi yetersiz.".into());
                }
                economy.board_missions.remove(idx);
                if m.cargo_provided {
                    pilot.add_cargo(m.commodity, m.amount);
                }
                pilot.last_notice = format!("Görev alındı: {}", m.title);
                pilot.active_missions.push(m);
                Ok(pilot.last_notice.clone())
            }
            "deliver_mission" => {
                let mid = body.get("id").and_then(|v| v.as_str()).unwrap_or("");
                deliver_specific_mission(db, completed_missions, economy, pilot, mid)
            }
            "mine_ore" => {
                if pilot.docked_station_id.is_some() {
                    return Err("Maden kazmak için istasyondan ayrılın.".into());
                }
                let req_amt = body.get("amount").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 5) as u32;
                let free = pilot.cargo_free();
                if free == 0 {
                    pilot.last_notice = "Ambar dolu! Cevheri satmak için rafineriye dönün.".into();
                    return Ok(pilot.last_notice.clone());
                }
                let add = req_amt.min(free);
                pilot.add_cargo(Commodity::Cevher, add);
                pilot.last_notice = format!(
                    "Asteroitten +{}t Ham Cevher çıkarıldı (Ambar: {}/{}).",
                    add,
                    pilot.cargo_used(),
                    pilot.ship.cargo_capacity()
                );
                Ok(pilot.last_notice.clone())
            }
            "buy_commodity" => {
                let cid = body.get("commodity").and_then(|v| v.as_str()).unwrap_or("");
                let amt = body.get("amount").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                let st_id = pilot.docked_station_id.clone().ok_or("İstasyona yanaşın.")?;
                let c = Commodity::from_id(cid).ok_or("Geçersiz mal.")?;
                if pilot.cargo_free() < amt {
                    return Err("Ambarda yeterli yer yok.".into());
                }
                let mk = economy.markets.get_mut(&st_id).ok_or("Pazar yok.")?;
                let sl = mk.slot_mut(c).ok_or("Mal bulunamadı.")?;
                if sl.stock < amt as f64 {
                    return Err("İstasyon stoğu yetersiz.".into());
                }
                let cost = sl.buy_price() * (amt as i64);
                if pilot.credits < cost {
                    return Err("Yetersiz kredi.".into());
                }
                sl.stock -= amt as f64;
                pilot.credits -= cost;
                pilot.add_cargo(c, amt);
                pilot.last_notice = format!("{}t {} alındı (-{} Kr).", amt, c.name_tr(), cost);
                Ok(pilot.last_notice.clone())
            }
            "sell_commodity" => {
                let cid = body.get("commodity").and_then(|v| v.as_str()).unwrap_or("");
                let amt = body.get("amount").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                let st_id = pilot.docked_station_id.clone().ok_or("İstasyona yanaşın.")?;
                let c = Commodity::from_id(cid).ok_or("Geçersiz mal.")?;
                let sell_amt = amt.min(pilot.cargo_qty(c));
                if sell_amt == 0 {
                    return Err("Ambarda bu maldan yok.".into());
                }
                let mk = economy.markets.get_mut(&st_id).ok_or("Pazar yok.")?;
                let sl = mk.slot_mut(c).ok_or("Mal bulunamadı.")?;
                let rev = sl.sell_price() * (sell_amt as i64);
                sl.stock = (sl.stock + sell_amt as f64).min(sl.target_stock * 2.5);
                pilot.remove_cargo(c, sell_amt);
                pilot.credits += rev;
                pilot.last_notice = format!("{}t {} satıldı (+{} Kr).", sell_amt, c.name_tr(), rev);
                Ok(pilot.last_notice.clone())
            }
            "buy_upgrade" => {
                let kind = body.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                let st_id = pilot.docked_station_id.clone().ok_or("Tersaneli istasyona yanaşın.")?;
                let (_, st) = universe.find_station(&st_id).ok_or("İstasyon bulunamadı.")?;
                if !st.has_shipyard {
                    return Err("Bu istasyonda tersane yok.".into());
                }
                let cost = match kind {
                    "cargo" => pilot.ship.upgrades.cargo_cost(),
                    "fuel" => pilot.ship.upgrades.fuel_cost(),
                    "warp" => pilot.ship.upgrades.warp_cost(),
                    _ => None,
                }
                .ok_or("Yükseltme yapılamıyor.")?;
                if pilot.credits < cost {
                    return Err("Yetersiz kredi.".into());
                }
                pilot.credits -= cost;
                match kind {
                    "cargo" => pilot.ship.upgrades.cargo_level += 1,
                    "fuel" => {
                        pilot.ship.upgrades.fuel_level += 1;
                        pilot.fuel = pilot.ship.max_fuel();
                    }
                    "warp" => pilot.ship.upgrades.warp_level += 1,
                    _ => {}
                }
                pilot.last_notice = format!("Gemi yükseltmesi tamamlandı (-{} Kr).", cost);
                Ok(pilot.last_notice.clone())
            }
            "buy_ship" => {
                let sid = body.get("ship_id").and_then(|v| v.as_str()).unwrap_or("");
                let st_id = pilot.docked_station_id.clone().ok_or("Tersaneli istasyona yanaşın.")?;
                let (_, st) = universe.find_station(&st_id).ok_or("İstasyon bulunamadı.")?;
                if !st.has_shipyard {
                    return Err("Bu istasyonda tersane yok.".into());
                }
                let target_cls = ShipClass::from_id(sid).ok_or("Geçersiz gemi.")?;
                let trade_in = (pilot.ship.spec().price as f64 * 0.65).round() as i64;
                let net = (target_cls.spec().price - trade_in).max(0);
                if pilot.credits < net {
                    return Err("Yetersiz kredi.".into());
                }
                pilot.credits -= net;
                pilot.ship.class = target_cls;
                pilot.fuel = pilot.ship.max_fuel();
                pilot.last_notice = format!("Yeni gemi alındı: {}", target_cls.spec().name);
                Ok(pilot.last_notice.clone())
            }
            "mine_ore" => {
                let amt = body.get("amount").and_then(|v| v.as_u64()).unwrap_or(1).min(4) as u32;
                let add = amt.min(pilot.cargo_free());
                if add > 0 {
                    pilot.add_cargo(Commodity::Cevher, add);
                }
                Ok(format!("+{}t Ham Cevher ambara eklendi.", add))
            }
            "complete_scan" => {
                let bid = body.get("body_id").and_then(|v| v.as_str()).unwrap_or("");
                let (sys, b) = universe.find_body(bid).ok_or("Taranabilir cisim bulunamadı.")?;
                if sys.id != pilot.system_id {
                    return Err("Cisim bulunduğunuz yıldız sisteminde değil.".into());
                }
                let dist = (pilot.pos.dist(b.pos) - b.radius).max(0.0);
                if dist > pilot.ship.spec().scan_range + 600.0 {
                    return Err(format!("Cisim tarama menzili dışında ({:.0} m).", dist));
                }
                if pilot.exploration.scanned_bodies.contains(bid) {
                    return Ok("Bu cisim zaten tarandı.".into());
                }
                let disc: PendingDiscovery = make_discovery_for_body(universe, bid).ok_or("Veri üretilemedi.")?;
                pilot.exploration.scanned_bodies.insert(bid.to_string());
                let name = disc.name.clone();
                let rew = disc.reward;
                pilot.exploration.pending_data.push(disc);
                pilot.last_notice = format!("Tarama kaydedildi: {} ({} Kr). Araştırma istasyonuna teslim edin!", name, rew);
                Ok(pilot.last_notice.clone())
            }
            "deliver_discoveries" => {
                let st_id = pilot.docked_station_id.clone().ok_or("Araştırma istasyonuna yanaşın.")?;
                let (_, st) = universe.find_station(&st_id).ok_or("İstasyon bulunamadı.")?;
                if !st.has_research {
                    return Err("Keşif verileri yalnızca Araştırma İstasyonlarına teslim edilebilir.".into());
                }
                let (earned, unlocked, msg) = deliver_pending_discoveries(
                    universe,
                    shared_exp,
                    &mut pilot.exploration,
                    pilot_name,
                );
                if earned == 0 && unlocked.is_empty() {
                    return Err(msg);
                }
                pilot.credits += earned;
                if !unlocked.is_empty() {
                    economy.refresh_shortage_missions(universe);
                }
                pilot.last_notice = msg.clone();
                Ok(msg)
            }
            _ => Err(format!("Bilinmeyen sunucu komutu: {}", cmd)),
        };

        if res.is_ok() {
            self.dirty = true;
            self.save_to_disk();
        }
        res
    }
}

fn account_to_row(acc: &PilotAccount) -> PilotRow {
    let p = &acc.pilot;

    let mut cargo_json = String::from("[");
    for (i, (c, amt)) in p.cargo.iter().enumerate() {
        if i > 0 { cargo_json.push(','); }
        cargo_json.push_str(&format!("{{\"id\":{},\"amount\":{}}}", escape_json(c.id()), amt));
    }
    cargo_json.push(']');

    let mut active_missions_json = String::from("[");
    for (i, m) in p.active_missions.iter().enumerate() {
        if i > 0 { active_missions_json.push(','); }
        write_mission_json(&mut active_missions_json, m);
    }
    active_missions_json.push(']');

    let autopilot_json = p.autopilot.as_ref().map(|ap| {
        let mut hops_json = String::from("[");
        for (i, h) in ap.remaining_hops.iter().enumerate() {
            if i > 0 { hops_json.push(','); }
            hops_json.push_str(&escape_json(h));
        }
        hops_json.push(']');
        format!(
            "{{\"target_system_id\":{},\"target_station_id\":{},\"target_body_id\":{},\"target_name\":{},\"remaining_hops\":{},\"stage_code\":{},\"stage_timer\":{:.2},\"stage_duration\":{:.2},\"eta_sec\":{:.1}}}",
            escape_json(&ap.target_system_id),
            ap.target_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            ap.target_body_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            escape_json(&ap.target_name),
            hops_json,
            escape_json(stage_to_code(ap.stage)),
            ap.stage_timer,
            ap.stage_duration,
            ap.total_eta_sec,
        )
    });

    let mut exp_json = String::from("{\"visited_systems\":[");
    for (i, s) in p.exploration.visited_systems.iter().enumerate() {
        if i > 0 { exp_json.push(','); }
        exp_json.push_str(&escape_json(s));
    }
    exp_json.push_str("],\"scanned_bodies\":[");
    for (i, s) in p.exploration.scanned_bodies.iter().enumerate() {
        if i > 0 { exp_json.push(','); }
        exp_json.push_str(&escape_json(s));
    }
    exp_json.push_str("],\"charted_routes\":[");
    for (i, s) in p.exploration.charted_routes.iter().enumerate() {
        if i > 0 { exp_json.push(','); }
        exp_json.push_str(&escape_json(s));
    }
    exp_json.push_str("],\"pending_data\":[");
    for (i, pd) in p.exploration.pending_data.iter().enumerate() {
        if i > 0 { exp_json.push(','); }
        exp_json.push_str(&format!(
            "{{\"id\":{},\"name\":{},\"kind\":{},\"reward\":{},\"lane_id\":{}}}",
            escape_json(&pd.id),
            escape_json(&pd.name),
            escape_json(&pd.kind),
            pd.reward,
            pd.lane_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
        ));
    }
    exp_json.push_str("]}");

    PilotRow {
        pilot_name: acc.pilot_name.clone(),
        email: acc.email.clone(),
        pass_hash: acc.pass_hash.clone(),
        token: acc.token.clone(),
        system_id: p.system_id.clone(),
        pos_x: p.pos.x,
        pos_y: p.pos.y,
        pos_z: p.pos.z,
        credits: p.credits,
        fuel: p.fuel,
        ship_id: p.ship.spec().id.to_string(),
        cargo_level: p.ship.upgrades.cargo_level,
        fuel_level: p.ship.upgrades.fuel_level,
        warp_level: p.ship.upgrades.warp_level,
        docked_station_id: p.docked_station_id.clone(),
        cargo_json,
        active_missions_json,
        autopilot_json,
        exploration_json: exp_json,
        last_seen_unix: acc.last_seen_unix,
    }
}

fn apply_guest_save_to_pilot(universe: &Universe, pilot: &mut PilotState, gs: &Json) {
    if let Some(sys_id) = gs.get("system_id").and_then(|v| v.as_str()) {
        if let Some(sys) = universe.system(sys_id) {
            if sys.unlocked {
                pilot.system_id = sys_id.to_string();
                pilot.exploration.visited_systems.insert(sys_id.to_string());
            }
        }
    }
    if let Some(pos) = gs.get("pos").and_then(|v| v.as_arr()) {
        if pos.len() == 3 {
            pilot.pos = Vec3::new(
                pos[0].as_f64().unwrap_or(pilot.pos.x),
                pos[1].as_f64().unwrap_or(pilot.pos.y),
                pos[2].as_f64().unwrap_or(pilot.pos.z),
            );
        }
    }
    if let Some(c) = gs.get("credits").and_then(|v| v.as_i64()) {
        pilot.credits = c.clamp(-50_000, 5_000_000);
    }
    if let Some(sid) = gs.get("ship_id").and_then(|v| v.as_str()) {
        if let Some(cls) = ShipClass::from_id(sid) {
            pilot.ship.class = cls;
        }
    }
    if let Some(u) = gs.get("upgrades") {
        pilot.ship.upgrades.cargo_level = u.get("cargo_level").and_then(|v| v.as_u64()).unwrap_or(0).min(4) as u32;
        pilot.ship.upgrades.fuel_level = u.get("fuel_level").and_then(|v| v.as_u64()).unwrap_or(0).min(4) as u32;
        pilot.ship.upgrades.warp_level = u.get("warp_level").and_then(|v| v.as_u64()).unwrap_or(0).min(4) as u32;
    }
    if let Some(f) = gs.get("fuel").and_then(|v| v.as_f64()) {
        pilot.fuel = f.clamp(0.0, pilot.ship.max_fuel());
    }
    if let Some(st_id) = gs.get("docked_station_id").and_then(|v| v.as_str()) {
        if universe.find_station(st_id).is_some() {
            pilot.docked_station_id = Some(st_id.to_string());
        }
    } else if gs.get("docked_station_id").is_some() {
        pilot.docked_station_id = None;
    }
    if let Some(cargo) = gs.get("cargo").and_then(|v| v.as_arr()) {
        pilot.cargo.clear();
        for item in cargo {
            if let (Some(cid), Some(amt)) = (
                item.get("id").and_then(|v| v.as_str()),
                item.get("amount").and_then(|v| v.as_u64()),
            ) {
                if let Some(c) = Commodity::from_id(cid) {
                    let add = (amt as u32).min(pilot.cargo_free());
                    pilot.add_cargo(c, add);
                }
            }
        }
    }
    if let Some(ams) = gs.get("active_missions").and_then(|v| v.as_arr()) {
        pilot.active_missions.clear();
        for m in ams {
            if let Some(pm) = parse_mission_json(m) {
                pilot.active_missions.push(pm);
            }
        }
    }
    if let Some(exp) = gs.get("exploration") {
        if let Some(vis) = exp.get("visited_systems").and_then(|v| v.as_arr()) {
            for s in vis {
                if let Some(id) = s.as_str() {
                    pilot.exploration.visited_systems.insert(id.to_string());
                }
            }
        }
        if let Some(sc) = exp.get("scanned_bodies").and_then(|v| v.as_arr()) {
            for s in sc {
                if let Some(id) = s.as_str() {
                    pilot.exploration.scanned_bodies.insert(id.to_string());
                }
            }
        }
    }
    pilot.last_notice = format!("Hoş geldin {}! Anonim ilerlemen hesabına aktarıldı.", pilot.pilot_name);
}

fn auto_deliver_for_pilot(
    db: &Db,
    completed_missions: &mut Vec<CompletedMissionRow>,
    economy: &mut EconomyState,
    pilot: &mut PilotState,
) {
    let st_id = match pilot.docked_station_id.clone() {
        Some(s) => s,
        None => return,
    };
    let ids: Vec<String> = pilot
        .active_missions
        .iter()
        .filter(|m| m.target_station_id == st_id && pilot.cargo_qty(m.commodity) >= m.amount)
        .map(|m| m.id.clone())
        .collect();
    for id in ids {
        let _ = deliver_specific_mission(db, completed_missions, economy, pilot, &id);
    }
}

fn deliver_specific_mission(
    db: &Db,
    completed_missions: &mut Vec<CompletedMissionRow>,
    economy: &mut EconomyState,
    pilot: &mut PilotState,
    mid: &str,
) -> Result<String, String> {
    let st_id = pilot.docked_station_id.clone().ok_or("Hedef istasyona yanaşın.")?;
    let idx = pilot.active_missions.iter().position(|m| m.id == mid).ok_or("Görev bulunamadı.")?;
    let m = pilot.active_missions[idx].clone();
    if m.target_station_id != st_id {
        return Err("Yanlış istasyondasınız.".into());
    }
    if pilot.cargo_qty(m.commodity) < m.amount {
        return Err("Yetersiz yük.".into());
    }
    pilot.remove_cargo(m.commodity, m.amount);
    pilot.credits += m.reward;
    pilot.active_missions.remove(idx);
    if let Some(mk) = economy.markets.get_mut(&st_id) {
        if let Some(sl) = mk.slot_mut(m.commodity) {
            sl.stock = (sl.stock + m.amount as f64).min(sl.target_stock * 2.0);
        }
    }
    let done_row = CompletedMissionRow {
        mission_id: m.id.clone(),
        pilot_name: pilot.pilot_name.clone(),
        title: m.title.clone(),
        kind: m.kind.clone(),
        target_station_id: m.target_station_id.clone(),
        target_station_name: m.target_station_name.clone(),
        commodity_id: m.commodity.id().to_string(),
        amount: m.amount,
        reward: m.reward,
        completed_unix: now_unix(),
    };
    let _ = db.insert_completed_mission(&done_row);
    completed_missions.insert(0, done_row);
    if completed_missions.len() > 100 {
        completed_missions.truncate(100);
    }
    pilot.last_notice = format!("Görev teslim edildi: {} (+{} Kr)!", m.title, m.reward);
    Ok(pilot.last_notice.clone())
}

fn stage_to_code(s: AutopilotStage) -> &'static str {
    match s {
        AutopilotStage::Aligning => "aligning",
        AutopilotStage::WarpCharging => "warp_charging",
        AutopilotStage::WarpTransit => "warp_transit",
        AutopilotStage::WarpArrival => "warp_arrival",
        AutopilotStage::Cruising => "cruising",
        AutopilotStage::Docking => "docking",
    }
}

fn write_mission_json(out: &mut String, m: &Mission) {
    out.push_str(&format!(
        "{{\"id\":{},\"title\":{},\"kind\":{},\"origin_station_id\":{},\"target_station_id\":{},\"target_system_id\":{},\"target_station_name\":{},\"commodity\":{},\"commodity_name\":{},\"amount\":{},\"reward\":{},\"time_remaining\":{:.1},\"cargo_provided\":{}}}",
        escape_json(&m.id),
        escape_json(&m.title),
        escape_json(&m.kind),
        escape_json(&m.origin_station_id),
        escape_json(&m.target_station_id),
        escape_json(&m.target_system_id),
        escape_json(&m.target_station_name),
        escape_json(m.commodity.id()),
        escape_json(m.commodity.name_tr()),
        m.amount,
        m.reward,
        m.time_remaining,
        if m.cargo_provided { "true" } else { "false" }
    ));
}

fn send_http(mut stream: TcpStream, status: &str, content_type: &str, body: impl AsRef<[u8]>) {
    let body = body.as_ref();
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_client(mut stream: TcpStream, world: Arc<Mutex<ServerWorld>>, web_dir: PathBuf) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = vec![0u8; 65536];
    let n = match stream.read(&mut buf) {
        Ok(0) | Err(_) => return,
        Ok(n) => n,
    };
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let mut parts = req_str.splitn(2, "\r\n\r\n");
    let head = parts.next().unwrap_or("");
    let mut body_str = parts.next().unwrap_or("").to_string();

    // Read remaining Content-Length if needed
    let mut content_len: usize = 0;
    for line in head.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    while body_str.len() < content_len && body_str.len() < 262144 {
        let mut extra = [0u8; 4096];
        match stream.read(&mut extra) {
            Ok(0) | Err(_) => break,
            Ok(m) => body_str.push_str(&String::from_utf8_lossy(&extra[..m])),
        }
    }

    let first_line = head.lines().next().unwrap_or("");
    let mut toks = first_line.split_whitespace();
    let method = toks.next().unwrap_or("GET");
    let raw_path = toks.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");

    if method == "OPTIONS" {
        send_http(stream, "204 No Content", "text/plain", b"");
        return;
    }

    if path == "/api/health" {
        let count = world.lock().unwrap().accounts.len();
        let resp = format!("{{\"ok\":true,\"online\":true,\"pilots\":{}}}", count);
        send_http(stream, "200 OK", "application/json", resp.as_bytes());
        return;
    }

    if method == "POST" && path.starts_with("/api/") {
        let parsed = match parse_json(&body_str) {
            Ok(v) => v,
            Err(_) => {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Geçersiz JSON\"}");
                return;
            }
        };

        if path == "/api/guest_sync" {
            let gid = parsed.get("guest_id").and_then(|v| v.as_str()).unwrap_or("").trim();
            if gid.len() < 3 || gid.len() > 28 {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Geçersiz misafir kimliği.\"}");
                return;
            }
            let sys_id = parsed.get("system_id").and_then(|v| v.as_str()).unwrap_or("merkez").to_string();
            let ship_name = parsed.get("ship_name").and_then(|v| v.as_str()).unwrap_or("Kırlangıç M-1 (Mekik)").to_string();
            let docked = parsed.get("docked_station_id").and_then(|v| v.as_str()).map(str::to_string);
            let pos = match parsed.get("pos").and_then(|v| v.as_arr()) {
                Some(a) if a.len() == 3 => Vec3::new(
                    a[0].as_f64().unwrap_or(0.0),
                    a[1].as_f64().unwrap_or(20.0),
                    a[2].as_f64().unwrap_or(1120.0),
                ),
                _ => Vec3::new(0.0, 20.0, 1120.0),
            };
            let now = now_unix();
            let mut w = world.lock().unwrap();
            w.guests.retain(|_, g| now.saturating_sub(g.last_seen_unix) <= 30);
            w.guests.insert(
                gid.to_string(),
                GuestPresence {
                    guest_id: gid.to_string(),
                    system_id: sys_id.clone(),
                    pos,
                    ship_name,
                    docked_station_id: docked.clone(),
                    last_seen_unix: now,
                },
            );

            let sensor_range = 15000.0;
            let mut out = String::from("{\"ok\":true,\"remote_players\":[");
            let mut rfirst = true;
            for other in w.accounts.values() {
                let is_active = now.saturating_sub(other.last_seen_unix) <= 45 || other.pilot.autopilot.is_some();
                if !is_active || other.pilot.system_id != sys_id {
                    continue;
                }
                if !rfirst {
                    out.push(',');
                }
                rfirst = false;
                let dist = pos.dist(other.pilot.pos);
                out.push_str(&format!(
                    "{{\"pilot_name\":{},\"ship_name\":{},\"system_id\":{},\"pos\":[{:.1},{:.1},{:.1}],\"docked_station_id\":{},\"dist_m\":{:.0},\"in_sensor_range\":{}}}",
                    escape_json(&other.pilot_name),
                    escape_json(other.pilot.ship.spec().name),
                    escape_json(&other.pilot.system_id),
                    other.pilot.pos.x,
                    other.pilot.pos.y,
                    other.pilot.pos.z,
                    other.pilot.docked_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    dist,
                    if dist <= sensor_range { "true" } else { "false" }
                ));
            }
            for g in w.guests.values() {
                if g.guest_id == gid || g.system_id != sys_id {
                    continue;
                }
                if !rfirst {
                    out.push(',');
                }
                rfirst = false;
                let dist = pos.dist(g.pos);
                out.push_str(&format!(
                    "{{\"pilot_name\":{},\"ship_name\":{},\"system_id\":{},\"pos\":[{:.1},{:.1},{:.1}],\"docked_station_id\":{},\"dist_m\":{:.0},\"in_sensor_range\":{}}}",
                    escape_json(&g.guest_id),
                    escape_json(&g.ship_name),
                    escape_json(&g.system_id),
                    g.pos.x,
                    g.pos.y,
                    g.pos.z,
                    g.docked_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    dist,
                    if dist <= sensor_range { "true" } else { "false" }
                ));
            }
            out.push_str("],\"docked_pilots\":[");
            if let Some(st_id) = &docked {
                let mut dfirst = true;
                for other in w.accounts.values() {
                    if other.pilot.docked_station_id.as_deref() == Some(st_id.as_str()) {
                        if !dfirst { out.push(','); }
                        dfirst = false;
                        out.push_str(&format!(
                            "{{\"pilot_name\":{},\"ship_name\":{}}}",
                            escape_json(&other.pilot_name),
                            escape_json(other.pilot.ship.spec().name)
                        ));
                    }
                }
                for g in w.guests.values() {
                    if g.docked_station_id.as_deref() == Some(st_id.as_str()) {
                        if !dfirst { out.push(','); }
                        dfirst = false;
                        out.push_str(&format!(
                            "{{\"pilot_name\":{},\"ship_name\":{}}}",
                            escape_json(&g.guest_id),
                            escape_json(&g.ship_name)
                        ));
                    }
                }
            }
            out.push_str("],\"station_chat\":[");
            if let Some(st_id) = &docked {
                if let Some(msgs) = w.station_chat.get(st_id) {
                    let start = msgs.len().saturating_sub(30);
                    for (i, m) in msgs[start..].iter().enumerate() {
                        if i > 0 { out.push(','); }
                        out.push_str(&format!(
                            "{{\"pilot_name\":{},\"ship_name\":{},\"text\":{},\"ts\":{}}}",
                            escape_json(&m.pilot_name),
                            escape_json(&m.ship_name),
                            escape_json(&m.text),
                            m.ts_unix
                        ));
                    }
                }
            }
            out.push_str("],\"direct_messages\":[");
            let mut dm_first = true;
            for dm in w.direct_messages.iter().rev().take(60).collect::<Vec<_>>().into_iter().rev() {
                if dm.from == gid || dm.to == gid {
                    if !dm_first { out.push(','); }
                    dm_first = false;
                    out.push_str(&format!(
                        "{{\"from\":{},\"to\":{},\"text\":{},\"ts\":{}}}",
                        escape_json(&dm.from),
                        escape_json(&dm.to),
                        escape_json(&dm.text),
                        dm.ts_unix
                    ));
                }
            }
            out.push_str("]}");
            send_http(stream, "200 OK", "application/json", out.as_bytes());
            return;
        }

        if path == "/api/register" {
            let name = parsed.get("pilot_name").and_then(|v| v.as_str()).unwrap_or("").trim();
            let email = parsed.get("email").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
            let pass = parsed.get("password").and_then(|v| v.as_str()).unwrap_or("").trim();

            if name.len() < 2 || name.len() > 24 {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"İsim 2-24 karakter olmalıdır.\"}");
                return;
            }
            if !email.contains('@') || !email.contains('.') || email.len() < 5 || email.len() > 80 {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Geçerli bir e-posta adresi girin.\"}");
                return;
            }
            if pass.len() < 4 {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Şifre en az 4 karakter olmalıdır.\"}");
                return;
            }

            let mut w = world.lock().unwrap();
            if w.accounts.contains_key(name) {
                send_http(stream, "409 Conflict", "application/json", "{\"ok\":false,\"error\":\"Bu pilot ismi zaten kullanılıyor.\"}");
                return;
            }
            if w.accounts.values().any(|a| !a.email.is_empty() && a.email == email) {
                send_http(stream, "409 Conflict", "application/json", "{\"ok\":false,\"error\":\"Bu e-posta adresi zaten kayıtlı.\"}");
                return;
            }

            let mut pilot = PilotState::new(name.to_string());
            let mut migrated = false;
            if let Some(gs) = parsed.get("guest_save") {
                if gs.as_obj().is_some() {
                    apply_guest_save_to_pilot(&w.universe, &mut pilot, gs);
                    migrated = true;
                }
            }
            // Prevent two pilots spawning at the exact same coordinate so they see each other immediately
            if pilot.docked_station_id.is_none() {
                let slot = w.accounts.len() as f64;
                if w.accounts.values().any(|a| {
                    a.pilot.system_id == pilot.system_id
                        && a.pilot.docked_station_id.is_none()
                        && a.pilot.pos.dist(pilot.pos) < 55.0
                }) {
                    let side = if (slot as u64) % 2 == 0 { 1.0 } else { -1.0 };
                    let ring = 1.0 + (slot / 2.0).floor();
                    pilot.pos.x += side * (65.0 * ring);
                    pilot.pos.y += (ring - 1.0) * 18.0;
                    pilot.pos.z -= 120.0 * ring;
                }
            }

            let tok = make_token(name);
            let ph = hash_pass(&email, pass);
            let acc = PilotAccount {
                pilot_name: name.to_string(),
                email: email.clone(),
                pass_hash: ph,
                token: tok.clone(),
                pilot,
                last_seen_unix: now_unix(),
            };
            w.accounts.insert(name.to_string(), acc);
            w.save_to_disk();
            let sync = w.build_sync_payload(name, true);
            let out = format!(
                "{{\"ok\":true,\"token\":{},\"pilot_name\":{},\"email\":{},\"migrated\":{},\"sync\":{}}}",
                escape_json(&tok),
                escape_json(name),
                escape_json(&email),
                if migrated { "true" } else { "false" },
                sync
            );
            send_http(stream, "200 OK", "application/json", out.as_bytes());
            return;
        }

        if path == "/api/login" {
            let email = parsed.get("email").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
            let pass = parsed.get("password").and_then(|v| v.as_str()).unwrap_or("").trim();
            if email.is_empty() || pass.is_empty() {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"E-posta ve şifre gereklidir.\"}");
                return;
            }
            let mut w = world.lock().unwrap();
            let found_name = w
                .accounts
                .values()
                .find(|a| a.email == email || a.pilot_name.to_lowercase() == email)
                .map(|a| a.pilot_name.clone());
            let pilot_name = match found_name {
                Some(n) => n,
                None => {
                    send_http(stream, "401 Unauthorized", "application/json", "{\"ok\":false,\"error\":\"Bu e-posta ile kayıtlı hesap bulunamadı.\"}");
                    return;
                }
            };
            let (tok, acc_email) = {
                let acc = w.accounts.get_mut(&pilot_name).unwrap();
                let key = if !acc.email.is_empty() { acc.email.as_str() } else { acc.pilot_name.as_str() };
                if acc.pass_hash != hash_pass(key, pass) {
                    send_http(stream, "403 Forbidden", "application/json", "{\"ok\":false,\"error\":\"Şifre hatalı.\"}");
                    return;
                }
                acc.last_seen_unix = now_unix();
                (acc.token.clone(), acc.email.clone())
            };
            let sync = w.build_sync_payload(&pilot_name, true);
            let out = format!(
                "{{\"ok\":true,\"token\":{},\"pilot_name\":{},\"email\":{},\"sync\":{}}}",
                escape_json(&tok),
                escape_json(&pilot_name),
                escape_json(&acc_email),
                sync
            );
            send_http(stream, "200 OK", "application/json", out.as_bytes());
            return;
        }

        if path == "/api/auth" {
            let name = parsed.get("pilot_name").and_then(|v| v.as_str()).unwrap_or("").trim();
            let pass = parsed.get("passcode").and_then(|v| v.as_str()).unwrap_or("").trim();
            if name.len() < 2 || name.len() > 24 {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Pilot adı 2-24 karakter olmalıdır.\"}");
                return;
            }
            let ph = hash_pass(name, pass);
            let mut w = world.lock().unwrap();
            let (token, resp) = if let Some(acc) = w.accounts.get_mut(name) {
                if acc.pass_hash != ph {
                    send_http(stream, "403 Forbidden", "application/json", "{\"ok\":false,\"error\":\"Parola hatalı.\"}");
                    return;
                }
                acc.last_seen_unix = now_unix();
                let tok = acc.token.clone();
                let sync = w.build_sync_payload(name, true);
                (tok, sync)
            } else {
                let tok = make_token(name);
                let acc = PilotAccount {
                    pilot_name: name.to_string(),
                    email: String::new(),
                    pass_hash: ph,
                    token: tok.clone(),
                    pilot: PilotState::new(name.to_string()),
                    last_seen_unix: now_unix(),
                };
                w.accounts.insert(name.to_string(), acc);
                w.save_to_disk();
                let sync = w.build_sync_payload(name, true);
                (tok, sync)
            };
            let out = format!("{{\"ok\":true,\"token\":{},\"pilot_name\":{},\"sync\":{}}}", escape_json(&token), escape_json(name), resp);
            send_http(stream, "200 OK", "application/json", out.as_bytes());
            return;
        }

        let token = parsed.get("token").and_then(|v| v.as_str()).unwrap_or("");
        let guest_id_req = parsed.get("guest_id").and_then(|v| v.as_str()).unwrap_or("").trim();

        // Allow both registered pilots AND active guests to use station chat & radar direct messages!
        if path == "/api/chat/station" || path == "/api/chat/direct" {
            let mut w = world.lock().unwrap();
            let reg_name = if !token.is_empty() { w.find_pilot_by_token(token) } else { None };
            let (sender_name, sender_sys, sender_pos, sender_ship, sender_docked, sender_range, is_reg) =
                if let Some(ref pn) = reg_name {
                    let a = w.accounts.get(pn).unwrap();
                    (
                        pn.clone(),
                        a.pilot.system_id.clone(),
                        a.pilot.pos,
                        a.pilot.ship.spec().name.to_string(),
                        a.pilot.docked_station_id.clone(),
                        a.pilot.ship.spec().sensor_range,
                        true,
                    )
                } else if !guest_id_req.is_empty() {
                    if let Some(g) = w.guests.get(guest_id_req) {
                        (
                            g.guest_id.clone(),
                            g.system_id.clone(),
                            g.pos,
                            g.ship_name.clone(),
                            g.docked_station_id.clone(),
                            15000.0,
                            false,
                        )
                    } else {
                        send_http(stream, "401 Unauthorized", "application/json", "{\"ok\":false,\"error\":\"Oturum bulunamadı. Bir saniye bekleyip tekrar deneyin.\"}");
                        return;
                    }
                } else {
                    send_http(stream, "401 Unauthorized", "application/json", "{\"ok\":false,\"error\":\"Mesaj göndermek için oturum gerekli.\"}");
                    return;
                };

            let text = parsed.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
            if text.is_empty() || text.len() > 240 {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Mesaj 1-240 karakter olmalıdır.\"}");
                return;
            }

            if path == "/api/chat/station" {
                let st_id = match sender_docked {
                    Some(s) => s,
                    None => {
                        send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Liman kanalında yazışmak için bir istasyona yanaşmış olmalısınız.\"}");
                        return;
                    }
                };
                let ts = now_unix();
                if is_reg {
                    let _ = w.db.insert_station_chat(&st_id, &sender_name, &sender_ship, text, ts);
                }
                let entry = w.station_chat.entry(st_id).or_default();
                entry.push(ChatMsg {
                    pilot_name: sender_name.clone(),
                    ship_name: sender_ship,
                    text: text.to_string(),
                    ts_unix: ts,
                });
                if entry.len() > 60 {
                    entry.remove(0);
                }
                if is_reg {
                    let sync = w.build_sync_payload(&sender_name, false);
                    send_http(stream, "200 OK", "application/json", format!("{{\"ok\":true,\"sync\":{}}}", sync).as_bytes());
                } else {
                    send_http(stream, "200 OK", "application/json", "{\"ok\":true,\"guest_sent\":true}");
                }
                return;
            }

            // /api/chat/direct (supports registered <-> registered, registered <-> guest, guest <-> guest)
            let target_raw = parsed.get("target_pilot").and_then(|v| v.as_str()).unwrap_or("").trim();
            if target_raw.is_empty() {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Hedef pilot adını girin veya listeden seçin.\"}");
                return;
            }
            let t_lower = target_raw.to_lowercase();
            let target_info = w
                .accounts
                .values()
                .find(|a| a.pilot_name.to_lowercase() == t_lower)
                .map(|a| (a.pilot_name.clone(), a.pilot.system_id.clone(), a.pilot.pos))
                .or_else(|| {
                    w.guests
                        .values()
                        .find(|g| g.guest_id.to_lowercase() == t_lower)
                        .map(|g| (g.guest_id.clone(), g.system_id.clone(), g.pos))
                });
            let (target_name, target_sys, target_pos) = match target_info {
                Some(info) => info,
                None => {
                    send_http(stream, "404 Not Found", "application/json", "{\"ok\":false,\"error\":\"Hedef pilot bulunamadı.\"}");
                    return;
                }
            };
            if sender_sys != target_sys {
                send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Özel mesaj gönderilemedi: Hedef pilot farklı bir yıldız sisteminde.\"}");
                return;
            }
            let dist = sender_pos.dist(target_pos);
            if dist > sender_range {
                let msg = format!(
                    "{{\"ok\":false,\"error\":\"Özel mesaj gönderilemedi: Hedef pilot sensör menzili dışında ({:.0} m > {:.0} m).\"}}",
                    dist, sender_range
                );
                send_http(stream, "400 Bad Request", "application/json", msg.as_bytes());
                return;
            }
            let ts = now_unix();
            if is_reg {
                let _ = w.db.insert_direct_msg(&sender_name, &target_name, text, ts);
            }
            w.direct_messages.push(DirectMsg {
                from: sender_name.clone(),
                to: target_name,
                text: text.to_string(),
                ts_unix: ts,
            });
            if w.direct_messages.len() > 200 {
                w.direct_messages.remove(0);
            }
            if is_reg {
                let sync = w.build_sync_payload(&sender_name, false);
                send_http(stream, "200 OK", "application/json", format!("{{\"ok\":true,\"sync\":{}}}", sync).as_bytes());
            } else {
                send_http(stream, "200 OK", "application/json", "{\"ok\":true,\"guest_sent\":true}");
            }
            return;
        }

        let mut w = world.lock().unwrap();
        let pilot_name = match w.find_pilot_by_token(token) {
            Some(n) => n,
            None => {
                send_http(stream, "401 Unauthorized", "application/json", "{\"ok\":false,\"error\":\"Oturum geçersiz. Tekrar giriş yapın.\"}");
                return;
            }
        };

        match path {
            "/api/sync" => {
                let is_initial = parsed.get("initial").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut moved = false;
                if let Some(acc) = w.accounts.get_mut(&pilot_name) {
                    acc.last_seen_unix = now_unix();
                    if !is_initial && acc.pilot.docked_station_id.is_none() && acc.pilot.autopilot.is_none() {
                        if let Some(pos) = parsed.get("pos").and_then(|v| v.as_arr()) {
                            if pos.len() == 3 {
                                let new_pos = Vec3::new(
                                    pos[0].as_f64().unwrap_or(acc.pilot.pos.x),
                                    pos[1].as_f64().unwrap_or(acc.pilot.pos.y),
                                    pos[2].as_f64().unwrap_or(acc.pilot.pos.z),
                                );
                                if new_pos.dist(acc.pilot.pos) > 1.0 {
                                    acc.pilot.pos = new_pos;
                                    moved = true;
                                }
                            }
                        }
                        if let Some(f) = parsed.get("fuel").and_then(|v| v.as_f64()) {
                            if f >= 0.0 && f <= acc.pilot.fuel {
                                acc.pilot.fuel = f;
                            }
                        }
                    }
                }
                if moved {
                    w.dirty = true;
                }
                let sync = w.build_sync_payload(&pilot_name, is_initial);
                send_http(stream, "200 OK", "application/json", sync.as_bytes());
            }
            "/api/action" => match w.execute_action(&pilot_name, &parsed) {
                Ok(msg) => {
                    let sync = w.build_sync_payload(&pilot_name, true);
                    let out = format!("{{\"ok\":true,\"message\":{},\"sync\":{}}}", escape_json(&msg), sync);
                    send_http(stream, "200 OK", "application/json", out.as_bytes());
                }
                Err(err) => {
                    let out = format!("{{\"ok\":false,\"error\":{}}}", escape_json(&err));
                    send_http(stream, "400 Bad Request", "application/json", out.as_bytes());
                }
            },
            "/api/chat/station" => {
                let text = parsed.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
                if text.is_empty() || text.len() > 240 {
                    send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Mesaj 1-240 karakter olmalıdır.\"}");
                    return;
                }
                let (st_id, ship_name) = match w.accounts.get(&pilot_name) {
                    Some(acc) => match &acc.pilot.docked_station_id {
                        Some(s) => (s.clone(), acc.pilot.ship.spec().name.to_string()),
                        None => {
                            send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Liman kanalında yazışmak için bir istasyona yanaşmış olmalısınız.\"}");
                            return;
                        }
                    },
                    None => return,
                };
                let ts = now_unix();
                let _ = w.db.insert_station_chat(&st_id, &pilot_name, &ship_name, text, ts);
                let entry = w.station_chat.entry(st_id).or_default();
                entry.push(ChatMsg {
                    pilot_name: pilot_name.clone(),
                    ship_name,
                    text: text.to_string(),
                    ts_unix: ts,
                });
                if entry.len() > 60 {
                    entry.remove(0);
                }
                let sync = w.build_sync_payload(&pilot_name, false);
                let out = format!("{{\"ok\":true,\"sync\":{}}}", sync);
                send_http(stream, "200 OK", "application/json", out.as_bytes());
            }
            "/api/chat/direct" => {
                let target_name = parsed.get("target_pilot").and_then(|v| v.as_str()).unwrap_or("").trim();
                let text = parsed.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
                if text.is_empty() || text.len() > 240 {
                    send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Mesaj 1-240 karakter olmalıdır.\"}");
                    return;
                }
                let sender = match w.accounts.get(&pilot_name) {
                    Some(a) => a.pilot.clone(),
                    None => return,
                };
                let target = match w.accounts.get(target_name) {
                    Some(a) => a.pilot.clone(),
                    None => {
                        send_http(stream, "404 Not Found", "application/json", "{\"ok\":false,\"error\":\"Hedef pilot bulunamadı.\"}");
                        return;
                    }
                };
                if sender.system_id != target.system_id {
                    send_http(stream, "400 Bad Request", "application/json", "{\"ok\":false,\"error\":\"Özel mesaj gönderilemedi: Hedef pilot farklı bir yıldız sisteminde.\"}");
                    return;
                }
                let dist = sender.pos.dist(target.pos);
                let range = sender.ship.spec().sensor_range;
                if dist > range {
                    let msg = format!(
                        "{{\"ok\":false,\"error\":\"Özel mesaj gönderilemedi: Hedef pilot sensör menzili dışında ({:.0} m > {:.0} m).\"}}",
                        dist, range
                    );
                    send_http(stream, "400 Bad Request", "application/json", msg.as_bytes());
                    return;
                }
                let ts = now_unix();
                let _ = w.db.insert_direct_msg(&pilot_name, target_name, text, ts);
                w.direct_messages.push(DirectMsg {
                    from: pilot_name.clone(),
                    to: target_name.to_string(),
                    text: text.to_string(),
                    ts_unix: ts,
                });
                if w.direct_messages.len() > 200 {
                    w.direct_messages.remove(0);
                }
                let sync = w.build_sync_payload(&pilot_name, false);
                let out = format!("{{\"ok\":true,\"sync\":{}}}", sync);
                send_http(stream, "200 OK", "application/json", out.as_bytes());
            }
            _ => send_http(stream, "404 Not Found", "application/json", "{\"ok\":false,\"error\":\"Bilinmeyen uç nokta\"}"),
        }
        return;
    }

    // Serve static files from web_dir
    let rel = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    if rel.contains("..") {
        send_http(stream, "403 Forbidden", "text/plain", b"Forbidden");
        return;
    }
    let file_path = web_dir.join(rel);
    if !file_path.is_file() {
        send_http(stream, "404 Not Found", "text/plain", b"Not Found");
        return;
    }
    let bytes = match fs::read(&file_path) {
        Ok(b) => b,
        Err(_) => {
            send_http(stream, "500 Internal Server Error", "text/plain", b"Read error");
            return;
        }
    };
    let mime = match file_path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ => "application/octet-stream",
    };
    send_http(stream, "200 OK", mime, &bytes);
}

fn main() {
    let addr = env::var("YORUNGE_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let web_dir = PathBuf::from(env::var("YORUNGE_WEB_DIR").unwrap_or_else(|_| "web".into()));
    let db_file = PathBuf::from(
        env::var("YORUNGE_DB_PATH")
            .or_else(|_| env::var("YORUNGE_DATA_FILE"))
            .unwrap_or_else(|_| "data/yorunge.db".into()),
    );

    if !Path::new(&web_dir).exists() {
        eprintln!("[yorunge-server] Uyarı: web dizini bulunamadı: {:?}", web_dir);
    }

    println!("Yörünge SQLite Veritabanı: {:?}", db_file);
    let world = Arc::new(Mutex::new(ServerWorld::new(db_file)));

    // Continuous universe & offline autopilot simulation thread
    let sim_world = Arc::clone(&world);
    thread::spawn(move || {
        let mut save_counter: u32 = 0;
        loop {
            thread::sleep(Duration::from_millis(200));
            let mut w = sim_world.lock().unwrap();
            w.step(0.2);
            save_counter += 1;
            if (w.dirty && save_counter >= 10) || save_counter >= 25 {
                save_counter = 0;
                w.save_to_disk();
            }
        }
    });

    let listener = TcpListener::bind(&addr).expect("Sunucu portu açılamadı");
    println!("Yörünge Çok Oyunculu Sunucusu dinliyor: http://{}", addr);

    for stream in listener.incoming().flatten() {
        let w = Arc::clone(&world);
        let wd = web_dir.clone();
        thread::spawn(move || handle_client(stream, w, wd));
    }
}
