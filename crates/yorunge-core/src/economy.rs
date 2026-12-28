pub const FIRST_FLIGHT_JOB: &str = "gorev_ilk_warp";

use std::collections::BTreeMap;
use crate::math::Vec3;
use crate::universe::Universe;
use crate::traffic;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Commodity {
    Cevher,
    Metal,
    Gida,
    Teknoloji,
    YakitHucresi,
    Tibbi,
}

impl Commodity {
    pub fn all() -> &'static [Commodity] {
        &[
            Commodity::Cevher,
            Commodity::Metal,
            Commodity::Gida,
            Commodity::Teknoloji,
            Commodity::YakitHucresi,
            Commodity::Tibbi,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            Commodity::Cevher => "cevher",
            Commodity::Metal => "metal",
            Commodity::Gida => "gida",
            Commodity::Teknoloji => "teknoloji",
            Commodity::YakitHucresi => "yakit_hucresi",
            Commodity::Tibbi => "tibbi",
        }
    }

    pub fn from_id(id: &str) -> Option<Commodity> {
        match id {
            "cevher" => Some(Commodity::Cevher),
            "metal" => Some(Commodity::Metal),
            "gida" => Some(Commodity::Gida),
            "teknoloji" => Some(Commodity::Teknoloji),
            "yakit_hucresi" => Some(Commodity::YakitHucresi),
            "tibbi" => Some(Commodity::Tibbi),
            _ => None,
        }
    }

    pub fn name_tr(self) -> &'static str {
        match self {
            Commodity::Cevher => "Ham Cevher",
            Commodity::Metal => "İşlenmiş Metal",
            Commodity::Gida => "Gıda Erzakı",
            Commodity::Teknoloji => "Teknoloji Modülü",
            Commodity::YakitHucresi => "Yakıt Hücresi",
            Commodity::Tibbi => "Tıbbi Malzeme",
        }
    }

    pub fn base_price(self) -> i64 {
        match self {
            Commodity::Cevher => 48,
            Commodity::Metal => 95,
            Commodity::Gida => 42,
            Commodity::Teknoloji => 165,
            Commodity::YakitHucresi => 68,
            Commodity::Tibbi => 115,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MarketSlot {
    pub commodity: Commodity,
    pub stock: f64,
    pub target_stock: f64,
    pub production_per_sec: f64,
    pub consumption_per_sec: f64,
    pub server_buy_price: Option<i64>,
    pub server_sell_price: Option<i64>,
}

impl MarketSlot {
    /// Price player pays to BUY from station
    pub fn buy_price(&self) -> i64 {
        let ratio = (self.stock / self.target_stock.max(1.0)).clamp(0.05, 2.0);
        let mult = (1.58 - ratio * 0.55).clamp(0.65, 1.70);
        ((self.commodity.base_price() as f64) * mult * 1.04).round().max(10.0) as i64
    }

    /// Price player receives when SELLING to station
    pub fn sell_price(&self) -> i64 {
        let ratio = (self.stock / self.target_stock.max(1.0)).clamp(0.05, 2.0);
        let mult = (1.58 - ratio * 0.55).clamp(0.62, 1.65);
        ((self.commodity.base_price() as f64) * mult * 0.96).round().max(8.0) as i64
    }
}

#[derive(Clone, Debug)]
pub struct StationMarket {
    pub station_id: String,
    pub slots: Vec<MarketSlot>,
}

impl StationMarket {
    pub fn slot(&self, c: Commodity) -> Option<&MarketSlot> {
        self.slots.iter().find(|s| s.commodity == c)
    }

    pub fn slot_mut(&mut self, c: Commodity) -> Option<&mut MarketSlot> {
        self.slots.iter_mut().find(|s| s.commodity == c)
    }
}

#[derive(Clone, Debug)]
pub struct Mission {
    pub id: String,
    pub title: String,
    pub kind: String, // "kurye" | "nakliye" | "maden"
    pub origin_station_id: String,
    pub target_station_id: String,
    pub target_system_id: String,
    pub target_station_name: String,
    pub commodity: Commodity,
    pub amount: u32,
    pub reward: i64,
    pub time_remaining: f64,
    pub age_unclaimed: f64,
    pub cargo_provided: bool, // true for courier jobs where cargo is handed to pilot on accept
}

#[derive(Clone, Debug)]
pub struct ConvoyOrbit {
    pub center: Vec3,
    pub radius: f64,
    pub phase: f64,
    pub angular_speed: f64,
    pub correction: f64,
}
impl ConvoyOrbit {
    fn point(&self, angle: f64) -> Vec3 {
        self.center.add(Vec3::new(angle.cos() * self.radius, 0., angle.sin() * self.radius))
    }
    pub fn pose(&self) -> (Vec3, Vec3, Vec3) {
        (self.point(self.phase), self.point(self.phase - 0.02), self.point(self.phase + 0.02))
    }
    pub fn reconcile(&mut self, previous: &Self) {
        let tau = std::f64::consts::TAU;
        let offset = (self.phase - previous.phase + tau / 2.).rem_euclid(tau) - tau / 2.;
        if self.center.dist(previous.center) < 0.1 && (self.radius - previous.radius).abs() < 0.1
            && offset.abs() * self.radius < 1000.
        {
            self.phase = previous.phase;
            self.correction = offset;
        }
    }
    fn advance(&mut self, dt: f64) {
        // Catch up gradually without ever reversing velocity.
        let fix = self.correction.clamp(-self.angular_speed * 0.45, self.angular_speed * 0.45) * dt.min(1.);
        self.correction -= fix;
        self.phase = (self.phase + self.angular_speed * dt + fix).rem_euclid(std::f64::consts::TAU);
    }
}

#[derive(Clone, Debug)]
pub struct NpcShip {
    pub id: String,
    pub name: String,
    pub ship_id: String,
    pub ship_name: String,
    pub system_id: String,
    pub pos: Vec3,
    pub origin_pos: Vec3,
    pub target_station_id: String,
    pub target_pos: Vec3,
    pub commodity: Commodity,
    pub amount: u32,
    pub speed: f64,
    pub orbit: Option<ConvoyOrbit>,
    // Reversed route: last element is the next safe waypoint. Server-owned
    // circular dispatches never use this local route.
    pub(crate) local_waypoints: Vec<Vec3>,
    pub hail_tr: String,
    pub hail_en: String,
}

impl NpcShip {
    pub fn travel_dir(&self) -> Vec3 {
        self.local_waypoints.last().copied().unwrap_or(self.target_pos).sub(self.pos).norm()
    }
}

#[derive(Clone, Debug)]
pub struct EconomyState {
    pub markets: BTreeMap<String, StationMarket>,
    pub board_missions: Vec<Mission>,
    pub npcs: Vec<NpcShip>,
    pub next_mission_seq: u64,
    pub next_npc_seq: u64,
    pub tick_accum: f64,
    pub price_multiplier: f64,
    pub repair_multiplier: f64,
    pub commodity_multipliers: BTreeMap<String, f64>,
}

impl EconomyState {
    pub fn commodity_mult(&self, c: Commodity) -> f64 {
        let base = self.price_multiplier.clamp(0.4, 3.0);
        let specific = self
            .commodity_multipliers
            .get(c.id())
            .copied()
            .unwrap_or(1.0)
            .clamp(0.4, 3.0);
        (base * specific).clamp(0.35, 4.0)
    }

    pub fn effective_buy_price(&self, slot: &MarketSlot) -> i64 {
        if let Some(p) = slot.server_buy_price {
            return p.max(10);
        }
        ((slot.buy_price() as f64) * self.commodity_mult(slot.commodity))
            .round()
            .max(10.0) as i64
    }

    pub fn effective_sell_price(&self, slot: &MarketSlot) -> i64 {
        if let Some(p) = slot.server_sell_price {
            return p.max(8);
        }
        ((slot.sell_price() as f64) * self.commodity_mult(slot.commodity))
            .round()
            .max(8.0) as i64
    }
    pub fn ensure_station_market(&mut self, station_id: &str) {
        if self.markets.contains_key(station_id) {
            return;
        }
        let make_slot = |c: Commodity, stock: f64, target: f64, prod: f64, cons: f64| MarketSlot {
            commodity: c,
            stock,
            target_stock: target,
            production_per_sec: prod,
            consumption_per_sec: cons,
            server_buy_price: None,
            server_sell_price: None,
        };
        self.markets.insert(
            station_id.to_string(),
            StationMarket {
                station_id: station_id.to_string(),
                slots: vec![
                    make_slot(Commodity::Cevher, 75.0, 90.0, 0.14, 0.04),
                    make_slot(Commodity::Metal, 65.0, 80.0, 0.10, 0.06),
                    make_slot(Commodity::Gida, 60.0, 80.0, 0.06, 0.12),
                    make_slot(Commodity::Teknoloji, 50.0, 70.0, 0.05, 0.08),
                    make_slot(Commodity::YakitHucresi, 70.0, 85.0, 0.08, 0.08),
                    make_slot(Commodity::Tibbi, 55.0, 75.0, 0.05, 0.10),
                ],
            },
        );
    }

    pub fn new(universe: &Universe) -> Self {
        let mut markets = BTreeMap::new();

        // Helper to build a station market
        let make_slot = |c: Commodity, stock: f64, target: f64, prod: f64, cons: f64| MarketSlot {
            commodity: c,
            stock,
            target_stock: target,
            production_per_sec: prod,
            consumption_per_sec: cons,
            server_buy_price: None,
            server_sell_price: None,
        };

        // Merkez Limanı: produces Gıda, Teknoloji, Tıbbi; consumes İşlenmiş Metal
        markets.insert(
            "merkez_limani".into(),
            StationMarket {
                station_id: "merkez_limani".into(),
                slots: vec![
                    make_slot(Commodity::Gida, 140.0, 120.0, 0.28, 0.06),
                    make_slot(Commodity::Teknoloji, 85.0, 75.0, 0.14, 0.04),
                    make_slot(Commodity::Tibbi, 95.0, 80.0, 0.16, 0.04),
                    make_slot(Commodity::Metal, 42.0, 100.0, 0.0, 0.24),
                    make_slot(Commodity::YakitHucresi, 65.0, 90.0, 0.04, 0.12),
                    make_slot(Commodity::Cevher, 30.0, 50.0, 0.0, 0.04),
                ],
            },
        );

        // Yörünge Pazarı: consumes Gıda, Tıbbi, Yakıt Hücresi; buys/sells broadly
        markets.insert(
            "yorunge_pazari".into(),
            StationMarket {
                station_id: "yorunge_pazari".into(),
                slots: vec![
                    make_slot(Commodity::Gida, 36.0, 80.0, 0.0, 0.20),
                    make_slot(Commodity::Tibbi, 24.0, 65.0, 0.0, 0.15),
                    make_slot(Commodity::YakitHucresi, 38.0, 75.0, 0.0, 0.14),
                    make_slot(Commodity::Metal, 52.0, 70.0, 0.06, 0.08),
                    make_slot(Commodity::Teknoloji, 44.0, 55.0, 0.05, 0.07),
                    make_slot(Commodity::Cevher, 20.0, 40.0, 0.0, 0.02),
                ],
            },
        );

        // Kuşak Rafinerisi: consumes Ham Cevher & Gıda; produces İşlenmiş Metal & Yakıt Hücresi
        markets.insert(
            "kusak_rafinerisi".into(),
            StationMarket {
                station_id: "kusak_rafinerisi".into(),
                slots: vec![
                    make_slot(Commodity::Cevher, 32.0, 130.0, 0.0, 0.35),
                    make_slot(Commodity::Metal, 155.0, 120.0, 0.32, 0.05),
                    make_slot(Commodity::YakitHucresi, 135.0, 100.0, 0.26, 0.04),
                    make_slot(Commodity::Gida, 34.0, 85.0, 0.0, 0.18),
                    make_slot(Commodity::Teknoloji, 28.0, 60.0, 0.0, 0.12),
                    make_slot(Commodity::Tibbi, 30.0, 50.0, 0.0, 0.08),
                ],
            },
        );

        // Maden Karakolu: produces Ham Cevher; consumes Gıda, Teknoloji, Tıbbi
        markets.insert(
            "maden_karakolu".into(),
            StationMarket {
                station_id: "maden_karakolu".into(),
                slots: vec![
                    make_slot(Commodity::Cevher, 150.0, 110.0, 0.36, 0.04),
                    make_slot(Commodity::Gida, 26.0, 70.0, 0.0, 0.16),
                    make_slot(Commodity::Teknoloji, 20.0, 55.0, 0.0, 0.12),
                    make_slot(Commodity::Tibbi, 18.0, 50.0, 0.0, 0.11),
                    make_slot(Commodity::Metal, 40.0, 60.0, 0.0, 0.06),
                    make_slot(Commodity::YakitHucresi, 45.0, 65.0, 0.04, 0.08),
                ],
            },
        );

        // Sınır Araştırma İstasyonu: produces Teknoloji & Tıbbi; consumes Metal, Gıda, Yakıt Hücresi
        markets.insert(
            "sinir_arastirma".into(),
            StationMarket {
                station_id: "sinir_arastirma".into(),
                slots: vec![
                    make_slot(Commodity::Teknoloji, 115.0, 85.0, 0.24, 0.04),
                    make_slot(Commodity::Tibbi, 105.0, 80.0, 0.20, 0.04),
                    make_slot(Commodity::Metal, 28.0, 75.0, 0.0, 0.16),
                    make_slot(Commodity::Gida, 25.0, 70.0, 0.0, 0.15),
                    make_slot(Commodity::YakitHucresi, 30.0, 80.0, 0.0, 0.18),
                    make_slot(Commodity::Cevher, 20.0, 35.0, 0.0, 0.02),
                ],
            },
        );

        // Derin Maden Platformu (Karanlık Kuşak - active once unlocked)
        markets.insert(
            "derin_platform".into(),
            StationMarket {
                station_id: "derin_platform".into(),
                slots: vec![
                    make_slot(Commodity::Cevher, 190.0, 120.0, 0.45, 0.02),
                    make_slot(Commodity::Gida, 20.0, 65.0, 0.0, 0.16),
                    make_slot(Commodity::Teknoloji, 18.0, 55.0, 0.0, 0.14),
                    make_slot(Commodity::Tibbi, 16.0, 50.0, 0.0, 0.12),
                    make_slot(Commodity::Metal, 30.0, 50.0, 0.0, 0.06),
                    make_slot(Commodity::YakitHucresi, 25.0, 70.0, 0.0, 0.15),
                ],
            },
        );

        // Merkez Yörünge Tersanesi (consumes Metal & Teknoloji for shipbuilding)
        markets.insert(
            "merkez_tersanesi".into(),
            StationMarket {
                station_id: "merkez_tersanesi".into(),
                slots: vec![
                    make_slot(Commodity::Metal, 28.0, 110.0, 0.0, 0.28),
                    make_slot(Commodity::Teknoloji, 32.0, 95.0, 0.04, 0.22),
                    make_slot(Commodity::YakitHucresi, 110.0, 90.0, 0.18, 0.05),
                    make_slot(Commodity::Gida, 55.0, 75.0, 0.04, 0.10),
                    make_slot(Commodity::Tibbi, 60.0, 70.0, 0.05, 0.08),
                    make_slot(Commodity::Cevher, 40.0, 60.0, 0.0, 0.05),
                ],
            },
        );

        let mut eco = Self {
            markets,
            board_missions: Vec::new(),
            npcs: Vec::new(),
            next_mission_seq: 100,
            next_npc_seq: 1,
            tick_accum: 0.0,
            price_multiplier: 1.0,
            repair_multiplier: 1.0,
            commodity_multipliers: BTreeMap::new(),
        };
        eco.refresh_shortage_missions(universe);
        eco
    }

    pub fn starter_courier_mission() -> Mission {
        Mission {
            id: "gorev_ilk_kurye".into(),
            title: "İlk Kurye Teslimatı: Yörünge Pazarı".into(),
            kind: "kurye".into(),
            origin_station_id: "merkez_limani".into(),
            target_station_id: "yorunge_pazari".into(),
            target_system_id: "merkez".into(),
            target_station_name: "Yörünge Pazarı".into(),
            commodity: Commodity::Tibbi,
            amount: 4,
            reward: 560,
            time_remaining: 480.0,
            age_unclaimed: 0.0,
            cargo_provided: true,
        }
    }

    pub fn first_warp_mission() -> Mission {
        Mission {
            id: FIRST_FLIGHT_JOB.into(),
            title: "İlk Warp Teslimatı".into(),
            kind: "kurye".into(),
            origin_station_id: "yorunge_pazari".into(),
            target_station_id: "kusak_rafinerisi".into(),
            target_system_id: "kusak".into(),
            target_station_name: "Kuşak Rafinerisi".into(),
            commodity: Commodity::Gida,
            amount: 2,
            reward: 360,
            time_remaining: 1200.0,
            age_unclaimed: 0.0,
            cargo_provided: true,
        }
    }

    pub fn step(&mut self, universe: &Universe, dt: f64) {
        // 1. Update station production & consumption
        for (st_id, market) in &mut self.markets {
            // Skip locked systems
            if let Some((sys, _)) = universe.find_station(st_id) {
                if !sys.unlocked {
                    continue;
                }
            }
            for slot in &mut market.slots {
                slot.stock = (slot.stock + (slot.production_per_sec - slot.consumption_per_sec) * dt)
                    .clamp(4.0, slot.target_stock * 2.1);
            }
        }

        // 2. Age board missions & expire old ones
        for m in &mut self.board_missions {
            if m.id == FIRST_FLIGHT_JOB { continue; }
            m.time_remaining -= dt;
            m.age_unclaimed += dt;
        }
        self.board_missions.retain(|m| m.time_remaining > 0.0);

        // 3. Move NPC freighters and deliver cargo when they arrive
        // If a newly synchronized world invalidates an existing server dispatch,
        // wait for its replacement from the Worker, never invent a client orbit.
        self.npcs.retain(|npc| npc.orbit.as_ref().is_none_or(|orbit|
            universe.system(&npc.system_id).is_some_and(|sys|
                traffic::orbit_clear(sys, orbit.center, orbit.radius))));
        let mut delivered_indices = Vec::new();
        for (idx, npc) in self.npcs.iter_mut().enumerate() {
            if let Some(orbit) = &mut npc.orbit {
                orbit.advance(dt);
                (npc.pos, npc.origin_pos, npc.target_pos) = orbit.pose();
                continue;
            }
            let Some(sys) = universe.system(&npc.system_id) else { continue; };
            // Legacy/local NPCs can have an unsafe starting position after
            // systems are updated. Correct it once; all subsequent legs are swept.
            npc.pos = traffic::safe_point(sys, npc.pos, traffic::CLEARANCE);
            npc.origin_pos = traffic::safe_point(sys, npc.origin_pos, traffic::CLEARANCE);
            npc.target_pos = traffic::safe_point(sys, npc.target_pos, traffic::CLEARANCE);
            if npc.target_pos.dist(npc.pos) <= 340.0
                && traffic::segment_clear(sys, npc.pos, npc.target_pos, traffic::CLEARANCE)
            {
                npc.local_waypoints.clear();
                if npc.id.starts_with("uni_npc_") || npc.id.starts_with("amb_npc_") {
                    std::mem::swap(&mut npc.origin_pos, &mut npc.target_pos);
                } else {
                    delivered_indices.push(idx);
                }
                continue;
            }
            if npc.local_waypoints.first() != Some(&npc.target_pos)
                || !npc.local_waypoints.last().is_some_and(|next|
                    traffic::segment_clear(sys, npc.pos, *next, traffic::CLEARANCE))
            {
                npc.local_waypoints = traffic::path(sys, npc.pos, npc.target_pos)
                    .map(|route| route.into_iter().skip(1).rev().collect()).unwrap_or_default();
            }
            let Some(next) = npc.local_waypoints.last().copied() else { continue; };
            let delta = next.sub(npc.pos);
            let dist = delta.len();
            let step = (npc.speed * dt).min(dist);
            if dist <= step + 1e-6 {
                npc.pos = next;
                npc.local_waypoints.pop();
            } else {
                npc.pos = npc.pos.add(delta.scale(step / dist));
            }
        }
        for idx in delivered_indices.into_iter().rev() {
            let npc = self.npcs.remove(idx);
            if let Some(m) = self.markets.get_mut(&npc.target_station_id) {
                if let Some(slot) = m.slot_mut(npc.commodity) {
                    slot.stock = (slot.stock + npc.amount as f64).min(slot.target_stock * 1.8);
                }
            }
        }

        // 4. Periodically generate shortage missions & dispatch NPCs for unclaimed needs
        self.tick_accum += dt;
        if self.tick_accum >= 4.0 {
            self.tick_accum = 0.0;
            self.refresh_shortage_missions(universe);
            self.dispatch_npcs_for_unclaimed(universe);
        }
    }

    pub fn refresh_shortage_missions(&mut self, universe: &Universe) {
        if self.board_missions.len() >= 10 {
            return;
        }
        for sys in &universe.systems {
            if !sys.unlocked {
                continue;
            }
            for st in &sys.stations {
                let market = match self.markets.get(&st.id) {
                    Some(m) => m,
                    None => continue,
                };
                for slot in &market.slots {
                    if slot.consumption_per_sec <= 0.05 {
                        continue;
                    }
                    let ratio = slot.stock / slot.target_stock.max(1.0);
                    if ratio < 0.72 {
                        let exists = self
                            .board_missions
                            .iter()
                            .any(|m| m.target_station_id == st.id && m.commodity == slot.commodity);
                        if exists || self.board_missions.len() >= 10 {
                            continue;
                        }
                        self.next_mission_seq += 1;
                        let is_ore = slot.commodity == Commodity::Cevher;
                        let is_courier = !is_ore && self.next_mission_seq % 2 == 0;
                        let amount = if is_courier {
                            6
                        } else if is_ore {
                            16
                        } else {
                            20
                        };
                        let unit_val = slot.sell_price();
                        let bonus = if is_courier { 320 } else { 480 };
                        let reward = (amount as i64) * unit_val + bonus;
                        let kind = if is_ore {
                            "maden"
                        } else if is_courier {
                            "kurye"
                        } else {
                            "nakliye"
                        };
                        let title = if is_ore {
                            format!("{} — {} Cevher İhtiyacı", st.name, amount)
                        } else if is_courier {
                            format!("{} — Acil {} Kuryesi", st.name, slot.commodity.name_tr())
                        } else {
                            format!("{} — {} Nakliye Sözleşmesi", st.name, slot.commodity.name_tr())
                        };
                        self.board_missions.push(Mission {
                            id: format!("grv_{}", self.next_mission_seq),
                            title,
                            kind: kind.into(),
                            origin_station_id: "merkez_limani".into(),
                            target_station_id: st.id.clone(),
                            target_system_id: sys.id.clone(),
                            target_station_name: st.name.clone(),
                            commodity: slot.commodity,
                            amount,
                            reward,
                            time_remaining: 420.0,
                            age_unclaimed: 0.0,
                            cargo_provided: is_courier,
                        });
                    }
                }
            }
        }
    }

    fn dispatch_npcs_for_unclaimed(&mut self, universe: &Universe) {
        if self.npcs.len() >= 6 {
            return;
        }
        for m in &mut self.board_missions {
            if m.id != FIRST_FLIGHT_JOB && m.age_unclaimed >= 28.0 && self.npcs.len() < 6 {
                // NPC fulfills part of the need so economy stays alive even with 0 players
                m.age_unclaimed = 0.0;
                if let Some((sys, st)) = universe.find_station(&m.target_station_id) {
                    self.next_npc_seq += 1;
                    let angle = (self.next_npc_seq as f64) * 1.7;
                    let spawn_pos = traffic::safe_point(sys, st.pos.add(Vec3::new(angle.cos() * 4800.0, 140.0, angle.sin() * 4800.0)), traffic::CLEARANCE);
                    let target_pos = traffic::safe_point(sys, st.pos, traffic::CLEARANCE);
                    let Some(route) = traffic::path(sys, spawn_pos, target_pos) else { continue; };
                    let partial_amt = (m.amount / 2).max(4);
                    self.npcs.push(NpcShip {
                        id: format!("npc_{}", self.next_npc_seq),
                        name: format!("NPC Kervan-{:02}", self.next_npc_seq % 100),
                        ship_id: "yuk_gemisi".into(),
                        ship_name: "Kervan Y-4 (NPC)".into(),
                        system_id: sys.id.clone(),
                        pos: spawn_pos,
                        origin_pos: spawn_pos,
                        target_station_id: st.id.clone(),
                        target_pos,
                        commodity: m.commodity,
                        amount: partial_amt,
                        speed: 240.0,
                        orbit: None,
                        local_waypoints: route.into_iter().skip(1).rev().collect(),
                        hail_tr: "Lonca teslimatına gidiyoruz kaptan, iyi uçuşlar!".into(),
                        hail_en: "Heading out on a guild delivery captain, fly safe!".into(),
                    });
                }
            }
        }
    }

    pub fn ensure_ambient_convoys(&mut self, universe: &Universe, system_id: &str) {
        let count_here = self.npcs.iter().filter(|n| n.system_id == system_id).count();
        if count_here >= 2 {
            return;
        }
        let Some(sys) = universe.system(system_id) else {
            return;
        };
        if sys.stations.is_empty() {
            return;
        }
        let templates = [
            ("Kervan İkmal Konvoyu", "yuk_gemisi", "Kervan Y-4 (NPC)", Commodity::YakitHucresi, 210.0),
            ("Sektör Maden Taşıyıcısı", "madenci", "Kazıcı D-3 (NPC)", Commodity::Cevher, 195.0),
            ("Hızlı Kurye Mekiği", "mekik", "Kırlangıç M-1 (NPC)", Commodity::Tibbi, 265.0),
        ];
        for i in count_here..2 {
            let id = format!("amb_npc_{}_{}", system_id, i + 1);
            if self.npcs.iter().any(|n| n.id == id) {
                continue;
            }
            let st_a = &sys.stations[i % sys.stations.len()];
            let (origin, target, target_st_id) = if sys.stations.len() >= 2 {
                let st_b = &sys.stations[(i + 1) % sys.stations.len()];
                (st_a.pos, st_b.pos, st_b.id.clone())
            } else {
                let ang = 0.9 + (i as f64) * 2.1;
                let far = st_a.pos.add(Vec3::new(ang.cos() * 6400.0, 180.0 * (i as f64 - 0.5), ang.sin() * 6400.0));
                (far, st_a.pos, st_a.id.clone())
            };
            let t = templates[i % templates.len()];
            let origin = traffic::safe_point(sys, origin, traffic::CLEARANCE);
            let target = traffic::safe_point(sys, target, traffic::CLEARANCE);
            let Some(route) = traffic::path(sys, origin, target) else { continue; };
            let start_frac = 0.22 + (i as f64) * 0.34;
            let pos = traffic::sample_path(&route, start_frac);
            let Some(remaining) = traffic::path(sys, pos, target) else { continue; };
            self.npcs.push(NpcShip {
                id,
                name: t.0.into(),
                ship_id: t.1.into(),
                ship_name: t.2.into(),
                system_id: system_id.to_string(),
                pos,
                origin_pos: origin,
                target_station_id: target_st_id,
                target_pos: target,
                commodity: t.3,
                amount: 14,
                speed: t.4,
                orbit: None,
                local_waypoints: remaining.into_iter().skip(1).rev().collect(),
                hail_tr: match i % 3 {
                    0 => "İkmal konvoyundan selam kaptan, rotamız açık!".into(),
                    1 => "Asteroit kuşağında cevher damarları bereketli, dikkatli uç.".into(),
                    _ => "Acil tıbbi kurye geçişte, koridoru açık tut kaptan.".into(),
                },
                hail_en: match i % 3 {
                    0 => "Supply convoy hailing captain, our lane is clear!".into(),
                    1 => "Rich ore veins in the belt today, fly safe out there.".into(),
                    _ => "Urgent medical courier passing through, keep the lane clear captain.".into(),
                },
            });
        }
    }
}

#[cfg(test)]
mod convoy_tests {
    use super::*;
    #[test]
    fn correcting_a_delayed_convoy_snapshot_does_not_turn_it_around() {
        let orbit = ConvoyOrbit {center:Vec3::ZERO,radius:5200.,phase:0.01,angular_speed:0.03,correction:0.};
        let mut next = ConvoyOrbit {phase:std::f64::consts::TAU - 0.01,..orbit.clone()};
        next.reconcile(&orbit);
        let before = next.pose().0;
        assert_eq!(before.z,orbit.pose().0.z);
        next.advance(0.1);
        let after = next.pose().0;
        assert!(after.z > before.z);
        assert_eq!(after.y,before.y);
    }
}
