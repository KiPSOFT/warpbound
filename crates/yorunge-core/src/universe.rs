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
    pub kind: BodyKind,
    pub pos: Vec3,
    pub radius: f64,
    pub color: String,
    pub secondary_color: String,
    pub has_rings: bool,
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
}

#[derive(Clone, Debug)]
pub struct Station {
    pub id: String,
    pub name: String,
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

#[derive(Clone, Debug)]
pub struct Asteroid {
    pub id: String,
    pub pos: Vec3,
    pub radius: f64,
    pub ore_remaining: f64,
    pub max_ore: f64,
    pub rot_phase: f64,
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

#[derive(Clone, Debug)]
pub struct StarSystem {
    pub id: String,
    pub name: String,
    pub subtitle: String,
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

        // 1. MERKEZ SİSTEMİ
        systems.push(StarSystem {
            id: "merkez".into(),
            name: "Merkez Sistemi".into(),
            subtitle: "Başlangıç Limanı ve Ticaret Merkezi".into(),
            map_x: 0.0,
            map_y: 0.0,
            sun_dir: Vec3::new(-0.62, 0.35, 0.70).norm(),
            sun_color: "#ffdf9e".into(),
            unlocked: true,
            bodies: vec![
                CelestialBody {
                    id: "merkez_gunesi".into(),
                    name: "Merkez Güneşi".into(),
                    kind: BodyKind::Star,
                    pos: Vec3::new(-38000.0, 21000.0, 42000.0),
                    radius: 4200.0,
                    color: "#ffe6a3".into(),
                    secondary_color: "#ff9b42".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 220,
                    description: "G-tipi kararlı ana kol yıldızı. Ticaret rotalarının odak noktası.".into(),
                },
                CelestialBody {
                    id: "anayurt".into(),
                    name: "Anayurt".into(),
                    kind: BodyKind::Planet,
                    pos: Vec3::new(-4200.0, -1400.0, 12500.0),
                    radius: 3200.0,
                    color: "#3e7cb8".into(),
                    secondary_color: "#69b09a".into(),
                    has_rings: true,
                    scannable: true,
                    scan_reward: 260,
                    description: "Okyanusları ve ince buz halkalarıyla Merkez Sistemi'nin yaşanabilir gezegeni.".into(),
                },
                CelestialBody {
                    id: "kaya".into(),
                    name: "Kaya Uydusu".into(),
                    kind: BodyKind::Moon,
                    pos: Vec3::new(5600.0, 1100.0, 11200.0),
                    radius: 1150.0,
                    color: "#8e887f".into(),
                    secondary_color: "#57524c".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 240,
                    description: "Anayurt'un kraterli doğal uydusu. Eski yörünge gözlemevlerine ev sahipliği yapar.".into(),
                },
            ],
            stations: vec![
                Station {
                    id: "merkez_limani".into(),
                    name: "Merkez Limanı".into(),
                    system_id: "merkez".into(),
                    kind: StationKind::TradeHub,
                    pos: Vec3::new(0.0, 0.0, 2200.0),
                    radius: 260.0,
                    dock_radius: 620.0,
                    has_shipyard: true,
                    has_research: false,
                    fuel_price_per_unit: 1.5,
                    description: "Ana yörünge ticaret merkezi, tersane ve lojistik üssü.".into(),
                },
                Station {
                    id: "yorunge_pazari".into(),
                    name: "Yörünge Pazarı".into(),
                    system_id: "merkez".into(),
                    kind: StationKind::Outpost,
                    pos: Vec3::new(3400.0, 280.0, 5600.0),
                    radius: 190.0,
                    dock_radius: 550.0,
                    has_shipyard: false,
                    has_research: false,
                    fuel_price_per_unit: 1.8,
                    description: "Kaya Uydusu rotasında hızlı kurye ve serbest ticaret karakolu.".into(),
                },
            ],
            asteroids: vec![],
        });

        // 2. KUŞAK SİSTEMİ
        let mut belt_asteroids = Vec::new();
        let mut rng = Rng::new(0xC05A_7711);
        let belt_center = Vec3::new(-2400.0, -120.0, 3900.0);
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
            id: "kusak".into(),
            name: "Kuşak Sistemi".into(),
            subtitle: "Madencilik ve Rafineri Bölgesi".into(),
            map_x: 7.5,
            map_y: 2.5,
            sun_dir: Vec3::new(0.75, 0.28, 0.59).norm(),
            sun_color: "#ff9b63".into(),
            unlocked: true,
            bodies: vec![
                CelestialBody {
                    id: "kizil_cuce".into(),
                    name: "Kızıl Cüce".into(),
                    kind: BodyKind::Star,
                    pos: Vec3::new(42000.0, 15000.0, 34000.0),
                    radius: 3600.0,
                    color: "#ff8c52".into(),
                    secondary_color: "#d94524".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 320,
                    description: "Turuncu-kızıl ışık saçan yoğun cüce yıldız.".into(),
                },
                CelestialBody {
                    id: "demirtasi".into(),
                    name: "Demirtaşı".into(),
                    kind: BodyKind::Planet,
                    pos: Vec3::new(5800.0, -1800.0, 14500.0),
                    radius: 2800.0,
                    color: "#a85a3a".into(),
                    secondary_color: "#69311e".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 380,
                    description: "Yüzeyi demir oksit ve ağır metallerle kaplı kayalık gezegen.".into(),
                },
                CelestialBody {
                    id: "kusak_kemeri".into(),
                    name: "Kuşak Kemeri".into(),
                    kind: BodyKind::AsteroidBelt,
                    pos: belt_center,
                    radius: 1350.0,
                    color: "#b09980".into(),
                    secondary_color: "#6e5c4a".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 400,
                    description: "Cevher bakımından zengin yoğun asteroit kuşağı. Madencilik lazeriyle kazılabilir.".into(),
                },
            ],
            stations: vec![
                Station {
                    id: "kusak_rafinerisi".into(),
                    name: "Kuşak Rafinerisi".into(),
                    system_id: "kusak".into(),
                    kind: StationKind::Refinery,
                    pos: Vec3::new(0.0, 0.0, 2400.0),
                    radius: 280.0,
                    dock_radius: 640.0,
                    has_shipyard: true,
                    has_research: false,
                    fuel_price_per_unit: 1.6,
                    description: "Ham cevheri işlenmiş metale çeviren dev endüstriyel rafineri.".into(),
                },
                Station {
                    id: "maden_karakolu".into(),
                    name: "Maden Karakolu".into(),
                    system_id: "kusak".into(),
                    kind: StationKind::MiningPost,
                    pos: Vec3::new(-3800.0, -160.0, 4400.0),
                    radius: 185.0,
                    dock_radius: 540.0,
                    has_shipyard: false,
                    has_research: false,
                    fuel_price_per_unit: 2.0,
                    description: "Kuşak Kemeri kenarında madenciler için ileri ikmal ve yükleme istasyonu.".into(),
                },
            ],
            asteroids: belt_asteroids,
        });

        // 3. SINIR SİSTEMİ
        systems.push(StarSystem {
            id: "sinir".into(),
            name: "Sınır Sistemi".into(),
            subtitle: "Araştırma ve Keşif Bölgesi".into(),
            map_x: 14.0,
            map_y: -3.5,
            sun_dir: Vec3::new(-0.35, 0.62, 0.70).norm(),
            sun_color: "#b7dcff".into(),
            unlocked: true,
            bodies: vec![
                CelestialBody {
                    id: "sinir_yildizi".into(),
                    name: "Sınır Yıldızı".into(),
                    kind: BodyKind::Star,
                    pos: Vec3::new(-22000.0, 36000.0, 42000.0),
                    radius: 4000.0,
                    color: "#cfe8ff".into(),
                    secondary_color: "#6bb4ff".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 420,
                    description: "Parlak mavi-beyaz tayflı genç yıldız.".into(),
                },
                CelestialBody {
                    id: "mavi_dev".into(),
                    name: "Mavi Dev".into(),
                    kind: BodyKind::Planet,
                    pos: Vec3::new(-6400.0, 1800.0, 16500.0),
                    radius: 4400.0,
                    color: "#2f5f9e".into(),
                    secondary_color: "#6ba4d9".into(),
                    has_rings: true,
                    scannable: true,
                    scan_reward: 520,
                    description: "Geniş halkalı gaz devi. Üst atmosferinde yüksek enerjili fırtınalar görülür.".into(),
                },
                CelestialBody {
                    id: "buzul".into(),
                    name: "Buzul".into(),
                    kind: BodyKind::Planet,
                    pos: Vec3::new(6200.0, -900.0, 12800.0),
                    radius: 2000.0,
                    color: "#a7cde0".into(),
                    secondary_color: "#5f8ca3".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 480,
                    description: "Kalın buz kabuğu altında yeraltı okyanusu barındıran soğuk dünya.".into(),
                },
                CelestialBody {
                    id: "sinir_anomali".into(),
                    name: "Karanlık Kuşak Warp İzi".into(),
                    kind: BodyKind::Anomaly,
                    pos: Vec3::new(3800.0, 420.0, 6200.0),
                    radius: 320.0,
                    color: "#6df0d8".into(),
                    secondary_color: "#9a6bff".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 1100,
                    description: "Haritalanmamış bir warp koridorunun uzay-zaman kırılımı. Tarayıp araştırma istasyonuna teslim ederek rotayı aç!".into(),
                },
            ],
            stations: vec![Station {
                id: "sinir_arastirma".into(),
                name: "Sınır Araştırma İstasyonu".into(),
                system_id: "sinir".into(),
                kind: StationKind::Research,
                pos: Vec3::new(0.0, 0.0, 2300.0),
                radius: 250.0,
                dock_radius: 620.0,
                has_shipyard: true,
                has_research: true,
                fuel_price_per_unit: 2.1,
                description: "Keşif verilerinin toplandığı, yeni warp rotalarının onaylandığı bilim üssü.".into(),
            }],
            asteroids: vec![],
        });

        // 4. KARANLIK KUŞAK (Keşif ile açılan yeni maden sahası - Phase 4 expansion!)
        let mut deep_asteroids = Vec::new();
        let deep_center = Vec3::new(2200.0, 120.0, 4600.0);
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
            id: "karanlik_kusak".into(),
            name: "Karanlık Kuşak".into(),
            subtitle: "Keşfedilen Derin Maden Sahası".into(),
            map_x: 21.5,
            map_y: 1.5,
            sun_dir: Vec3::new(0.45, 0.45, 0.77).norm(),
            sun_color: "#c6a8ff".into(),
            unlocked: false, // Unlocked when sinir_anomali route is delivered!
            bodies: vec![
                CelestialBody {
                    id: "solgun_yildiz".into(),
                    name: "Solgun Yıldız".into(),
                    kind: BodyKind::Star,
                    pos: Vec3::new(28000.0, 26000.0, 46000.0),
                    radius: 3400.0,
                    color: "#d4c2ff".into(),
                    secondary_color: "#7f5cd6".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 650,
                    description: "Morötesi parıltılı yaşlı yıldız.".into(),
                },
                CelestialBody {
                    id: "kristal_kemeri".into(),
                    name: "Kristal Maden Sahası".into(),
                    kind: BodyKind::AsteroidBelt,
                    pos: deep_center,
                    radius: 1300.0,
                    color: "#9fd4e8".into(),
                    secondary_color: "#4e7c94".into(),
                    has_rings: false,
                    scannable: true,
                    scan_reward: 750,
                    description: "Yüksek saflıkta cevher içeren bakir asteroit sahası.".into(),
                },
            ],
            stations: vec![Station {
                id: "derin_platform".into(),
                name: "Derin Maden Platformu".into(),
                system_id: "karanlik_kusak".into(),
                kind: StationKind::MiningPost,
                pos: Vec3::new(0.0, 0.0, 2400.0),
                radius: 210.0,
                dock_radius: 580.0,
                has_shipyard: false,
                has_research: false,
                fuel_price_per_unit: 2.3,
                description: "Yeni açılan Karanlık Kuşak maden sahasındaki ileri ikmal platformu.".into(),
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
