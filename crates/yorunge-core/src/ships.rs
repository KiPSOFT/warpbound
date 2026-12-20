#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipClass {
    Mekik,
    YukGemisi,
    Madenci,
    Kesif,
    Poyraz,
    Siper,
    Atlas,
}

#[derive(Clone, Debug)]
pub struct ShipSpec {
    pub class: ShipClass,
    pub id: &'static str,
    pub name: &'static str,
    pub role: &'static str,
    pub description: &'static str,
    pub price: i64,
    pub base_cargo: u32,
    pub base_fuel: f64,
    pub base_hull: f64,
    pub base_warp_range: f64, // Light-years
    pub max_speed: f64,       // m/s
    pub accel: f64,           // m/s^2
    pub strafe_accel: f64,    // m/s^2
    pub turn_rate: f64,       // rad/s
    pub fuel_burn_rate: f64,  // fuel per LY
    pub mining_power: f64,    // ore per second
    pub scan_speed: f64,      // progress per second
    pub scan_range: f64,      // meters
    pub sensor_range: f64,    // meters (radar & direct msg)
}

impl ShipClass {
    pub fn all() -> &'static [ShipClass] {
        &[
            ShipClass::Mekik,
            ShipClass::YukGemisi,
            ShipClass::Madenci,
            ShipClass::Poyraz,
            ShipClass::Siper,
            ShipClass::Atlas,
            ShipClass::Kesif,
        ]
    }

    pub fn from_id(id: &str) -> Option<ShipClass> {
        match id {
            "mekik" => Some(ShipClass::Mekik),
            "yuk_gemisi" => Some(ShipClass::YukGemisi),
            "madenci" => Some(ShipClass::Madenci),
            "kesif" => Some(ShipClass::Kesif),
            "poyraz" => Some(ShipClass::Poyraz),
            "siper" => Some(ShipClass::Siper),
            "atlas" => Some(ShipClass::Atlas),
            _ => None,
        }
    }

    pub fn spec(self) -> ShipSpec {
        match self {
            ShipClass::Mekik => ShipSpec {
                class: ShipClass::Mekik,
                id: "mekik",
                name: "Kırlangıç M-1 (Mekik)",
                role: "Kurye ve Hızlı Teslimat",
                description: "Çevik başlangıç mekiği. Küçük kurye işleri ve istasyonlar arası hızlı teslimatlar için ideal.",
                price: 0,
                base_cargo: 12,
                base_fuel: 100.0,
                base_hull: 100.0,
                base_warp_range: 10.5,
                max_speed: 420.0,
                accel: 260.0,
                strafe_accel: 185.0,
                turn_rate: 1.45,
                fuel_burn_rate: 3.4,
                mining_power: 0.45,
                scan_speed: 0.25,
                scan_range: 5500.0,
                sensor_range: 15000.0,
            },
            ShipClass::YukGemisi => ShipSpec {
                class: ShipClass::YukGemisi,
                id: "yuk_gemisi",
                name: "Kervan Y-4 (Yük Gemisi)",
                role: "Büyük Nakliye ve Ticaret",
                description: "Geniş ambarlı ağır nakliye gemisi. Büyük sözleşmeler ve istasyonlar arası toplu ticaret için tasarlandı.",
                price: 14000,
                base_cargo: 72,
                base_fuel: 170.0,
                base_hull: 220.0,
                base_warp_range: 12.0,
                max_speed: 310.0,
                accel: 165.0,
                strafe_accel: 115.0,
                turn_rate: 0.95,
                fuel_burn_rate: 4.2,
                mining_power: 0.35,
                scan_speed: 0.22,
                scan_range: 5000.0,
                sensor_range: 15000.0,
            },
            ShipClass::Madenci => ShipSpec {
                class: ShipClass::Madenci,
                id: "madenci",
                name: "Kazıcı D-3 (Madenci Gemisi)",
                role: "Asteroit Madenciliği",
                description: "Endüstriyel maden lazeri ve güçlendirilmiş cevher haznesi. Kuşak asteroitlerinden yüksek verimle cevher çıkarır.",
                price: 8500,
                base_cargo: 46,
                base_fuel: 145.0,
                base_hull: 180.0,
                base_warp_range: 11.5,
                max_speed: 345.0,
                accel: 195.0,
                strafe_accel: 150.0,
                turn_rate: 1.12,
                fuel_burn_rate: 3.8,
                mining_power: 1.65,
                scan_speed: 0.28,
                scan_range: 6000.0,
                sensor_range: 15000.0,
            },
            ShipClass::Kesif => ShipSpec {
                class: ShipClass::Kesif,
                id: "kesif",
                name: "Ufuk K-7 (Keşif Gemisi)",
                role: "Derin Uzay Keşfi ve Tarama",
                description: "Uzun menzilli warp çekirdeği ve gelişmiş spektrum tarayıcı. Uzak gök cisimlerini ve gizli warp rotalarını hızla haritalar.",
                price: 36000,
                base_cargo: 24,
                base_fuel: 220.0,
                base_hull: 150.0,
                base_warp_range: 20.0,
                max_speed: 470.0,
                accel: 290.0,
                strafe_accel: 210.0,
                turn_rate: 1.55,
                fuel_burn_rate: 2.5,
                mining_power: 0.50,
                scan_speed: 0.72,
                scan_range: 11000.0,
                sensor_range: 22000.0,
            },
            ShipClass::Poyraz => ShipSpec {
                class: ShipClass::Poyraz,
                id: "poyraz",
                name: "Poyraz P-2 (Ekspres Kurye)",
                role: "Yüksek Hızlı Kurye",
                description: "Kısa rotaların en hızlı gemisi. Hafif gövde ve küçük ambar karşılığında çok yüksek hız ve ivme.",
                price: 9500,
                base_cargo: 16,
                base_fuel: 105.0,
                base_hull: 82.0,
                base_warp_range: 9.5,
                max_speed: 550.0,
                accel: 350.0,
                strafe_accel: 245.0,
                turn_rate: 1.75,
                fuel_burn_rate: 2.9,
                mining_power: 0.38,
                scan_speed: 0.23,
                scan_range: 4800.0,
                sensor_range: 15000.0,
            },
            ShipClass::Siper => ShipSpec {
                class: ShipClass::Siper,
                id: "siper",
                name: "Siper S-6 (Sınır Destek)",
                role: "Sınır İkmali ve Şantiye Desteği",
                description: "Sınır şantiyelerine malzeme taşımak için dayanıklı gövde, uzun warp menzili ve geniş yakıt deposu. Ufuk kadar hızlı tarayamaz, Kervan kadar yük taşıyamaz.",
                price: 16500,
                base_cargo: 48,
                base_fuel: 205.0,
                base_hull: 280.0,
                base_warp_range: 15.5,
                max_speed: 365.0,
                accel: 210.0,
                strafe_accel: 160.0,
                turn_rate: 1.11,
                fuel_burn_rate: 3.5,
                mining_power: 0.45,
                scan_speed: 0.43,
                scan_range: 7600.0,
                sensor_range: 19000.0,
            },
            ShipClass::Atlas => ShipSpec {
                class: ShipClass::Atlas,
                id: "atlas",
                name: "Atlas A-9 (Ağır Nakliye)",
                role: "Yüksek Hacimli Nakliye",
                description: "Filonun en geniş ambarı uzun tedarik listelerini tek sefere sığdırır. Kervan’dan yavaş, warp menzili daha kısa ve yakıt tüketimi daha yüksektir.",
                price: 21000,
                base_cargo: 96,
                base_fuel: 185.0,
                base_hull: 245.0,
                base_warp_range: 10.5,
                max_speed: 275.0,
                accel: 140.0,
                strafe_accel: 95.0,
                turn_rate: 0.83,
                fuel_burn_rate: 5.2,
                mining_power: 0.28,
                scan_speed: 0.19,
                scan_range: 4600.0,
                sensor_range: 15000.0,
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ShipUpgrades {
    pub cargo_level: u32,  // 0..=4
    pub fuel_level: u32,   // 0..=4
    pub warp_level: u32,   // 0..=4
    pub weapon_level: u32, // 0..=4
}

impl ShipUpgrades {
    pub const MAX_LEVEL: u32 = 4;

    pub fn cargo_cost(&self) -> Option<i64> {
        if self.cargo_level >= Self::MAX_LEVEL {
            None
        } else {
            Some(650 + (self.cargo_level as i64) * 750)
        }
    }

    pub fn fuel_cost(&self) -> Option<i64> {
        if self.fuel_level >= Self::MAX_LEVEL {
            None
        } else {
            Some(500 + (self.fuel_level as i64) * 600)
        }
    }

    pub fn warp_cost(&self) -> Option<i64> {
        if self.warp_level >= Self::MAX_LEVEL {
            None
        } else {
            Some(900 + (self.warp_level as i64) * 1100)
        }
    }

    pub fn weapon_cost(&self) -> Option<i64> {
        if self.weapon_level >= Self::MAX_LEVEL {
            None
        } else {
            Some(800 + (self.weapon_level as i64) * 950)
        }
    }
}

#[derive(Clone, Debug)]
pub struct ShipConfig {
    pub class: ShipClass,
    pub upgrades: ShipUpgrades,
}

impl Default for ShipConfig {
    fn default() -> Self {
        Self {
            class: ShipClass::Mekik,
            upgrades: ShipUpgrades::default(),
        }
    }
}

impl ShipConfig {
    pub fn spec(&self) -> ShipSpec {
        self.class.spec()
    }

    pub fn cargo_capacity(&self) -> u32 {
        let base = self.spec().base_cargo;
        let bonus_per_level = match self.class {
            ShipClass::Mekik => 6,
            ShipClass::YukGemisi => 24,
            ShipClass::Madenci => 14,
            ShipClass::Kesif => 8,
            ShipClass::Poyraz => 7,
            ShipClass::Siper => 15,
            ShipClass::Atlas => 28,
        };
        base + self.upgrades.cargo_level * bonus_per_level
    }

    pub fn max_fuel(&self) -> f64 {
        self.spec().base_fuel + (self.upgrades.fuel_level as f64) * 40.0
    }

    pub fn max_hull(&self) -> f64 {
        self.spec().base_hull
    }

    pub fn warp_range(&self) -> f64 {
        self.spec().base_warp_range + (self.upgrades.warp_level as f64) * 4.5
    }

    pub fn weapon_damage(&self) -> f64 {
        crate::combat::weapon_damage(self.spec().id, self.upgrades.weapon_level)
    }

    pub fn weapon_range(&self) -> f64 {
        2100.0 + (self.upgrades.weapon_level as f64) * 300.0
    }

    pub fn weapon_cooldown(&self) -> f64 {
        (0.52 - (self.upgrades.weapon_level as f64) * 0.055).max(0.28)
    }
}
