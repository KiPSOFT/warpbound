use crate::json::Json;
use crate::math::{Rng, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    Star,
    Planet,
    Moon,
    AsteroidBelt,
    Anomaly,
}

#[derive(Clone, Debug)]
pub struct CelestialBody {
    pub id: String,
    pub name: String,
    pub name_en: Option<String>,
    pub kind: BodyKind,
    pub planet_type: String,
    pub pos: Vec3,
    pub radius: f64,
    pub color: String,
    pub secondary_color: String,
    pub has_rings: bool,
    /// A new world remains off the public navigation chart until named.
    pub hidden_from_chart: bool,
    pub scannable: bool,
    pub scan_reward: i64,
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationKind {
    TradeHub,
    Outpost,
    Refinery,
    MiningPost,
    Research,
    Shipyard,
}

#[derive(Clone, Debug)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub name_en: Option<String>,
    pub under_construction: bool,
    pub system_id: String,
    pub kind: StationKind,
    pub pos: Vec3,
    pub radius: f64,
    pub dock_radius: f64,
    pub has_shipyard: bool,
    pub has_research: bool,
    pub fuel_price_per_unit: f64,
    pub description: String,
}

/// Fixed authored entrance, shared by flight, renderer and the Worker route.
#[derive(Clone, Copy, Debug)]
pub struct DockingPort {
    pub origin: Vec3,
    pub scale: f64,
    pub mouth: f64,
    pub approach: Vec3,
    pub berth: Vec3,
}
impl Station {
    pub fn hangar_capacity(&self) -> u32 {
        if self.under_construction { 2 } else { 6 }
    }
    pub fn docking_port(&self) -> DockingPort {
        let (front, width, height, offset) = if self.under_construction {
            (-0.91_f64, 1.84_f64, 0.84_f64, 0.10_f64)
        } else {
            match self.kind {
                StationKind::TradeHub => (-0.57, 0.49, 0.30, 0.),
                StationKind::Research => (-0.54, 0.39, 0.27, 0.),
                StationKind::Outpost => (-0.91818, 0.35107, 0.24305, 0.),
                StationKind::MiningPost => (-0.50, 0.40, 0.28, 0.),
                StationKind::Refinery => (-0.72, 0.41, 0.29, 0.),
                StationKind::Shipyard => (-0.77, 0.36, 0.25, 0.),
            }
        };
        let mouth = if self.under_construction { -45. } else { -92.5 };
        let model_scale = if self.under_construction { 65. } else { (38. / width).max(28. / height) };
        let exterior = self.radius * 1.18;
        let scale = exterior / model_scale;
        let origin = self.pos.sub(Vec3::new(0., offset * exterior, mouth * scale - front * exterior));
        // The outer approach is clear even when arriving from the wrong side;
        // the final corridor is straight along the actual authored port axis.
        let approach = Vec3::new(origin.x, origin.y, self.pos.z - self.radius * 1.38 - 180.);
        let berth = origin.add(Vec3::new(0., -1., 20.).scale(scale));
        DockingPort { origin, scale, mouth, approach, berth }
    }
    pub fn in_docking_approach_lane(&self, from: Vec3) -> bool {
        let port=self.docking_port();
        let front=port.origin.z+port.mouth*port.scale;
        Vec3::new(from.x-port.origin.x,from.y-port.origin.y,0.).len()<=75.
            && from.z<front-20.
    }
    pub fn docking_approach_from(&self, from: Vec3) -> Vec3 {
        let port=self.docking_port();
        let front=port.origin.z+port.mouth*port.scale;
        // Do not send a pilot already in front of the door backwards to a
        // distant preset point. Merge gently onto the lane at their distance,
        // but never begin the final run from inside the station shell.
        let z=if self.in_docking_approach_lane(from) {
            from.z.clamp(port.approach.z,front-80.)
        } else {port.approach.z};
        Vec3::new(port.origin.x,port.origin.y,z)
    }
    pub(crate) fn from_server(st: &Json, system_id: &str) -> Option<Self> {
        let id = st.get("id")?.as_str().filter(|s| !s.is_empty())?;
        let kind = match st.get("kind").and_then(Json::as_str) {
            Some("hub" | "trade_hub") => StationKind::TradeHub,
            Some("refinery") => StationKind::Refinery,
            Some("mining" | "mining_post") => StationKind::MiningPost,
            Some("research") => StationKind::Research,
            Some("shipyard") => StationKind::Shipyard,
            _ => StationKind::Outpost,
        };
        let pos = match st.get("pos").and_then(Json::as_arr) {
            Some([x, y, z]) => Vec3::new(
                x.as_f64().unwrap_or(0.),
                y.as_f64().unwrap_or(0.),
                z.as_f64().unwrap_or(3200.),
            ),
            _ => Vec3::new(2600., 120., 3800.),
        };
        let number = |key, default| st.get(key).and_then(Json::as_f64).unwrap_or(default);
        let flag = |key| st.get(key).and_then(Json::as_bool).unwrap_or(false);
        let under_construction = flag("under_construction");
        Some(Self {
            id: id.into(),
            name: st.get("name").and_then(Json::as_str).unwrap_or(id).into(),
            name_en: st.get("name_en").and_then(Json::as_str).filter(|s| !s.is_empty()).map(str::to_owned),
            system_id: system_id.into(),
            kind,
            pos,
            radius: number("radius", 220.),
            dock_radius: number("dock_r", 580.),
            under_construction,
            has_shipyard: !under_construction && flag("has_shipyard"),
            has_research: !under_construction && flag("has_research"),
            fuel_price_per_unit: number("fuel_price", 2.),
            description: st.get("description").and_then(Json::as_str).unwrap_or_default().into(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Asteroid {
    pub id: String,
    pub pos: Vec3,
    pub radius: f64,
    pub ore_remaining: f64,
    pub max_ore: f64,
    pub rot_phase: f64,
}

// Known rocky belts which are not productive mining fields. These are real
// collision bodies outside the central scan/approach corridor, with no ore and
// therefore no new economy or starter route impact.
fn barren_belt(prefix: &str, center: Vec3, seed: u64) -> Vec<Asteroid> {
    let mut rng = Rng::new(seed);
    (0..28).map(|i| {
        let a = (i as f64 / 28.) * std::f64::consts::TAU + rng.range(-0.09, 0.09);
        let d = rng.range(680., 1520.);
        Asteroid {
            id: format!("{prefix}_rock_{}", i+1),
            pos: center.add(Vec3::new(a.cos()*d, rng.range(-220., 220.), a.sin()*d)),
            radius: rng.range(32., 93.), ore_remaining: 0., max_ore: 0.,
            rot_phase: rng.range(0., std::f64::consts::TAU),
        }
    }).collect()
}

#[derive(Clone, Debug)]
pub struct WarpLane {
    pub id: String,
    pub from_system: String,
    pub to_system: String,
    pub distance_ly: f64,
    pub discovered: bool,
    pub discovered_by: Option<String>,
    pub anomaly_body_id: Option<String>,
}

// Numeric IDs are shared with SKY.FS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Sky {
    Clear = 0,
    Nebula = 1,
    Aurora = 2,
    Comet = 3,
    MeteorShower = 4,
}

impl Sky {
    pub fn from_id(id: &str) -> Self {
        match id {
            "nebula" => Self::Nebula,
            "aurora" => Self::Aurora,
            "comet" => Self::Comet,
            "meteor_shower" => Self::MeteorShower,
            _ => Self::Clear,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StarSystem {
    pub sky: Sky,
    pub id: String,
    pub name: String,
    pub name_en: String,
    pub subtitle: String,
    pub subtitle_en: String,
    pub map_x: f64,
    pub map_y: f64,
    pub sun_dir: Vec3,
    pub sun_color: String,
    pub unlocked: bool,
    pub bodies: Vec<CelestialBody>,
    pub stations: Vec<Station>,
    pub asteroids: Vec<Asteroid>,
}

#[derive(Clone, Debug)]
pub struct Universe {
    pub systems: Vec<StarSystem>,
    pub warp_lanes: Vec<WarpLane>,
}

impl Universe {
    pub fn new() -> Self {
        let mut systems = Vec::new();

        // 1. MERKEZ SİSTEMİ (G-tipi Sarı Yıldız — 360° Gerçekçi Eşmerkezli Yörüngeler)
        // Yıldız merkezde: (0, 0, -28000) | 4 farklı çeyrekte gezegenler (asla yan yana dizilmez!)
        systems.push(StarSystem {
            sky: Sky::Clear,
            id: "merkez".into(),
            name: "Merkez Sistemi".into(),
            name_en: "Core System".into(),
            subtitle: "Başlangıç Limanı ve Ticaret Merkezi".into(),
            subtitle_en: "Starting Harbor and Trade Hub".into(),
            map_x: 0.0,
            map_y: 0.0,
            sun_dir: Vec3::new(0.0, 0.12, -0.99).norm(),
            sun_color: "#ffdf9e".into(),
            unlocked: true,
            bodies: vec![
                CelestialBody {
                    id: "merkez_gunesi".into(),
                    name: "Merkez Güneşi".into(),
                    name_en: None,
                    kind: BodyKind::Star,
                    planet_type: "star".into(),
                    pos: Vec3::new(0.0, 0.0, -28000.0),
                    radius: 4400.0,
                    color: "#ffe6a3".into(),
                    secondary_color: "#ff9b42".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 220,
                    description: "G-tipi kararlı ana kol yıldızı. Merkez Sistemi'nin kütleçekim merkezi.".into(),
                },
                CelestialBody {
                    id: "kavruk_1".into(),
                    name: "Kavruk I".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "scorched_rock".into(),
                    // R = 15,000 m, angle = -140° (yıldızın arka-sol tarafında!)
                    pos: Vec3::new(-11500.0, -240.0, -37600.0),
                    radius: 1350.0,
                    color: "#9a8572".into(),
                    secondary_color: "#57483d".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 250,
                    description: "Yıldıza en yakın kavruk iç yörünge gezegeni. Yoğun kraterli silikat kabuk.".into(),
                },
                CelestialBody {
                    id: "anayurt".into(),
                    name: "Anayurt".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "terran".into(),
                    // R = 30,500 m, angle = +98° (yaşanabilir bölge, Merkez Limanı yörüngesinde!)
                    pos: Vec3::new(-4600.0, -350.0, 2200.0),
                    radius: 3200.0,
                    color: "#3e7cb8".into(),
                    secondary_color: "#69b09a".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 260,
                    description: "Yaşanabilir bölgenin kalbindeki mavi okyanuslu ana gezegen.".into(),
                },
                CelestialBody {
                    id: "kaya".into(),
                    name: "Kaya Uydusu".into(),
                    name_en: None,
                    kind: BodyKind::Moon,
                    planet_type: "rocky_moon".into(),
                    // Anayurt'un uydusu (~8.2 km uzakta yörüngede)
                    pos: Vec3::new(-11400.0, 260.0, 6800.0),
                    radius: 1150.0,
                    color: "#8e887f".into(),
                    secondary_color: "#57524c".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 240,
                    description: "Anayurt yörüngesindeki kraterli doğal uydu.".into(),
                },
                CelestialBody {
                    id: "merkez_kemeri".into(),
                    name: "Merkez Asteroit Kuşağı".into(),
                    name_en: None,
                    kind: BodyKind::AsteroidBelt,
                    planet_type: "belt".into(),
                    // R = 44,500 m, orta donma çizgisinde (Anayurt ile Altın Halka arasında!)
                    pos: Vec3::new(31460.0, 220.0, -59460.0),
                    radius: 1400.0,
                    color: "#b8a28c".into(),
                    secondary_color: "#6e5c4a".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 310,
                    description: "Anayurt ile Altın Halka arasındaki orta asteroit kuşağı.".into(),
                },
                CelestialBody {
                    id: "altin_dev".into(),
                    name: "Altın Halka".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "gas_giant_gold".into(),
                    // R = 61,000 m, angle = +15° (kuşağın dışındaki gaz devi!)
                    pos: Vec3::new(58920.0, 1450.0, -12210.0),
                    radius: 4200.0,
                    color: "#e2c385".into(),
                    secondary_color: "#9e7c48".into(),
                    has_rings: true,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 340,
                    description: "Dış yörüngedeki görkemli buz halkalı altın gaz devi.".into(),
                },
            ],
            stations: vec![
                Station {
                    id: "merkez_limani".into(),
                    name: "Merkez Limanı".into(),
                    name_en: None,
                    under_construction: false,
                    system_id: "merkez".into(),
                    kind: StationKind::TradeHub,
                    pos: Vec3::new(0.0, 0.0, 2200.0),
                    radius: 260.0,
                    dock_radius: 620.0,
                    has_shipyard: true,
                    has_research: false,
                    fuel_price_per_unit: 1.5,
                    description: "Anayurt yörüngesindeki ana ticaret merkezi, tersane ve lojistik üssü.".into(),
                },
                Station {
                    id: "yorunge_pazari".into(),
                    name: "Yörünge Pazarı".into(),
                    name_en: None,
                    under_construction: false,
                    system_id: "merkez".into(),
                    kind: StationKind::Outpost,
                    pos: Vec3::new(4200.0, 240.0, 7400.0),
                    radius: 190.0,
                    dock_radius: 550.0,
                    has_shipyard: false,
                    has_research: false,
                    fuel_price_per_unit: 1.8,
                    description: "Anayurt-Kaya Lagrange noktasındaki hızlı kurye ve serbest ticaret karakolu.".into(),
                },
                Station {
                    id: "merkez_tersanesi".into(),
                    name: "Merkez Yörünge Tersanesi".into(),
                    name_en: None,
                    under_construction: false,
                    system_id: "merkez".into(),
                    kind: StationKind::Shipyard,
                    // Altın Halka yörüngesinde (gezegen yüzeyinden ~7 km açıkta)
                    pos: Vec3::new(52600.0, 1180.0, -9200.0),
                    radius: 270.0,
                    dock_radius: 760.0,
                    has_shipyard: true,
                    has_research: false,
                    fuel_price_per_unit: 1.55,
                    description: "Altın Halka yörüngesindeki açık-çerçeveli kuru havuz ve filo tersanesi.".into(),
                },
            ],
            asteroids: barren_belt("merkez", Vec3::new(31460.,220.,-59460.), 0x5b16_c9e1),
        });

        // 2. KUŞAK SİSTEMİ (K-tipi Kızıl Cüce — Kepler Yörüngeleri + Orta Kuşak)
        let mut belt_asteroids = Vec::new();
        let mut rng = Rng::new(0xC05A_7711);
        let belt_center = Vec3::new(-40400.0, -140.0, -11290.0);
        for i in 0..24 {
            let angle = (i as f64 / 24.0) * std::f64::consts::TAU + rng.range(-0.15, 0.15);
            let dist = rng.range(380.0, 1450.0);
            let y_off = rng.range(-260.0, 260.0);
            let max_ore = rng.range(18.0, 42.0).round();
            belt_asteroids.push(Asteroid {
                id: format!("kusak_ast_{}", i + 1),
                pos: Vec3::new(
                    belt_center.x + angle.cos() * dist,
                    belt_center.y + y_off,
                    belt_center.z + angle.sin() * dist,
                ),
                radius: rng.range(38.0, 92.0),
                ore_remaining: max_ore,
                max_ore,
                rot_phase: rng.range(0.0, 6.28),
            });
        }

        systems.push(StarSystem {
            sky: Sky::MeteorShower,
            id: "kusak".into(),
            name: "Kuşak Sistemi".into(),
            name_en: "Belt System".into(),
            subtitle: "Madencilik ve Rafineri Bölgesi".into(),
            subtitle_en: "Mining and Refinery Zone".into(),
            map_x: 7.5,
            map_y: 2.5,
            sun_dir: Vec3::new(0.0, 0.12, -0.99).norm(),
            sun_color: "#ff9b63".into(),
            unlocked: true,
            bodies: vec![
                CelestialBody {
                    id: "kizil_cuce".into(),
                    name: "Kızıl Cüce".into(),
                    name_en: None,
                    kind: BodyKind::Star,
                    planet_type: "star".into(),
                    pos: Vec3::new(0.0, 0.0, -26000.0),
                    radius: 3800.0,
                    color: "#ff8c52".into(),
                    secondary_color: "#d94524".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 320,
                    description: "Turuncu-kızıl ışık saçan yoğun K-tipi cüce yıldız.".into(),
                },
                CelestialBody {
                    id: "volkan_1".into(),
                    name: "Kor Çekirdek".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "lava_world".into(),
                    // R = 14,500 m, yıldızın sağ-arkasında
                    pos: Vec3::new(11880.0, -850.0, -34320.0),
                    radius: 1650.0,
                    color: "#d94e1f".into(),
                    secondary_color: "#2b1612".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 360,
                    description: "Yıldıza aşırı yakın yörüngedeki magma nehirli lav gezegeni.".into(),
                },
                CelestialBody {
                    id: "demirtasi".into(),
                    name: "Demirtaşı".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "iron_rust".into(),
                    // R = 28,600 m, Kuşak Rafinerisi yörüngesinde
                    pos: Vec3::new(5600.0, -240.0, 2100.0),
                    radius: 2800.0,
                    color: "#a85a3a".into(),
                    secondary_color: "#69311e".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 380,
                    description: "Yüzeyi demir oksit ve ağır metallerle kaplı kayalık gezegen.".into(),
                },
                CelestialBody {
                    id: "kusak_kemeri".into(),
                    name: "Kuşak Kemeri".into(),
                    name_en: None,
                    kind: BodyKind::AsteroidBelt,
                    planet_type: "belt".into(),
                    // R = 43,000 m, orta donma çizgisinde!
                    pos: belt_center,
                    radius: 1350.0,
                    color: "#b09980".into(),
                    secondary_color: "#6e5c4a".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 400,
                    description: "Cevher bakımından zengin yoğun orta asteroit kuşağı. Madencilik lazeriyle kazılabilir.".into(),
                },
                CelestialBody {
                    id: "firtina_devi".into(),
                    name: "Kızıl Fırtına".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "gas_giant_crimson".into(),
                    // R = 60,000 m, dış yörüngede
                    pos: Vec3::new(-25360.0, 1650.0, -80380.0),
                    radius: 3900.0,
                    color: "#cc663d".into(),
                    secondary_color: "#e6ccb0".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 420,
                    description: "Kuşak dış yörüngesinde dev siklon fırtınaları barındıran kızıl gaz devi.".into(),
                },
            ],
            stations: vec![
                Station {
                    id: "kusak_rafinerisi".into(),
                    name: "Kuşak Rafinerisi".into(),
                    name_en: None,
                    under_construction: false,
                    system_id: "kusak".into(),
                    kind: StationKind::Refinery,
                    pos: Vec3::new(0.0, 0.0, 2400.0),
                    radius: 280.0,
                    dock_radius: 640.0,
                    has_shipyard: true,
                    has_research: false,
                    fuel_price_per_unit: 1.6,
                    description: "Demirtaşı yörüngesinde ham cevheri işlenmiş metale çeviren dev rafineri.".into(),
                },
                Station {
                    id: "maden_karakolu".into(),
                    name: "Maden Karakolu".into(),
                    name_en: None,
                    under_construction: false,
                    system_id: "kusak".into(),
                    kind: StationKind::MiningPost,
                    pos: Vec3::new(-36800.0, -100.0, -9800.0),
                    radius: 215.0,
                    dock_radius: 600.0,
                    has_shipyard: false,
                    has_research: false,
                    fuel_price_per_unit: 2.0,
                    description: "Kuşak Kemeri kenarında ağır plazma kırıcılı madencilik platformu.".into(),
                },
            ],
            asteroids: belt_asteroids,
        });

        // 3. SINIR SİSTEMİ (İKİLİ YILDIZ SİSTEMİ: B-tipi Mavi Dev + K-tipi Turuncu Eşlikçi!)
        systems.push(StarSystem {
            sky: Sky::Aurora,
            id: "sinir".into(),
            name: "Sınır Sistemi".into(),
            name_en: "Frontier System".into(),
            subtitle: "İkili Yıldız Araştırma ve Keşif Bölgesi".into(),
            subtitle_en: "Binary Star Research and Exploration Sector".into(),
            map_x: 14.0,
            map_y: -3.5,
            sun_dir: Vec3::new(0.0, 0.12, -0.99).norm(),
            sun_color: "#b7dcff".into(),
            unlocked: true,
            bodies: vec![
                CelestialBody {
                    id: "sinir_yildizi".into(),
                    name: "Sınır Yıldızı A".into(),
                    name_en: None,
                    kind: BodyKind::Star,
                    planet_type: "star".into(),
                    pos: Vec3::new(-3800.0, 0.0, -28900.0),
                    radius: 4400.0,
                    color: "#cfe8ff".into(),
                    secondary_color: "#6bb4ff".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 420,
                    description: "Parlak mavi-beyaz tayflı ikili sistem birincil dev yıldızı.".into(),
                },
                CelestialBody {
                    id: "sinir_yildizi_b".into(),
                    name: "Sınır Yıldızı B".into(),
                    name_en: None,
                    kind: BodyKind::Star,
                    planet_type: "star".into(),
                    pos: Vec3::new(4600.0, 420.0, -27100.0),
                    radius: 2900.0,
                    color: "#ffbe73".into(),
                    secondary_color: "#d95b24".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 440,
                    description: "Sınır Yıldızı A ile ortak kütle merkezi etrafında dönen turuncu eşlikçi yıldız.".into(),
                },
                CelestialBody {
                    id: "asit_dunya".into(),
                    name: "Sülfür Bulutu".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "venusian_haze".into(),
                    // R = 19,000 m, sağ-arka çeyrek
                    pos: Vec3::new(16110.0, -920.0, -38070.0),
                    radius: 1950.0,
                    color: "#e6c468".into(),
                    secondary_color: "#9c752b".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 450,
                    description: "İkili yıldızın sıcak iç yörüngesinde sülfürik bulutlarla örtülü gezegen.".into(),
                },
                CelestialBody {
                    id: "mavi_dev".into(),
                    name: "Mavi Dev".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "gas_giant_blue".into(),
                    // R = 31,100 m, Sınır Araştırma İstasyonu yörüngesinde
                    pos: Vec3::new(-6800.0, 220.0, 2300.0),
                    radius: 4400.0,
                    color: "#2f5f9e".into(),
                    secondary_color: "#6ba4d9".into(),
                    has_rings: true,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 520,
                    description: "Geniş halkalı mavi gaz devi. Üst atmosferinde yüksek enerjili fırtınalar görülür.".into(),
                },
                CelestialBody {
                    id: "sinir_kemeri".into(),
                    name: "Sınır Enkaz Kuşağı".into(),
                    name_en: None,
                    kind: BodyKind::AsteroidBelt,
                    planet_type: "belt".into(),
                    // R = 45,500 m, orta-dış kuşak
                    pos: Vec3::new(-39400.0, 320.0, -50750.0),
                    radius: 1400.0,
                    color: "#9eb4c7".into(),
                    secondary_color: "#52697d".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 470,
                    description: "İkili yıldızın kütleçekim rezonansında toplanmış buzlu asteroit kuşağı.".into(),
                },
                CelestialBody {
                    id: "buzul".into(),
                    name: "Buzul".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "ice_world".into(),
                    // R = 62,000 m, doğu dış yörüngede
                    pos: Vec3::new(58260.0, -1450.0, -6800.0),
                    radius: 2200.0,
                    color: "#a7cde0".into(),
                    secondary_color: "#5f8ca3".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 480,
                    description: "Dış soğuk yörüngede yeraltı okyanusu barındıran çatlak buz dünyası.".into(),
                },
                CelestialBody {
                    id: "sinir_anomali".into(),
                    name: "Karanlık Kuşak Warp İzi".into(),
                    name_en: None,
                    kind: BodyKind::Anomaly,
                    planet_type: "anomaly".into(),
                    // R = 76,000 m, en dış sınırda
                    pos: Vec3::new(23480.0, 520.0, 44280.0),
                    radius: 320.0,
                    color: "#6df0d8".into(),
                    secondary_color: "#9a6bff".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 1100,
                    description: "Haritalanmamış bir warp koridorunun uzay-zaman kırılımı. Tarayıp araştırma istasyonuna teslim ederek rotayı aç!".into(),
                },
            ],
            stations: vec![Station {
                id: "sinir_arastirma".into(),
                name: "Sınır Araştırma İstasyonu".into(),
                name_en: None,
                under_construction: false,
                system_id: "sinir".into(),
                kind: StationKind::Research,
                pos: Vec3::new(0.0, 0.0, 2300.0),
                radius: 250.0,
                dock_radius: 620.0,
                has_shipyard: true,
                has_research: true,
                fuel_price_per_unit: 2.1,
                description: "Mavi Dev yörüngesinde keşif verilerinin toplandığı ve yeni warp rotalarının onaylandığı bilim üssü.".into(),
            }],
            asteroids: barren_belt("sinir", Vec3::new(-39400.,320.,-50750.), 0x5b16_c9e2),
        });

        // 4. KARANLIK KUŞAK (Yaşlı Morötesi Yıldız — Alaca -> Orta Kristal Kuşağı -> Karanlık Titan)
        let mut deep_asteroids = Vec::new();
        let deep_center = Vec3::new(6200.0, 120.0, 3800.0);
        for i in 0..18 {
            let angle = (i as f64 / 18.0) * std::f64::consts::TAU + rng.range(-0.1, 0.1);
            let dist = rng.range(350.0, 1200.0);
            let max_ore = rng.range(35.0, 65.0).round();
            deep_asteroids.push(Asteroid {
                id: format!("derin_ast_{}", i + 1),
                pos: Vec3::new(
                    deep_center.x + angle.cos() * dist,
                    deep_center.y + rng.range(-200.0, 200.0),
                    deep_center.z + angle.sin() * dist,
                ),
                radius: rng.range(42.0, 95.0),
                ore_remaining: max_ore,
                max_ore,
                rot_phase: rng.range(0.0, 6.28),
            });
        }

        systems.push(StarSystem {
            sky: Sky::Nebula,
            id: "karanlik_kusak".into(),
            name: "Karanlık Kuşak".into(),
            name_en: "Dark Belt".into(),
            subtitle: "Keşfedilen Derin Maden Sahası".into(),
            subtitle_en: "Charted Deep Mining Frontier".into(),
            map_x: 21.5,
            map_y: 1.5,
            sun_dir: Vec3::new(0.0, 0.12, -0.99).norm(),
            sun_color: "#c6a8ff".into(),
            unlocked: false, // Unlocked when sinir_anomali route is delivered!
            bodies: vec![
                CelestialBody {
                    id: "solgun_yildiz".into(),
                    name: "Solgun Yıldız".into(),
                    name_en: None,
                    kind: BodyKind::Star,
                    planet_type: "star".into(),
                    pos: Vec3::new(0.0, 0.0, -26000.0),
                    radius: 3400.0,
                    color: "#d4c2ff".into(),
                    secondary_color: "#7f5cd6".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 650,
                    description: "Morötesi parıltılı yaşlı yıldız.".into(),
                },
                CelestialBody {
                    id: "alaca_dunya".into(),
                    name: "Alaca Dünya".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "biolum_world".into(),
                    // R = 16,500 m, iç-orta yörüngede
                    pos: Vec3::new(-14290.0, -880.0, -17750.0),
                    radius: 2600.0,
                    color: "#4452b8".into(),
                    secondary_color: "#22e0cc".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 690,
                    description: "Gece yarımküresinde biyolüminesans ormanları parlayan gizemli dünya.".into(),
                },
                CelestialBody {
                    id: "kristal_kemeri".into(),
                    name: "Kristal Maden Sahası".into(),
                    name_en: None,
                    kind: BodyKind::AsteroidBelt,
                    planet_type: "belt".into(),
                    // R = 30,500 m, orta kuşakta!
                    pos: deep_center,
                    radius: 1300.0,
                    color: "#9fd4e8".into(),
                    secondary_color: "#4e7c94".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 750,
                    description: "Yüksek saflıkta cevher içeren bakir orta asteroit sahası.".into(),
                },
                CelestialBody {
                    id: "metan_dunya".into(),
                    name: "Karanlık Titan".into(),
                    name_en: None,
                    kind: BodyKind::Planet,
                    planet_type: "methane_tundra".into(),
                    // R = 48,000 m, dış yörüngede
                    pos: Vec3::new(37820.0, 1480.0, -55550.0),
                    radius: 2900.0,
                    color: "#c8904a".into(),
                    secondary_color: "#2c3448".into(),
                    has_rings: true,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 780,
                    description: "Dış soğuk yörüngede hidrokarbon gölleri ve kehribar sisli atmosfer.".into(),
                },
                CelestialBody {
                    id: "karanlik_anomali".into(),
                    name: "Bilinmeyen Sınır Warp İzi".into(),
                    name_en: None,
                    kind: BodyKind::Anomaly,
                    planet_type: "anomaly".into(),
                    // R = 64,000 m, en dış sınırda
                    pos: Vec3::new(-33920.0, 620.0, 28270.0),
                    radius: 320.0,
                    color: "#7fffe4".into(),
                    secondary_color: "#c084ff".into(),
                    has_rings: false,
                    hidden_from_chart: false,
                    scannable: true,
                    scan_reward: 1350,
                    description: "Karanlık Kuşak'ın ötesine uzanan gizemli warp sinyali. Taranıp teslim edildiğinde Universea yeni bir yıldız sistemi keşfini çözümler!".into(),
                },
            ],
            stations: vec![Station {
                id: "derin_platform".into(),
                name: "Derin Maden Platformu".into(),
                name_en: None,
                under_construction: false,
                system_id: "karanlik_kusak".into(),
                kind: StationKind::MiningPost,
                pos: Vec3::new(0.0, 0.0, 2400.0),
                radius: 220.0,
                dock_radius: 600.0,
                has_shipyard: false,
                has_research: false,
                fuel_price_per_unit: 2.3,
                description: "Yeni açılan Karanlık Kuşak maden sahasındaki ileri madencilik platformu.".into(),
            }],
            asteroids: deep_asteroids,
        });

        let warp_lanes = vec![
            WarpLane {
                id: "merkez_kusak".into(),
                from_system: "merkez".into(),
                to_system: "kusak".into(),
                distance_ly: 7.9,
                discovered: true,
                discovered_by: None,
                anomaly_body_id: None,
            },
            WarpLane {
                id: "kusak_sinir".into(),
                from_system: "kusak".into(),
                to_system: "sinir".into(),
                distance_ly: 8.8,
                discovered: true,
                discovered_by: None,
                anomaly_body_id: None,
            },
            WarpLane {
                id: "merkez_sinir".into(),
                from_system: "merkez".into(),
                to_system: "sinir".into(),
                distance_ly: 14.4,
                discovered: true,
                discovered_by: None,
                anomaly_body_id: None,
            },
            WarpLane {
                id: "sinir_karanlik".into(),
                from_system: "sinir".into(),
                to_system: "karanlik_kusak".into(),
                distance_ly: 9.0,
                discovered: false,
                discovered_by: None,
                anomaly_body_id: Some("sinir_anomali".into()),
            },
        ];

        Self {
            systems,
            warp_lanes,
        }
    }

    pub fn system(&self, id: &str) -> Option<&StarSystem> {
        self.systems.iter().find(|s| s.id == id)
    }

    pub fn system_mut(&mut self, id: &str) -> Option<&mut StarSystem> {
        self.systems.iter_mut().find(|s| s.id == id)
    }

    pub fn find_station(&self, station_id: &str) -> Option<(&StarSystem, &Station)> {
        for sys in &self.systems {
            if let Some(st) = sys.stations.iter().find(|s| s.id == station_id) {
                return Some((sys, st));
            }
        }
        None
    }

    pub fn find_body(&self, body_id: &str) -> Option<(&StarSystem, &CelestialBody)> {
        for sys in &self.systems {
            if let Some(b) = sys.bodies.iter().find(|b| b.id == body_id) {
                return Some((sys, b));
            }
        }
        None
    }

    pub fn upsert_dynamic_system(
        &mut self,
        mut sys: StarSystem,
        parent_system_id: &str,
        lane_id: &str,
        distance_ly: f64,
        discovered_by: Option<String>,
    ) {
        if sys.asteroids.is_empty() {
            let mut seed: u64 = 0x517cc1b727220a95;
            for b in sys.id.bytes() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(b as u64);
            }
            let mut rng = Rng::new(seed | 1);
            // Spawn mineable asteroids right around the system's mid-system AsteroidBelt body!
            let center = sys
                .bodies
                .iter()
                .find(|b| b.kind == BodyKind::AsteroidBelt)
                .map(|b| b.pos)
                .unwrap_or(Vec3::new(-2200.0, 140.0, 4400.0));
            for i in 0..16 {
                let ang = (i as f64 / 16.0) * std::f64::consts::TAU + rng.range(-0.2, 0.2);
                let dist = rng.range(420.0, 1250.0);
                sys.asteroids.push(Asteroid {
                    id: format!("{}_ast_{}", sys.id, i + 1),
                    pos: Vec3::new(
                        center.x + ang.cos() * dist,
                        center.y + rng.range(-220.0, 220.0),
                        center.z + ang.sin() * dist,
                    ),
                    radius: rng.range(24.0, 56.0),
                    ore_remaining: rng.range(8.0, 18.0),
                    max_ore: 18.0,
                    rot_phase: rng.range(0.0, 6.28),
                });
            }
        }
        let sys_id = sys.id.clone();
        if let Some(existing) = self.systems.iter_mut().find(|s| s.id == sys_id) {
            let extra_stations: Vec<Station> = existing
                .stations
                .iter()
                .filter(|st| !sys.stations.iter().any(|ns| ns.id == st.id))
                .cloned()
                .collect();
            *existing = sys;
            existing.stations.extend(extra_stations);
        } else {
            self.systems.push(sys);
        }
        if !lane_id.is_empty() && !parent_system_id.is_empty() {
            if let Some(lane) = self.warp_lanes.iter_mut().find(|l| l.id == lane_id) {
                lane.discovered = true;
                if discovered_by.is_some() {
                    lane.discovered_by = discovered_by;
                }
            } else {
                self.warp_lanes.push(WarpLane {
                    id: lane_id.to_string(),
                    from_system: parent_system_id.to_string(),
                    to_system: sys_id,
                    distance_ly: distance_ly.max(2.0),
                    discovered: true,
                    discovered_by,
                    anomaly_body_id: None,
                });
            }
        }
    }

    pub fn upsert_dynamic_station(&mut self, st: Station) {
        if let Some(sys) = self.systems.iter_mut().find(|s| s.id == st.system_id) {
            if let Some(existing) = sys.stations.iter_mut().find(|x| x.id == st.id) {
                *existing = st;
            } else {
                sys.stations.push(st);
            }
        }
    }

    pub fn system_distance_ly(&self, from_id: &str, to_id: &str) -> Option<f64> {
        if from_id == to_id {
            return Some(0.0);
        }
        for lane in &self.warp_lanes {
            if (lane.from_system == from_id && lane.to_system == to_id)
                || (lane.from_system == to_id && lane.to_system == from_id)
            {
                return Some(lane.distance_ly);
            }
        }
        let a = self.system(from_id)?;
        let b = self.system(to_id)?;
        let dx = a.map_x - b.map_x;
        let dy = a.map_y - b.map_y;
        Some((dx * dx + dy * dy).sqrt())
    }

    pub fn lane_between(&self, from_id: &str, to_id: &str) -> Option<&WarpLane> {
        self.warp_lanes.iter().find(|l| {
            (l.from_system == from_id && l.to_system == to_id)
                || (l.from_system == to_id && l.to_system == from_id)
        })
    }

    pub fn can_warp_between(&self, from_id: &str, to_id: &str, max_range_ly: f64) -> Result<f64, String> {
        let (_hops, total_ly) = self.find_warp_route(from_id, to_id, max_range_ly)?;
        Ok(total_ly)
    }

    /// Shortest-path multi-hop warp router across discovered warp lanes within ship warp range.
    /// Returns `(hops_excluding_start, total_distance_ly)`.
    pub fn find_warp_route(&self, from_id: &str, to_id: &str, max_range_ly: f64) -> Result<(Vec<String>, f64), String> {
        if from_id == to_id {
            return Err("Zaten bu sistemdesiniz.".into());
        }
        let target = self
            .system(to_id)
            .ok_or_else(|| "Hedef sistem bulunamadı.".to_string())?;
        if !target.unlocked {
            return Err("Bu sisteme giden warp rotası henüz haritalanmadı.".into());
        }

        // Dijkstra over unlocked systems using discovered warp lanes within single-jump range
        let mut dist: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
        let mut prev: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        let mut visited: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        dist.insert(from_id.to_string(), 0.0);

        loop {
            let mut next_node: Option<(String, f64)> = None;
            for (node, &d) in &dist {
                if visited.contains(node) {
                    continue;
                }
                if next_node.is_none() || d < next_node.as_ref().unwrap().1 {
                    next_node = Some((node.clone(), d));
                }
            }
            let (cur, cur_d) = match next_node {
                Some(n) => n,
                None => break,
            };
            if cur == to_id {
                let mut path = Vec::new();
                let mut step = to_id.to_string();
                while step != from_id {
                    path.push(step.clone());
                    step = match prev.get(&step) {
                        Some(p) => p.clone(),
                        None => break,
                    };
                }
                path.reverse();
                return Ok((path, cur_d));
            }
            visited.insert(cur.clone());

            for lane in &self.warp_lanes {
                if !lane.discovered || lane.distance_ly > max_range_ly + 1e-6 {
                    continue;
                }
                let neighbor = if lane.from_system == cur {
                    &lane.to_system
                } else if lane.to_system == cur {
                    &lane.from_system
                } else {
                    continue;
                };
                if let Some(ns) = self.system(neighbor) {
                    if !ns.unlocked {
                        continue;
                    }
                }
                let alt = cur_d + lane.distance_ly;
                if alt < *dist.get(neighbor).unwrap_or(&f64::INFINITY) {
                    dist.insert(neighbor.clone(), alt);
                    prev.insert(neighbor.clone(), cur.clone());
                }
            }
        }

        let direct_ly = self.system_distance_ly(from_id, to_id).unwrap_or(0.0);
        Err(format!(
            "Warp menzili yetersiz ({:.1} IY; gemi menzili {:.1} IY). Warp motorunu yükseltin.",
            direct_ly, max_range_ly
        ))
    }
}
