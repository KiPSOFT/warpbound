pub mod combat;
pub mod celestial;
use combat::{Class, Loadout};
pub mod economy;
pub mod exploration;
pub mod flight;
pub mod json;
pub mod math;
pub mod render;
pub mod ships;
pub mod traffic;
pub mod universe;

use std::collections::BTreeMap;

use economy::{Commodity, EconomyState, Mission};
use exploration::{
    compute_exploration_stats, deliver_pending_discoveries, make_discovery_for_body,
    PendingDiscovery, PersonalExploration, SharedDiscoveryRecord, SharedExploration,
};
use flight::{preview_route, step_free_flight, AutopilotStage, AutopilotState, FlightInput, FlightStatus, ServerFlightTrack};
use json::{escape_json, parse_json};
use math::{Basis, Vec3};
use render::{build_render_frame_json, generate_starfield, CombatRenderData, RaiderRender, RemoteShipRender, StarPoint};
use ships::{ShipClass, ShipConfig, ShipUpgrades};
use universe::Universe;

#[derive(Clone, Debug)]
pub struct PilotState {
    pub pilot_name: String,
    pub system_id: String,
    pub pos: Vec3,
    pub vel: Vec3,
    pub basis: Basis,
    pub ship: ShipConfig,
    pub owned_ships: Vec<String>,
    pub ship_locations: BTreeMap<String, String>,
    pub fuel: f64,
    pub hull: f64,
    pub damage_flash: f64,
    pub collision_cd: f64,
    pub hazard_warning: Option<String>,
    pub active_event_storm: bool,
    pub active_hazards: Vec<(String, String, f64)>, // (system_id, label, dps) set by Universea
    pub credits: i64,
    pub cargo: BTreeMap<Commodity, u32>,
    pub active_missions: Vec<Mission>,
    pub docked_station_id: Option<String>,
    pub target_id: Option<String>,
    pub autopilot: Option<AutopilotState>,
    pub warp_intensity: f64,
    pub mining_active: bool,
    pub mining_accum: f64,
    pub exploration: PersonalExploration,
    pub scan_active: bool,
    pub scan_target_id: Option<String>,
    pub scan_progress: f64,
    pub auto_lock_enabled: bool,
    pub locked_raider_id: Option<String>,
    pub weapon_cd: f64,
    pub player_beam_timer: f64,
    pub player_beam_target: Option<Vec3>,
    pub explosion_pos: Option<Vec3>,
    pub explosion_timer: f64,
    pub kills_count: u32,
    pub pending_bounties: Vec<(String, String, i64, String, Vec3)>,
    pub last_notice: String,
}

impl PilotState {
    pub fn new(pilot_name: String) -> Self {
        let ship = ShipConfig::default();
        let fuel = ship.max_fuel();
        let hull = ship.max_hull();
        let starter = EconomyState::starter_courier_mission();
        let mut cargo = BTreeMap::new();
        cargo.insert(starter.commodity, starter.amount);
        Self {
            pilot_name,
            system_id: "merkez".into(),
            // Start in free flight directly facing Merkez Limanı (0,0,2200)
            // with Yörünge Pazarı nearby for the starter courier job!
            pos: Vec3::new(0.0, 20.0, 1120.0),
            vel: Vec3::ZERO,
            basis: Basis::identity(),
            ship,
            owned_ships: vec!["mekik".into()],
            ship_locations: BTreeMap::new(),
            fuel,
            hull,
            damage_flash: 0.0,
            collision_cd: 0.0,
            hazard_warning: None,
            active_event_storm: false,
            active_hazards: Vec::new(),
            credits: 1200,
            cargo,
            active_missions: vec![starter],
            docked_station_id: None,
            target_id: Some("yorunge_pazari".into()),
            autopilot: None,
            warp_intensity: 0.0,
            mining_active: false,
            mining_accum: 0.0,
            exploration: PersonalExploration::default(),
            scan_active: false,
            scan_target_id: None,
            scan_progress: 0.0,
            auto_lock_enabled: true,
            locked_raider_id: None,
            weapon_cd: 0.0,
            player_beam_timer: 0.0,
            player_beam_target: None,
            explosion_pos: None,
            explosion_timer: 0.0,
            kills_count: 0,
            pending_bounties: Vec::new(),
            last_notice: "İlk kurye görevi hazır: 4t Tıbbi Malzeme -> Yörünge Pazarı (560 Kr). Ok tuşlarıyla uçun veya M ile rota seçin.".into(),
        }
    }

    pub fn cargo_used(&self) -> u32 {
        self.cargo.values().copied().sum()
    }

    pub fn cargo_free(&self) -> u32 {
        self.ship.cargo_capacity().saturating_sub(self.cargo_used())
    }

    pub fn cargo_qty(&self, c: Commodity) -> u32 {
        self.cargo.get(&c).copied().unwrap_or(0)
    }

    pub fn add_cargo(&mut self, c: Commodity, amount: u32) {
        if amount == 0 {
            return;
        }
        *self.cargo.entry(c).or_insert(0) += amount;
    }

    pub fn remove_cargo(&mut self, c: Commodity, amount: u32) -> bool {
        let cur = self.cargo_qty(c);
        if cur < amount {
            return false;
        }
        if cur == amount {
            self.cargo.remove(&c);
        } else {
            self.cargo.insert(c, cur - amount);
        }
        true
    }

    pub fn flight_status(&self) -> FlightStatus {
        if self.docked_station_id.is_some() {
            return FlightStatus::Docked;
        }
        if let Some(ap) = &self.autopilot {
            return match ap.stage {
                AutopilotStage::Aligning | AutopilotStage::Cruising => FlightStatus::Autopilot,
                AutopilotStage::WarpCharging => FlightStatus::WarpCharging,
                AutopilotStage::WarpTransit => FlightStatus::WarpTransit,
                AutopilotStage::WarpArrival => FlightStatus::WarpArrival,
                AutopilotStage::Docking => FlightStatus::Docking,
            };
        }
        FlightStatus::FreeFlight
    }
}

#[derive(Clone, Debug)]
pub struct RaiderShip {
    pub guard_base: Option<String>,
    pub loadout: Loadout,
    pub shield: f64,
    pub id: String,
    pub name: String,
    pub system_id: String,
    pub home_pos: Vec3,
    pub pos: Vec3,
    pub dir: Vec3,
    pub hp: f64,
    pub max_hp: f64,
    pub bounty: i64,
    pub fire_cd: f64,
    pub beam_timer: f64,
    pub hit_flash: f64,
    pub respawn_timer: f64,
    pub orbit_phase: f64,
    pub aggro: bool,
    pub hail_tr: String,
    pub hail_en: String,
}

#[derive(Clone, Debug)]
pub struct RemotePlayer {
    pub pilot_name: String,
    pub ship_name: String,
    pub system_id: String,
    pub pos: Vec3,
    pub target_pos: Vec3,
    pub last_server_pos: Vec3,
    pub vel: Vec3,
    pub dir: Vec3,
    pub last_sync_sec: f64,
    pub docked_station_id: Option<String>,
}

pub struct KragorBaseVisual {
    pub id: String,
    pub guard_count: usize,
    pub hp: f64,
    pub max_hp: f64,
    pub system_id: String,
    pub pos: Vec3,
    pub constructing: bool,
}

pub struct Simulation {
    pub shield: f64,
    shield_delay: f64,
    pub drops: Vec<combat::Drop>,
    pub online_cargo: bool,
    // A transient, process-local destruction event. Not part of pilot saves or
    // server snapshots: revisiting a dock must not replay the loss cinematic.
    pub ship_loss_epoch: u64,
    pub awaiting_online_rescue: bool,
    loss_control_until: f64,
    pub pickups: Vec<(String, Vec3)>,
    pub combat_events: [u8; 3],
    // Cosmetic deduplication only: a previously disabled convoy dispatch cannot replay a blast.
    seen_disabled_convoys: std::collections::VecDeque<String>,
    pub celestial_event: Option<celestial::CelestialEvent>,
    // Projected cockpit bounds (x/z and y/z); None disables assisted shots.
    aim_assist_view: Option<[f64; 4]>,
    fleets: BTreeMap<String, Loadout>,
    pub universe: Universe,
    pub economy: EconomyState,
    pub shared_exploration: SharedExploration,
    pub pilot: PilotState,
    pub remote_players: Vec<RemotePlayer>,
    hangar_usage: BTreeMap<String,u32>,
    hangar_checked_at: f64,
    pub raiders: Vec<RaiderShip>,
    pub kragor_bases: Vec<KragorBaseVisual>,
    pub kragor_zones: Vec<(String, usize, f64, i64)>, // (system_id, count, hp, bounty) decided by Universea
    pub kragor_hails: BTreeMap<String, (String, String)>,
    pub kragor_zones_from_server: bool,
    pub stars: Vec<StarPoint>,
    pub completed_missions: Vec<(String, i64)>,
    // Guest practice contract: 0 locked, 1 offered, 2 accepted, 3 completed.
    pub first_flight_job: u8,
    pub time_sec: f64,
    pub input: FlightInput,
}

impl Simulation {
    pub fn new() -> Self {
        let universe = Universe::new();
        let economy = EconomyState::new(&universe);
        Self {
            universe,
            economy,
            shared_exploration: SharedExploration::default(),
            pilot: PilotState::new("Pilot-01".into()),
            remote_players: Vec::new(),
            hangar_usage: BTreeMap::new(),
            hangar_checked_at: f64::NEG_INFINITY,
            shield: combat::MAX_SHIELD,
            shield_delay: 0.,
            drops: Vec::new(),
            online_cargo: false,
            ship_loss_epoch: 0,
            awaiting_online_rescue: false,
            loss_control_until: 0.,
            pickups: Vec::new(),
            combat_events: [0; 3],
            seen_disabled_convoys: std::collections::VecDeque::new(),
            celestial_event: None,
            aim_assist_view: Some([-1., 1., -1., 1.]),
            fleets: BTreeMap::new(),
            raiders: Vec::new(),
            kragor_bases: Vec::new(),
            kragor_zones: Vec::new(),
            kragor_hails: BTreeMap::new(),
            kragor_zones_from_server: false,
            stars: generate_starfield(),
            completed_missions: Vec::new(),
            first_flight_job: 0,
            time_sec: 0.0,
            input: FlightInput::default(),
        }
    }

    pub fn set_input(&mut self, thrust_fwd: f64, strafe_right: f64, yaw: f64, pitch: f64, roll: f64) {
        self.input.thrust_fwd = thrust_fwd.clamp(-1.0, 1.0);
        self.input.strafe_right = strafe_right.clamp(-1.0, 1.0);
        self.input.yaw_input = yaw.clamp(-1.0, 1.0);
        self.input.pitch_input = pitch.clamp(-1.0, 1.0);
        self.input.roll_input = roll.clamp(-1.0, 1.0);
    }

    pub fn set_boost(&mut self, active: bool) {
        self.input.boost = active;
    }

    pub fn set_mining(&mut self, active: bool) {
        self.pilot.mining_active = active;
    }

    pub fn step(&mut self, dt_raw: f64) {
        let dt = dt_raw.clamp(0.001, 0.25);
        self.time_sec += dt;

        // Tick background economy & NPC freighters
        self.economy.step(&self.universe, dt);
        self.economy.ensure_ambient_convoys(&self.universe, &self.pilot.system_id);

        // Smoothly extrapolate & blend undocked remote players between server polls
        for rp in &mut self.remote_players {
            if rp.docked_station_id.is_some() {
                continue;
            }
            if self.time_sec - rp.last_sync_sec <= 3.5 {
                rp.target_pos = rp.target_pos.add(rp.vel.scale(dt));
            }
            let alpha = 1.0 - (-dt * 6.5).exp();
            rp.pos = rp.pos.add(rp.target_pos.sub(rp.pos).scale(alpha));
        }

        // Tick player active mission timers & apply timeout penalty when expired
        let mut expired_missions = Vec::new();
        for m in &mut self.pilot.active_missions {
            if m.id == economy::FIRST_FLIGHT_JOB { continue; }
            m.time_remaining = (m.time_remaining - dt).max(0.0);
            if m.time_remaining <= 0.0 {
                expired_missions.push(m.clone());
            }
        }
        if !expired_missions.is_empty() {
            self.pilot.active_missions.retain(|m| m.time_remaining > 0.0);
            for em in expired_missions {
                let penalty = ((em.reward as f64) * 0.25).round().max(50.0) as i64;
                self.pilot.credits = (self.pilot.credits - penalty).max(0);
                if em.cargo_provided {
                    let reclaim = self.pilot.cargo_qty(em.commodity).min(em.amount);
                    if reclaim > 0 {
                        self.pilot.remove_cargo(em.commodity, reclaim);
                    }
                }
                self.pilot.last_notice = format!(
                    "Sözleşme süresi doldu: {} (-{} Kr ceza)!",
                    em.title, penalty
                );
            }
        }

        // Smoothly decay visual damage flash, collision cooldown & clear transient hazard warning each tick
        self.pilot.damage_flash = (self.pilot.damage_flash - dt * 2.2).max(0.0);
        self.pilot.collision_cd = (self.pilot.collision_cd - dt).max(0.0);
        self.pilot.weapon_cd = (self.pilot.weapon_cd - dt).max(0.0);
        self.pilot.player_beam_timer = (self.pilot.player_beam_timer - dt).max(0.0);
        if self.pilot.explosion_timer > 0.0 {
            self.pilot.explosion_timer = (self.pilot.explosion_timer - dt).max(0.0);
            if self.pilot.explosion_timer <= 0.0 {
                self.pilot.explosion_pos = None;
            }
        }
        self.pilot.hazard_warning = None;

        // Hold a destroyed online ship at zero hull until the Worker resolves
        // its rescue. A short local safety window also prevents a held key from
        // undocking a guest immediately after the loss.
        if self.awaiting_online_rescue || self.time_sec < self.loss_control_until {
            self.pilot.vel = Vec3::ZERO;
            self.input = FlightInput::default();
            return;
        }

        // If player presses manual flight controls while docked, automatically undock!
        if self.pilot.docked_station_id.is_some() {
            if self.input.thrust_fwd.abs() > 0.15 || self.input.strafe_right.abs() > 0.15 {
                self.undock();
            } else {
                self.pilot.vel = Vec3::ZERO;
                self.pilot.warp_intensity = 0.0;
                self.pilot.mining_active = false;
                self.step_recovery(dt, false);
                return;
            }
        }

        if self.pilot.autopilot.is_some() {
            self.pilot.mining_active = false;
            let was_docked = self.pilot.docked_station_id.is_some();
            if !self.online_cargo && self.pilot.autopilot.as_ref()
                .filter(|ap|ap.stage==AutopilotStage::Docking && ap.stage_timer==0.)
                .and_then(|ap|ap.target_station_id.as_deref())
                .and_then(|id|self.hangar_availability(id)).is_some_and(|(_,free)|free==0) {
                self.pilot.autopilot=None;
                self.pilot.vel=Vec3::ZERO;
                self.pilot.last_notice="Hangar dolu. Yanaşma izni verilmedi; boş yer açılmasını bekleyin.".into();
                return;
            }
            step_autopilot_for_pilot(&self.universe, &mut self.pilot, dt);
            if !was_docked && self.pilot.docked_station_id.is_some() {
                self.auto_deliver_missions_if_ready();
            }
        } else {
            self.pilot.warp_intensity = (self.pilot.warp_intensity - dt * 2.0).max(0.0);
            step_free_flight(
                &mut self.pilot.pos,
                &mut self.pilot.vel,
                &mut self.pilot.basis,
                &mut self.pilot.fuel,
                &self.pilot.ship,
                self.input,
                dt,
            );
            let before_loss = self.ship_loss_epoch;
            self.resolve_world_collisions();
            if self.ship_loss_epoch != before_loss { return; }
            self.step_environmental_hazards(dt);
            if self.ship_loss_epoch != before_loss { return; }
            if self.pilot.mining_active {
                self.step_mining(dt);
            }
            if self.pilot.scan_active {
                self.step_scan(dt);
            }
        }

        self.step_raiders(dt);
    }

    fn ensure_raiders_for_system(&mut self, sys_id: &str) {
        let zone_cfg: Option<(usize, f64, i64)> = if self.kragor_zones_from_server {
            self.kragor_zones
                .iter()
                .find(|(sid, _, _, _)| sid == sys_id)
                .map(|(_, c, hp, b)| (*c, *hp, *b))
        } else {
            match sys_id {
                "kusak" => Some((2, 75.0, 350)),
                "sinir" => Some((3, 110.0, 480)),
                "karanlik_kusak" => Some((3, 145.0, 650)),
                _ => None,
            }
        };

        let Some((count, base_hp, base_bounty)) = zone_cfg else {
            self.raiders.retain(|r| r.system_id != sys_id || r.guard_base.is_some());
            return;
        };
        let loadout = self.fleets.get(sys_id).copied().unwrap_or_default();
        let (default_hail_tr, default_hail_en) = self
            .kragor_hails
            .get(sys_id)
            .cloned()
            .unwrap_or_else(|| (
                "Motorlarını kapat pilot, bu sektör artık Kragor toprağı!".into(),
                "Cut your engines pilot, this sector belongs to the Kragor!".into(),
            ));
        if self.raiders.iter().filter(|r| r.system_id == sys_id && r.guard_base.is_none()).count() == count {
            for (i, r) in self.raiders.iter_mut().filter(|r| r.system_id == sys_id && r.guard_base.is_none()).enumerate() {
                if r.loadout.class != loadout.class {
                    r.shield *= loadout.class.shield() / r.loadout.class.shield();
                }
                let hp = base_hp + i as f64 * 15.;
                r.hp *= hp / r.max_hp;
                r.max_hp = hp;
                r.bounty = base_bounty + i as i64 * 50;
                r.loadout = loadout;
                r.hail_tr = default_hail_tr.clone();
                r.hail_en = default_hail_en.clone();
            }
            return;
        }
        self.raiders.retain(|r| r.system_id != sys_id || r.guard_base.is_some());
        let Some(sys) = self.universe.system(sys_id) else {
            return;
        };
        let mut anchors: Vec<Vec3> = Vec::new();
        // Place Kragor raiders along active station approaches (~2.4km away) so pilots encounter them on patrol/undock!
        for st in &sys.stations {
            anchors.push(st.pos.add(Vec3::new(1900.0, 260.0, 1600.0)));
        }
        for b in &sys.bodies {
            if matches!(b.kind, universe::BodyKind::AsteroidBelt | universe::BodyKind::Anomaly) {
                let offset = Vec3::new(b.radius + 1400.0, 260.0, 1100.0);
                anchors.push(b.pos.add(offset));
            }
        }
        if anchors.is_empty() {
            anchors.push(Vec3::new(3800.0, 220.0, 3200.0));
            anchors.push(Vec3::new(-4200.0, -180.0, 4600.0));
        }

        let rank_names: [&str; 4] = [
            "Kragor Akıncısı Martok",
            "Kragor Yırtıcısı Kor'Vek",
            "Kragor Savaş Beyi Kael",
            "Kragor Kıyıcı Gorn",
        ];

        for i in 0..count {
            let anchor = anchors[i % anchors.len()];
            let ang = (i as f64) * 2.15 + 0.6;
            let home = traffic::safe_point(sys, anchor.add(Vec3::new(ang.cos() * 1100.0, ((i as f64) - 1.0) * 220.0, ang.sin() * 1100.0)), traffic::CLEARANCE + 900.);
            let hp = base_hp + (i as f64) * 15.0;
            let bounty = base_bounty + (i as i64) * 50;
            self.raiders.push(RaiderShip {
                guard_base: None,
                loadout,
                shield: loadout.class.shield(),
                id: format!("kragor_{}_{}", sys_id, i + 1),
                name: rank_names[i % rank_names.len()].to_string(),
                system_id: sys_id.to_string(),
                home_pos: home,
                pos: home,
                dir: Vec3::new(0.0, 0.0, -1.0),
                hp,
                max_hp: hp,
                bounty,
                fire_cd: 1.8 + (i as f64) * 0.6,
                beam_timer: 0.0,
                hit_flash: 0.0,
                respawn_timer: 0.0,
                orbit_phase: (i as f64) * 2.1,
                aggro: false,
                hail_tr: default_hail_tr.clone(),
                hail_en: default_hail_en.clone(),
            });
        }
    }

    // Each surveyed base has a local defensive encounter; its shared hull
    // still belongs to the server. Guard kills are not patrol bounties.
    fn sync_base_guards(&mut self) {
        self.raiders.retain(|r| r.guard_base.as_ref().is_none_or(|id| {
            self.kragor_bases.iter().any(|base| {
                &base.id == id && base.system_id == r.system_id
                    && r.id.rsplit('_').next().and_then(|i| i.parse::<usize>().ok())
                        .is_some_and(|slot| slot < base.guard_count.min(5))
            })
        }));
        for base in &self.kragor_bases {
            if base.system_id != self.pilot.system_id { continue; }
            let Some(sys) = self.universe.system(&base.system_id) else { continue };
            for i in 0..base.guard_count.min(5) {
                let id = format!("guard_{}_{i}", base.id);
                if self.raiders.iter().any(|r| r.id == id) { continue; }
                let angle = i as f64 * std::f64::consts::TAU / 5.;
                let side = Vec3::new(angle.cos() * 680., 145. * (i as f64 - 2.), angle.sin() * 680.);
                let home = [1., 0.7, 0.4].into_iter().map(|scale| base.pos.add(side.scale(scale)))
                    .find(|home| traffic::point_clear(sys, *home, traffic::CLEARANCE)
                        && segment_blocked(sys, base.pos, *home).is_none())
                    .unwrap_or_else(|| traffic::safe_point(sys, base.pos.add(side), traffic::CLEARANCE));
                let loadout = Loadout { class: Class::Scout, ..Loadout::default() };
                self.raiders.push(RaiderShip {
                    guard_base: Some(base.id.clone()),
                    loadout,
                    shield: loadout.class.shield(),
                    id,
                    name: format!("Kragor Muhafızı {}", i + 1),
                    system_id: base.system_id.clone(),
                    home_pos: home, pos: home, dir: Vec3::new(0., 0., -1.),
                    hp: 55., max_hp: 55., bounty: 0,
                    fire_cd: 1.2 + i as f64 * 0.75, beam_timer: 0., hit_flash: 0.,
                    respawn_timer: 0., orbit_phase: i as f64 * 3.14, aggro: false,
                    hail_tr: "Kragor üssüne yaklaşıyorsun. Geri dön!".into(),
                    hail_en: "You're approaching a Kragor base. Turn back!".into(),
                });
            }
        }
    }

    pub fn can_aim_at_convoy(&self, pos: Vec3) -> bool {
        let pilot = &self.pilot;
        pos.sub(pilot.pos).norm().dot(pilot.basis.forward) >= 0.985
            && self.universe.system(&pilot.system_id)
                .is_some_and(|system| segment_blocked(system, pilot.pos, pos).is_none())
    }

    // Shared game-model dimensions: the renderer scales the station mesh to this radius.
    pub const KRAGOR_BASE_RADIUS: f64 = 154.;
    pub const KRAGOR_BASE_RANGE: f64 = 1800.;

    pub fn base_in_reticle(&self, pos: Vec3) -> bool {
        let delta = pos.sub(self.pilot.pos);
        let forward = delta.dot(self.pilot.basis.forward);
        // The center does not need to be exactly under the reticle when the
        // reticle is on the large station model (especially at close range).
        forward > 0. && (self.centered(pos)
            || delta.sub(self.pilot.basis.forward.scale(forward)).len() <= Self::KRAGOR_BASE_RADIUS)
    }

    // Assistance is limited to the visible cockpit window. The client supplies
    // its actual HUD bounds; the simulation default is suitable for desktop tests.
    pub fn set_aim_assist_view(&mut self, bounds: Option<[f64; 4]>) {
        self.aim_assist_view = bounds;
    }

    pub fn in_aim_assist_zone(&self, pos: Vec3) -> bool {
        let Some([left, right, bottom, top]) = self.aim_assist_view else { return false; };
        let v = self.pilot.basis.world_to_local(pos.sub(self.pilot.pos));
        v.z > 2.5 && v.norm().z >= combat::ASSIST_AIM
            && (left..=right).contains(&(v.x / v.z))
            && (bottom..=top).contains(&(v.y / v.z))
    }

    pub fn base_in_aim_zone(&self, pos: Vec3) -> bool {
        self.base_in_reticle(pos) || self.in_aim_assist_zone(pos)
    }

    fn raider_in_aim_zone(&self, r: &RaiderShip) -> bool {
        self.centered(r.pos)
            || (self.pilot.locked_raider_id.as_deref() == Some(r.id.as_str())
                && self.in_aim_assist_zone(r.pos))
    }

    fn aimed_kragor_targets(&self) -> (Option<&RaiderShip>, Option<&KragorBaseVisual>) {
        let p = &self.pilot;
        if p.docked_station_id.is_some() || p.autopilot.is_some() {
            return (None, None);
        }
        let Some(sys) = self.universe.system(&p.system_id) else { return (None, None); };
        let distance = |pos: Vec3| pos.dist(p.pos);
        let eligible_raiders = self.raiders.iter().filter(|r| r.system_id == p.system_id
            && r.respawn_timer <= 0. && r.hp > 0.
            && distance(r.pos) <= p.ship.weapon_range()
            && self.raider_in_aim_zone(r)
            && segment_blocked(sys, p.pos, r.pos).is_none());
        let eligible_bases = self.kragor_bases.iter().filter(|b| b.system_id == p.system_id
            && b.hp > 0. && distance(b.pos) <= Self::KRAGOR_BASE_RANGE
            && self.base_in_aim_zone(b.pos)
            && segment_blocked(sys, p.pos, b.pos).is_none());
        let direct_raider = eligible_raiders.clone().filter(|r| self.centered(r.pos))
            .min_by(|a,b| distance(a.pos).total_cmp(&distance(b.pos)));
        let direct_base = eligible_bases.clone().filter(|b| self.base_in_reticle(b.pos))
            .min_by(|a,b| distance(a.pos).total_cmp(&distance(b.pos)));
        // A direct hit always takes precedence over assistance. Preserve the
        // nearest directly aligned ship intercepting an aligned base.
        match (direct_raider, direct_base) {
            (Some(r), Some(b)) if distance(r.pos) < distance(b.pos) => return (Some(r), None),
            (_, Some(b)) => return (None, Some(b)),
            (Some(r), None) => return (Some(r), None),
            _ => {}
        }
        // Only the locked ship can receive assisted fire. A revealed stationary
        // base can be assisted when no ship is being directly or assist-aimed.
        if let Some(r) = eligible_raiders.min_by(|a,b| distance(a.pos).total_cmp(&distance(b.pos))) {
            return (Some(r), None);
        }
        (None, eligible_bases.min_by(|a,b| distance(a.pos).total_cmp(&distance(b.pos))))
    }

    pub fn aimed_raider(&self) -> Option<&RaiderShip> {
        self.aimed_kragor_targets().0
    }

    pub fn aimed_kragor_base(&self) -> Option<&KragorBaseVisual> {
        self.aimed_kragor_targets().1
    }

    // Explain why an otherwise visible scanned base cannot be fired on.
    pub fn nearby_kragor_base(&self) -> Option<&KragorBaseVisual> {
        self.kragor_bases.iter().filter(|b| b.system_id == self.pilot.system_id && b.hp > 0.
            && b.pos.dist(self.pilot.pos) <= 8000.)
            .min_by(|a,b| a.pos.dist(self.pilot.pos).total_cmp(&b.pos.dist(self.pilot.pos)))
    }

    pub fn paint_kragor_base_shot(&mut self, pos: Vec3) {
        self.pilot.weapon_cd = self.pilot.ship.weapon_cooldown();
        self.combat_events[0] = self.combat_events[0].wrapping_add(1);
        self.pilot.player_beam_timer = 0.24;
        self.pilot.player_beam_target = Some(pos);
    }

    fn step_raiders(&mut self, dt: f64) {
        let sys_id = self.pilot.system_id.clone();
        self.ensure_raiders_for_system(&sys_id);

        let in_warp = matches!(
            self.pilot.autopilot.as_ref().map(|a| a.stage),
            Some(AutopilotStage::WarpCharging | AutopilotStage::WarpTransit | AutopilotStage::WarpArrival)
        );
        let player_pos = self.pilot.pos;
        let docked = self.pilot.docked_station_id.is_some();
        let weapon_range = self.pilot.ship.weapon_range();

        self.step_recovery(dt, !docked && !in_warp);
        let mut incoming_hits: Vec<(f64, String)> = Vec::new();
        let mut nearby_hostiles = 0usize;
        let system = self.universe.system(&sys_id);

        for r in &mut self.raiders {
            if r.system_id != sys_id {
                continue;
            }
            if let Some(sys) = system {
                r.home_pos = traffic::safe_point(sys, r.home_pos, traffic::CLEARANCE);
                r.pos = traffic::safe_point(sys, r.pos, traffic::CLEARANCE);
            }
            r.hit_flash = (r.hit_flash - dt * 3.5).max(0.0);
            r.beam_timer = (r.beam_timer - dt).max(0.0);
            if r.respawn_timer > 0.0 {
                r.respawn_timer = (r.respawn_timer - dt).max(0.0);
                if r.respawn_timer <= 0.0 {
                    r.hp = r.max_hp;
                    r.shield = r.loadout.class.shield();
                    r.pos = r.home_pos;
                    r.aggro = false;
                    r.fire_cd = 2.0;
                }
                continue;
            }

            let to_player = player_pos.sub(r.pos);
            let dist = to_player.len();
            let within_guard_zone = r.guard_base.is_none() || player_pos.dist(r.home_pos) <= 4200.;
            if !docked && !in_warp && within_guard_zone && dist < 3100.0 {
                r.aggro = true;
            } else if docked || in_warp || !within_guard_zone || dist > 4800.0 {
                r.aggro = false;
            }

            r.orbit_phase += dt * if r.aggro { 0.62 } else { 0.28 };
            if r.aggro {
                nearby_hostiles += 1;
                let desired_orbit = Vec3::new(
                    r.orbit_phase.cos() * 980.0,
                    (r.orbit_phase * 1.4).sin() * 240.0,
                    r.orbit_phase.sin() * 980.0,
                );
                let target_pt = player_pos.add(desired_orbit);
                let move_vec = target_pt.sub(r.pos);
                let move_len = move_vec.len();
                if move_len > 15.0 {
                    let move_dir = move_vec.norm();
                    let spd = if dist > 1600.0 { 220.0 } else { 155.0 };
                    let budget = spd * r.loadout.class.speed() * dt;
                    r.pos = system.map_or_else(|| r.pos.add(move_dir.scale(budget.min(move_len))),
                        |sys| traffic::steer(sys, r.pos, target_pt, budget));
                }
                if dist > 10.0 {
                    r.dir = to_player.norm();
                }

                r.fire_cd -= dt;
                if r.fire_cd <= 0.0 && dist < 2150.0 {
                    let blocked = self
                        .universe
                        .system(&sys_id)
                        .is_some_and(|sys| segment_blocked(sys, r.pos, player_pos).is_some());
                    if !blocked {
                        r.fire_cd = 2.0 + (r.orbit_phase.sin().abs()) * 0.9;
                        r.beam_timer = 0.34;
                        self.combat_events[1] = self.combat_events[1].wrapping_add(1);
                        let dmg = combat::shield_overflow(&mut self.shield, r.loadout.class.damage());
                        self.shield_delay = 6.;
                        if dmg <= 0. { continue; }
                        incoming_hits.push((dmg, format!("⚔️ {} bozucu ateşi! (-{:.0} gövde)", r.name, dmg)));
                    } else {
                        r.fire_cd = 0.45;
                    }
                }
            } else {
                let patrol_pt = r.home_pos.add(Vec3::new(
                    r.orbit_phase.cos() * 850.0,
                    (r.orbit_phase * 0.7).sin() * 140.0,
                    r.orbit_phase.sin() * 850.0,
                ));
                let mv = patrol_pt.sub(r.pos);
                if mv.len() > 10.0 {
                    let previous = r.pos;
                    r.pos = system.map_or_else(|| r.pos.add(mv.norm().scale((115.0 * dt).min(mv.len()))),
                        |sys| traffic::steer(sys, r.pos, patrol_pt, 115.0 * dt));
                    if r.pos.dist(previous) > 1e-6 { r.dir = r.pos.sub(previous).norm(); }
                }
            }
        }

        if nearby_hostiles > 0 && self.pilot.hazard_warning.is_none() {
            self.pilot.hazard_warning = Some(format!("⚔️ KRAGOR AKINCI SALDIRISI ({} düşman)", nearby_hostiles));
        }

        for (dmg, reason) in incoming_hits {
            let before_loss = self.ship_loss_epoch;
            self.apply_hull_damage(dmg, reason);
            if self.ship_loss_epoch != before_loss { return; }
        }

        // Auto-target lock onto nearest alive Kragor raider in lock range with clear line of sight
        let lock_range = weapon_range * 1.45;
        let has_los = |rpos: Vec3| -> bool {
            self.universe
                .system(&sys_id)
                .is_none_or(|sys| segment_blocked(sys, self.pilot.pos, rpos).is_none())
        };
        let current_valid = self.pilot.locked_raider_id.as_deref().and_then(|lid| {
            self.raiders.iter().find(|r| {
                r.id == lid
                    && r.system_id == sys_id
                    && r.respawn_timer <= 0.0
                    && r.pos.dist(self.pilot.pos) <= lock_range
                    && has_los(r.pos)
            })
        }).is_some();

        if !current_valid {
            self.pilot.locked_raider_id = None;
        }
        if self.pilot.auto_lock_enabled && !docked && !in_warp && self.pilot.locked_raider_id.is_none() {
            let nearest = self.raiders.iter()
                .filter(|r| r.system_id == sys_id && r.respawn_timer <= 0.0 && has_los(r.pos))
                .map(|r| (r.id.as_str(), r.pos.dist(self.pilot.pos)))
                .filter(|(_, d)| *d <= lock_range)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id.to_string());
            self.pilot.locked_raider_id = nearest;
        }
    }

    pub fn fire_weapon(&mut self) -> Result<String, String> {
        if self.awaiting_online_rescue || self.time_sec < self.loss_control_until {
            return Err("Acil kurtarma sürüyor.".into());
        }
        if self.pilot.docked_station_id.is_some() {
            return Err("İstasyondayken silahlar kilitlidir.".into());
        }
        if self.pilot.autopilot.is_some() {
            return Err("Ateş etmek için manuel uçuşa geç.".into());
        }
        if self.pilot.weapon_cd > 0.0 {
            return Ok(String::new());
        }
        let sys_id = self.pilot.system_id.clone();
        let weapon_range = self.pilot.ship.weapon_range();
        let dmg = self.pilot.ship.weapon_damage();
        let cd = self.pilot.ship.weapon_cooldown();
        let los_blocker = |rpos: Vec3| -> Option<String> {
            self.universe
                .system(&sys_id)
                .and_then(|sys| segment_blocked(sys, self.pilot.pos, rpos))
        };

        // Unlocked ships require direct aim. A locked ship may use the
        // limited visible assist zone, but range and clear sight still apply.
        let target_idx = self.aimed_raider().and_then(|target|
            self.raiders.iter().position(|r| r.id == target.id));
        let Some(idx) = target_idx else {
            if let Some(blocked_name) = self.raiders.iter()
                .filter(|r| r.system_id == sys_id && r.respawn_timer <= 0. && r.hp > 0.
                    && r.pos.dist(self.pilot.pos) <= weapon_range && self.raider_in_aim_zone(r))
                .find_map(|r| los_blocker(r.pos))
            {
                return Err(format!("Atış hattı kapalı: {blocked_name} aradan geçiyor."));
            }
            if self.raiders.iter().any(|r| r.system_id == sys_id && r.respawn_timer <= 0.
                && r.hp > 0. && r.pos.dist(self.pilot.pos) <= weapon_range) {
                return Err("Kragor gemisini nişangâha al.".into());
            }
            return Err(format!("Lazer menzilinde ({:.1} km) Kragor hedefi yok.", weapon_range / 1000.0));
        };

        self.pilot.weapon_cd = cd;
        self.combat_events[0] = self.combat_events[0].wrapping_add(1);
        self.pilot.player_beam_timer = 0.24;
        let r = &mut self.raiders[idx];
        self.pilot.locked_raider_id = Some(r.id.clone());
        self.pilot.player_beam_target = Some(r.pos);
        let hull_damage = combat::shield_overflow(&mut r.shield, dmg);
        r.hp = (r.hp - hull_damage).max(0.0);
        r.hit_flash = 0.28;
        r.aggro = true;

        if r.hp <= 0.0 {
            let r_id = r.id.clone();
            let r_name = r.name.clone();
            let bounty = r.bounty;
            let epos = r.pos;
            r.respawn_timer = if r.guard_base.is_some() { 22. + r.orbit_phase.sin().abs() * 6. } else { 45. };
            r.aggro = false;
            r.beam_timer = 0.0;
            self.pilot.explosion_pos = Some(epos);
            self.pilot.explosion_timer = 0.85;
            self.pilot.locked_raider_id = None;
            self.combat_events[2] = self.combat_events[2].wrapping_add(1);
            if r.guard_base.is_some() {
                let msg = format!("💥 {} yok edildi!", r_name);
                return Ok(msg);
            }
            self.pilot.credits += bounty;
            self.pilot.kills_count += 1;
            let id = format!("{}:{}", r_id, (self.time_sec * 1000.) as u64);
            self.drops.push(combat::Drop {
                id: id.clone(), system: sys_id, pos: epos, item: r.loadout.item,
                tons: r.loadout.tons, ttl: 90.,
            });
            self.pilot.pending_bounties.push((r_id, r_name.clone(), bounty, id, epos));
            let msg = format!("💥 {} yok edildi! (+{} GPL av ödülü)", r_name, bounty);
            self.pilot.last_notice = msg.clone();
            Ok(msg)
        } else {
            Ok(String::new())
        }
    }

    pub fn toggle_auto_lock(&mut self) -> Result<String, String> {
        self.pilot.auto_lock_enabled = !self.pilot.auto_lock_enabled;
        if !self.pilot.auto_lock_enabled {
            self.pilot.locked_raider_id = None;
        }
        let msg = if self.pilot.auto_lock_enabled {
            "🎯 Otomatik hedef kilitleme AÇIK.".to_string()
        } else {
            "Otomatik hedef kilitleme KAPALI.".to_string()
        };
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn cycle_raider_target(&mut self) -> Result<String, String> {
        let sys_id = self.pilot.system_id.clone();
        let lock_range = self.pilot.ship.weapon_range() * 1.45;
        let mut candidates: Vec<(String, String, f64)> = self.raiders.iter()
            .filter(|r| {
                r.system_id == sys_id
                    && r.respawn_timer <= 0.0
                    && r.pos.dist(self.pilot.pos) <= lock_range
                    && self.universe.system(&sys_id).is_none_or(|sys| segment_blocked(sys, self.pilot.pos, r.pos).is_none())
            })
            .map(|r| (r.id.clone(), r.name.clone(), r.pos.dist(self.pilot.pos)))
            .collect();
        if candidates.is_empty() {
            return Err("Yakında kilitlenecek Kragor gemisi yok.".into());
        }
        candidates.sort_by(|a, b| a.2.total_cmp(&b.2));
        let next_idx = if let Some(cur) = self.pilot.locked_raider_id.as_deref() {
            candidates.iter().position(|(id, _, _)| id == cur).map(|i| (i + 1) % candidates.len()).unwrap_or(0)
        } else {
            0
        };
        let (nid, nname, _) = &candidates[next_idx];
        self.pilot.locked_raider_id = Some(nid.clone());
        let msg = format!("🎯 Hedef kilitlendi: {}", nname);
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    fn apply_hull_damage(&mut self, amount: f64, reason: String) {
        if amount <= 0.05 || self.awaiting_online_rescue || self.time_sec < self.loss_control_until
            || self.pilot.docked_station_id.is_some() {
            return;
        }
        self.pilot.hull = (self.pilot.hull - amount).max(0.0);
        self.pilot.damage_flash = (self.pilot.damage_flash + (amount / 22.0).clamp(0.28, 1.0)).min(1.0);
        if !reason.is_empty() {
            self.pilot.last_notice = reason;
        }
        if self.pilot.hull <= 0.05 {
            self.ship_loss_epoch = self.ship_loss_epoch.wrapping_add(1);
            self.combat_events[2] = self.combat_events[2].wrapping_add(1);
            self.loss_control_until = self.time_sec + 3.2;
            self.clear_loss_flight_state();
            if self.online_cargo {
                // Do not invent a local destination, hull repair or credit
                // debit for an authenticated pilot. Send zero hull and let
                // the authoritative Worker choose the rescue station.
                self.awaiting_online_rescue = true;
                self.pilot.hull = 0.0;
                return;
            }
            // Emergency rescue tow to nearest station in system (or Merkez Limanı) — never soft-locks the pilot
            let rescue_st = self
                .universe
                .system(&self.pilot.system_id)
                .and_then(|s| s.stations.first())
                .map(|st| (self.pilot.system_id.clone(), st.id.clone(), st.name.clone(), st.pos))
                .unwrap_or_else(|| {
                    ("merkez".into(), "merkez_limani".into(), "Merkez Limanı".into(), Vec3::new(0.0, 0.0, 2200.0))
                });
            let fee = ((self.pilot.credits / 10).max(250)).min(1500);
            self.pilot.credits = (self.pilot.credits - fee).max(0);
            self.pilot.system_id = rescue_st.0;
            self.pilot.pos = rescue_st.3;
            self.pilot.vel = Vec3::ZERO;
            self.pilot.autopilot = None;
            self.pilot.mining_active = false;
            self.pilot.scan_active = false;
            self.pilot.docked_station_id = Some(rescue_st.1);
            self.pilot.hull = (self.pilot.ship.max_hull() * 0.35).round().max(25.0);
            self.pilot.damage_flash = 1.0;
            self.pilot.last_notice = format!(
                "🚨 GÖVDE KRİTİK! Acil kurtarma ekibi gemiyi {} istasyonuna çekti (-{} GPL).",
                rescue_st.2, fee
            );
        }
    }

    fn clear_loss_flight_state(&mut self) {
        self.input = FlightInput::default();
        self.pilot.vel = Vec3::ZERO;
        self.pilot.autopilot = None;
        self.pilot.mining_active = false;
        self.pilot.scan_active = false;
        self.pilot.scan_target_id = None;
        self.pilot.scan_progress = 0.0;
        self.pilot.locked_raider_id = None;
        self.pilot.warp_intensity = 0.0;
        self.pilot.hazard_warning = None;
        self.pilot.player_beam_timer = 0.0;
        self.pilot.player_beam_target = None;
    }

    // Must only be called when a matching authoritative rescue receipt was
    // returned. A stale pre-loss sync must never release the flight freeze.
    pub fn complete_online_rescue(&mut self) {
        if self.awaiting_online_rescue {
            self.awaiting_online_rescue = false;
            self.loss_control_until = self.time_sec + 0.9;
            self.clear_loss_flight_state();
            self.pilot.damage_flash = 0.0;
        }
    }

    fn step_environmental_hazards(&mut self, dt: f64) {
        let sys_id = self.pilot.system_id.clone();
        let pos = self.pilot.pos;
        let mut star_dps: f64 = 0.0;
        let mut near_anom_dps: f64 = 0.0;
        if let Some(sys) = self.universe.system(&sys_id) {
            for b in &sys.bodies {
                if b.kind == universe::BodyKind::Star {
                    let dist = pos.dist(b.pos);
                    let heat_zone = b.radius + 2200.0;
                    if dist < heat_zone {
                        let intensity = (1.0 - (dist - b.radius).max(0.0) / 2200.0).clamp(0.15, 1.0);
                        star_dps = star_dps.max(intensity * 14.0);
                    }
                } else if b.kind == universe::BodyKind::Anomaly {
                    let dist = pos.dist(b.pos);
                    if dist < 2400.0 {
                        near_anom_dps = near_anom_dps.max(2.6);
                    }
                }
            }
        }
        if star_dps > 0.0 {
            self.pilot.hazard_warning = Some("YILDIZ RADYASYONU".into());
            self.apply_hull_damage(star_dps * dt, String::new());
            return;
        }
        // Universea-driven per-system hazards (ion storms, solar flares, radiation belts)
        let mut uni_hazard: Option<(String, f64)> = None;
        for (h_sys, h_label, h_dps) in &self.pilot.active_hazards {
            if h_sys == &sys_id {
                uni_hazard = Some((h_label.clone(), *h_dps));
                break;
            }
        }
        if let Some((h_label, h_dps)) = uni_hazard {
            let field = (pos.x * 0.00016 + self.time_sec * 0.24).sin()
                * (pos.z * 0.00016 - self.time_sec * 0.20).cos();
            // Always show Universea's sector hazard warning; deal damage inside storm cells (> 0.25)
            self.pilot.hazard_warning = Some(h_label.to_uppercase());
            if field > 0.25 {
                self.apply_hull_damage(h_dps.clamp(0.5, 7.5) * dt, String::new());
            }
            return;
        }
        if near_anom_dps > 0.0 {
            self.pilot.hazard_warning = Some("ANOMALİ RADYASYONU".into());
            self.apply_hull_damage(near_anom_dps * dt, String::new());
        } else if self.pilot.active_event_storm {
            let field = (pos.x * 0.00018 + self.time_sec * 0.22).sin()
                * (pos.z * 0.00018 - self.time_sec * 0.19).cos();
            if field > 0.65 {
                self.pilot.hazard_warning = Some("İYON FIRTINASI".into());
                self.apply_hull_damage(2.8 * dt, String::new());
            }
        }
    }

    fn resolve_world_collisions(&mut self) {
        let sys = match self.universe.system(&self.pilot.system_id) {
            Some(s) => s,
            None => return,
        };
        let ship_radius = 24.0;
        let mut pending_dmg: Option<(f64, String)> = None;

        // Solid asteroid collision with impact damage + deflector bounce
        for ast in &sys.asteroids {
            if ast.max_ore > 0. && ast.ore_remaining <= 0.1 {
                continue;
            }
            let min_dist = ast.radius + ship_radius;
            let delta = self.pilot.pos.sub(ast.pos);
            let dist = delta.len();
            if dist < min_dist {
                let normal = if dist > 1e-4 {
                    delta.scale(1.0 / dist)
                } else {
                    Vec3::new(0.0, 1.0, 0.0)
                };
                self.pilot.pos = ast.pos.add(normal.scale(min_dist + 1.5));
                let vn = self.pilot.vel.dot(normal);
                if vn < 0.0 {
                    self.pilot.vel = self.pilot.vel.sub(normal.scale(vn * 1.45));
                    if vn < -18.0 && self.pilot.collision_cd <= 0.0 {
                        let dmg = ((vn.abs() - 14.0) * 0.06).clamp(4.0, 14.0);
                        pending_dmg = Some((dmg, format!("⚠️ Asteroit çarpışması! Gövde hasarı: -{:.0}", dmg)));
                    }
                }
            }
        }

        // Solid spaceport / station hull collision (still leaves generous docking zone outside the hull!)
        for st in &sys.stations {
            let hull_radius = st.radius * 1.38 + ship_radius;
            let delta = self.pilot.pos.sub(st.pos);
            let dist = delta.len();
            if dist < hull_radius {
                let normal = if dist > 1e-4 {
                    delta.scale(1.0 / dist)
                } else {
                    Vec3::new(0.0, 0.0, -1.0)
                };
                self.pilot.pos = st.pos.add(normal.scale(hull_radius + 2.0));
                let vn = self.pilot.vel.dot(normal);
                if vn < 0.0 {
                    self.pilot.vel = self.pilot.vel.sub(normal.scale(vn * 1.35));
                    if vn < -15.0 && self.pilot.collision_cd <= 0.0 {
                        let dmg = ((vn.abs() - 12.0) * 0.08).clamp(5.0, 18.0);
                        pending_dmg = Some((
                            dmg,
                            format!("⚠️ {} gövdesine çarpıldı! Hasar: -{:.0} (Yanaşmak için [F])", st.name, dmg),
                        ));
                    }
                }
            }
        }

        // Solid planet/moon/star collision boundary with hull damage
        for b in &sys.bodies {
            if matches!(b.kind, universe::BodyKind::Planet | universe::BodyKind::Moon | universe::BodyKind::Star) {
                let min_dist = b.radius + 140.0;
                let delta = self.pilot.pos.sub(b.pos);
                let dist = delta.len();
                if dist < min_dist {
                    let normal = if dist > 1e-4 {
                        delta.scale(1.0 / dist)
                    } else {
                        Vec3::new(0.0, 1.0, 0.0)
                    };
                    self.pilot.pos = b.pos.add(normal.scale(min_dist + 3.0));
                    let vn = self.pilot.vel.dot(normal);
                    if vn < 0.0 {
                        self.pilot.vel = self.pilot.vel.sub(normal.scale(vn * 1.35));
                        if vn < -14.0 && self.pilot.collision_cd <= 0.0 {
                            let mult = if b.kind == universe::BodyKind::Star { 1.35 } else { 1.0 };
                            let dmg = (((vn.abs() - 10.0) * 0.09) * mult).clamp(8.0, 28.0);
                            pending_dmg = Some((
                                dmg,
                                format!("⚠️ {} yüzey/atmosfer çarpması! Gövde hasarı: -{:.0}", b.name, dmg),
                            ));
                        }
                    }
                }
            }
        }
        if let Some((dmg, reason)) = pending_dmg {
            self.pilot.collision_cd = 1.25;
            let before_loss = self.ship_loss_epoch;
            self.apply_hull_damage(dmg, reason);
            if self.ship_loss_epoch != before_loss { return; }
        }

        // Solid collision with other human player ships in the same system
        let cur_sys_id = self.pilot.system_id.clone();
        for rp in &self.remote_players {
            if rp.system_id != cur_sys_id || rp.docked_station_id.is_some() {
                continue;
            }
            let min_dist = 42.0;
            let delta = self.pilot.pos.sub(rp.pos);
            let dist = delta.len();
            if dist < min_dist {
                let normal = if dist > 1e-4 {
                    delta.scale(1.0 / dist)
                } else {
                    Vec3::new(1.0, 0.0, 0.0)
                };
                self.pilot.pos = rp.pos.add(normal.scale(min_dist + 1.5));
                let vn = self.pilot.vel.dot(normal);
                if vn < 0.0 {
                    self.pilot.vel = self.pilot.vel.sub(normal.scale(vn * 1.4));
                    if vn < -18.0 {
                        self.pilot.last_notice = format!(
                            "Deflektör kalkanı {} gemisiyle çarpışmayı engelledi!",
                            rp.pilot_name
                        );
                    }
                }
            }
        }

        // Solid collision with NPC freighter ships in the same system
        for npc in &self.economy.npcs {
            if npc.system_id != cur_sys_id {
                continue;
            }
            let min_dist = 46.0;
            let delta = self.pilot.pos.sub(npc.pos);
            let dist = delta.len();
            if dist < min_dist {
                let normal = if dist > 1e-4 {
                    delta.scale(1.0 / dist)
                } else {
                    Vec3::new(0.0, 1.0, 0.0)
                };
                self.pilot.pos = npc.pos.add(normal.scale(min_dist + 1.5));
                let vn = self.pilot.vel.dot(normal);
                if vn < 0.0 {
                    self.pilot.vel = self.pilot.vel.sub(normal.scale(vn * 1.4));
                    if vn < -18.0 {
                        self.pilot.last_notice = format!(
                            "Deflektör kalkanı {} gemisiyle çarpışmayı engelledi!",
                            npc.name
                        );
                    }
                }
            }
        }
    }

    fn nearest_scannable_body(&self) -> Option<(String, String, f64)> {
        let sys = self.universe.system(&self.pilot.system_id)?;
        let max_range = self.pilot.ship.spec().scan_range;
        let mut best: Option<(String, String, f64)> = None;
        for b in &sys.bodies {
            if !b.scannable || self.pilot.exploration.scanned_bodies.contains(&b.id) {
                continue;
            }
            let d = (self.pilot.pos.dist(b.pos) - b.radius).max(0.0);
            if d <= max_range {
                if best.is_none() || d < best.as_ref().unwrap().2 {
                    best = Some((b.id.clone(), b.name.clone(), d));
                }
            }
        }
        best
    }

    fn anomaly_lock_error(&self, body_id: &str) -> Option<String> {
        if !body_id.ends_with("_anomali") {
            return None;
        }
        let scanned = &self.pilot.exploration.scanned_bodies;
        if body_id == "sinir_anomali" {
            let have = scanned.iter().filter(|id| !id.ends_with("_anomali")).count();
            if have < 2 {
                return Some(format!(
                    "Şifreli Sınır Warp İzi: Tarama için önce en az 2 gök cismi tarayın ({have}/2)."
                ));
            }
            return None;
        }
        if let Some(sys) = self
            .universe
            .systems
            .iter()
            .find(|s| s.bodies.iter().any(|b| b.id == body_id))
        {
            let ordinary: Vec<&str> = sys
                .bodies
                .iter()
                .filter(|b| b.scannable && !b.id.ends_with("_anomali"))
                .map(|b| b.id.as_str())
                .collect();
            let need = ((ordinary.len() * 3).div_ceil(4))
                .max(3)
                .min(ordinary.len());
            let have = ordinary.iter().filter(|id| scanned.contains(**id)).count();
            if have < need {
                return Some(format!(
                    "Şifreli Sınır Warp İzi: Önce {} sisteminde en az {need} gök cismi tarayın ({have}/{need}).",
                    sys.name
                ));
            }
        }
        None
    }

    pub fn start_scan(&mut self) -> Result<String, String> {
        if self.pilot.docked_station_id.is_some() {
            return Err("Tarama yapmak için istasyondan ayrılın.".into());
        }
        let (bid, bname, _d) = self
            .nearest_scannable_body()
            .ok_or_else(|| "Tarama menzilinde taranmamış gök cismi veya warp anomalisi yok.".to_string())?;
        if let Some(err) = self.anomaly_lock_error(&bid) {
            return Err(err);
        }
        self.pilot.scan_active = true;
        self.pilot.scan_target_id = Some(bid.clone());
        self.pilot.target_id = Some(bid);
        self.pilot.scan_progress = 0.0;
        self.pilot.last_notice = format!("Spektrum taraması başlatıldı: {}...", bname);
        Ok(self.pilot.last_notice.clone())
    }

    fn step_scan(&mut self, dt: f64) {
        let bid = match self.pilot.scan_target_id.clone() {
            Some(id) => id,
            None => {
                self.pilot.scan_active = false;
                return;
            }
        };
        let speed = self.pilot.ship.spec().scan_speed;
        self.pilot.scan_progress = (self.pilot.scan_progress + speed * dt).min(1.0);
        if self.pilot.scan_progress >= 1.0 {
            self.pilot.scan_active = false;
            self.pilot.scan_progress = 0.0;
            self.pilot.scan_target_id = None;
            let _ = self.complete_scan(&bid);
        }
    }

    pub fn complete_scan(&mut self, body_id: &str) -> Result<String, String> {
        if self.pilot.exploration.scanned_bodies.contains(body_id) {
            return Ok("Bu cisim zaten tarandı.".into());
        }
        if let Some(err) = self.anomaly_lock_error(body_id) {
            return Err(err);
        }
        let disc = make_discovery_for_body(&self.universe, body_id)
            .ok_or_else(|| "Taranabilir cisim bulunamadı.".to_string())?;
        self.pilot.exploration.scanned_bodies.insert(body_id.to_string());
        let name = disc.name.clone();
        let reward = disc.reward;
        self.pilot.exploration.pending_data.push(disc);
        self.pilot.last_notice = format!(
            "Tarama tamamlandı: {} (Tahmini değer: {} Kr). Sınır Araştırma İstasyonu'na teslim edin!",
            name, reward
        );
        Ok(self.pilot.last_notice.clone())
    }

    pub fn deliver_discoveries(&mut self) -> Result<String, String> {
        let st_id = self
            .pilot
            .docked_station_id
            .clone()
            .ok_or_else(|| "Keşif verilerini satmak için bir araştırma istasyonuna yanaşın.".to_string())?;
        let (_sys, st) = self
            .universe
            .find_station(&st_id)
            .ok_or_else(|| "İstasyon bulunamadı.".to_string())?;
        if !st.has_research {
            return Err("Keşif verileri yalnızca Araştırma İstasyonlarına (Sınır Araştırma İstasyonu) teslim edilebilir.".into());
        }
        let (earned, unlocked, msg) = deliver_pending_discoveries(
            &mut self.universe,
            &mut self.shared_exploration,
            &mut self.pilot.exploration,
            &self.pilot.pilot_name,
        );
        if earned == 0 && unlocked.is_empty() {
            return Err(msg);
        }
        self.pilot.credits += earned;
        if !unlocked.is_empty() {
            self.economy.refresh_shortage_missions(&self.universe);
        }
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn nearest_mineable_asteroid_idx(&self) -> Option<(usize, f64)> {
        let sys = self.universe.system(&self.pilot.system_id)?;
        let mut best: Option<(usize, f64)> = None;
        for (i, a) in sys.asteroids.iter().enumerate() {
            if a.ore_remaining <= 0.1 {
                continue;
            }
            let d = self.pilot.pos.dist(a.pos);
            if d <= 1200.0 {
                if best.is_none() || d < best.unwrap().1 {
                    best = Some((i, d));
                }
            }
        }
        best
    }

    fn step_mining(&mut self, dt: f64) {
        if self.pilot.cargo_free() == 0 {
            self.pilot.mining_active = false;
            self.pilot.last_notice = "Ambar dolu! Cevheri satmak için rafineriye dönün.".into();
            return;
        }
        let idx = match self.nearest_mineable_asteroid_idx() {
            Some((i, _)) => i,
            None => return,
        };
        let power = self.pilot.ship.spec().mining_power;
        let extracted = power * dt;
        if let Some(sys) = self.universe.system_mut(&self.pilot.system_id) {
            if let Some(ast) = sys.asteroids.get_mut(idx) {
                let take = extracted.min(ast.ore_remaining);
                ast.ore_remaining -= take;
                self.pilot.mining_accum += take;
                if self.pilot.mining_accum >= 1.0 {
                    let whole = (self.pilot.mining_accum.floor() as u32).min(self.pilot.cargo_free());
                    if whole > 0 {
                        self.pilot.add_cargo(Commodity::Cevher, whole);
                        self.pilot.mining_accum -= whole as f64;
                        self.pilot.last_notice = format!(
                            "Asteroitten +{}t Ham Cevher çıkarıldı (Ambar: {}/{}).",
                            whole,
                            self.pilot.cargo_used(),
                            self.pilot.ship.cargo_capacity()
                        );
                    }
                }
            }
        }
    }

    pub fn auto_deliver_missions_if_ready(&mut self) {
        let st_id = match self.pilot.docked_station_id.clone() {
            Some(s) => s,
            None => return,
        };
        let mut completed_ids = Vec::new();
        for m in &self.pilot.active_missions {
            if m.target_station_id == st_id && self.pilot.cargo_qty(m.commodity) >= m.amount {
                completed_ids.push(m.id.clone());
            }
        }
        for mid in completed_ids {
            let _ = self.deliver_mission(&mid);
        }
    }

    pub fn set_first_flight_job(&mut self, phase: u8) {
        self.first_flight_job = phase.min(3);
        self.economy.board_missions.retain(|m| m.id != economy::FIRST_FLIGHT_JOB);
        if self.first_flight_job == 1 {
            self.economy.board_missions.insert(0, EconomyState::first_warp_mission());
        }
    }

    pub fn accept_mission(&mut self, mission_id: &str) -> Result<String, String> {
        let idx = self
            .economy
            .board_missions
            .iter()
            .position(|m| m.id == mission_id)
            .ok_or_else(|| "Görev panoda bulunamadı.".to_string())?;
        let m = self.economy.board_missions[idx].clone();
        if m.id == economy::FIRST_FLIGHT_JOB
            && (self.first_flight_job != 1
                || self.pilot.docked_station_id.as_deref() != Some(m.origin_station_id.as_str()))
        {
            return Err("İlk warp görevini Yörünge Pazarı'na yanaştığınızda alabilirsiniz.".into());
        }
        if self.pilot.docked_station_id.as_deref() == Some(m.target_station_id.as_str()) {
            return Err("Bulunduğunuz istasyonun kendi teslimat görevi buradan alınamaz. Başka bir istasyondan alın.".into());
        }
        if m.cargo_provided && self.pilot.cargo_free() < m.amount {
            return Err(format!(
                "Ambar kapasitesi yetersiz ({}t boş yer gerekli, mevcut boş: {}t).",
                m.amount,
                self.pilot.cargo_free()
            ));
        }
        self.economy.board_missions.remove(idx);
        if m.id == economy::FIRST_FLIGHT_JOB { self.first_flight_job = 2; }
        if m.cargo_provided {
            self.pilot.add_cargo(m.commodity, m.amount);
        }
        let msg = format!(
            "Görev alındı: {} ({}t {} -> {}, Ödül: {} Kr)",
            m.title,
            m.amount,
            m.commodity.name_tr(),
            m.target_station_name,
            m.reward
        );
        self.pilot.active_missions.push(m);
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn deliver_mission(&mut self, mission_id: &str) -> Result<String, String> {
        let st_id = self
            .pilot
            .docked_station_id
            .clone()
            .ok_or_else(|| "Görevi teslim etmek için hedef istasyona yanaşın.".to_string())?;
        let idx = self
            .pilot
            .active_missions
            .iter()
            .position(|m| m.id == mission_id)
            .ok_or_else(|| "Aktif görev bulunamadı.".to_string())?;
        let m = self.pilot.active_missions[idx].clone();
        if m.target_station_id != st_id {
            return Err(format!("Bu görev {} istasyonuna teslim edilmelidir.", m.target_station_name));
        }
        if self.pilot.cargo_qty(m.commodity) < m.amount {
            return Err(format!(
                "Yetersiz yük: {}t {} gerekli, ambarda {}t var.",
                m.amount,
                m.commodity.name_tr(),
                self.pilot.cargo_qty(m.commodity)
            ));
        }
        self.pilot.remove_cargo(m.commodity, m.amount);
        self.pilot.credits += m.reward;
        if self.completed_missions.len() >= 100 {
            self.completed_missions.remove(0);
        }
        self.completed_missions.push((m.title.clone(), m.reward));
        self.pilot.active_missions.remove(idx);
        if !self.online_cargo && m.id == "gorev_ilk_kurye" && self.first_flight_job == 0 {
            self.set_first_flight_job(1);
        } else if !self.online_cargo && m.id == economy::FIRST_FLIGHT_JOB {
            self.set_first_flight_job(3);
        }

        // Increase station stock
        if let Some(market) = self.economy.markets.get_mut(&st_id) {
            if let Some(slot) = market.slot_mut(m.commodity) {
                slot.stock = (slot.stock + m.amount as f64).min(slot.target_stock * 2.0);
            }
        }
        let msg = format!("Görev tamamlandı: {} (+{} Kr)!", m.title, m.reward);
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn buy_commodity(&mut self, commodity_id: &str, amount: u32) -> Result<String, String> {
        if amount == 0 {
            return Err("Miktar 0 olamaz.".into());
        }
        let st_id = self
            .pilot
            .docked_station_id
            .clone()
            .ok_or_else(|| "Ticaret için bir istasyona yanaşmalısınız.".to_string())?;
        let c = Commodity::from_id(commodity_id).ok_or_else(|| "Geçersiz mal.".to_string())?;
        if self.pilot.cargo_free() < amount {
            return Err(format!("Ambarda yeterli yer yok (boş: {}t).", self.pilot.cargo_free()));
        }
        let market = self
            .economy
            .markets
            .get_mut(&st_id)
            .ok_or_else(|| "Pazar bulunamadı.".to_string())?;
        let slot = market
            .slot_mut(c)
            .ok_or_else(|| "Bu mal bu istasyonda yok.".to_string())?;
        if slot.stock < amount as f64 {
            return Err(format!("İstasyon stoğu yetersiz (mevcut: {:.0}t).", slot.stock));
        }
        let total_cost = slot.buy_price() * (amount as i64);
        if self.pilot.credits < total_cost {
            return Err(format!("Yetersiz kredi ({} Kr gerekli).", total_cost));
        }
        slot.stock -= amount as f64;
        self.pilot.credits -= total_cost;
        self.pilot.add_cargo(c, amount);
        let msg = format!("{}t {} satın alındı (-{} Kr).", amount, c.name_tr(), total_cost);
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn sell_commodity(&mut self, commodity_id: &str, amount: u32) -> Result<String, String> {
        if amount == 0 {
            return Err("Miktar 0 olamaz.".into());
        }
        let st_id = self
            .pilot
            .docked_station_id
            .clone()
            .ok_or_else(|| "Ticaret için bir istasyona yanaşmalısınız.".to_string())?;
        let c = Commodity::from_id(commodity_id).ok_or_else(|| "Geçersiz mal.".to_string())?;
        let owned = self.pilot.cargo_qty(c);
        let sell_amt = amount.min(owned);
        if sell_amt == 0 {
            return Err("Ambarda satılacak bu maldan yok.".into());
        }
        let market = self
            .economy
            .markets
            .get_mut(&st_id)
            .ok_or_else(|| "Pazar bulunamadı.".to_string())?;
        let slot = market
            .slot_mut(c)
            .ok_or_else(|| "Bu mal bu istasyonda alınmıyor.".to_string())?;
        let revenue = slot.sell_price() * (sell_amt as i64);
        slot.stock = (slot.stock + sell_amt as f64).min(slot.target_stock * 2.5);
        self.pilot.remove_cargo(c, sell_amt);
        self.pilot.credits += revenue;
        let msg = format!("{}t {} satıldı (+{} Kr).", sell_amt, c.name_tr(), revenue);
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn buy_upgrade(&mut self, upgrade_kind: &str) -> Result<String, String> {
        let st_id = self
            .pilot
            .docked_station_id
            .clone()
            .ok_or_else(|| "Yükseltme için tersaneli bir istasyona yanaşın.".to_string())?;
        let (_sys, st) = self
            .universe
            .find_station(&st_id)
            .ok_or_else(|| "İstasyon bulunamadı.".to_string())?;
        if !st.has_shipyard {
            return Err("Bu istasyonda tersane yok (Merkez Limanı, Kuşak Rafinerisi veya Sınır Araştırma'ya gidin).".into());
        }
        let cost = match upgrade_kind {
            "cargo" => self.pilot.ship.upgrades.cargo_cost(),
            "fuel" => self.pilot.ship.upgrades.fuel_cost(),
            "warp" => self.pilot.ship.upgrades.warp_cost(),
            "weapon" => self.pilot.ship.upgrades.weapon_cost(),
            _ => return Err("Geçersiz yükseltme türü.".into()),
        }
        .ok_or_else(|| "Bu sistem zaten maksimum seviyede.".to_string())?;

        if self.pilot.credits < cost {
            return Err(format!("Yetersiz kredi ({} Kr gerekli).", cost));
        }
        self.pilot.credits -= cost;
        let label = match upgrade_kind {
            "cargo" => {
                self.pilot.ship.upgrades.cargo_level += 1;
                format!("Ambar Seviye {} yükseltildi (Kapasite: {}t).", self.pilot.ship.upgrades.cargo_level, self.pilot.ship.cargo_capacity())
            }
            "fuel" => {
                self.pilot.ship.upgrades.fuel_level += 1;
                self.pilot.fuel = self.pilot.ship.max_fuel();
                format!("Yakıt Deposu Seviye {} yükseltildi (Kapasite: {:.0}).", self.pilot.ship.upgrades.fuel_level, self.pilot.ship.max_fuel())
            }
            "warp" => {
                self.pilot.ship.upgrades.warp_level += 1;
                format!("Warp Motoru Seviye {} yükseltildi (Menzil: {:.1} IY).", self.pilot.ship.upgrades.warp_level, self.pilot.ship.warp_range())
            }
            "weapon" => {
                self.pilot.ship.upgrades.weapon_level += 1;
                format!("Lazer Silahı Seviye {} yükseltildi (Hasar: {:.0}, Menzil: {:.1} km).", self.pilot.ship.upgrades.weapon_level, self.pilot.ship.weapon_damage(), self.pilot.ship.weapon_range() / 1000.0)
            }
            _ => unreachable!(),
        };
        self.pilot.last_notice = label.clone();
        Ok(label)
    }

    pub fn buy_ship(&mut self, ship_id: &str) -> Result<String, String> {
        let st_id = self
            .pilot
            .docked_station_id
            .clone()
            .ok_or_else(|| "Gemi satın almak veya değiştirmek için bir istasyona yanaşın.".to_string())?;
        let (_sys, st) = self
            .universe
            .find_station(&st_id)
            .ok_or_else(|| "İstasyon bulunamadı.".to_string())?;
        let st_has_shipyard = st.has_shipyard;
        let st_name = st.name.clone();
        let target_class = ShipClass::from_id(ship_id).ok_or_else(|| "Geçersiz gemi sınıfı.".to_string())?;
        if self.pilot.ship.class == target_class {
            return Err("Zaten bu gemi sınıfını kullanıyorsunuz.".into());
        }
        let old_spec = self.pilot.ship.spec();
        let new_spec = target_class.spec();
        let already_owned = self.pilot.owned_ships.iter().any(|s| s == new_spec.id);
        if already_owned {
            let parked_id = self
                .pilot
                .ship_locations
                .get(new_spec.id)
                .map(|s| s.as_str())
                .unwrap_or("merkez_limani");
            if parked_id != st_id.as_str() {
                let parked_name = self
                    .universe
                    .find_station(parked_id)
                    .map(|(_, s)| s.name.clone())
                    .unwrap_or_else(|| parked_id.to_string());
                return Err(format!(
                    "Bu gemi {} istasyonunda park halinde. Kullanmak için oraya yanaşın.",
                    parked_name
                ));
            }
        } else if !st_has_shipyard {
            return Err("Yeni gemi satın almak için tersaneli bir istasyona yanaşın.".into());
        }
        let new_cap = ShipConfig {
            class: target_class,
            upgrades: self.pilot.ship.upgrades.clone(),
        }
        .cargo_capacity();
        if self.pilot.cargo_used() > new_cap {
            return Err("Mevcut yükünüz bu geminin ambarına sığmıyor. Önce yükünüzü satın veya teslim edin.".into());
        }
        let msg = if already_owned {
            self.pilot
                .ship_locations
                .insert(old_spec.id.to_string(), st_id.clone());
            self.pilot.ship_locations.remove(new_spec.id);
            self.pilot.ship.class = target_class;
            self.pilot.fuel = self.pilot.fuel.min(self.pilot.ship.max_fuel());
            self.pilot.hull = self.pilot.hull.min(self.pilot.ship.max_hull());
            format!(
                "Gemi değiştirildi: {} artık aktif! ({} {} istasyonuna park edildi.)",
                new_spec.name, old_spec.name, st_name
            )
        } else {
            if self.pilot.credits < new_spec.price {
                return Err(format!("Yetersiz Latinum ({} GPL gerekli).", new_spec.price));
            }
            self.pilot.credits -= new_spec.price;
            self.pilot
                .ship_locations
                .insert(old_spec.id.to_string(), st_id.clone());
            self.pilot.ship_locations.remove(new_spec.id);
            self.pilot.owned_ships.push(new_spec.id.to_string());
            self.pilot.ship.class = target_class;
            self.pilot.fuel = self.pilot.ship.max_fuel();
            self.pilot.hull = self.pilot.ship.max_hull();
            format!(
                "Yeni gemi satın alındı: {} (-{} GPL)! ({} {} istasyonuna park edildi.)",
                new_spec.name, new_spec.price, old_spec.name, st_name
            )
        };
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn undock(&mut self) {
        if let Some(st_id) = self.pilot.docked_station_id.take() {
            if let Some((_sys, st)) = self.universe.find_station(&st_id) {
                self.pilot.pos = st.docking_port().approach;
                self.pilot.basis = Basis::from_forward(Vec3::new(0.0, 0.0, -1.0));
                self.pilot.vel = Vec3::ZERO;
                self.pilot.last_notice = format!("{} istasyonundan ayrılındı.", st.name);
            }
        }
    }

    pub fn try_dock_nearby(&mut self) -> Result<String, String> {
        if let Some(st_id) = &self.pilot.docked_station_id {
            return Ok(format!("Zaten {} istasyonundasınız.", st_id));
        }
        let sys = self
            .universe
            .system(&self.pilot.system_id)
            .ok_or_else(|| "Sistem bulunamadı.".to_string())?;
        for st in &sys.stations {
            if self.pilot.pos.dist(st.pos) <= st.dock_radius {
                let st_name = st.name.clone();
                self.pilot.docked_station_id = Some(st.id.clone());
                self.pilot.vel = Vec3::ZERO;
                self.pilot.autopilot = None;
                self.pilot.warp_intensity = 0.0;
                self.pilot.mining_active = false;
                self.pilot.last_notice = format!("{} istasyonuna yanaşıldı.", st_name);
                self.auto_deliver_missions_if_ready();
                return Ok(self.pilot.last_notice.clone());
            }
        }
        Err("Yanaşma menzilinde istasyon yok (istasyona yaklaşın veya otopilot kullanın).".into())
    }

    pub fn hangar_availability(&self, id: &str) -> Option<(u32,u32)> {
        let (_,st)=self.universe.find_station(id)?;
        let capacity=st.hangar_capacity();
        let used=if self.time_sec-self.hangar_checked_at<=45. {
            self.hangar_usage.get(id).copied().unwrap_or(0)
        } else {
            u32::from(self.pilot.docked_station_id.as_deref()==Some(id))
        };
        Some((capacity,capacity.saturating_sub(used)))
    }

    pub fn nearby_docking_target(&self) -> Option<&universe::Station> {
        if self.pilot.docked_station_id.is_some() { return None; }
        self.universe.system(&self.pilot.system_id)?.stations.iter()
            .filter(|st| self.pilot.pos.dist(st.pos) <= st.dock_radius)
            .min_by(|a,b| self.pilot.pos.dist(a.pos).total_cmp(&self.pilot.pos.dist(b.pos)))
    }

    pub fn request_docking(&mut self) -> Result<String, String> {
        let st = self.nearby_docking_target()
            .ok_or_else(|| "Yanaşma menzilinde istasyon yok (istasyona yaklaşın veya otopilot kullanın).".to_string())?;
        let (system, station) = (st.system_id.clone(), st.id.clone());
        self.start_autopilot(&system, Some(&station), None)
    }

    pub fn start_autopilot(
        &mut self,
        target_system_id: &str,
        target_station_id: Option<&str>,
        target_body_id: Option<&str>,
    ) -> Result<String, String> {
        if let Some(st) = target_station_id {
            if !self.online_cargo && self.pilot.docked_station_id.as_deref()!=Some(st)
                && self.hangar_availability(st).is_some_and(|(_,free)|free==0) {
                return Err("Hangar dolu. Yanaşma izni verilmedi; boş yer açılmasını bekleyin.".into());
            }
        }
        let preview = preview_route(
            &self.universe,
            &self.pilot.system_id,
            self.pilot.pos,
            &self.pilot.ship,
            self.pilot.fuel,
            target_system_id,
            target_station_id,
            target_body_id,
        );
        if !preview.can_start {
            return Err(preview.error.unwrap_or_else(|| "Rota başlatılamadı.".into()));
        }

        if self.pilot.docked_station_id.is_some() {
            self.undock();
        }

        if let Some(st) = target_station_id {
            self.pilot.target_id = Some(st.to_string());
        } else if let Some(b) = target_body_id {
            self.pilot.target_id = Some(b.to_string());
        }

        self.pilot.autopilot = Some(AutopilotState {
            target_system_id: preview.target_system_id.clone(),
            target_station_id: preview.target_station_id.clone(),
            target_body_id: preview.target_body_id.clone(),
            target_name: preview.target_name.clone(),
            remaining_hops: preview.hops.clone(),
            stage: AutopilotStage::Aligning,
            stage_timer: 0.0,
            stage_duration: 1.4,
            total_eta_sec: preview.estimated_sec.max(1.0),
            fuel_cost: preview.fuel_cost,
            fuel_paid: false,
            warp_distance_ly: preview.distance_ly,
            turbo: false,
            server_track: None,
        });

        self.pilot.last_notice = if let Some(warn) = preview.low_fuel_warning {
            warn
        } else if preview.is_warp {
            format!(
                "Warp otopilotu başlatıldı: {} ({:.1} IY, yakıt: {:.0})",
                preview.target_name, preview.distance_ly, preview.fuel_cost
            )
        } else {
            format!(
                "Otopilot başlatıldı: {} (yakıt: {:.0})",
                preview.target_name, preview.fuel_cost
            )
        };
        Ok(self.pilot.last_notice.clone())
    }

    pub fn cancel_autopilot(&mut self) {
        if self.pilot.autopilot.is_some() {
            self.pilot.autopilot = None;
            self.pilot.warp_intensity = 0.0;
            self.pilot.last_notice = "Otopilot iptal edildi. Manuel uçuş aktif.".into();
        }
    }

    pub fn toggle_autopilot_turbo(&mut self) -> Result<String, String> {
        let fuel = self.pilot.fuel;
        let Some(ap) = self.pilot.autopilot.as_mut() else {
            return Err("Aktif otopilot yok.".into());
        };
        if !ap.turbo && fuel <= 1.0 {
            return Err("Turbo için yeterli yakıt yok.".into());
        }
        ap.turbo = !ap.turbo;
        let msg = if ap.turbo {
            "⚡ Otopilot Turbo AÇIK (2.2x hız, ekstra yakıt tüketimi)".to_string()
        } else {
            "Otopilot Turbo kapatıldı (normal seyir).".to_string()
        };
        self.pilot.last_notice = msg.clone();
        Ok(msg)
    }

    pub fn repair_hull(&mut self) -> Result<String, String> {
        let st_id = self.pilot.docked_station_id.as_deref()
            .ok_or_else(|| "Gövde tamiri için bir istasyona yanaşmış olmalısınız.".to_owned())?;
        if self.universe.find_station(st_id).is_some_and(|(_, st)| st.under_construction) {
            return Err("Şantiyede tamir hizmeti verilmiyor.".into());
        }
        let max_hull = self.pilot.ship.max_hull();
        let missing = (max_hull - self.pilot.hull).max(0.0);
        if missing < 0.5 {
            return Ok("Gövde bütünlüğü zaten %100.".into());
        }
        let cost = (missing * 4.0).ceil() as i64;
        if self.pilot.credits < cost {
            return Err(format!("Yetersiz kredi! Gövde tamiri için {} GPL gerekiyor.", cost));
        }
        self.pilot.credits -= cost;
        self.pilot.hull = max_hull;
        self.pilot.last_notice = format!("Gövde tamir edildi (+{:.0} bütünlük, -{} GPL).", missing, cost);
        Ok(self.pilot.last_notice.clone())
    }

    pub fn refuel(&mut self) -> Result<String, String> {
        let st_id = self
            .pilot
            .docked_station_id
            .clone()
            .ok_or_else(|| "Yakıt ikmali için bir istasyona yanaşmış olmalısınız.".to_string())?;
        let (_sys, st) = self
            .universe
            .find_station(&st_id)
            .ok_or_else(|| "İstasyon bulunamadı.".to_string())?;
        if st.under_construction {
            return Err("Şantiyede yakıt ikmali yapılamıyor.".into());
        }
        let max_fuel = self.pilot.ship.max_fuel();
        let missing = (max_fuel - self.pilot.fuel).max(0.0);
        if missing < 0.5 {
            return Ok("Yakıt deposu zaten dolu.".into());
        }
        let cost = (missing * st.fuel_price_per_unit).ceil() as i64;
        // Only fuel refuel is allowed to take Latinum balance negative (emergency debt)
        self.pilot.credits -= cost;
        self.pilot.fuel = max_fuel;
        self.pilot.last_notice = format!("Yakıt deposu dolduruldu (+{:.0} yakıt, -{} GPL).", missing, cost);
        Ok(self.pilot.last_notice.clone())
    }

    pub fn emergency_refuel(&mut self) -> Result<String, String> {
        let max_fuel = self.pilot.ship.max_fuel();
        let missing = (max_fuel - self.pilot.fuel).max(0.0);
        if missing < 0.5 {
            return Ok("Yakıt deposu zaten dolu.".into());
        }
        let cost = (missing * 2.2).ceil() as i64;
        // Emergency refuel service is allowed to take balance negative
        self.pilot.credits -= cost;
        self.pilot.fuel = max_fuel;
        self.pilot.last_notice = format!(
            "Acil ikmal servisi tamamlandı (+{:.0} yakıt, -{} GPL).",
            missing, cost
        );
        Ok(self.pilot.last_notice.clone())
    }

    pub fn apply_server_sync(&mut self, data: &json::Json) {
        if let Some(hangars)=data.get("hangars").and_then(|v|v.as_obj()) {
            self.hangar_usage=hangars.iter().filter_map(|(id,v)|
                v.get("used").and_then(|n|n.as_u64()).map(|n|(id.clone(),n.min(u32::MAX as u64) as u32))).collect();
            self.hangar_checked_at=self.time_sec;
        }
        if let Some(event) = data.get("sky_observation").or_else(|| data.get("active_event")) {
            self.celestial_event = data.get("server_unix").and_then(|v| v.as_f64())
                .and_then(|now| celestial::CelestialEvent::parse(event, now, self.time_sec));
        }
        // Intelligence carries no coordinates until this pilot surveys a base.
        // Rebuild only visual targets: they are never docks, routes, or market stations.
        let base_groups = data.get("kragor_campaign").and_then(|v| v.get("systems")).and_then(|v| v.as_arr());
        if let Some(groups) = base_groups {
            self.kragor_bases.clear();
            // Universea's galaxy can contain more than eight active systems.
            // The server sends coordinates only for surveyed local bases, so
            // a fixed prefix would silently drop valid discoveries.
            for group in groups {
                let Some(system_id) = group.get("system_id").and_then(|v| v.as_str()) else { continue };
                if system_id == "merkez" { continue; }
                let Some(bases) = group.get("bases").and_then(|v| v.as_arr()) else { continue };
                for base in bases {
                    let Some(state) = base.get("state").and_then(|v| v.as_str()) else { continue };
                    if !matches!(state, "constructing" | "active") { continue; }
                    let Some(a) = base.get("pos").and_then(|v| v.as_arr()).filter(|a| a.len() == 3) else { continue };
                    let (Some(x), Some(y), Some(z)) = (a[0].as_f64(), a[1].as_f64(), a[2].as_f64()) else { continue };
                    if !x.is_finite() || !y.is_finite() || !z.is_finite() { continue; }
                    let Some(id) = base.get("id").and_then(|v| v.as_str()).filter(|id| !id.is_empty()) else { continue; };
                    self.kragor_bases.push(KragorBaseVisual {
                        id: id.into(),
                        guard_count: base.get("guard_count").and_then(|v| v.as_f64())
                            .unwrap_or(2.).clamp(2., 5.) as usize,
                        hp: base.get("hp").and_then(|v| v.as_f64()).unwrap_or(120.),
                        max_hp: base.get("max_hp").and_then(|v| v.as_f64()).unwrap_or(120.),
                        system_id: system_id.into(),
                        pos: Vec3::new(x, y, z),
                        constructing: state == "constructing",
                    });
                }
            }
        }
        // 0. Merge Universea dynamic systems & stations BEFORE applying pilot/market/warp state!
        if let Some(ds_arr) = data.get("dynamic_systems").and_then(|v| v.as_arr()) {
            for ds in ds_arr {
                let id = match ds.get("id").and_then(|v| v.as_str()) {
                    Some(s) if !s.is_empty() => s.to_string(),
                    _ => continue,
                };
                let name = ds.get("name").and_then(|v| v.as_str()).unwrap_or(&id).to_string();
                let name_en = ds
                    .get("name_en")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&name)
                    .to_string();
                let subtitle = ds.get("subtitle").and_then(|v| v.as_str()).unwrap_or("Universea Keşif Sistemi").to_string();
                let subtitle_en = ds
                    .get("subtitle_en")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&subtitle)
                    .to_string();
                let map_x = ds.get("map_x").and_then(|v| v.as_f64()).unwrap_or(28.0);
                let map_y = ds.get("map_y").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let sun_color = ds.get("sun_color").and_then(|v| v.as_str()).unwrap_or("#ffdca8").to_string();
                let parent_system_id = ds.get("parent_system_id").and_then(|v| v.as_str()).unwrap_or("karanlik_kusak");
                let lane_id = ds.get("lane_id").and_then(|v| v.as_str()).unwrap_or("");
                let distance_ly = ds.get("distance_ly").and_then(|v| v.as_f64()).unwrap_or(8.0);
                let discovered_by = ds.get("discovered_by").and_then(|v| v.as_str()).map(str::to_string);

                let mut bodies = Vec::new();
                if let Some(b_arr) = ds.get("bodies").and_then(|v| v.as_arr()) {
                    for b in b_arr {
                        let bid = match b.get("id").and_then(|v| v.as_str()) {
                            Some(s) if !s.is_empty() => s.to_string(),
                            _ => continue,
                        };
                        let bkind = match b.get("kind").and_then(|v| v.as_str()).unwrap_or("planet") {
                            "star" => universe::BodyKind::Star,
                            "moon" => universe::BodyKind::Moon,
                            "asteroid_belt" => universe::BodyKind::AsteroidBelt,
                            "anomaly" | "route" => universe::BodyKind::Anomaly,
                            _ => universe::BodyKind::Planet,
                        };
                        let pos_arr = b.get("pos").and_then(|v| v.as_arr());
                        let pos = if let Some(a) = pos_arr {
                            if a.len() == 3 {
                                Vec3::new(
                                    a[0].as_f64().unwrap_or(0.0),
                                    a[1].as_f64().unwrap_or(0.0),
                                    a[2].as_f64().unwrap_or(10000.0),
                                )
                            } else {
                                Vec3::new(0.0, 0.0, 12000.0)
                            }
                        } else {
                            Vec3::new(0.0, 0.0, 12000.0)
                        };
                        bodies.push(universe::CelestialBody {
                            id: bid.clone(),
                            name: b.get("name").and_then(|v| v.as_str()).unwrap_or(&bid).to_string(),
                            name_en: b.get("name_en").and_then(|v| v.as_str()).filter(|v| !v.is_empty()).map(str::to_owned),
                            hidden_from_chart: matches!(bkind, universe::BodyKind::Planet | universe::BodyKind::Moon)
                                && b.get("namable").and_then(|v| v.as_bool()).unwrap_or(false)
                                && b.get("named_by").and_then(|v| v.as_str()).is_none_or(str::is_empty),
                            kind: bkind,
                            planet_type: b.get("planet_type").and_then(|v| v.as_str()).unwrap_or("terran").to_string(),
                            pos,
                            radius: b.get("radius").and_then(|v| v.as_f64()).unwrap_or(2000.0),
                            color: b.get("color").and_then(|v| v.as_str()).unwrap_or("#7aa7d9").to_string(),
                            secondary_color: b.get("secondary_color").and_then(|v| v.as_str()).unwrap_or("#3c5a7a").to_string(),
                            has_rings: b.get("has_rings").and_then(|v| v.as_bool()).unwrap_or(false),
                            scannable: true,
                            scan_reward: b.get("reward").and_then(|v| v.as_i64()).unwrap_or(450),
                            description: b.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        });
                    }
                }

                let mut stations = Vec::new();
                if let Some(st_arr) = ds.get("stations").and_then(|v| v.as_arr()) {
                    for st in st_arr.iter().filter_map(|st| universe::Station::from_server(st, &id)) {
                        if !st.under_construction {
                            self.economy.ensure_station_market(&st.id);
                        }
                        stations.push(st);
                    }
                }

                let star_sys = universe::StarSystem {
                    sky: universe::Sky::from_id(ds.get("sky_type").and_then(|v| v.as_str()).unwrap_or("clear")),
                    id,
                    name,
                    name_en,
                    subtitle,
                    subtitle_en,
                    map_x,
                    map_y,
                    sun_dir: Vec3::new(0.0, 0.12, -0.99).norm(),
                    sun_color,
                    unlocked: true,
                    bodies,
                    stations,
                    asteroids: Vec::new(),
                };
                self.universe
                    .upsert_dynamic_system(star_sys, parent_system_id, lane_id, distance_ly, discovered_by);
            }
        }
        if let Some(dst_arr) = data.get("dynamic_stations").and_then(|v| v.as_arr()) {
            for st in dst_arr {
                let Some(sys_id) = st.get("system_id").and_then(|v| v.as_str()).filter(|id| !id.is_empty()) else {
                    continue;
                };
                let Some(station) = universe::Station::from_server(st, sys_id) else {
                    continue;
                };
                if station.under_construction {
                    self.economy.markets.remove(&station.id);
                } else {
                    self.economy.ensure_station_market(&station.id);
                }
                self.universe.upsert_dynamic_station(station);
            }
        }

        if let Some(kz_arr) = data.get("kragor_zones").and_then(|v| v.as_arr()) {
            self.kragor_zones_from_server = true;
            self.kragor_zones.clear();
            self.kragor_hails.clear();
            self.fleets.clear();
            for z in kz_arr {
                if let Some(z_sys) = z.get("system_id").and_then(|v| v.as_str()) {
                    let cnt = z.get("count").and_then(|v| v.as_u64()).unwrap_or(2).clamp(1, 5) as usize;
                    let hp = z.get("hp").and_then(|v| v.as_f64()).unwrap_or(110.0).clamp(60.0, 220.0);
                    let bounty = z.get("bounty").and_then(|v| v.as_i64()).unwrap_or(450).clamp(250, 750);
                    let class = match z.get("class").and_then(|v| v.as_str()) {
                        Some("scout") => Class::Scout,
                        Some("heavy") => Class::Heavy,
                        _ => Class::Raider,
                    };
                    let item = z.get("loot").and_then(|v| v.as_str()).and_then(Commodity::from_id).unwrap_or(Commodity::Cevher);
                    let tons = z.get("tons").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 3) as u32;
                    let h_tr = z.get("hail_tr").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("Motorlarını kapat pilot, bu sektör artık Kragor toprağı!");
                    let h_en = z.get("hail_en").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("Cut your engines pilot, this sector belongs to the Kragor!");
                    self.fleets.insert(z_sys.into(), Loadout { class, item, tons });
                    self.kragor_hails.insert(z_sys.to_string(), (h_tr.to_string(), h_en.to_string()));
                    self.kragor_zones.push((z_sys.to_string(), cnt, hp, bounty));
                }
            }
        }
        if let Some(p) = data.get("pilot") {
            if let Some(name) = p.get("pilot_name").and_then(|v| v.as_str()) {
                self.pilot.pilot_name = name.to_string();
            }
            if let Some(c) = p.get("credits").and_then(|v| v.as_i64()) {
                self.pilot.credits = c;
            }
            if let Some(f) = p.get("fuel").and_then(|v| v.as_f64()) {
                self.pilot.fuel = f;
            }
            if let Some(h) = p.get("hull").and_then(|v| v.as_f64()) {
                self.pilot.hull = h.clamp(0.0, self.pilot.ship.max_hull());
            }
            if let Some(hz_arr) = data.get("active_hazards").and_then(|v| v.as_arr()) {
                self.pilot.active_hazards.clear();
                for h in hz_arr {
                    if let Some(h_sys) = h.get("system_id").and_then(|v| v.as_str()) {
                        let label = h.get("label").and_then(|v| v.as_str()).unwrap_or("SEKTÖR TEHLİKESİ").to_string();
                        let dps = h.get("dps").and_then(|v| v.as_f64()).unwrap_or(2.5).clamp(0.5, 7.5);
                        self.pilot.active_hazards.push((h_sys.to_string(), label, dps));
                    }
                }
            }
            if let Some(ev) = data.get("active_event") {
                let ev_txt = format!(
                    "{} {}",
                    ev.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                    ev.get("summary").and_then(|v| v.as_str()).unwrap_or("")
                ).to_lowercase();
                self.pilot.active_event_storm = ev_txt.contains("fırtına")
                    || ev_txt.contains("firtina")
                    || ev_txt.contains("storm")
                    || ev_txt.contains("iyon")
                    || ev_txt.contains("radyasyon");
            }
            if let Some(sid) = p.get("ship_id").and_then(|v| v.as_str()) {
                if let Some(cls) = ShipClass::from_id(sid) {
                    self.pilot.ship.class = cls;
                    if !self.pilot.owned_ships.iter().any(|s| s == sid) {
                        self.pilot.owned_ships.push(sid.to_string());
                    }
                }
            }
            if let Some(os_arr) = p.get("owned_ships").and_then(|v| v.as_arr()) {
                for item in os_arr {
                    if let Some(sid) = item.as_str() {
                        if ShipClass::from_id(sid).is_some() && !self.pilot.owned_ships.iter().any(|s| s == sid) {
                            self.pilot.owned_ships.push(sid.to_string());
                        }
                    }
                }
            }
            if let Some(loc_obj) = p.get("ship_locations").and_then(|v| v.as_obj()) {
                self.pilot.ship_locations.clear();
                for (sid, st_val) in loc_obj {
                    if let Some(st_id) = st_val.as_str() {
                        if ShipClass::from_id(sid).is_some() && self.universe.find_station(st_id).is_some() {
                            self.pilot.ship_locations.insert(sid.clone(), st_id.to_string());
                        }
                    }
                }
            }
            let active_sid = self.pilot.ship.spec().id.to_string();
            self.pilot.ship_locations.remove(&active_sid);
            for sid in &self.pilot.owned_ships {
                if sid != &active_sid && !self.pilot.ship_locations.contains_key(sid) {
                    self.pilot.ship_locations.insert(sid.clone(), "merkez_limani".into());
                }
            }
            if let Some(u) = p.get("upgrades") {
                if let Some(v) = u.get("cargo_level").and_then(|x| x.as_u64()) {
                    self.pilot.ship.upgrades.cargo_level = v as u32;
                }
                if let Some(v) = u.get("fuel_level").and_then(|x| x.as_u64()) {
                    self.pilot.ship.upgrades.fuel_level = v as u32;
                }
                if let Some(v) = u.get("warp_level").and_then(|x| x.as_u64()) {
                    self.pilot.ship.upgrades.warp_level = v as u32;
                }
                if let Some(v) = u.get("weapon_level").and_then(|x| x.as_u64()) {
                    self.pilot.ship.upgrades.weapon_level = v as u32;
                }
            }
            if let Some(cargo_arr) = p.get("cargo").and_then(|v| v.as_arr()) {
                self.pilot.cargo.clear();
                for item in cargo_arr {
                    if let (Some(cid), Some(amt)) = (
                        item.get("id").and_then(|v| v.as_str()),
                        item.get("amount").and_then(|v| v.as_u64()),
                    ) {
                        if let Some(c) = Commodity::from_id(cid) {
                            if amt > 0 {
                                self.pilot.cargo.insert(c, amt as u32);
                            }
                        }
                    }
                }
            }
            if let Some(docked) = p.get("docked_station_id") {
                let departed=self.pilot.docked_station_id.is_some() && docked.as_str().is_none();
                self.pilot.docked_station_id = docked.as_str().map(str::to_string);
                if departed { self.pilot.basis=Basis::from_forward(Vec3::new(0.,0.,-1.)); self.pilot.vel=Vec3::ZERO; }
            }
            if let Some(notice) = p.get("notice").and_then(|v| v.as_str()) {
                if !notice.is_empty() {
                    self.pilot.last_notice = notice.to_string();
                }
            }
            // Docking, recovery and changing systems still update the pose immediately.
            // New Worker autopilot tracks correct timing instead; the old server
            // response format retains the legacy distance-based recovery.'
            let force_pose = data.get("force_pose").and_then(|v| v.as_bool()).unwrap_or(false);
            let server_ap_obj = p.get("autopilot").and_then(|v| v.as_obj());
            let server_ap = server_ap_obj.is_some();
            let incoming_track = p.get("autopilot")
                .and_then(|v| v.get("track")).and_then(ServerFlightTrack::parse);
            let same_track = incoming_track.as_ref().is_some_and(|track|
                self.pilot.autopilot.as_ref().and_then(|ap| ap.server_track.as_ref())
                    .is_some_and(|old| old.id == track.id));
            let smooth_replan = incoming_track.as_ref().is_some_and(|track| !track.points.is_empty())
                && self.pilot.autopilot.as_ref().is_some_and(|ap| ap.server_track.is_some());
            let server_ap_stage = p
                .get("autopilot")
                .and_then(|v| v.get("stage_code"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let incoming_sys = p.get("system_id").and_then(|v| v.as_str());
            let sys_changed = incoming_sys.map(|s| s != self.pilot.system_id).unwrap_or(false);
            let local_ap_active = self.pilot.autopilot.is_some();
            let incoming_pos = p.get("pos").and_then(|v| v.as_arr()).and_then(|pos_arr| {
                if pos_arr.len() == 3 {
                    Some(Vec3::new(
                        pos_arr[0].as_f64().unwrap_or(0.0),
                        pos_arr[1].as_f64().unwrap_or(0.0),
                        pos_arr[2].as_f64().unwrap_or(0.0),
                    ))
                } else {
                    None
                }
            });
            let ap_cruise_drift = server_ap
                && local_ap_active
                && !sys_changed
                && incoming_track.is_none()
                && server_ap_stage == "cruising"
                && incoming_pos
                    .map(|sp| self.pilot.pos.dist(sp) > 2500.0)
                    .unwrap_or(false);
            if (force_pose && !same_track && !smooth_replan)
                || sys_changed
                || self.pilot.docked_station_id.is_some()
                || (server_ap && !local_ap_active)
                || ap_cruise_drift
            {
                if let Some(sys_id) = incoming_sys {
                    self.pilot.system_id = sys_id.to_string();
                }
                if let Some(sp) = incoming_pos {
                    self.pilot.pos = sp;
                }
            }
            if let Some(ap) = p.get("autopilot") {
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
                    let t_sys = ap.get("target_system_id").and_then(|v| v.as_str()).unwrap_or("merkez");
                    let t_st = ap.get("target_station_id").and_then(|v| v.as_str()).map(str::to_string);
                    let t_body = ap.get("target_body_id").and_then(|v| v.as_str()).map(str::to_string);
                    let eta_sec = ap.get("eta_sec").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let turbo = ap.get("turbo").and_then(|v| v.as_bool()).unwrap_or(false);

                    let same_target = self.pilot.autopilot.as_ref().map(|cur| {
                        cur.target_system_id == t_sys
                            && cur.target_station_id == t_st
                            && cur.target_body_id == t_body
                    }).unwrap_or(false);

                    if let Some(mut track) = incoming_track {
                        if same_track && !sys_changed {
                            if let Some(old) = self.pilot.autopilot.as_ref().and_then(|ap| ap.server_track.as_ref()) {
                                track.playhead = old.playhead;
                                track.offset = old.offset;
                            }
                        } else if smooth_replan && !sys_changed {
                            if let Some(at) = track.point_at(track.playhead) {
                                let offset = self.pilot.pos.sub(at);
                                // Turbo is a speed change, not a visual teleport.
                                if offset.len() < 1800.0 { track.offset = offset; }
                            }
                        }
                        self.pilot.warp_intensity = match stage {
                            AutopilotStage::WarpCharging => 0.5,
                            AutopilotStage::WarpTransit => 1.0,
                            AutopilotStage::WarpArrival => 1.0,
                            _ => self.pilot.warp_intensity,
                        };
                        if sys_changed {
                            if let (Some(pos), Some(ahead)) = (track.point_at(track.playhead),track.point_at(track.playhead+0.1)) {
                                let direction = ahead.sub(pos);
                                if direction.len() > 0.001 {
                                    self.pilot.basis = Basis::from_forward(direction.norm());
                                }
                                self.pilot.vel = Vec3::ZERO;
                            }
                        }
                        self.pilot.autopilot = Some(AutopilotState {
                            target_system_id: t_sys.into(),
                            target_station_id: t_st,
                            target_body_id: t_body,
                            target_name: ap.get("target_name").and_then(|v| v.as_str()).unwrap_or("").into(),
                            remaining_hops: Vec::new(),
                            stage, stage_timer: 0.0, stage_duration: 1.0, total_eta_sec: eta_sec,
                            fuel_cost: 0.0, fuel_paid: true, warp_distance_ly: 0.0, turbo,
                            server_track: Some(track),
                        });
                    } else if same_target && !force_pose {
                        if let Some(cur) = self.pilot.autopilot.as_mut() {
                            cur.total_eta_sec = eta_sec;
                            cur.turbo = turbo;
                            if stage == AutopilotStage::WarpCharging || stage == AutopilotStage::WarpTransit {
                                cur.stage = stage;
                                cur.stage_timer = 0.0;
                                cur.stage_duration = eta_sec.max(2.5);
                                self.pilot.warp_intensity = if stage == AutopilotStage::WarpTransit { 1.0 } else { 0.50 };
                            }
                        }
                    } else {
                        self.pilot.warp_intensity = match stage {
                            AutopilotStage::WarpCharging => 0.50,
                            AutopilotStage::WarpTransit => 1.0,
                            AutopilotStage::WarpArrival => 0.5,
                            _ => 0.0,
                        };
                        self.pilot.autopilot = Some(AutopilotState {
                            target_system_id: t_sys.into(),
                            target_station_id: t_st,
                            target_body_id: t_body,
                            target_name: ap.get("target_name").and_then(|v| v.as_str()).unwrap_or("").into(),
                            remaining_hops: ap
                                .get("remaining_hops")
                                .and_then(|v| v.as_arr())
                                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                                .unwrap_or_default(),
                            stage,
                            stage_timer: 0.0,
                            stage_duration: if stage == AutopilotStage::WarpTransit || stage == AutopilotStage::WarpCharging {
                                eta_sec.max(2.5)
                            } else {
                                2.0
                            },
                            total_eta_sec: eta_sec,
                            fuel_cost: 0.0,
                            fuel_paid: true,
                            warp_distance_ly: 0.0,
                            turbo,
                            server_track: None,
                        });
                    }
                } else {
                    if self.pilot.autopilot.as_ref().is_some_and(|ap| ap.server_track.is_some()) {
                        self.pilot.vel = Vec3::ZERO;
                    }
                    self.pilot.autopilot = None;
                    self.pilot.warp_intensity = 0.0;
                }
            }
            if let Some(am_arr) = p.get("active_missions").and_then(|v| v.as_arr()) {
                self.pilot.active_missions.clear();
                for m in am_arr {
                    if let Some(parsed_m) = parse_mission_json(m) {
                        if parsed_m.time_remaining > 0.0 {
                            self.pilot.active_missions.push(parsed_m);
                        }
                    }
                }
            }
        }

        if let Some(bm_arr) = data.get("board_missions").and_then(|v| v.as_arr()) {
            let prev_ages: std::collections::HashMap<String, f64> = self
                .economy
                .board_missions
                .iter()
                .map(|m| (m.id.clone(), m.age_unclaimed))
                .collect();
            self.economy.board_missions.clear();
            for m in bm_arr {
                if let Some(mut parsed_m) = parse_mission_json(m) {
                    if let Some(&age) = prev_ages.get(&parsed_m.id) {
                        parsed_m.age_unclaimed = age;
                    }
                    self.economy.board_missions.push(parsed_m);
                }
            }
        }

        if let Some(nc_arr) = data.get("npc_convoys").and_then(|v| v.as_arr()) {
            {
                let prev_npcs: std::collections::HashMap<String, (Vec3, Vec3, Vec3, Option<economy::ConvoyOrbit>)> = self
                    .economy
                    .npcs
                    .iter()
                    .map(|n| (n.id.clone(), (n.pos, n.origin_pos, n.target_pos, n.orbit.clone())))
                    .collect();
                // Keep non-Universea NPCs in other systems, refresh Universea convoys cleanly without teleporting!
                self.economy.npcs.retain(|n| !n.id.starts_with("uni_npc_"));
                for (i, c) in nc_arr.iter().enumerate() {
                    let cid = c.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let sid = c.get("system_id").and_then(|v| v.as_str()).unwrap_or("");
                    if cid.is_empty() || sid.is_empty() {
                        continue;
                    }
                    if c.get("disabled").and_then(|v| v.as_bool()) == Some(true) {
                        // Only use the authoritative disabled flag (a surrender
                        // sets raided, not disabled). A newly observed defeat
                        // of a convoy that was actually present in our own
                        // system gets a cosmetic blast at its last drawn pose.
                        // Never infer a blast from an expired/missing convoy.
                        if let Some(key) = c.get("raid_key").and_then(|v| v.as_str())
                            .filter(|k| !k.is_empty() && k.len() <= 116)
                        {
                            if !self.seen_disabled_convoys.iter().any(|k| k == key) {
                                if self.seen_disabled_convoys.len() >= 128 {
                                    self.seen_disabled_convoys.pop_front();
                                }
                                self.seen_disabled_convoys.push_back(key.to_owned());
                                if sid == self.pilot.system_id && self.pilot.docked_station_id.is_none() {
                                    if let Some((pos, _, _, _)) = prev_npcs.get(cid) {
                                        if pos.dist(self.pilot.pos) <= 15000. {
                                            self.pilot.explosion_pos = Some(*pos);
                                            self.pilot.explosion_timer = 0.85;
                                            self.combat_events[2] = self.combat_events[2].wrapping_add(1);
                                        }
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    let Some(sys) = self.universe.system(sid) else {
                        continue;
                    };
                    if sys.stations.is_empty() {
                        continue;
                    }
                    let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or("Universea Konvoyu");
                    let ship_id = c.get("ship_id").and_then(|v| v.as_str()).unwrap_or("yuk_gemisi");
                    let comm = c
                        .get("commodity")
                        .and_then(|v| v.as_str())
                        .and_then(Commodity::from_id)
                        .unwrap_or(Commodity::YakitHucresi);
                    let amount = c.get("amount").and_then(|v| v.as_u64()).unwrap_or(16) as u32;
                    let st_a = &sys.stations[i % sys.stations.len()];
                    let (def_origin, def_target, target_st_id) = if sys.stations.len() >= 2 {
                        let st_b = &sys.stations[(i + 1) % sys.stations.len()];
                        (st_a.pos, st_b.pos, st_b.id.clone())
                    } else {
                        let ang = 0.7 + (i as f64) * 1.9;
                        let far = st_a.pos.add(Vec3::new(ang.cos() * 6800.0, 160.0, ang.sin() * 6800.0));
                        (far, st_a.pos, st_a.id.clone())
                    };
                    let vector = |field: &str| -> Option<Vec3> {
                        let v = c.get(field)?.as_arr()?;
                        Some(Vec3::new(v.first()?.as_f64()?, v.get(1)?.as_f64()?, v.get(2)?.as_f64()?))
                    };
                    let target_st_id = c.get("target_station_id").and_then(|v| v.as_str())
                        .map(str::to_owned).unwrap_or(target_st_id);
                    let orbit = (|| {
                        let route = c.get("orbit")?;
                        let center = route.get("center")?.as_arr()?;
                        let center = Vec3::new(center.first()?.as_f64()?, center.get(1)?.as_f64()?, center.get(2)?.as_f64()?);
                        let radius = route.get("radius")?.as_f64()?;
                        let phase = route.get("phase")?.as_f64()?;
                        let angular_speed = route.get("angular_speed")?.as_f64()?;
                        if !(radius > 0. && angular_speed > 0.) { return None; }
                        let mut orbit = economy::ConvoyOrbit {center,radius,phase,angular_speed,correction:0.};
                        if let Some((_, _, _, Some(previous))) = prev_npcs.get(cid) {
                            orbit.reconcile(previous);
                        }
                        Some(orbit)
                    })();
                    if orbit.as_ref().is_some_and(|o| !traffic::orbit_clear(sys, o.center, o.radius)) {
                        // The Worker assigns safe dispatches. Never substitute a different
                        // actionable position; skip an inconsistent snapshot until a valid one.
                        continue;
                    }
                    let (pos, origin_pos, target_pos) = if let Some(orbit) = &orbit {
                        orbit.pose()
                    } else if let (Some(p), Some(o), Some(t)) =
                        (vector("pos"), vector("origin_pos"), vector("target_pos"))
                    {
                        // Actionable convoys follow the server path so raid distance
                        // matches the vessel the pilot actually sees.
                        (p, o, t)
                    } else if let Some((p, o, t, _)) = prev_npcs.get(cid) {
                        (*p, *o, *t)
                    } else {
                        let frac = 0.25 + ((i % 3) as f64) * 0.25;
                        (def_origin.add(def_target.sub(def_origin).scale(frac)), def_origin, def_target)
                    };
                    let actionable = c.get("raid_key").and_then(|v| v.as_str()).is_some();
                    if actionable && orbit.is_none() {
                        // Current server actionables always publish an orbit. A
                        // malformed/partial record cannot establish the authoritative
                        // trajectory, so don't draw a locally rerouted contact.
                        continue;
                    }
                    let (pos, origin_pos, target_pos) = if orbit.is_none() && !actionable {
                        (traffic::safe_point(sys, pos, traffic::CLEARANCE),
                         traffic::safe_point(sys, origin_pos, traffic::CLEARANCE),
                         traffic::safe_point(sys, target_pos, traffic::CLEARANCE))
                    } else { (pos, origin_pos, target_pos) };
                    let (ship_name, speed) = match ship_id {
                        "madenci" => ("Kazıcı D-3 (NPC)", 195.0),
                        "kesif" => ("Ufuk K-7 (NPC)", 255.0),
                        "mekik" => ("Kırlangıç M-1 (NPC)", 275.0),
                        _ => ("Kervan Y-4 (NPC)", 215.0),
                    };
                    let hail_tr = c.get("hail_tr").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("Selam kaptan, rotamız açık. İyi uçuşlar!");
                    let hail_en = c.get("hail_en").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("Greetings captain, our lane is clear. Safe travels!");
                    self.economy.npcs.push(economy::NpcShip {
                        id: cid.to_string(),
                        name: cname.to_string(),
                        ship_id: ship_id.to_string(),
                        ship_name: ship_name.into(),
                        system_id: sid.to_string(),
                        pos,
                        origin_pos,
                        target_station_id: target_st_id,
                        target_pos,
                        commodity: comm,
                        amount,
                        speed,
                        orbit,
                        local_waypoints: Vec::new(),
                        hail_tr: hail_tr.to_string(),
                        hail_en: hail_en.to_string(),
                    });
                }
            }
        }

        if let Some(mk_arr) = data.get("market").and_then(|v| v.as_arr()) {
            if let Some(st_id) = &self.pilot.docked_station_id {
                if let Some(market) = self.economy.markets.get_mut(st_id) {
                    for item in mk_arr {
                        if let (Some(cid), Some(stock)) = (
                            item.get("id").and_then(|v| v.as_str()),
                            item.get("stock").and_then(|v| v.as_f64()),
                        ) {
                            if let Some(c) = Commodity::from_id(cid) {
                                if let Some(slot) = market.slot_mut(c) {
                                    slot.stock = stock;
                                    slot.server_buy_price = item.get("buy_price").and_then(|v| v.as_i64());
                                    slot.server_sell_price = item.get("sell_price").and_then(|v| v.as_i64());
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Some(em) = data.get("economy_multipliers") {
            if let Some(p) = em.get("price").and_then(|v| v.as_f64()) {
                self.economy.price_multiplier = p.clamp(0.4, 3.0);
            }
            if let Some(r) = em.get("repair").and_then(|v| v.as_f64()) {
                self.economy.repair_multiplier = r.clamp(0.4, 3.0);
            }
            if let Some(cm) = em.get("commodities").and_then(|v| v.as_obj()) {
                self.economy.commodity_multipliers.clear();
                for (k, v) in cm {
                    if let Some(m) = v.as_f64() {
                        self.economy
                            .commodity_multipliers
                            .insert(k.clone(), m.clamp(0.4, 3.0));
                    }
                }
            }
        }

        if let Some(rp_arr) = data.get("remote_players").and_then(|v| v.as_arr()) {
            let parse_vec3 = |val: Option<&json::Json>| -> Option<Vec3> {
                let a = val.and_then(|v| v.as_arr())?;
                if a.len() == 3 {
                    Some(Vec3::new(
                        a[0].as_f64().unwrap_or(0.0),
                        a[1].as_f64().unwrap_or(0.0),
                        a[2].as_f64().unwrap_or(0.0),
                    ))
                } else {
                    None
                }
            };
            let prev: std::collections::HashMap<String, (String, Vec3, Vec3, Vec3, f64)> = self
                .remote_players
                .iter()
                .map(|r| {
                    (
                        r.pilot_name.clone(),
                        (r.system_id.clone(), r.pos, r.last_server_pos, r.dir, r.last_sync_sec),
                    )
                })
                .collect();
            self.remote_players.clear();
            for rp in rp_arr {
                let name = rp.get("pilot_name").and_then(|v| v.as_str()).unwrap_or("");
                if name.is_empty() || name == self.pilot.pilot_name {
                    continue;
                }
                let sys_id = rp.get("system_id").and_then(|v| v.as_str()).unwrap_or("merkez");
                let docked_station_id = rp
                    .get("docked_station_id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let incoming_pos = parse_vec3(rp.get("pos")).unwrap_or(Vec3::ZERO);
                let server_vel = parse_vec3(rp.get("vel"));
                let server_dir = parse_vec3(rp.get("dir"))
                    .filter(|d| d.len() > 1e-4)
                    .map(|d| d.norm());
                let (pos, target_pos, vel, dir) = match prev.get(name) {
                    Some((old_sys, old_rendered_pos, old_server_pos, old_dir, old_sync_sec))
                        if old_sys == sys_id && incoming_pos.dist(*old_rendered_pos) < 8000.0 =>
                    {
                        let server_delta = incoming_pos.sub(*old_server_pos);
                        let vel = if docked_station_id.is_some() {
                            Vec3::ZERO
                        } else if let Some(sv) = server_vel.filter(|v| v.len() > 1e-3) {
                            sv
                        } else if server_delta.len() <= 0.5 {
                            Vec3::ZERO
                        } else {
                            let dt_sync = (self.time_sec - *old_sync_sec).clamp(0.5, 6.0);
                            let est = server_delta.scale(1.0 / dt_sync);
                            let spd = est.len();
                            if spd > 1200.0 {
                                est.scale(1200.0 / spd)
                            } else {
                                est
                            }
                        };
                        let dir = if let Some(sd) = server_dir {
                            sd
                        } else if server_delta.len() > 2.0 {
                            server_delta.norm()
                        } else {
                            *old_dir
                        };
                        (*old_rendered_pos, incoming_pos, vel, dir)
                    }
                    _ => {
                        let vel = if docked_station_id.is_some() {
                            Vec3::ZERO
                        } else {
                            server_vel.unwrap_or(Vec3::ZERO)
                        };
                        let dir = server_dir.unwrap_or_else(|| {
                            if vel.len() > 1.0 {
                                vel.norm()
                            } else {
                                Vec3::new(0.0, 0.0, 1.0)
                            }
                        });
                        (incoming_pos, incoming_pos, vel, dir)
                    }
                };
                self.remote_players.push(RemotePlayer {
                    pilot_name: name.into(),
                    ship_name: rp.get("ship_name").and_then(|v| v.as_str()).unwrap_or("Mekik").into(),
                    system_id: sys_id.into(),
                    pos,
                    target_pos,
                    last_server_pos: incoming_pos,
                    vel,
                    dir,
                    last_sync_sec: self.time_sec,
                    docked_station_id,
                });
            }
        }

        // Sync unlocked systems & warp lanes (used in Phase 4 too!)
        if let Some(lanes) = data.get("warp_lanes").and_then(|v| v.as_arr()) {
            let mut to_unlock = Vec::new();
            for l in lanes {
                if let Some(lid) = l.get("id").and_then(|v| v.as_str()) {
                    if let Some(wl) = self.universe.warp_lanes.iter_mut().find(|x| x.id == lid) {
                        if let Some(disc) = l.get("discovered").and_then(|v| v.as_bool()) {
                            wl.discovered = disc;
                            if disc {
                                to_unlock.push(wl.to_system.clone());
                            }
                        }
                        wl.discovered_by = l.get("discovered_by").and_then(|v| v.as_str()).map(str::to_string);
                    }
                }
            }
            for sys_id in to_unlock {
                if let Some(s) = self.universe.system_mut(&sys_id) {
                    s.unlocked = true;
                }
            }
        }

        // Sync exploration records & personal discovery progress from server
        let exp_opt = data.get("exploration").or_else(|| data.get("pilot").and_then(|p| p.get("exploration")));
        if let Some(exp) = exp_opt {
            if let Some(vis) = exp.get("visited_systems").and_then(|v| v.as_arr()) {
                for s in vis {
                    if let Some(id) = s.as_str() {
                        self.pilot.exploration.visited_systems.insert(id.to_string());
                    }
                }
            }
            if let Some(sc) = exp.get("scanned_bodies").and_then(|v| v.as_arr()) {
                self.pilot.exploration.scanned_bodies.clear();
                for s in sc {
                    if let Some(id) = s.as_str() {
                        self.pilot.exploration.scanned_bodies.insert(id.to_string());
                    }
                }
            }
            if let Some(cr) = exp.get("charted_routes").and_then(|v| v.as_arr()) {
                for s in cr {
                    if let Some(id) = s.as_str() {
                        self.pilot.exploration.charted_routes.insert(id.to_string());
                    }
                }
            }
            if let Some(pd) = exp.get("pending_data").and_then(|v| v.as_arr()) {
                self.pilot.exploration.pending_data.clear();
                for item in pd {
                    if let (Some(id), Some(name), Some(kind), Some(reward)) = (
                        item.get("id").and_then(|v| v.as_str()),
                        item.get("name").and_then(|v| v.as_str()),
                        item.get("kind").and_then(|v| v.as_str()),
                        item.get("reward").and_then(|v| v.as_i64()),
                    ) {
                        self.pilot.exploration.pending_data.push(PendingDiscovery {
                            id: id.into(),
                            name: name.into(),
                            kind: kind.into(),
                            reward,
                            lane_id: item.get("lane_id").and_then(|v| v.as_str()).map(str::to_string),
                        });
                    }
                }
            }
            if let Some(sr) = exp.get("shared_records").and_then(|v| v.as_arr()) {
                self.shared_exploration.records.clear();
                for rec in sr {
                    if let (Some(id), Some(name), Some(kind), Some(who)) = (
                        rec.get("id").and_then(|v| v.as_str()),
                        rec.get("name").and_then(|v| v.as_str()),
                        rec.get("kind").and_then(|v| v.as_str()),
                        rec.get("first_discoverer").and_then(|v| v.as_str()),
                    ) {
                        self.shared_exploration.records.insert(
                            id.into(),
                            SharedDiscoveryRecord {
                                id: id.into(),
                                name: name.into(),
                                kind: kind.into(),
                                first_discoverer: who.into(),
                            },
                        );
                    }
                }
            }
        }
        if base_groups.is_some() {
            self.sync_base_guards();
        }
    }

    pub fn handle_command_json(&mut self, raw: &str) -> String {
        let parsed = match parse_json(raw) {
            Ok(v) => v,
            Err(e) => return format!("{{\"ok\":false,\"error\":{}}}", escape_json(&e)),
        };
        let cmd = parsed.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
        let res: Result<String, String> = match cmd {
            "select_target" => {
                let id = parsed.get("id").and_then(|v| v.as_str()).map(str::to_string);
                self.pilot.target_id = id.clone();
                Ok(format!("Hedef kilitlendi: {}", id.unwrap_or_default()))
            }
            "preview_route" => {
                let sys_id = parsed
                    .get("system_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&self.pilot.system_id);
                let st_id = parsed.get("station_id").and_then(|v| v.as_str());
                let body_id = parsed.get("body_id").and_then(|v| v.as_str());
                let p = preview_route(
                    &self.universe,
                    &self.pilot.system_id,
                    self.pilot.pos,
                    &self.pilot.ship,
                    self.pilot.fuel,
                    sys_id,
                    st_id,
                    body_id,
                );
                return format!(
                    "{{\"ok\":true,\"preview\":{{\"system_id\":{},\"station_id\":{},\"body_id\":{},\"name\":{},\"hops\":{},\"is_warp\":{},\"distance_ly\":{:.1},\"distance_m\":{:.0},\"estimated_sec\":{:.1},\"fuel_cost\":{:.0},\"can_start\":{},\"error\":{},\"low_fuel_warning\":{}}}}}",
                    escape_json(&p.target_system_id),
                    p.target_station_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    p.target_body_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    escape_json(&p.target_name),
                    p.hops.len(),
                    if p.is_warp { "true" } else { "false" },
                    p.distance_ly,
                    p.distance_m,
                    p.estimated_sec,
                    p.fuel_cost,
                    if p.can_start { "true" } else { "false" },
                    p.error.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    p.low_fuel_warning.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                );
            }
            "start_autopilot" => {
                let sys_id = parsed
                    .get("system_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&self.pilot.system_id)
                    .to_string();
                let st_id = parsed.get("station_id").and_then(|v| v.as_str()).map(str::to_string);
                let body_id = parsed.get("body_id").and_then(|v| v.as_str()).map(str::to_string);
                self.start_autopilot(&sys_id, st_id.as_deref(), body_id.as_deref())
            }
            "cancel_autopilot" => {
                self.cancel_autopilot();
                Ok("Otopilot iptal edildi.".into())
            }
            "toggle_autopilot_turbo" => self.toggle_autopilot_turbo(),
            "fire_weapon" => self.fire_weapon(),
            "toggle_auto_lock" => self.toggle_auto_lock(),
            "cycle_raider_target" => self.cycle_raider_target(),
            "ack_bounties" => {
                self.pilot.pending_bounties.clear();
                Ok(String::new())
            }
            "dock" => self.request_docking(),
            "undock" => {
                self.undock();
                Ok("İstasyondan ayrılındı.".into())
            }
            "refuel" => self.refuel(),
            "repair_hull" => self.repair_hull(),
            "emergency_refuel" => self.emergency_refuel(),
            "accept_mission" => {
                let id = parsed.get("id").and_then(|v| v.as_str()).unwrap_or("");
                self.accept_mission(id)
            }
            "deliver_mission" => {
                let id = parsed.get("id").and_then(|v| v.as_str()).unwrap_or("");
                self.deliver_mission(id)
            }
            "buy_commodity" => {
                let cid = parsed.get("commodity").and_then(|v| v.as_str()).unwrap_or("");
                let amt = parsed.get("amount").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                self.buy_commodity(cid, amt)
            }
            "sell_commodity" => {
                let cid = parsed.get("commodity").and_then(|v| v.as_str()).unwrap_or("");
                let amt = parsed.get("amount").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                self.sell_commodity(cid, amt)
            }
            "buy_upgrade" => {
                let kind = parsed.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                self.buy_upgrade(kind)
            }
            "buy_ship" => {
                let sid = parsed.get("ship_id").and_then(|v| v.as_str()).unwrap_or("");
                self.buy_ship(sid)
            }
            "toggle_mining" => {
                let active = parsed.get("active").and_then(|v| v.as_bool()).unwrap_or(!self.pilot.mining_active);
                self.pilot.mining_active = active;
                Ok(if active { "Maden lazeri devrede." } else { "Maden lazeri kapatıldı." }.into())
            }
            "start_scan" => self.start_scan(),
            "complete_scan" => {
                let bid = parsed.get("body_id").and_then(|v| v.as_str()).unwrap_or("");
                self.complete_scan(bid)
            }
            "deliver_discoveries" => self.deliver_discoveries(),
            "sync_from_server" => {
                self.apply_server_sync(&parsed);
                Ok("Senkronize edildi.".into())
            }
            _ => Err(format!("Bilinmeyen komut: {}", cmd)),
        };

        match res {
            Ok(msg) => format!("{{\"ok\":true,\"message\":{}}}", escape_json(&msg)),
            Err(err) => format!("{{\"ok\":false,\"error\":{}}}", escape_json(&err)),
        }
    }

    pub fn render_frame_json(&self) -> String {
        let sys = match self.universe.system(&self.pilot.system_id) {
            Some(s) => s,
            None => return "{}".into(),
        };
        let warp_stage = self.pilot.autopilot.as_ref().map(|a| a.stage);
        let mining_target_pos = if self.pilot.mining_active {
            self.nearest_mineable_asteroid_idx()
                .and_then(|(i, _)| sys.asteroids.get(i).map(|a| a.pos))
        } else {
            None
        };
        let mut remotes: Vec<RemoteShipRender<'_>> = self
            .economy
            .npcs
            .iter()
            .filter(|n| n.system_id == self.pilot.system_id)
            .map(|n| RemoteShipRender {
                id: n.id.as_str(),
                name: n.name.as_str(),
                kind: "npc",
                ship_name: n.ship_name.as_str(),
                pos: n.pos,
                dir: n.travel_dir(),
                in_sensor_range: self.pilot.pos.dist(n.pos) <= self.pilot.ship.spec().sensor_range,
            })
            .collect();

        for rp in &self.remote_players {
            if rp.system_id == self.pilot.system_id && rp.docked_station_id.is_none() {
                remotes.push(RemoteShipRender {
                    id: rp.pilot_name.as_str(),
                    name: rp.pilot_name.as_str(),
                    kind: "player",
                    ship_name: rp.ship_name.as_str(),
                    pos: rp.pos,
                    dir: Vec3::new(0.0, 0.0, 1.0),
                    in_sensor_range: self.pilot.pos.dist(rp.pos) <= self.pilot.ship.spec().sensor_range,
                });
            }
        }

        let weapon_range = self.pilot.ship.weapon_range();
        let mut raider_renders: Vec<RaiderRender<'_>> = Vec::new();
        for r in &self.raiders {
            if r.system_id == self.pilot.system_id && r.respawn_timer <= 0.0 {
                let d = self.pilot.pos.dist(r.pos);
                remotes.push(RemoteShipRender {
                    id: r.id.as_str(),
                    name: r.name.as_str(),
                    kind: "kragor",
                    ship_name: "Kragor Yırtıcı Kuş",
                    pos: r.pos,
                    dir: r.dir,
                    in_sensor_range: d <= self.pilot.ship.spec().sensor_range,
                });
                raider_renders.push(RaiderRender {
                    id: r.id.as_str(),
                    name: r.name.as_str(),
                    pos: r.pos,
                    hp: r.hp,
                    max_hp: r.max_hp,
                    locked: self.pilot.locked_raider_id.as_deref() == Some(r.id.as_str()),
                    in_range: d <= weapon_range,
                    firing: (r.beam_timer / 0.34).clamp(0.0, 1.0),
                    hit_flash: r.hit_flash.clamp(0.0, 1.0),
                });
            }
        }

        let combat_fx = CombatRenderData {
            raiders: &raider_renders,
            player_beam_target: self.pilot.player_beam_target,
            player_beam_intensity: (self.pilot.player_beam_timer / 0.24).clamp(0.0, 1.0),
            explosion_pos: self.pilot.explosion_pos,
            explosion_progress: if self.pilot.explosion_timer > 0.0 { 1.0 - (self.pilot.explosion_timer / 0.85).clamp(0.0, 1.0) } else { 0.0 },
        };

        build_render_frame_json(
            &self.stars,
            sys,
            self.pilot.pos,
            self.pilot.vel,
            &self.pilot.basis,
            self.pilot.flight_status(),
            self.pilot.warp_intensity,
            warp_stage,
            self.time_sec,
            self.pilot.target_id.as_deref(),
            self.pilot.mining_active && mining_target_pos.is_some(),
            mining_target_pos,
            self.pilot.scan_progress,
            &remotes,
            &combat_fx,
        )
    }

    pub fn state_json(&self) -> String {
        let spec = self.pilot.ship.spec();
        let sys = self.universe.system(&self.pilot.system_id);
        let can_dock_station = if self.pilot.docked_station_id.is_none() {
            sys.and_then(|s| {
                s.stations
                    .iter()
                    .find(|st| self.pilot.pos.dist(st.pos) <= st.dock_radius)
                    .map(|st| st.name.clone())
            })
        } else {
            None
        };
        let can_mine = self.pilot.docked_station_id.is_none()
            && self.pilot.autopilot.is_none()
            && self.nearest_mineable_asteroid_idx().is_some();

        let mut out = String::with_capacity(16384);
        out.push('{');
        out.push_str(&format!(
            "\"pilot_name\":{},\"system_id\":{},\"system_name\":{},\"pos\":[{:.1},{:.1},{:.1}],\"speed\":{:.1},\"max_speed\":{:.1},\"fuel\":{:.1},\"max_fuel\":{:.1},\"warp_range\":{:.1},\"credits\":{},\"ship_id\":{},\"ship_name\":{},\"ship_role\":{},\"cargo_used\":{},\"cargo_cap\":{},\"docked_station_id\":{},\"can_dock_station\":{},\"can_mine\":{},\"mining_active\":{},\"target_id\":{},\"status\":{},\"status_label\":{},\"notice\":{},\"npc_count\":{},",
            escape_json(&self.pilot.pilot_name),
            escape_json(&self.pilot.system_id),
            escape_json(sys.map(|s| s.name.as_str()).unwrap_or("")),
            self.pilot.pos.x,
            self.pilot.pos.y,
            self.pilot.pos.z,
            self.pilot.vel.len(),
            spec.max_speed,
            self.pilot.fuel,
            self.pilot.ship.max_fuel(),
            self.pilot.ship.warp_range(),
            self.pilot.credits,
            escape_json(spec.id),
            escape_json(spec.name),
            escape_json(spec.role),
            self.pilot.cargo_used(),
            self.pilot.ship.cargo_capacity(),
            self.pilot
                .docked_station_id
                .as_deref()
                .map(escape_json)
                .unwrap_or_else(|| "null".into()),
            can_dock_station
                .as_deref()
                .map(escape_json)
                .unwrap_or_else(|| "null".into()),
            if can_mine { "true" } else { "false" },
            if self.pilot.mining_active { "true" } else { "false" },
            self.pilot
                .target_id
                .as_deref()
                .map(escape_json)
                .unwrap_or_else(|| "null".into()),
            escape_json(self.pilot.flight_status().code()),
            escape_json(self.pilot.flight_status().label_tr()),
            escape_json(&self.pilot.last_notice),
            self.economy.npcs.len(),
        ));

        out.push_str(&format!(
            "\"hull\":{:.1},\"max_hull\":{:.1},\"damage_flash\":{:.2},\"hazard_warning\":{},",
            self.pilot.hull,
            self.pilot.ship.max_hull(),
            self.pilot.damage_flash,
            self.pilot
                .hazard_warning
                .as_deref()
                .map(escape_json)
                .unwrap_or_else(|| "null".into()),
        ));

        // Autopilot info
        if let Some(ap) = &self.pilot.autopilot {
            out.push_str(&format!(
                "\"autopilot\":{{\"target_name\":{},\"target_system_id\":{},\"eta_sec\":{:.1},\"stage\":{},\"turbo\":{}}},",
                escape_json(&ap.target_name),
                escape_json(&ap.target_system_id),
                ap.total_eta_sec.max(0.0),
                escape_json(match ap.stage {
                    AutopilotStage::Aligning => "Hizalanıyor",
                    AutopilotStage::WarpCharging => "Warp Yükleniyor",
                    AutopilotStage::WarpTransit => "Warp Sıçraması",
                    AutopilotStage::WarpArrival => "Sisteme Varış",
                    AutopilotStage::Cruising => "Seyir",
                    AutopilotStage::Docking => "Yanaşılıyor",
                }),
                if ap.turbo { "true" } else { "false" },
            ));
        } else {
            out.push_str("\"autopilot\":null,");
        }

        // Cargo hold
        out.push_str("\"cargo\":[");
        let mut cfirst = true;
        for (c, qty) in &self.pilot.cargo {
            if !cfirst {
                out.push(',');
            }
            cfirst = false;
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"amount\":{}}}",
                escape_json(c.id()),
                escape_json(c.name_tr()),
                qty
            ));
        }
        out.push_str("],");

        // Upgrades & Shipyard catalog
        let u = &self.pilot.ship.upgrades;
        out.push_str(&format!(
            "\"upgrades\":{{\"cargo_level\":{},\"cargo_cost\":{},\"fuel_level\":{},\"fuel_cost\":{},\"warp_level\":{},\"warp_cost\":{},\"weapon_level\":{},\"weapon_cost\":{},\"weapon_damage\":{:.0},\"weapon_range\":{:.0},\"max_level\":{}}},",
            u.cargo_level,
            u.cargo_cost().map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            u.fuel_level,
            u.fuel_cost().map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            u.warp_level,
            u.warp_cost().map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            u.weapon_level,
            u.weapon_cost().map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            self.pilot.ship.weapon_damage(),
            self.pilot.ship.weapon_range(),
            ShipUpgrades::MAX_LEVEL,
        ));

        // Combat status & locked Kragor target
        let w_range = self.pilot.ship.weapon_range();
        let alive_in_sys: Vec<&RaiderShip> = self.raiders.iter()
            .filter(|r| r.system_id == self.pilot.system_id && r.respawn_timer <= 0.0)
            .collect();
        let locked_r = self.pilot.locked_raider_id.as_deref().and_then(|lid| {
            alive_in_sys.iter().copied().find(|r| r.id == lid)
        });
        out.push_str(&format!(
            "\"combat\":{{\"auto_lock\":{},\"kills\":{},\"nearby_raiders\":{},\"weapon_damage\":{:.0},\"weapon_range\":{:.0},\"locked\":",
            if self.pilot.auto_lock_enabled { "true" } else { "false" },
            self.pilot.kills_count,
            alive_in_sys.len(),
            self.pilot.ship.weapon_damage(),
            w_range,
        ));
        if let Some(lr) = locked_r {
            let ld = self.pilot.pos.dist(lr.pos);
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"hp\":{:.0},\"max_hp\":{:.0},\"dist\":{:.0},\"in_range\":{}}}",
                escape_json(&lr.id),
                escape_json(&lr.name),
                lr.hp,
                lr.max_hp,
                ld,
                if ld <= w_range { "true" } else { "false" },
            ));
        } else {
            out.push_str("null");
        }
        out.push_str(",\"pending_bounties\":[");
        for (i, (rid, rname, bounty, ..)) in self.pilot.pending_bounties.iter().enumerate() {
            if i > 0 { out.push(','); }
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"bounty\":{}}}",
                escape_json(rid),
                escape_json(rname),
                bounty
            ));
        }
        out.push_str("]},");

        out.push_str("\"owned_ships\":[");
        for (i, sid) in self.pilot.owned_ships.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&escape_json(sid));
        }
        out.push_str("],");

        out.push_str("\"ship_locations\":{");
        for (i, (sid, st_id)) in self.pilot.ship_locations.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("{}:{}", escape_json(sid), escape_json(st_id)));
        }
        out.push_str("},");

        out.push_str("\"ships_catalog\":[");
        for (i, cls) in ShipClass::all().iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let sp = cls.spec();
            let is_active = *cls == self.pilot.ship.class;
            let is_owned = is_active || self.pilot.owned_ships.iter().any(|s| s == sp.id);
            let net_price = if is_owned { 0 } else { sp.price };
            let parked_id: Option<&str> = if is_owned && !is_active {
                Some(
                    self.pilot
                        .ship_locations
                        .get(sp.id)
                        .map(|s| s.as_str())
                        .unwrap_or("merkez_limani"),
                )
            } else {
                None
            };
            let parked_name_json = match parked_id {
                Some(pid) => {
                    let pname = self
                        .universe
                        .find_station(pid)
                        .map(|(_, s)| s.name.as_str())
                        .unwrap_or(pid);
                    escape_json(pname)
                }
                None => "null".into(),
            };
            let parked_id_json = match parked_id {
                Some(pid) => escape_json(pid),
                None => "null".into(),
            };
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"role\":{},\"desc\":{},\"price\":{},\"net_price\":{},\"cargo\":{},\"fuel\":{:.0},\"warp\":{:.1},\"speed\":{:.0},\"hull\":{:.0},\"mining\":{:.2},\"scan\":{:.2},\"active\":{},\"owned\":{},\"parked_station_id\":{},\"parked_station_name\":{}}}",
                escape_json(sp.id),
                escape_json(sp.name),
                escape_json(sp.role),
                escape_json(sp.description),
                sp.price,
                net_price,
                sp.base_cargo,
                sp.base_fuel,
                sp.base_warp_range,
                sp.max_speed,
                sp.base_hull,
                sp.mining_power,
                sp.scan_speed,
                if is_active { "true" } else { "false" },
                if is_owned { "true" } else { "false" },
                parked_id_json,
                parked_name_json
            ));
        }
        out.push_str("],");

        // Active missions
        let write_mission = |out: &mut String, m: &Mission| {
            out.push_str(&format!(
                "{{\"id\":{},\"title\":{},\"kind\":{},\"origin_station_id\":{},\"target_station_id\":{},\"target_system_id\":{},\"target_station_name\":{},\"commodity\":{},\"commodity_name\":{},\"amount\":{},\"reward\":{},\"time_remaining\":{:.0},\"cargo_provided\":{}}}",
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
                if m.cargo_provided { "true" } else { "false" },
            ));
        };
        out.push_str("\"active_missions\":[");
        for (i, m) in self.pilot.active_missions.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            write_mission(&mut out, m);
        }
        out.push_str("],");

        out.push_str("\"board_missions\":[");
        for (i, m) in self.economy.board_missions.iter().filter(|m|
            m.id != economy::FIRST_FLIGHT_JOB
                || self.pilot.docked_station_id.as_deref() == Some(m.origin_station_id.as_str())
        ).enumerate() {
            if i > 0 {
                out.push(',');
            }
            write_mission(&mut out, m);
        }
        out.push_str("],");

        out.push_str(&format!(
            "\"repair_multiplier\":{:.2},",
            self.economy.repair_multiplier
        ));

        // Current docked station market
        out.push_str("\"market\":");
        if let Some(st_id) = &self.pilot.docked_station_id {
            if let Some(market) = self.economy.markets.get(st_id) {
                out.push('[');
                for (i, slot) in market.slots.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!(
                        "{{\"id\":{},\"name\":{},\"stock\":{:.0},\"target_stock\":{:.0},\"buy_price\":{},\"sell_price\":{},\"owned\":{}}}",
                        escape_json(slot.commodity.id()),
                        escape_json(slot.commodity.name_tr()),
                        slot.stock,
                        slot.target_stock,
                        self.economy.effective_buy_price(slot),
                        self.economy.effective_sell_price(slot),
                        self.pilot.cargo_qty(slot.commodity),
                    ));
                }
                out.push_str("],");
            } else {
                out.push_str("null,");
            }
        } else {
            out.push_str("null,");
        }

        // Systems list
        out.push_str("\"systems\":[");
        for (i, s) in self.universe.systems.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let dist_ly = self
                .universe
                .system_distance_ly(&self.pilot.system_id, &s.id)
                .unwrap_or(0.0);
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"name_en\":{},\"subtitle\":{},\"subtitle_en\":{},\"map_x\":{:.2},\"map_y\":{:.2},\"sun_color\":{},\"unlocked\":{},\"distance_ly\":{:.1},\"stations\":[",
                escape_json(&s.id),
                escape_json(&s.name),
                escape_json(&s.name_en),
                escape_json(&s.subtitle),
                escape_json(&s.subtitle_en),
                s.map_x,
                s.map_y,
                escape_json(&s.sun_color),
                if s.unlocked { "true" } else { "false" },
                dist_ly,
            ));
            for (j, st) in s.stations.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                let dist_m = if s.id == self.pilot.system_id {
                    self.pilot.pos.dist(st.pos)
                } else {
                    0.0
                };
                out.push_str(&format!(
                    "{{\"id\":{},\"name\":{},\"name_en\":{},\"x\":{:.0},\"y\":{:.0},\"z\":{:.0},\"dist_m\":{:.0},\"fuel_price\":{},\"has_shipyard\":{},\"has_research\":{},\"under_construction\":{},\"desc\":{}}}",
                    escape_json(&st.id),
                    escape_json(&st.name),
                    st.name_en.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    st.pos.x,
                    st.pos.y,
                    st.pos.z,
                    dist_m,
                    st.fuel_price_per_unit,
                    if st.has_shipyard { "true" } else { "false" },
                    if st.has_research { "true" } else { "false" },
                    st.under_construction,
                    escape_json(&st.description),
                ));
            }
            out.push_str("],\"bodies\":[");
            for (j, b) in s.bodies.iter().enumerate() {
                if j > 0 {
                    out.push(',');
                }
                let dist_m = if s.id == self.pilot.system_id {
                    self.pilot.pos.dist(b.pos)
                } else {
                    0.0
                };
                let bkind = match b.kind {
                    universe::BodyKind::Star => "star",
                    universe::BodyKind::Planet => "planet",
                    universe::BodyKind::Moon => "moon",
                    universe::BodyKind::AsteroidBelt => "asteroid_belt",
                    universe::BodyKind::Anomaly => "anomaly",
                };
                out.push_str(&format!(
                    "{{\"id\":{},\"name\":{},\"name_en\":{},\"kind\":{},\"hidden_from_chart\":{},\"x\":{:.0},\"y\":{:.0},\"z\":{:.0},\"dist_m\":{:.0},\"color\":{},\"desc\":{}}}",
                    escape_json(&b.id),
                    escape_json(&b.name),
                    b.name_en.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
                    escape_json(bkind),
                    b.hidden_from_chart,
                    b.pos.x,
                    b.pos.y,
                    b.pos.z,
                    dist_m,
                    escape_json(&b.color),
                    escape_json(&b.description),
                ));
            }
            out.push_str("]}");
        }
        out.push_str("],");

        // Warp lanes
        out.push_str("\"warp_lanes\":[");
        for (i, l) in self.universe.warp_lanes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"from\":{},\"to\":{},\"distance_ly\":{:.1},\"discovered\":{},\"discovered_by\":{}}}",
                escape_json(&l.id),
                escape_json(&l.from_system),
                escape_json(&l.to_system),
                l.distance_ly,
                if l.discovered { "true" } else { "false" },
                l.discovered_by.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            ));
        }
        out.push_str("],");

        // Exploration stats & scan telemetry
        let estats = compute_exploration_stats(&self.universe, &self.pilot.exploration, &self.shared_exploration);
        let scan_candidate = if self.pilot.docked_station_id.is_none() && self.pilot.autopilot.is_none() {
            self.nearest_scannable_body()
        } else {
            None
        };
        out.push_str(&format!(
            "\"exploration\":{{\"personal_done\":{},\"personal_total\":{},\"personal_pct\":{:.1},\"shared_done\":{},\"shared_total\":{},\"shared_pct\":{:.1},\"total_systems\":{},\"unlocked_systems\":{},\"scan_active\":{},\"scan_progress\":{:.2},\"can_scan_id\":{},\"can_scan_name\":{},\"pending_data\":[",
            estats.personal_done,
            estats.personal_total,
            estats.personal_pct,
            estats.shared_done,
            estats.shared_total,
            estats.shared_pct,
            estats.total_systems,
            estats.unlocked_systems,
            if self.pilot.scan_active { "true" } else { "false" },
            self.pilot.scan_progress,
            scan_candidate.as_ref().map(|(id, _, _)| escape_json(id)).unwrap_or_else(|| "null".into()),
            scan_candidate.as_ref().map(|(_, nm, _)| escape_json(nm)).unwrap_or_else(|| "null".into()),
        ));
        for (i, pd) in self.pilot.exploration.pending_data.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"name\":{},\"kind\":{},\"reward\":{},\"lane_id\":{}}}",
                escape_json(&pd.id),
                escape_json(&pd.name),
                escape_json(&pd.kind),
                pd.reward,
                pd.lane_id.as_deref().map(escape_json).unwrap_or_else(|| "null".into()),
            ));
        }
        out.push_str("],\"visited_systems\":[");
        for (i, s) in self.pilot.exploration.visited_systems.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&escape_json(s));
        }
        out.push_str("],\"scanned_bodies\":[");
        for (i, s) in self.pilot.exploration.scanned_bodies.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&escape_json(s));
        }
        out.push_str("],\"charted_routes\":[");
        for (i, s) in self.pilot.exploration.charted_routes.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&escape_json(s));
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
        out.push_str("]}}");
        out
    }
}

pub fn parse_mission_json(m: &json::Json) -> Option<Mission> {
    let cid = m.get("commodity")?.as_str()?;
    let commodity = Commodity::from_id(cid)?;
    Some(Mission {
        id: m.get("id")?.as_str()?.to_string(),
        title: m.get("title")?.as_str()?.to_string(),
        kind: m.get("kind").and_then(|v| v.as_str()).unwrap_or("kurye").to_string(),
        origin_station_id: m.get("origin_station_id").and_then(|v| v.as_str()).unwrap_or("merkez_limani").to_string(),
        target_station_id: m.get("target_station_id")?.as_str()?.to_string(),
        target_system_id: m.get("target_system_id")?.as_str()?.to_string(),
        target_station_name: m.get("target_station_name")?.as_str()?.to_string(),
        commodity,
        amount: m.get("amount")?.as_u64()? as u32,
        reward: m.get("reward")?.as_i64()?,
        time_remaining: m.get("time_remaining").and_then(|v| v.as_f64()).unwrap_or(300.0),
        age_unclaimed: 0.0,
        cargo_provided: m.get("cargo_provided").and_then(|v| v.as_bool()).unwrap_or(false),
    })
}

/// Shared autopilot & warp state machine — used identically by WASM client AND authoritative server!
pub fn step_autopilot_for_pilot(universe: &Universe, pilot: &mut PilotState, dt: f64) {
    let mut ap = match pilot.autopilot.take() {
        Some(a) => a,
        None => return,
    };

    if let Some(track) = ap.server_track.as_mut() {
        // Server-clock error changes playback speed, never assigns a new pose
        // mid-route. Progress is monotonic under delayed/quantized snapshots.
        track.server_clock += dt;
        let rate = (1.0 + (track.server_clock - track.playhead) * 0.75).clamp(0.70, 1.55);
        track.playhead = (track.playhead + dt * rate).min(track.duration);
        ap.total_eta_sec = (track.duration - track.playhead).max(0.0);
        if let Some(at) = track.point_at(track.playhead) {
            track.offset = track.offset.scale((-4.0*dt).exp());
            let next = at.add(track.offset);
            pilot.vel = next.sub(pilot.pos).scale(1.0/dt);
            pilot.pos = next;
            if pilot.vel.len() > 1.0 {
                let aligned=track.dock_seconds>0. && track.points.len()>=2
                    && (ap.total_eta_sec<=track.dock_seconds || pilot.pos.dist(track.points[track.points.len()-2])<75.);
                let heading=if aligned {Vec3::new(0.,0.,1.)} else {pilot.vel.norm()};
                pilot.basis.steer_toward(heading,pilot.ship.spec().turn_rate*2.4*dt);
            }
            if track.warp && track.playhead < 1.1 {
                ap.stage = AutopilotStage::WarpArrival;
                pilot.warp_intensity = (1.0 - track.playhead/1.1).clamp(0.0,1.0);
            } else {
                pilot.warp_intensity = 0.0;
                ap.stage = if track.station && ap.total_eta_sec <= if track.dock_seconds > 0. { track.dock_seconds } else { 1.3 } {
                    AutopilotStage::Docking
                } else {
                    AutopilotStage::Cruising
                };
            }
        } else {
            // Don't predict a system change before the Worker admits emergence.
            pilot.vel = Vec3::ZERO;
            if track.playhead >= -0.2 {
                ap.stage = AutopilotStage::WarpTransit;
            }
            pilot.warp_intensity = if ap.stage == AutopilotStage::WarpCharging { 0.5 } else { 1.0 };
        }
        pilot.autopilot = Some(ap);
        return;
    }

    // Progressive fuel burn during autopilot & automatic cutoff when fuel runs out!
    if !ap.fuel_paid && ap.fuel_cost > 0.0 {
        let rem_t = ap.total_eta_sec.max(dt);
        let burn = (ap.fuel_cost * (dt / rem_t)).min(ap.fuel_cost);
        ap.fuel_cost = (ap.fuel_cost - burn).max(0.0);
        pilot.fuel = (pilot.fuel - burn).max(0.0);
    }
    if pilot.fuel <= 0.01 {
        pilot.fuel = 0.0;
        pilot.vel = Vec3::ZERO;
        pilot.warp_intensity = 0.0;
        pilot.last_notice = "YAKIT TÜKENDİ! Otopilot otomatik olarak durduruldu. Acil ikmal çağırın.".into();
        return;
    }

    ap.stage_timer += dt;
    ap.total_eta_sec = (ap.total_eta_sec - dt).max(0.0);
    let spec = pilot.ship.spec();
    let needs_warp = ap.target_system_id != pilot.system_id;

    let target_station = if !needs_warp {
        ap.target_station_id.as_deref().and_then(|id| universe.find_station(id)).map(|(_, st)| st)
    } else { None };
    let target_pos_in_current = if !needs_warp {
        if ap.target_station_id.is_some() {
            target_station.map(|st| st.docking_approach_from(pilot.pos))
        } else if let Some(b_id) = &ap.target_body_id {
            universe.find_body(b_id).map(|(_, b)| b.pos)
        } else {
            None
        }
    } else {
        None
    };

    match ap.stage {
        AutopilotStage::Aligning => {
            if let Some(tpos) = target_pos_in_current {
                let dir = tpos.sub(pilot.pos).norm();
                let heading = if target_station.is_some() && pilot.pos.dist(tpos)<75. {
                    Vec3::new(0.,0.,1.)
                } else {dir};
                pilot.basis.steer_toward(heading, spec.turn_rate * 1.8 * dt);
            } else {
                pilot.basis.steer_toward(Vec3::new(0.15, 0.08, 1.0).norm(), spec.turn_rate * 1.6 * dt);
            }
            pilot.vel = pilot.vel.scale((-2.0 * dt).exp());
            pilot.warp_intensity = 0.0;
            if ap.stage_timer >= ap.stage_duration {
                ap.stage_timer = 0.0;
                if needs_warp {
                    ap.stage = AutopilotStage::WarpCharging;
                    ap.stage_duration = 3.0;
                    pilot.last_notice = format!("Warp motoru yükleniyor: {}...", ap.target_name);
                } else {
                    ap.stage = AutopilotStage::Cruising;
                    ap.stage_duration = 0.0;
                    pilot.last_notice = format!("Otopilot seyirde: {}", ap.target_name);
                }
            }
        }
        AutopilotStage::WarpCharging => {
            let p = (ap.stage_timer / ap.stage_duration).clamp(0.0, 1.0);
            pilot.warp_intensity = p * 0.65;
            pilot.vel = pilot.basis.forward.scale(140.0 + p * 320.0);
            pilot.pos = pilot.pos.add(pilot.vel.scale(dt));
            if ap.stage_timer >= ap.stage_duration {
                ap.stage = AutopilotStage::WarpTransit;
                ap.stage_timer = 0.0;
                ap.stage_duration = 3.4;
                pilot.last_notice = format!("WARP SIÇRAMASI: {} rotasında...", ap.target_name);
            }
        }
        AutopilotStage::WarpTransit => {
            pilot.warp_intensity = 1.0;
            pilot.vel = pilot.basis.forward.scale(2400.0);
            if ap.stage_timer >= ap.stage_duration {
                // Multi-hop support: pop next intermediate system or jump directly to target_system_id!
                let next_sys = if !ap.remaining_hops.is_empty() {
                    ap.remaining_hops.remove(0)
                } else {
                    ap.target_system_id.clone()
                };
                pilot.system_id = next_sys.clone();
                pilot.exploration.visited_systems.insert(pilot.system_id.clone());
                let is_final_system = pilot.system_id == ap.target_system_id;
                let (tpos, drop_offset) = if is_final_system {
                    if let Some(st_id) = &ap.target_station_id {
                        universe.find_station(st_id).map(|(_, s)| (s.pos, 1850.0)).unwrap_or((Vec3::new(0.0, 0.0, 2200.0), 1850.0))
                    } else if let Some(b_id) = &ap.target_body_id {
                        universe.find_body(b_id).map(|(_, b)| (b.pos, b.radius + 1850.0)).unwrap_or((Vec3::new(0.0, 0.0, 2200.0), 1850.0))
                    } else {
                        universe
                            .system(&pilot.system_id)
                            .and_then(|s| s.stations.first())
                            .map(|s| (s.pos, 1850.0))
                            .unwrap_or((Vec3::new(0.0, 0.0, 2200.0), 1850.0))
                    }
                } else {
                    universe
                        .system(&pilot.system_id)
                        .and_then(|s| s.stations.first())
                        .map(|s| (s.pos, 1850.0))
                        .unwrap_or((Vec3::new(0.0, 0.0, 2200.0), 1850.0))
                };
                pilot.pos = tpos.add(Vec3::new(0.0, 45.0, -drop_offset));
                pilot.basis = Basis::from_forward(tpos.sub(pilot.pos).norm());
                pilot.vel = pilot.basis.forward.scale(spec.max_speed * 0.9);
                ap.stage = AutopilotStage::WarpArrival;
                ap.stage_timer = 0.0;
                ap.stage_duration = 1.6;
                if is_final_system {
                    pilot.last_notice = format!("Hedef sisteme varıldı: {}", ap.target_name);
                } else {
                    let sys_name = universe.system(&pilot.system_id).map(|s| s.name.as_str()).unwrap_or(&pilot.system_id);
                    pilot.last_notice = format!("Ara geçiş tamamlandı ({}). Sonraki sıçrama hazırlanıyor...", sys_name);
                }
            }
        }
        AutopilotStage::WarpArrival => {
            let p = (ap.stage_timer / ap.stage_duration).clamp(0.0, 1.0);
            pilot.warp_intensity = (1.0 - p).max(0.0);
            if let Some(tpos) = target_pos_in_current {
                pilot.basis.steer_toward(tpos.sub(pilot.pos).norm(), spec.turn_rate * 2.0 * dt);
            }
            pilot.pos = pilot.pos.add(pilot.vel.scale(dt));
            if ap.stage_timer >= ap.stage_duration {
                pilot.warp_intensity = 0.0;
                if pilot.system_id != ap.target_system_id {
                    // Continue multi-hop chain automatically!
                    ap.stage = AutopilotStage::Aligning;
                    ap.stage_timer = 0.0;
                    ap.stage_duration = 1.4;
                } else if ap.target_station_id.is_some() || ap.target_body_id.is_some() {
                    ap.stage = AutopilotStage::Cruising;
                    ap.stage_timer = 0.0;
                } else {
                    pilot.vel = Vec3::ZERO;
                    pilot.last_notice = format!("{} sistemine ulaşıldı.", ap.target_name);
                    return;
                }
            }
        }
        AutopilotStage::Cruising => {
            let turbo_active = ap.turbo && pilot.fuel > 0.5;
            if ap.turbo && !turbo_active {
                ap.turbo = false;
                pilot.last_notice = "Yakıt azaldı — otopilot turbo kapatıldı.".into();
            }
            pilot.warp_intensity = 0.0;
            let tpos = match target_pos_in_current {
                Some(p) => p,
                None => {
                    pilot.vel = Vec3::ZERO;
                    return;
                }
            };
            let delta = tpos.sub(pilot.pos);
            let dist = delta.len();
            let dir = delta.norm();

            // Smooth 3D spherical obstacle avoidance so autopilot arcs around Stars, Planets & Moons instead of flying through them!
            let mut steer_dir = dir;
            if let Some(cur_sys) = universe.system(&pilot.system_id) {
                let mut avoid = Vec3::ZERO;
                for body in &cur_sys.bodies {
                    if !matches!(body.kind, universe::BodyKind::Star | universe::BodyKind::Planet | universe::BodyKind::Moon) {
                        continue;
                    }
                    let is_target_body = ap.target_body_id.as_deref() == Some(body.id.as_str());
                    if is_target_body {
                        // Target body has its own safe stop_dist outside the atmosphere; never push away from it!
                        continue;
                    }
                    let pad = match body.kind {
                        universe::BodyKind::Star => 1700.0,
                        _ => 850.0,
                    };
                    let clear_r = body.radius + pad;
                    let to_body = body.pos.sub(pilot.pos);
                    let dist_to_body = to_body.len();
                    let proj = to_body.dot(dir);

                    // Ignore bodies behind us (unless we're already inside their safety shell) or beyond the target
                    if dist_to_body < clear_r * 1.15 {
                        let away = pilot.pos.sub(body.pos);
                        let away_dir = if away.len() > 1.0 { away.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
                        let strength = ((clear_r * 1.15 - dist_to_body) / (clear_r * 0.45)).clamp(0.4, 2.2);
                        avoid = avoid.add(away_dir.scale(strength));
                    } else if proj > 0.0 && proj < dist && proj < clear_r * 4.5 {
                        let closest = pilot.pos.add(dir.scale(proj));
                        let perp = closest.sub(body.pos);
                        let perp_len = perp.len();
                        if perp_len < clear_r {
                            let away_dir = if perp_len > 1.0 {
                                perp.norm()
                            } else {
                                // Dead-center collision course: deflect smoothly upward/sideways perpendicular to dir
                                let up = if dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                                dir.cross(up).norm()
                            };
                            let proximity = (1.0 - (proj / (clear_r * 4.5))).clamp(0.25, 1.0);
                            let penetration = ((clear_r - perp_len) / clear_r).clamp(0.2, 1.0);
                            avoid = avoid.add(away_dir.scale(1.65 * proximity * (0.45 + penetration)));
                        }
                    }
                }
                if avoid.len() > 0.001 {
                    let combined = dir.add(avoid);
                    if combined.len() > 0.15 {
                        steer_dir = combined.norm();
                    } else {
                        let up = if dir.y.abs() < 0.9 { Vec3::new(0.0, 1.0, 0.0) } else { Vec3::new(1.0, 0.0, 0.0) };
                        steer_dir = dir.cross(up).norm();
                    }
                }
            }

            if let Some(st) = target_station {
                let off = pilot.pos.sub(st.pos);
                let clearance = st.radius * 1.38 + 70.;
                let closest = pilot.pos.add(dir.scale(st.pos.sub(pilot.pos).dot(dir).clamp(0.,dist)));
                if !st.in_docking_approach_lane(pilot.pos) && closest.dist(st.pos) < clearance && dist > 12. {
                    // Move around the shell on our current side, toward the
                    // entrance-facing hemisphere, instead of steering through it.
                    let lateral = Vec3::new(off.x, off.y, 0.);
                    let lateral = if lateral.len() < 1. { Vec3::new(1.,0.,0.) } else { lateral.norm() };
                    let waypoint = st.pos.add(lateral.scale(clearance+100.))
                        .add(Vec3::new(0.,0., (off.z - 220.).max(-clearance-100.)));
                    steer_dir = waypoint.sub(pilot.pos).norm();
                }
            }
            let heading=if target_station.is_some() && dist<75. {
                Vec3::new(0.,0.,1.)
            } else {steer_dir};
            pilot.basis.steer_toward(heading, spec.turn_rate * 2.4 * dt);

            let stop_dist = if ap.target_station_id.is_some() {
                10.0
            } else if let Some(b_id) = &ap.target_body_id {
                universe
                    .find_body(b_id)
                    .map(|(_, b)| b.radius + if b.kind == universe::BodyKind::Star { 1600.0 } else { 950.0 })
                    .unwrap_or(680.0)
            } else {
                680.0
            };

            if dist <= stop_dist {
                if ap.target_station_id.is_some() {
                    ap.stage = AutopilotStage::Docking;
                    ap.stage_timer = 0.0;
                    ap.stage_duration = target_station.map_or(4., |st| (pilot.pos.dist(st.docking_port().berth)/130.).ceil().max(4.));
                    ap.total_eta_sec = ap.stage_duration;
                    pilot.vel = Vec3::ZERO;
                    ap.turbo = false;
                    pilot.last_notice = format!("{} istasyonuna yanaşılıyor...", ap.target_name);
                } else {
                    pilot.vel = Vec3::ZERO;
                    pilot.last_notice = format!("{} hedefine ulaşıldı.", ap.target_name);
                    return;
                }
            } else {
                let speed_mult = if turbo_active { 2.2 } else { 1.0 };
                let cruise_speed = if target_station.is_some() {
                    (spec.max_speed * 1.15 * speed_mult).min((dist * 1.2).max(24.))
                } else {
                    (spec.max_speed * 1.15 * speed_mult).min((dist - stop_dist + 180.0) * 1.15).max(95.)
                };
                let desired_vel = steer_dir.scale(cruise_speed);
                pilot.vel = pilot.vel.lerp(desired_vel, (dt * 3.5).min(1.0));
                pilot.pos = pilot.pos.add(pilot.vel.scale(dt));
                if let Some(st) = target_station {
                    let off = pilot.pos.sub(st.pos);
                    let shell = st.radius * 1.38 + 45.;
                    if !st.in_docking_approach_lane(pilot.pos) && off.len() < shell {
                        pilot.pos = st.pos.add(off.norm().scale(shell));
                    }
                }
                if turbo_active {
                    pilot.fuel = (pilot.fuel - 0.35 * dt).max(0.0);
                }
                let eff_speed = (spec.max_speed * 1.15 * speed_mult).max(95.0);
                ap.total_eta_sec = ((dist - stop_dist).max(0.0) / eff_speed)
                    + target_station.map_or(0.,|st| (st.docking_port().approach.dist(st.docking_port().berth)/130.).ceil().max(4.));

                // Hard safety shell so the ship can never clip inside a star or planet surface
                if let Some(cur_sys) = universe.system(&pilot.system_id) {
                    for body in &cur_sys.bodies {
                        if !matches!(body.kind, universe::BodyKind::Star | universe::BodyKind::Planet | universe::BodyKind::Moon) {
                            continue;
                        }
                        let min_r = body.radius + if body.kind == universe::BodyKind::Star { 900.0 } else { 380.0 };
                        let off = pilot.pos.sub(body.pos);
                        let d = off.len();
                        if d < min_r {
                            let n = if d > 1.0 { off.norm() } else { Vec3::new(0.0, 1.0, 0.0) };
                            pilot.pos = body.pos.add(n.scale(min_r));
                        }
                    }
                }
            }
        }
        AutopilotStage::Docking => {
            pilot.warp_intensity = 0.0;
            if let Some(st) = target_station {
                let port = st.docking_port();
                // Advance monotonically through the lane, easing to zero speed
                // at touchdown. Keep facing forward even during descent.
                let prev = ((ap.stage_timer-dt)/ap.stage_duration).clamp(0.,1.);
                let t = (ap.stage_timer/ap.stage_duration).clamp(0.,1.);
                let remaining = (1.-prev).powf(1.6);
                let frac = if remaining>1e-9 { 1.-(1.-t).powf(1.6)/remaining } else { 1. };
                let next = pilot.pos.lerp(port.berth,frac);
                pilot.basis.steer_toward(Vec3::new(0.,0.,1.), spec.turn_rate * 2.4 * dt);
                pilot.vel = next.sub(pilot.pos).scale(1./dt);
                pilot.pos = next;
                ap.total_eta_sec = (ap.stage_duration-ap.stage_timer).max(0.);
            } else {
                pilot.vel = Vec3::ZERO;
                return;
            }
            if ap.stage_timer >= ap.stage_duration {
                pilot.docked_station_id = ap.target_station_id.clone();
                pilot.vel = Vec3::ZERO;
                pilot.last_notice = format!("{} istasyonuna başarıyla yanaşıldı.", ap.target_name);
                return;
            }
        }
    }

    pilot.autopilot = Some(ap);
}

/// Returns the name of the first solid celestial body (star/planet/moon) or station
/// intersecting the line segment `a -> b`, blocking weapon line of sight.
fn segment_blocked(sys: &universe::StarSystem, a: Vec3, b: Vec3) -> Option<String> {
    let ab = b.sub(a);
    let len_sq = ab.dot(ab);
    if len_sq < 1.0 {
        return None;
    }
    let hits = |center: Vec3, radius: f64| -> bool {
        let t = (center.sub(a).dot(ab) / len_sq).clamp(0.0, 1.0);
        let closest = a.add(ab.scale(t));
        closest.dist(center) < radius
    };
    for body in &sys.bodies {
        if matches!(
            body.kind,
            universe::BodyKind::Star | universe::BodyKind::Planet | universe::BodyKind::Moon
        ) && hits(body.pos, body.radius)
        {
            return Some(body.name.clone());
        }
    }
    for st in &sys.stations {
        if hits(st.pos, st.radius) {
            return Some(st.name.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ship_loss_is_one_shot_and_guest_gets_existing_tow_penalty() {
        let mut sim = Simulation::new();
        let cargo = sim.pilot.cargo.clone();
        sim.pilot.hull = 2.;
        sim.apply_hull_damage(12., "lethal".into());
        assert_eq!(sim.ship_loss_epoch, 1);
        assert_eq!(sim.pilot.docked_station_id.as_deref(), Some("merkez_limani"));
        assert_eq!(sim.pilot.credits, 950);
        assert_eq!(sim.pilot.hull, (sim.pilot.ship.max_hull()*0.35).round().max(25.));
        assert_eq!(sim.pilot.cargo, cargo);
        sim.set_input(1.,0.,0.,0.,0.);
        sim.step(0.05);
        assert!(sim.pilot.docked_station_id.is_some(), "held thrust cannot bypass the loss screen");
        sim.apply_hull_damage(999., "second hit in same frame".into());
        assert_eq!(sim.ship_loss_epoch, 1);
        assert_eq!(sim.pilot.credits, 950);
    }

    #[test]
    fn authenticated_ship_stays_dead_until_authoritative_rescue() {
        let mut sim = Simulation::new();
        sim.online_cargo = true;
        sim.pilot.hull = 3.;
        let pos = sim.pilot.pos;
        sim.apply_hull_damage(10., "lethal".into());
        assert_eq!(sim.ship_loss_epoch, 1);
        assert!(sim.awaiting_online_rescue);
        assert_eq!(sim.pilot.hull, 0.);
        assert_eq!(sim.pilot.credits, 1200);
        assert!(sim.pilot.docked_station_id.is_none());
        sim.set_input(1.,1.,1.,1.,1.);
        for _ in 0..15 { sim.step(0.25); }
        assert_eq!(sim.pilot.pos, pos);
        assert_eq!(sim.pilot.hull, 0.);
        assert_eq!(sim.ship_loss_epoch, 1);
        sim.handle_command_json(r#"{"cmd":"sync_from_server","force_pose":true,"pilot":{"system_id":"merkez","pos":[0,0,2200],"credits":950,"hull":35,"docked_station_id":"merkez_limani","autopilot":null}}"#);
        sim.complete_online_rescue();
        assert!(!sim.awaiting_online_rescue);
        assert_eq!(sim.pilot.docked_station_id.as_deref(),Some("merkez_limani"));
        assert_eq!(sim.pilot.credits,950);
        assert_eq!(sim.pilot.hull,35.);
        assert_eq!(sim.ship_loss_epoch,1);
    }


    fn flight_sync(id: &str, system: &str, stage: &str, now: f64, pose: Vec3, force: bool, approach: bool) -> String {
        let points = if approach { "[[0,0,0],[0,0,6000],[6000,0,6000]]" } else { "[]" };
        let warp = id == "warp";
        format!(r#"{{"cmd":"sync_from_server","force_pose":{force},"pilot":{{"system_id":"{system}","pos":[{},{},{}],"autopilot":{{"target_system_id":"kusak","stage_code":"{stage}","eta_sec":30,"track":{{"id":"{id}","elapsed":{now},"duration":30,"points":{points},"station":true,"warp":{warp}}}}}}}}}"#,
            pose.x,pose.y,pose.z)
    }

    #[test]
    fn authoritative_flight_corrects_a_delayed_snapshot_without_teleporting() {
        let mut sim = Simulation::new();
        sim.handle_command_json(&flight_sync("cruise","kusak","cruising",0.0,Vec3::ZERO,true,true));
        for _ in 0..30 { sim.step(0.05); }
        let before = sim.pilot.pos;
        assert!((before.z - 605.0).abs() < 30.0, "{before:?}");
        // Deliberately push the authoritative pose >2.5 km ahead; an old sync
        // snapped immediately and the client could then snap back next tick.
        sim.handle_command_json(&flight_sync("cruise","kusak","cruising",10.0,Vec3::new(0.,0.,4000.),false,true));
        assert_eq!(sim.pilot.pos,before);
        for _ in 0..36 {
            let previous = sim.pilot.pos;
            sim.step(0.05);
            assert!(sim.pilot.pos.z >= previous.z);
            assert!(sim.pilot.pos.dist(previous) <= 31.1);
        }
        let past = sim.pilot.pos;
        sim.handle_command_json(&flight_sync("cruise","kusak","cruising",1.0,Vec3::new(0.,0.,400.),true,true));
        sim.step(0.05);
        assert!(sim.pilot.pos.z > past.z);
        assert!(sim.pilot.pos.dist(past) <= 31.1);
    }

    #[test]
    fn repeated_warp_packets_never_fake_emergence_or_erase_destination_approach() {
        let mut sim = Simulation::new();
        let initial = sim.pilot.pos;
        sim.handle_command_json(&flight_sync("warp","merkez","warp_charging",-6.0,initial,true,false));
        for i in 0..4 {
            sim.handle_command_json(&flight_sync("warp","merkez","warp_transit",-4.0+i as f64,initial,false,false));
            for _ in 0..20 { sim.step(0.05); }
            assert_eq!(sim.pilot.system_id,"merkez");
            assert_eq!(sim.pilot.pos,initial);
        }
        sim.handle_command_json(&flight_sync("warp","kusak","warp_arrival",0.2,Vec3::new(0.,0.,80.),false,true));
        assert_eq!(sim.pilot.system_id,"kusak");
        assert_eq!(sim.pilot.autopilot.as_ref().unwrap().stage,AutopilotStage::WarpArrival);
        for _ in 0..26 { sim.step(0.05); }
        assert_eq!(sim.pilot.autopilot.as_ref().unwrap().stage,AutopilotStage::Cruising);
        assert!(sim.pilot.pos.z > 500.0 && sim.pilot.pos.z < 650.0);
        assert!(sim.pilot.docked_station_id.is_none());
    }

    #[test]
    fn only_surveyed_live_kragor_bases_enter_the_renderer() {
        let mut sim = Simulation::new();
        sim.handle_command_json(r#"{"cmd":"sync_from_server","kragor_campaign":{"systems":[{"system_id":"sinir","bases":[
          {"state":"constructing"},{"id":"active","state":"active","pos":[10,15,1200]},
          {"id":"dead","state":"destroyed","pos":[0,0,1300]},{"id":"build","state":"constructing","pos":[15,0,2100]}
        ]},{"system_id":"merkez","bases":[{"id":"safe","state":"active","pos":[10,0,1500]}]}]}}"#);
        assert_eq!(sim.kragor_bases.len(), 2);
        assert!(!sim.kragor_bases[0].constructing);
        assert!(sim.kragor_bases[1].constructing);
        assert_eq!(sim.kragor_bases[0].pos, Vec3::new(10., 15., 1200.));
        assert!(sim.universe.systems.iter().all(|s| !s.stations.iter().any(|st| st.pos == Vec3::new(10., 15., 1200.))));
        sim.handle_command_json(r#"{"cmd":"sync_from_server","kragor_campaign":{"systems":[]}}"#);
        assert!(sim.kragor_bases.is_empty());
    }

    #[test]
    fn surveyed_base_after_eight_campaign_systems_is_not_dropped() {
        let mut sim = Simulation::new();
        let mut groups = (0..10).map(|i| format!(r#"{{"system_id":"remote_{i}","bases":[{{"id":"unscanned_{i}","state":"active"}}]}}"#)).collect::<Vec<_>>();
        groups.push(r#"{"system_id":"sinir","bases":[{"id":"known","state":"active","surveyed":true,"pos":[1,2,3]}]}"#.into());
        let payload = format!(r#"{{"cmd":"sync_from_server","kragor_campaign":{{"systems":[{}]}}}}"#, groups.join(","));
        sim.handle_command_json(&payload);
        assert_eq!(sim.kragor_bases.len(), 1);
        assert_eq!(sim.kragor_bases[0].id, "known");
        assert_eq!(sim.kragor_bases[0].pos, Vec3::new(1.,2.,3.));
    }

    #[test]
    fn surveyed_base_guards_fight_reinforce_and_leave_when_it_falls() {
        let mut sim = Simulation::new();
        sim.pilot.system_id = "sinir".into();
        sim.pilot.docked_station_id = None;
        sim.pilot.pos = Vec3::ZERO;
        sim.kragor_zones_from_server = true;
        let sys = sim.universe.systems.iter_mut().find(|sys| sys.id == "sinir").unwrap();
        sys.bodies.clear();
        sys.stations.clear();
        let base_pos = sim.pilot.basis.forward.scale(1100.);
        let update = |count| format!(
            r#"{{"kragor_campaign":{{"systems":[{{"system_id":"sinir","bases":[{{"id":"fixture","state":"active","guard_count":{count},"pos":[{},{},{}]}}]}}]}}}}"#,
            base_pos.x, base_pos.y, base_pos.z);
        sim.apply_server_sync(&parse_json(&update(12)).unwrap());
        assert_eq!(sim.aimed_kragor_base().unwrap().id, "fixture");
        sim.step_raiders(0.01);
        assert_eq!(sim.raiders.len(), 5, "no more than five guards");
        sim.apply_server_sync(&parse_json("{}").unwrap());
        let first = sim.raiders[0].id.clone();
        sim.raiders[0].pos = sim.pilot.basis.forward.scale(400.);
        sim.raiders[0].hp = 1.;
        sim.raiders[0].shield = 0.;
        sim.raiders[0].fire_cd = 0.;
        sim.step_raiders(0.01);
        assert!(sim.shield < combat::MAX_SHIELD, "guards defend the base");
        assert!(sim.aimed_kragor_base().is_none(), "ship in front takes the shot");
        sim.fire_weapon().unwrap();
        assert_eq!(sim.raiders[0].hp, 0.);
        assert!(sim.raiders[0].respawn_timer >= 22.);
        assert!(sim.pilot.pending_bounties.is_empty() && sim.drops.is_empty());
        sim.apply_server_sync(&parse_json(&update(5)).unwrap());
        sim.step_raiders(0.1);
        assert_eq!(sim.raiders[0].hp, 0., "server polling does not revive a downed guard");
        sim.step_raiders(29.);
        assert_eq!(sim.raiders[0].id, first);
        assert!(sim.raiders[0].hp > 0.);
        sim.apply_server_sync(&parse_json(&update(2)).unwrap());
        sim.step_raiders(0.01);
        assert_eq!(sim.raiders.len(), 2, "a changed defense limit removes excess patrols");
        sim.apply_server_sync(&parse_json(r#"{"kragor_campaign":{"systems":[]}}"#).unwrap());
        sim.step_raiders(0.01);
        assert!(sim.raiders.is_empty());
    }

    #[test]
    fn local_traffic_detours_around_worlds_in_base_and_dynamic_systems() {
        let mut sim = Simulation::new();
        sim.apply_server_sync(&parse_json(r#"{
            "dynamic_systems":[{"id":"traffic_fixture","bodies":[
                {"id":"traffic_world","kind":"planet","pos":[0,0,0],"radius":2400},
                {"id":"traffic_moon","kind":"moon","pos":[-4500,0,0],"radius":460}
            ]}],
            "dynamic_stations":[
                {"id":"a_traffic","system_id":"traffic_fixture","pos":[-5100,0,0]},
                {"id":"b_traffic","system_id":"traffic_fixture","pos":[5300,0,0]}
            ],
            "kragor_zones":[{"system_id":"traffic_fixture","count":3,"hp":100,"bounty":350}]
        }"#).unwrap());
        let mut economy = EconomyState::new(&sim.universe);
        let systems = ["merkez", "kusak", "sinir", "karanlik_kusak", "traffic_fixture"];
        for system in systems {
            economy.ensure_ambient_convoys(&sim.universe, system);
            let sys = sim.universe.system(system).unwrap();
            let contacts: Vec<_> = economy.npcs.iter().filter(|n| n.system_id == system).collect();
            assert_eq!(contacts.len(), 2, "{system} should still have both ambient convoys");
            assert!(contacts.iter().all(|n| traffic::point_clear(sys, n.pos, traffic::CLEARANCE)), "{system}");
        }
        let fixture = sim.universe.system("traffic_fixture").unwrap();
        let contact = economy.npcs.iter().find(|n| n.system_id == fixture.id).unwrap();
        assert!(!traffic::segment_clear(fixture, contact.origin_pos, contact.target_pos, traffic::CLEARANCE),
            "fixture must actually exercise an obstructed straight route");
        assert!(contact.local_waypoints.len() > 1, "detour should have at least one intermediate waypoint");
        let initial = contact.pos;
        let initial_target = contact.target_pos;
        let id = contact.id.clone();
        let mut turned = false;
        for _ in 0..1400 {
            let old: BTreeMap<_,_> = economy.npcs.iter().map(|n| (n.id.clone(),n.pos)).collect();
            economy.step(&sim.universe, 0.25);
            for npc in &economy.npcs {
                let sys = sim.universe.system(&npc.system_id).unwrap();
                assert!(traffic::point_clear(sys, npc.pos, traffic::CLEARANCE), "{}", npc.id);
                if let Some(before) = old.get(&npc.id) {
                    assert!(traffic::segment_clear(sys, *before, npc.pos, traffic::CLEARANCE), "{}",npc.id);
                }
                if npc.id == id && npc.target_pos != initial_target { turned = true; }
            }
        }
        let after = economy.npcs.iter().find(|n| n.id == id).unwrap();
        assert!(after.pos.dist(initial) > 100., "NPCs must continue moving");
        assert!(turned, "ambient traffic should reach the other port, not simply stop at the obstruction");
    }

    #[test]
    fn kragor_spawn_patrol_chase_and_respawn_clear_solid_bodies() {
        let mut sim = Simulation::new();
        sim.apply_server_sync(&parse_json(r#"{
            "dynamic_systems":[{"id":"kragor_fixture","bodies":[
                {"id":"kragor_world","kind":"planet","pos":[5200,0,2750],"radius":2500}
            ]}],
            "dynamic_stations":[{"id":"kragor_station","system_id":"kragor_fixture","pos":[0,0,0]}],
            "kragor_zones":[{"system_id":"kusak","count":5,"hp":100,"bounty":350},
                {"system_id":"kragor_fixture","count":5,"hp":100,"bounty":350}]
        }"#).unwrap());
        for system in ["kusak","kragor_fixture"] {
            sim.pilot.system_id = system.into();
            sim.ensure_raiders_for_system(system);
            let sys = sim.universe.system(system).unwrap();
            assert_eq!(sim.raiders.iter().filter(|r| r.system_id == system).count(), 5);
            assert!(sim.raiders.iter().filter(|r| r.system_id == system).all(|r|
                traffic::point_clear(sys, r.home_pos, traffic::CLEARANCE)
                && traffic::point_clear(sys, r.pos, traffic::CLEARANCE)), "{system}");
        }
        sim.pilot.system_id = "kragor_fixture".into();
        sim.pilot.pos = Vec3::new(50000.,0.,50000.);
        sim.pilot.docked_station_id = None;
        // Near-surface guard fixture forces both a close patrol and player orbit
        // against the planet; its safe home must survive respawn.
        sim.apply_server_sync(&parse_json(r#"{"kragor_campaign":{"systems":[{
            "system_id":"kragor_fixture","bases":[{"id":"near_world","state":"active","guard_count":5,"pos":[5200,0,-100]}]
        }]}}"#).unwrap());
        let center = Vec3::new(5200.,0.,2750.);
        let mut previous = BTreeMap::new();
        let mut chased = false;
        let mut moved_during_chase = false;
        // Isolate motion from player rescue when a large scripted guard group
        // attacks repeatedly; separate existing combat tests verify damage.
        for r in &mut sim.raiders { r.fire_cd = 1000.; }
        for step in 0..900 {
            if step == 300 { sim.pilot.pos = center.add(Vec3::new(0.,0.,-2800.)); }
            if step == 650 { sim.pilot.pos = Vec3::new(50000.,0.,50000.); }
            sim.step_raiders(0.1);
            let sys = sim.universe.system("kragor_fixture").unwrap();
            for r in sim.raiders.iter().filter(|r| r.system_id == sys.id) {
                assert!(traffic::point_clear(sys, r.pos, traffic::CLEARANCE), "tick {step}: {}", r.id);
                chased |= r.aggro;
                if let Some(old) = previous.insert(r.id.clone(),r.pos) {
                    assert!(traffic::segment_clear(sys, old, r.pos, traffic::CLEARANCE), "tick {step}: {}",r.id);
                    moved_during_chase |= r.aggro && old.dist(r.pos) > 0.1;
                }
            }
        }
        assert!(chased && moved_during_chase, "guards must still engage and move instead of being hidden or frozen");
        let index = sim.raiders.iter().position(|r| r.guard_base.is_some()).unwrap();
        sim.raiders[index].respawn_timer = 0.01;
        sim.raiders[index].hp = 0.;
        sim.step_raiders(0.02);
        let r = &sim.raiders[index];
        assert_eq!(r.pos, r.home_pos);
        assert!(traffic::point_clear(sim.universe.system("kragor_fixture").unwrap(),r.pos,traffic::CLEARANCE));
    }

    #[test]
    fn synchronized_orbit_keeps_authoritative_pose_and_does_not_enter_new_world() {
        let mut sim = Simulation::new();
        let payload = r#"{"dynamic_systems":[{"id":"orbit_fixture","bodies":[
            {"id":"orb_world","kind":"planet","pos":[0,0,0],"radius":2400}
        ]}], "dynamic_stations":[{"id":"orb_port","system_id":"orbit_fixture","pos":[-4000,0,0]}],
        "npc_convoys":[{"id":"uni_npc_fixture","system_id":"orbit_fixture","raid_key":"fixture:1",
        "orbit":{"center":[0,0,0],"radius":5200,"phase":0,"angular_speed":0.03}}]}"#;
        sim.apply_server_sync(&parse_json(payload).unwrap());
        let npc = sim.economy.npcs.iter().find(|n| n.id == "uni_npc_fixture").unwrap();
        assert_eq!(npc.pos, Vec3::new(5200.,0.,0.));
        sim.economy.step(&sim.universe, 0.2);
        let npc = sim.economy.npcs.iter().find(|n| n.id == "uni_npc_fixture").unwrap();
        assert!((npc.pos.dist(Vec3::ZERO)-5200.).abs()<1e-6);
        // A new invalid snapshot must not replace the real server track with
        // a locally invented position eligible for a raid.
        sim.apply_server_sync(&parse_json(&payload.replace("5200","2500")).unwrap());
        assert!(sim.economy.npcs.iter().all(|n| n.id != "uni_npc_fixture"));
    }

    #[test]
    fn confirmed_convoy_disabling_emits_only_one_cosmetic_blast() {
        let mut sim = Simulation::new();
        let alive = r#"{"dynamic_systems":[{"id":"fx_fixture","bodies":[]}],
          "dynamic_stations":[{"id":"fx_station","system_id":"fx_fixture","pos":[-4000,0,0]}],
          "npc_convoys":[{"id":"uni_npc_fx","system_id":"fx_fixture","raid_key":"fixture:1",
          "orbit":{"center":[0,0,0],"radius":5200,"phase":0,"angular_speed":0.03}}]}"#;
        let disabled = alive.replace(r#""raid_key":"fixture:1","#,
            r#""raid_key":"fixture:1","raided":true,"disabled":true,"#);
        let surrendered = alive.replace(r#""raid_key":"fixture:1","#,
            r#""raid_key":"fixture:1","raided":true,"disabled":false,"#);
        sim.apply_server_sync(&parse_json(alive).unwrap());
        sim.pilot.system_id = "fx_fixture".into();
        sim.pilot.pos = Vec3::new(4800.,0.,0.);
        sim.pilot.docked_station_id = None;
        let credits = sim.pilot.credits;
        let cargo = sim.pilot.cargo.clone();
        let events = sim.combat_events;
        sim.apply_server_sync(&parse_json(&surrendered).unwrap());
        let position = sim.economy.npcs.iter().find(|n| n.id=="uni_npc_fx").unwrap().pos;
        assert!(sim.pilot.explosion_pos.is_none(), "surrender does not destroy a convoy");
        sim.apply_server_sync(&parse_json(&disabled).unwrap());
        assert_eq!(sim.pilot.explosion_pos, Some(position));
        assert_eq!(sim.pilot.explosion_timer, 0.85);
        assert!(sim.economy.npcs.iter().all(|n| n.id!="uni_npc_fx"));
        assert_eq!(sim.pilot.credits,credits);
        assert_eq!(sim.pilot.cargo,cargo);
        assert_eq!(sim.combat_events,[events[0],events[1],events[2].wrapping_add(1)]);
        // Repeated sync, plus an out-of-order older visible snapshot, cannot
        // replay one dispatch's blast. A new dispatch has its own key.
        sim.pilot.explosion_pos = None;
        sim.pilot.explosion_timer = 0.;
        for payload in [disabled.as_str(), alive, disabled.as_str()] {
            sim.apply_server_sync(&parse_json(payload).unwrap());
            assert!(sim.pilot.explosion_pos.is_none());
            assert_eq!(sim.combat_events[2],events[2].wrapping_add(1));
        }
        sim.apply_server_sync(&parse_json(&alive.replace("fixture:1","fixture:2")).unwrap());
        sim.apply_server_sync(&parse_json(&disabled.replace("fixture:1","fixture:2")).unwrap());
        assert!(sim.pilot.explosion_pos.is_some());
    }

    #[test]
    fn new_fleet_ships_can_be_bought_parked_and_switched_locally() {
        assert_eq!(ShipClass::all().len(), 7);
        let premium_tail: Vec<_> = ShipClass::all()[3..]
            .iter()
            .map(|ship| ship.spec().id)
            .collect();
        assert_eq!(premium_tail, ["poyraz", "siper", "atlas", "kesif"]);
        for (id, price, cargo_cap, fuel, hull) in [
            ("poyraz", 9_500, 23, 145., 82.),
            ("siper", 16_500, 63, 245., 280.),
            ("atlas", 21_000, 124, 225., 245.),
            ("kesif", 36_000, 32, 260., 150.),
        ] {
            let mut s = Simulation::new();
            s.pilot.docked_station_id = Some("merkez_limani".into());
            s.pilot.credits = 50_000;
            s.pilot.ship.upgrades.cargo_level = 1;
            s.pilot.ship.upgrades.fuel_level = 1;
            s.buy_ship(id).unwrap();
            assert_eq!(s.pilot.ship.spec().id, id);
            assert_eq!(s.pilot.ship.cargo_capacity(), cargo_cap);
            assert_eq!(s.pilot.credits, 50_000 - price);
            assert_eq!(s.pilot.fuel, fuel);
            assert_eq!(s.pilot.hull, hull);
            assert_eq!(s.pilot.ship_locations["mekik"], "merkez_limani");
            assert!(s.buy_ship(id).is_err());
            s.buy_ship("mekik").unwrap();
            assert_eq!(s.pilot.ship_locations[id], "merkez_limani");
            assert_eq!(s.pilot.hull, hull.min(100.));
            s.buy_ship(id).unwrap();
            assert_eq!(s.pilot.credits, 50_000 - price);
            assert!(!s.pilot.ship_locations.contains_key(id));
        }
    }

    #[test]
    fn discovery_sync_uses_universea_sky() {
        use universe::Sky;
        let mut sim = Simulation::new();
        for (kind, expected) in [
            ("aurora", Sky::Aurora),
            ("meteor_shower", Sky::MeteorShower),
            ("nebula", Sky::Nebula),
            ("comet", Sky::Comet),
            ("clear", Sky::Clear),
            ("unknown", Sky::Clear),
        ] {
            let payload = r#"{"dynamic_systems":[{"id":"new_sector","sky_type":"TYPE"}]}"#
                .replace("TYPE", kind);
            sim.apply_server_sync(&json::parse_json(&payload).unwrap());
            assert_eq!(sim.universe.system("new_sector").unwrap().sky, expected);
        }
    }

    #[test]
    fn frontier_site_can_be_docked_and_updates_in_place() {
        use universe::StationKind;
        let mut sim = Simulation::new();
        let site = r#"{
            "dynamic_systems":[{"id":"frontier","bodies":[
                {"id":"frontier_p1","kind":"planet","name":"İsimsiz","name_en":"Uncharted","pos":[0, 0, 90000]}
            ]}],
            "dynamic_stations":[{
                "id":"frontier_station","system_id":"frontier","name":"Şantiye","name_en":"Construction site",
                "kind":"research","pos":[120, 0, 2450],"dock_r":620,
                "under_construction":true,"has_shipyard":true,"has_research":true
            }]
        }"#;
        sim.apply_server_sync(&json::parse_json(site).unwrap());
        let station = sim.universe.find_station("frontier_station").unwrap().1;
        assert!(station.under_construction);
        assert_eq!(station.kind, StationKind::Research);
        assert!(!station.has_shipyard && !station.has_research);
        assert!(!sim.economy.markets.contains_key("frontier_station"));
        sim.pilot.system_id = "frontier".into();
        sim.pilot.pos = station.pos;
        sim.try_dock_nearby().unwrap();
        assert_eq!(sim.pilot.docked_station_id.as_deref(), Some("frontier_station"));
        assert!(sim.refuel().is_err());
        assert!(sim.repair_hull().is_err());

        // A rename can arrive in a system-only update while the pilot stays docked.
        let renamed = r#"{"dynamic_systems":[{"id":"frontier","bodies":[
            {"id":"frontier_p1","kind":"planet","name":"Yeni Dünya","name_en":"Yeni Dünya","pos":[0,0,90000]}
        ]}]}"#;
        sim.apply_server_sync(&json::parse_json(renamed).unwrap());
        let system = sim.universe.system("frontier").unwrap();
        assert_eq!(system.bodies[0].name, "Yeni Dünya");
        assert_eq!(system.bodies[0].name_en.as_deref(), Some("Yeni Dünya"));
        assert_eq!(system.stations.len(), 1);
        assert!(system.stations[0].under_construction);

        let commissioned = r#"{"dynamic_stations":[{
            "id":"frontier_station","system_id":"frontier","kind":"research","pos":[120,0,2450],
            "name":"Araştırma Üssü","name_en":"Research Base","has_research":true,"has_shipyard":true
        }]}"#;
        sim.apply_server_sync(&json::parse_json(commissioned).unwrap());
        let system = sim.universe.system("frontier").unwrap();
        assert_eq!(system.stations.len(), 1);
        let station = &system.stations[0];
        assert!(!station.under_construction);
        assert!(station.has_shipyard && station.has_research);
        assert_eq!(station.name_en.as_deref(), Some("Research Base"));
        assert_eq!(sim.pilot.docked_station_id.as_deref(), Some("frontier_station"));
        assert!(sim.economy.markets.contains_key("frontier_station"));
        assert!(sim.refuel().is_ok());
    }

    #[test]
    fn near_aligned_docking_does_not_turn_around() {
        let mut sim=Simulation::new();
        let st=sim.universe.find_station("yorunge_pazari").unwrap().1.clone();
        let start=st.pos.add(Vec3::new(0.,27.,-292.));
        sim.pilot.pos=start;
        sim.pilot.vel=Vec3::ZERO;
        sim.pilot.basis=Basis::identity();
        sim.request_docking().unwrap();
        for _ in 0..500 {
            sim.step(0.05);
            assert!(sim.pilot.pos.z>=start.z-8.,"unnecessary retreat: {:?}",sim.pilot.pos);
            assert!(sim.pilot.basis.forward.z>0.8,"unnecessary turn");
            if sim.pilot.docked_station_id.is_some() {break;}
        }
        assert_eq!(sim.pilot.docked_station_id.as_deref(),Some(st.id.as_str()));
    }

    #[test]
    fn guest_docking_request_reports_full_hangar_and_retries_when_open() {
        let mut sim=Simulation::new();
        let st=sim.universe.find_station("yorunge_pazari").unwrap().1.clone();
        sim.pilot.pos=st.pos.add(Vec3::new(0.,0.,-500.));
        sim.apply_server_sync(&json::parse_json(r#"{"hangars":{"yorunge_pazari":{"capacity":6,"used":6,"free":0}}}"#).unwrap());
        assert_eq!(sim.hangar_availability(&st.id),Some((6,0)));
        assert!(sim.request_docking().unwrap_err().contains("Hangar dolu"));
        assert!(sim.pilot.autopilot.is_none());
        sim.apply_server_sync(&json::parse_json(r#"{"hangars":{"yorunge_pazari":{"capacity":6,"used":5,"free":1}}}"#).unwrap());
        assert_eq!(sim.hangar_availability(&st.id),Some((6,1)));
        sim.request_docking().unwrap();
        assert!(sim.pilot.autopilot.is_some());
    }

    #[test]
    fn dock_request_flies_to_entrance_before_berthing() {
        for offset in [Vec3::new(0.,0.,-500.),Vec3::new(500.,0.,0.),
            Vec3::new(-500.,0.,0.),Vec3::new(0.,0.,500.),Vec3::new(0.,500.,0.)] {
            let mut sim = Simulation::new();
            let st = sim.universe.find_station("yorunge_pazari").unwrap().1.clone();
            let port = st.docking_port();
            sim.pilot.pos = st.pos.add(offset);
            sim.pilot.vel = Vec3::ZERO;
            sim.pilot.fuel = sim.pilot.ship.max_fuel();
            sim.request_docking().unwrap();
            assert!(sim.pilot.docked_station_id.is_none());
            let mut entered=false;
            for _ in 0..1600 {
                sim.step(0.05);
                if sim.pilot.docked_station_id.is_some() {break;}
                if sim.pilot.autopilot.as_ref().is_some_and(|ap| ap.stage==AutopilotStage::Docking) {
                    if !entered { assert!(sim.pilot.pos.dist(st.docking_approach_from(sim.pilot.pos))<=10.1); }
                    entered=true;
                } else {
                    assert!(sim.pilot.pos.dist(st.pos)>=st.radius*1.18, "{offset:?}: flew through station");
                }
            }
            assert!(entered,"{offset:?}: never entered final corridor");
            assert_eq!(sim.pilot.docked_station_id.as_deref(),Some(st.id.as_str()),"{offset:?}");
            assert!(sim.pilot.pos.dist(port.berth)<0.01);
        }
    }

    #[test]
    fn free_flight_moves_and_damps() {
        let mut sim = Simulation::new();
        let start_z = sim.pilot.pos.z;
        sim.set_input(1.0, 0.0, 0.0, 0.0, 0.0);
        for _ in 0..30 {
            sim.step(0.05);
        }
        assert!(sim.pilot.pos.z > start_z + 100.0);
        let speed_before = sim.pilot.vel.len();
        sim.set_input(0.0, 0.0, 0.0, 0.0, 0.0);
        for _ in 0..40 {
            sim.step(0.05);
        }
        assert!(sim.pilot.vel.len() < speed_before * 0.15);
    }

    #[test]
    fn starter_delivery_unlocks_one_private_cross_system_training_job() {
        let mut sim = Simulation::new();
        let job = EconomyState::first_warp_mission();
        sim.pilot.docked_station_id = Some(job.origin_station_id.clone());
        assert!(sim.accept_mission(&job.id).is_err());
        sim.auto_deliver_missions_if_ready();
        assert_eq!(sim.first_flight_job, 1);
        assert!(sim.pilot.active_missions.is_empty());
        assert!(sim.economy.board_missions.iter().any(|m| m.id == job.id));
        sim.economy.step(&sim.universe, 3600.);
        sim.pilot.docked_station_id = Some("merkez_limani".into());
        assert!(!sim.state_json().contains(&job.id));
        assert!(sim.accept_mission(&job.id).is_err());
        sim.pilot.docked_station_id = Some(job.origin_station_id.clone());
        let before = sim.pilot.cargo_qty(job.commodity);
        assert!(sim.accept_mission(&job.id).is_ok());
        assert_eq!(sim.pilot.cargo_qty(job.commodity), before + job.amount);
        assert!(sim.accept_mission(&job.id).is_err());
        assert!(sim.universe.can_warp_between("merkez", &job.target_system_id, sim.pilot.ship.warp_range()).is_ok());
        sim.pilot.docked_station_id = Some(job.target_station_id.clone());
        let before = sim.pilot.credits;
        sim.auto_deliver_missions_if_ready();
        sim.auto_deliver_missions_if_ready();
        assert_eq!(sim.pilot.credits, before + job.reward);
        assert_eq!(sim.first_flight_job, 3);
        assert!(sim.accept_mission(&job.id).is_err());
    }

    #[test]
    fn starter_courier_mission_profits_after_refuel_and_allows_upgrade() {
        let mut sim = Simulation::new();
        let start_credits = sim.pilot.credits;
        assert_eq!(sim.pilot.active_missions.len(), 1);

        // Autopilot to Yörünge Pazarı -> auto delivers starter courier mission!
        sim.start_autopilot("merkez", Some("yorunge_pazari"), None).unwrap();
        for _ in 0..400 {
            sim.step(0.1);
            if sim.pilot.docked_station_id.as_deref() == Some("yorunge_pazari") {
                break;
            }
        }
        assert_eq!(sim.pilot.docked_station_id.as_deref(), Some("yorunge_pazari"));
        assert!(sim.pilot.active_missions.is_empty(), "Starter mission should auto-deliver");
        sim.refuel().unwrap();
        assert!(
            sim.pilot.credits > start_credits + 450,
            "Should make solid profit after fuel cost: start={}, now={}",
            start_credits,
            sim.pilot.credits
        );

        // Return to Merkez Limanı and buy Cargo Upgrade
        sim.start_autopilot("merkez", Some("merkez_limani"), None).unwrap();
        for _ in 0..400 {
            sim.step(0.1);
            if sim.pilot.docked_station_id.as_deref() == Some("merkez_limani") {
                break;
            }
        }
        let cap_before = sim.pilot.ship.cargo_capacity();
        sim.buy_upgrade("cargo").unwrap();
        assert!(sim.pilot.ship.cargo_capacity() > cap_before);
    }

    #[test]
    fn mining_and_npc_economy_cycle_work() {
        let mut sim = Simulation::new();
        // Move to Kuşak asteroid belt near asteroid 1
        sim.pilot.system_id = "kusak".into();
        let ast_pos = sim.universe.system("kusak").unwrap().asteroids[0].pos;
        sim.pilot.pos = ast_pos.add(Vec3::new(0.0, 0.0, -300.0));
        sim.pilot.cargo.clear();
        sim.set_mining(true);
        for _ in 0..60 {
            sim.step(0.1);
        }
        assert!(sim.pilot.cargo_qty(Commodity::Cevher) >= 2, "Mining should extract ore");

        // Advance economy 35s to verify NPC freighter spawns for unclaimed shortage
        for _ in 0..350 {
            sim.step(0.1);
        }
        assert!(!sim.economy.npcs.is_empty(), "NPC freighter should spawn for unclaimed shortage");
    }

    #[test]
    fn core_and_frontier_barren_belts_are_real_clear_and_have_no_ore() {
        let mut sim = Simulation::new();
        for id in ["merkez", "sinir"] {
            let sys=sim.universe.system(id).unwrap();
            let belt=sys.bodies.iter().find(|b|b.kind==universe::BodyKind::AsteroidBelt).unwrap();
            assert_eq!(sys.asteroids.len(),28);
            for rock in &sys.asteroids {
                assert_eq!(rock.ore_remaining,0.);
                assert_eq!(rock.max_ore,0.);
                assert!(rock.pos.dist(belt.pos)>650. && rock.pos.dist(belt.pos)<1600.);
                // Center remains clear for a route to the charted observation.
                assert!(rock.pos.dist(belt.pos)>rock.radius+600.);
                for st in &sys.stations {
                    assert!(rock.pos.dist(st.pos)>st.dock_radius+rock.radius+1500.);
                }
                for body in sys.bodies.iter().filter(|b| matches!(b.kind, universe::BodyKind::Planet|universe::BodyKind::Moon|universe::BodyKind::Star)) {
                    assert!(rock.pos.dist(body.pos)>body.radius+rock.radius+1500.);
                }
            }
            let rock=sys.asteroids[0].clone();
            sim.pilot.system_id=id.into();
            sim.pilot.pos=rock.pos.add(Vec3::new(0.,0.,rock.radius+20.));
            assert!(sim.nearest_mineable_asteroid_idx().is_none());
            // An ore-free rock is still a solid physical object.
            sim.resolve_world_collisions();
            assert!(sim.pilot.pos.dist(rock.pos)>=rock.radius+24.);
        }
    }

    #[test]
    fn asteroid_collision_prevents_clipping() {
        let mut sim = Simulation::new();
        sim.pilot.system_id = "kusak".into();
        let ast = sim.universe.system("kusak").unwrap().asteroids[0].clone();
        // Place ship right in front of asteroid and thrust directly into it
        sim.pilot.pos = ast.pos.add(Vec3::new(0.0, 0.0, -(ast.radius + 40.0)));
        sim.pilot.basis = Basis::identity();
        sim.set_input(1.0, 0.0, 0.0, 0.0, 0.0);
        for _ in 0..40 {
            sim.step(0.05);
            let dist = sim.pilot.pos.dist(ast.pos);
            assert!(
                dist >= ast.radius + 20.0,
                "Ship clipped inside asteroid! dist={} < min={}",
                dist,
                ast.radius + 20.0
            );
        }
    }

    #[test]
    fn station_and_planet_collisions_prevent_clipping() {
        let mut sim = Simulation::new();
        let st = sim.universe.system("merkez").unwrap().stations[0].clone();
        // Thrust straight into Merkez Limanı
        sim.pilot.pos = st.pos.add(Vec3::new(0.0, 0.0, -(st.radius * 1.38 + 50.0)));
        sim.pilot.basis = Basis::identity();
        sim.set_input(1.0, 0.0, 0.0, 0.0, 0.0);
        for _ in 0..50 {
            sim.step(0.05);
            let dist = sim.pilot.pos.dist(st.pos);
            assert!(
                dist >= st.radius * 1.38 + 20.0,
                "Ship clipped inside spaceport! dist={} < min={}",
                dist,
                st.radius * 1.38 + 20.0
            );
        }

        // Thrust straight into Anayurt planet
        let pl = sim.universe.system("merkez").unwrap().bodies[1].clone();
        sim.pilot.pos = pl.pos.add(Vec3::new(0.0, 0.0, -(pl.radius + 190.0)));
        sim.pilot.vel = Vec3::ZERO;
        sim.pilot.basis = Basis::identity();
        for _ in 0..50 {
            sim.step(0.05);
            let dist = sim.pilot.pos.dist(pl.pos);
            assert!(
                dist >= pl.radius + 135.0,
                "Ship clipped inside planet! dist={} < min={}",
                dist,
                pl.radius + 135.0
            );
        }
    }

    #[test]
    fn autopilot_warns_on_low_fuel_and_stops_when_fuel_runs_out() {
        let mut sim = Simulation::new();
        sim.pilot.system_id = "sinir".into();
        sim.pilot.pos = Vec3::new(0.0, 0.0, 2300.0);
        sim.pilot.fuel = 10.0;

        let p = preview_route(
            &sim.universe,
            &sim.pilot.system_id,
            sim.pilot.pos,
            &sim.pilot.ship,
            sim.pilot.fuel,
            "sinir",
            None,
            Some("sinir_yildizi"),
        );
        assert!(p.can_start, "Should allow starting with low-fuel warning");
        assert!(p.low_fuel_warning.is_some(), "Should warn when fuel is insufficient for route");

        sim.start_autopilot("sinir", None, Some("sinir_yildizi")).unwrap();
        assert!(sim.pilot.autopilot.is_some());
        for _ in 0..400 {
            sim.step(0.1);
            if sim.pilot.autopilot.is_none() {
                break;
            }
        }
        assert!(sim.pilot.autopilot.is_none(), "Autopilot must stop automatically when fuel runs out");
        assert!(sim.pilot.fuel <= 0.01, "Fuel should be depleted");
    }

    #[test]
    fn weapon_blocked_by_planet_and_station() {
        let mut sim = Simulation::new();
        let st = sim.universe.system("merkez").unwrap().stations[0].clone();
        // Place pilot on one side of station and a Kragor raider directly on the opposite side
        sim.pilot.pos = st.pos.add(Vec3::new(0.0, 0.0, -(st.radius + 450.0)));
        sim.raiders.push(RaiderShip {
            guard_base: None,
            loadout: Loadout::default(),
            shield: 0.,
            id: "test_kragor".into(),
            name: "Kragor Test".into(),
            system_id: "merkez".into(),
            pos: st.pos.add(Vec3::new(0.0, 0.0, st.radius + 450.0)),
            home_pos: st.pos,
            dir: Vec3::new(0.0, 0.0, -1.0),
            hp: 100.0,
            max_hp: 100.0,
            bounty: 350,
            fire_cd: 2.0,
            beam_timer: 0.0,
            hit_flash: 0.0,
            respawn_timer: 0.0,
            orbit_phase: 0.0,
            aggro: false,
            hail_tr: String::new(),
            hail_en: String::new(),
        });
        sim.pilot.locked_raider_id = Some("test_kragor".into());
        sim.pilot.basis = math::Basis::from_forward(sim.raiders[0].pos.sub(sim.pilot.pos));
        assert!(
            sim.fire_weapon().is_err(),
            "Player must not be able to shoot through a station"
        );
        // Move raider sideways into clear line of sight
        sim.raiders[0].pos = sim.pilot.pos.add(Vec3::new(900.0, 0.0, 0.0));
        sim.pilot.basis = math::Basis::from_forward(sim.raiders[0].pos.sub(sim.pilot.pos));
        assert!(
            sim.fire_weapon().is_ok(),
            "Player should be able to shoot when line of sight is clear"
        );
    }

    #[test]
    fn assisted_fire_cannot_hit_a_raider_or_base_behind_a_station() {
        let mut s = Simulation::new();
        s.pilot.system_id = "sinir".into();
        s.pilot.docked_station_id = None;
        s.pilot.pos = Vec3::ZERO;
        let target = s.pilot.basis.forward.scale(1000.).add(s.pilot.basis.right.scale(220.));
        let station = s.universe.systems.iter_mut().find(|sys| sys.id == "sinir").unwrap();
        station.bodies.clear();
        station.stations.truncate(1);
        station.stations[0].pos = target.scale(0.5);
        station.stations[0].radius = 80.;
        s.ensure_raiders_for_system("sinir");
        s.raiders.truncate(1);
        s.raiders[0].pos = target;
        s.pilot.locked_raider_id = Some(s.raiders[0].id.clone());
        s.kragor_bases.push(KragorBaseVisual {
            id: "behind-station".into(), system_id: "sinir".into(), pos: target,
            hp: 600., max_hp: 600., guard_count: 2, constructing: false,
        });
        assert!(!s.centered(target));
        assert!(s.in_aim_assist_zone(target));
        assert!(s.aimed_kragor_base().is_none());
        assert!(s.fire_weapon().is_err());
        assert_eq!(s.combat_events[0], 0);
    }

    #[test]
    fn remote_player_stops_without_ping_pong_or_flip() {
        let mut sim = Simulation::new();
        sim.handle_command_json(
            r#"{"cmd":"sync_from_server","remote_players":[{"pilot_name":"Peer","ship_name":"Mekik","system_id":"merkez","pos":[0,0,0]}]}"#,
        );
        for _ in 0..40 {
            sim.step(0.05);
        }
        sim.handle_command_json(
            r#"{"cmd":"sync_from_server","remote_players":[{"pilot_name":"Peer","ship_name":"Mekik","system_id":"merkez","pos":[200,0,0]}]}"#,
        );
        for _ in 0..40 {
            sim.step(0.05);
        }
        sim.handle_command_json(
            r#"{"cmd":"sync_from_server","remote_players":[{"pilot_name":"Peer","ship_name":"Mekik","system_id":"merkez","pos":[200,0,0]}]}"#,
        );
        assert_eq!(sim.remote_players[0].vel, Vec3::ZERO);
        assert!(sim.remote_players[0].dir.x > 0.9);
        for _ in 0..40 {
            sim.step(0.05);
        }
        assert!(
            sim.remote_players[0].pos.dist(Vec3::new(200.0, 0.0, 0.0)) < 1.0,
            "Remote player should converge cleanly to (200, 0, 0), got {:?}",
            sim.remote_players[0].pos
        );
        assert!(sim.remote_players[0].dir.x > 0.9);
    }
}
