use super::{Commodity, Simulation, Vec3};
use crate::json::{parse_json, Json};
use std::sync::OnceLock;

fn stat(path: &[&str]) -> f64 {
    static BALANCE: OnceLock<Json> = OnceLock::new();
    let mut node = BALANCE.get_or_init(|| {
        parse_json(include_str!("../../../cloudflare/combat-balance.json"))
            .expect("valid combat balance JSON")
    });
    for key in path {
        node = node.get(key).expect("combat balance key");
    }
    node.as_f64().expect("numeric combat stat")
}

pub fn weapon_damage(ship_id: &str, level: u32) -> f64 {
    let level = f64::from(level).min(stat(&["weapon", "max_level"]));
    stat(&["weapon", "base_by_ship", ship_id]) + level * stat(&["weapon", "level_step"])
}

pub fn weapon_cooldown(level: u32) -> f64 {
    let level = f64::from(level).min(stat(&["weapon", "max_level"]));
    (stat(&["weapon", "cooldown_ms"]) - level * stat(&["weapon", "cooldown_step_ms"]))
        .max(stat(&["weapon", "minimum_cooldown_ms"])) / 1000.
}

// Both sides use the same rule: shields absorb first; any overflow hits hull.
pub fn shield_overflow(shield: &mut f64, damage: f64) -> f64 {
    let absorbed = shield.min(damage);
    *shield -= absorbed;
    damage - absorbed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Scout,
    Raider,
    Heavy,
}
impl Class {
    pub fn speed(self) -> f64 {
        match self {
            Self::Scout => 1.4,
            Self::Raider => 1.,
            Self::Heavy => 0.72,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::Scout => "scout",
            Self::Raider => "raider",
            Self::Heavy => "heavy",
        }
    }
    pub fn shield(self) -> f64 {
        stat(&["kragor", self.id(), "shield"])
    }
    pub fn damage(self) -> f64 {
        stat(&["kragor", self.id(), "damage"])
    }
    pub fn label(self, en: bool) -> &'static str {
        match (self, en) {
            (Self::Scout, true) => "Scout",
            (Self::Scout, false) => "İzci",
            (Self::Raider, true) => "Raider",
            (Self::Raider, false) => "Akıncı",
            (Self::Heavy, true) => "Heavy",
            (Self::Heavy, false) => "Ağır",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loadout {
    pub class: Class,
    pub item: Commodity,
    pub tons: u32,
}
impl Default for Loadout {
    fn default() -> Self {
        Self {
            class: Class::Raider,
            item: Commodity::Cevher,
            tons: 1,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Drop {
    pub id: String,
    pub system: String,
    pub pos: Vec3,
    pub item: Commodity,
    pub tons: u32,
    pub ttl: f64,
}
pub const MAX_SHIELD: f64 = 40.;
pub const AIM: f64 = 0.994521895; // six degrees
pub const ASSIST_AIM: f64 = 0.961261696; // sixteen degrees; visible locked target only
impl Simulation {
    pub fn centered(&self, pos: Vec3) -> bool {
        pos.sub(self.pilot.pos).norm().dot(self.pilot.basis.forward) >= AIM
    }
    pub(super) fn step_recovery(&mut self, dt: f64, flying: bool) {
        let recharge = (dt - self.shield_delay).max(0.);
        self.shield_delay = (self.shield_delay - dt).max(0.);
        self.shield = (self.shield + recharge * 5.).min(MAX_SHIELD);
        let p = &mut self.pilot;
        self.drops.retain_mut(|d| {
            d.ttl -= dt;
            if d.ttl <= 0. {
                return false;
            }
            if flying
                && d.system == p.system_id
                && d.pos.dist(p.pos) <= 120.
                && p.cargo_free() >= d.tons
            {
                if self.online_cargo {
                    self.pickups.push((d.id.clone(), p.pos));
                } else {
                    p.add_cargo(d.item, d.tons);
                    p.last_notice = format!("Ganimet +{} t {}", d.tons, d.item.name_tr());
                }
                return false;
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fleet() -> Simulation {
        let mut s = Simulation::new();
        s.apply_server_sync(&crate::json::parse_json(r#"{"kragor_zones":[{"system_id":"merkez","count":1,"class":"heavy","loot":"metal","tons":2}]}"#).unwrap());
        s.ensure_raiders_for_system("merkez");
        s.raiders[0].pos = s.pilot.pos.add(s.pilot.basis.forward.scale(500.));
        s
    }
    #[test]
    fn weapon_cadence_matches_server_balance() {
        for (level, millis) in [(0,520.), (1,465.), (2,410.), (3,355.), (4,300.), (99,300.)] {
            assert!((weapon_cooldown(level) * 1000. - millis).abs() < 1e-9);
        }
    }
    #[test]
    fn guest_fleet_aim_shield_and_drop() {
        let mut s = fleet();
        let hp = s.raiders[0].hp;
        assert_eq!(s.raiders[0].shield, 50.);
        s.fire_weapon().unwrap();
        assert_eq!(s.raiders[0].shield, 50. - s.pilot.ship.weapon_damage());
        assert_eq!(s.raiders[0].hp, hp);
        s.pilot.weapon_cd = 0.;
        s.raiders[0].shield = 0.;
        s.raiders[0].hp = 1.;
        s.fire_weapon().unwrap();
        assert_eq!(s.combat_events, [2, 0, 1]);
        s.step_recovery(1., true);
        assert_eq!(s.drops.len(), 1);
        s.pilot.pos = s.drops[0].pos;
        s.pilot
            .add_cargo(Commodity::Cevher, s.pilot.cargo_free() - 1);
        s.step_recovery(1., true);
        assert_eq!(s.drops.len(), 1);
        s.pilot.cargo.clear();
        s.step_recovery(1., true);
        s.step_recovery(1., true);
        assert_eq!(s.pilot.cargo_qty(Commodity::Metal), 2);
        assert!(s.drops.is_empty());
    }
    #[test]
    fn locked_or_unlocked_side_or_rear_raiders_cannot_take_damage() {
        let mut s = fleet();
        let pilot = s.pilot.pos;
        let hp = s.raiders[0].hp;
        let shield = s.raiders[0].shield;
        for locked in [false, true] {
            s.pilot.locked_raider_id = locked.then(|| s.raiders[0].id.clone());
            for pos in [pilot.add(s.pilot.basis.right.scale(500.)),
                        pilot.sub(s.pilot.basis.forward.scale(500.))] {
                s.raiders[0].pos = pos;
                assert!(s.fire_weapon().is_err());
                assert_eq!(s.raiders[0].hp, hp);
                assert_eq!(s.raiders[0].shield, shield);
                assert_eq!(s.combat_events[0], 0);
                assert_eq!(s.pilot.weapon_cd, 0.);
            }
        }
        s.raiders[0].pos = pilot.add(s.pilot.basis.forward.scale(500.));
        s.fire_weapon().unwrap();
        assert_eq!(s.raiders[0].shield, shield - s.pilot.ship.weapon_damage());
    }

    #[test]
    fn locked_visible_raider_gets_assist_but_unlocked_or_outside_does_not() {
        let mut s = fleet();
        let system = s.universe.systems.iter_mut().find(|sys| sys.id == "merkez").unwrap();
        system.bodies.clear();
        system.stations.clear();
        let at = |s: &Simulation, forward: f64, right: f64| {
            s.pilot.pos.add(s.pilot.basis.forward.scale(forward))
                .add(s.pilot.basis.right.scale(right))
        };
        s.raiders[0].pos = at(&s, 500., 100.);
        let shield = s.raiders[0].shield;
        assert!(!s.centered(s.raiders[0].pos));
        assert!(s.fire_weapon().is_err(), "unlocked: no assist");
        s.pilot.locked_raider_id = Some(s.raiders[0].id.clone());
        s.set_aim_assist_view(Some([-0.1, 0.1, -1., 1.]));
        assert!(s.fire_weapon().is_err(), "offscreen in a narrow cockpit");
        s.set_aim_assist_view(None);
        assert!(s.fire_weapon().is_err(), "no assist outside cockpit view");
        s.set_aim_assist_view(Some([-1., 1., -1., 1.]));
        s.raiders[0].pos = at(&s, 500., 170.);
        assert!(s.fire_weapon().is_err(), "outside the assist cone");
        s.raiders[0].pos = at(&s, 500., 100.);
        s.raiders[0].system_id = "sinir".into();
        assert!(s.fire_weapon().is_err(), "no cross-system fire");
        s.raiders[0].system_id = "merkez".into();
        s.raiders[0].pos = at(&s, s.pilot.ship.weapon_range() + 100., 100.);
        assert!(s.fire_weapon().is_err(), "no extended range");
        s.raiders[0].pos = at(&s, 500., 100.);
        assert_eq!(s.raiders[0].shield, shield);
        assert!(s.fire_weapon().is_ok());
        assert_eq!(s.raiders[0].shield, shield - s.pilot.ship.weapon_damage());
        assert_eq!(s.pilot.player_beam_target, Some(s.raiders[0].pos));
    }

    #[test]
    fn direct_target_takes_precedence_over_assisted_lock() {
        let mut s = fleet();
        let system = s.universe.systems.iter_mut().find(|sys| sys.id == "merkez").unwrap();
        system.bodies.clear();
        system.stations.clear();
        let p = s.pilot.pos;
        let b = s.pilot.basis;
        s.raiders[0].pos = p.add(b.forward.scale(500.)).add(b.right.scale(100.));
        s.pilot.locked_raider_id = Some(s.raiders[0].id.clone());
        let mut other = s.raiders[0].clone();
        other.id = "direct".into();
        other.pos = p.add(b.forward.scale(700.));
        s.raiders.push(other);
        let shield = s.raiders[0].shield;
        assert_eq!(s.aimed_raider().unwrap().id, "direct");
        s.fire_weapon().unwrap();
        assert_eq!(s.raiders[0].shield, shield);
        assert_eq!(s.raiders[1].shield, shield - s.pilot.ship.weapon_damage());
    }

    #[test]
    fn online_pickup_is_not_local_mining_and_expires_in_port() {
        let mut s = fleet();
        s.online_cargo = true;
        s.raiders[0].hp = 1.;
        s.raiders[0].shield = 0.;
        s.fire_weapon().unwrap();
        s.pilot.pos = s.drops[0].pos;
        let mut expired = s.drops[0].clone();
        s.step_recovery(0.01, true);
        assert_eq!(s.pickups.len(), 1);
        assert_eq!(s.pilot.cargo_qty(Commodity::Metal), 0);
        expired.ttl = 0.05;
        s.drops.push(expired);
        s.pilot.docked_station_id = Some("merkez_limani".into());
        s.step(0.1);
        assert!(s.drops.is_empty());
        assert_eq!(s.pickups.len(), 1);
    }

    #[test]
    fn kragor_class_controls_shield_damage_and_exact_hull_overflow() {
        for (class, expected_shield, expected_hull_damage) in [
            (Class::Scout, 1., 0.),
            (Class::Raider, 0., 1.),
            (Class::Heavy, 0., 4.),
        ] {
            let mut s = fleet();
            s.fleets.get_mut("merkez").unwrap().class = class;
            s.shield = 7.;
            s.shield_delay = 6.;
            let hull = s.pilot.hull;
            s.raiders[0].fire_cd = 0.;
            s.step_raiders(0.01);
            assert_eq!(s.combat_events[1], 1);
            assert_eq!(s.shield, expected_shield);
            assert_eq!(s.pilot.hull, hull - expected_hull_damage);
        }
    }

    #[test]
    fn ufuk_weapon_upgrades_match_the_shared_combat_table() {
        assert_eq!(weapon_damage("kesif", 3), 18.);
        assert_eq!(weapon_damage("kesif", 4), 20.);
        assert_eq!(weapon_damage("kesif", 500), 20.);
        assert!(weapon_damage("mekik", 4) < weapon_damage("kesif", 4));
    }

    #[test]
    fn incoming_and_recharge() {
        let mut s = fleet();
        let hull = s.pilot.hull;
        s.raiders[0].fire_cd = 0.;
        s.step_raiders(0.01);
        assert_eq!(s.combat_events[1], 1);
        assert_eq!(s.pilot.hull, hull);
        let hit = s.shield;
        assert!(hit < MAX_SHIELD);
        s.step_recovery(5., false);
        assert_eq!(s.shield, hit);
        s.step_recovery(2., false);
        assert!(s.shield > hit);
    }
}
