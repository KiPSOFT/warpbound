use super::{Commodity, Simulation, Vec3};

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
    pub fn shield(self) -> f64 {
        match self {
            Self::Scout => 12.,
            Self::Raider => 25.,
            Self::Heavy => 50.,
        }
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
    fn guest_fleet_aim_shield_and_drop() {
        let mut s = fleet();
        let hp = s.raiders[0].hp;
        assert_eq!(s.raiders[0].shield, 50.);
        s.fire_weapon().unwrap();
        assert_eq!(
            s.raiders[0].shield,
            50. - 1.5 * s.pilot.ship.weapon_damage()
        );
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
