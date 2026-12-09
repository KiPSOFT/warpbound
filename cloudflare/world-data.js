// Shared base universe constants used by both the public game Worker and the isolated Universea Admin Worker.
// Aligned 1-to-1 with crates/yorunge-core/src/universe.rs (concentric orbital physics around each system's star!).

export const COMMODITIES = {
  cevher: { id: "cevher", name: "Ham Cevher", base: 48 },
  metal: { id: "metal", name: "İşlenmiş Metal", base: 95 },
  gida: { id: "gida", name: "Gıda Erzakı", base: 42 },
  teknoloji: { id: "teknoloji", name: "Teknoloji Modülü", base: 165 },
  yakit_hucresi: { id: "yakit_hucresi", name: "Yakıt Hücresi", base: 68 },
  tibbi: { id: "tibbi", name: "Tıbbi Malzeme", base: 115 },
};

// 20 Astrophysical Planet Archetypes grouped by orbital thermal zone
export const PLANET_ARCHETYPES = [
  { id: "lava_world", name: "Lav Dünyası", zone: "inner", radius: [1300, 1900], rings: false, color: "#d94e1f", color2: "#2b1612" },
  { id: "scorched_rock", name: "Kavruk Kaya", zone: "inner", radius: [1150, 1650], rings: false, color: "#9a8572", color2: "#57483d" },
  { id: "sulfur_volcanic", name: "Kükürt Volkanik", zone: "inner", radius: [1300, 1850], rings: false, color: "#e6c938", color2: "#7a3b14" },
  { id: "venusian_haze", name: "Asit Bulutlu Venüs", zone: "inner", radius: [1700, 2300], rings: false, color: "#e6c468", color2: "#9c752b" },
  { id: "hot_jupiter", name: "Sıcak Jüpiter", zone: "inner", radius: [3400, 4400], rings: false, color: "#e06424", color2: "#6b180e" },

  { id: "terran", name: "Yeryüzü (Terran)", zone: "habitable", radius: [2600, 3400], rings: false, color: "#3e7cb8", color2: "#4b9e6c" },
  { id: "ocean_world", name: "Okyanus Dünyası", zone: "habitable", radius: [2500, 3300], rings: false, color: "#1c8eb8", color2: "#0a3666" },
  { id: "desert_dune", name: "Çöl / Kumul", zone: "habitable", radius: [2200, 3000], rings: false, color: "#d9a452", color2: "#8c5726" },
  { id: "jungle_super", name: "Orman Süper-Dünya", zone: "habitable", radius: [2800, 3600], rings: false, color: "#2b9452", color2: "#124c4a" },
  { id: "savanna_steppe", name: "Savan / Bozkır", zone: "habitable", radius: [2300, 3100], rings: false, color: "#b58c44", color2: "#226b82" },
  { id: "iron_rust", name: "Demirtaşı (Kızıl Çöl)", zone: "habitable", radius: [2100, 2900], rings: false, color: "#a85a3a", color2: "#69311e" },
  { id: "biolum_world", name: "Biyolüminesans Dünya", zone: "habitable", radius: [2300, 3100], rings: false, color: "#4452b8", color2: "#22e0cc" },
  { id: "eyeball_locked", name: "Gelgit Kilitli Dünya", zone: "habitable", radius: [2100, 2800], rings: false, color: "#c99254", color2: "#a8d2eb" },

  { id: "gas_giant_blue", name: "Mavi Gaz Devi", zone: "outer", radius: [3800, 4600], rings: true, color: "#2f5f9e", color2: "#6ba4d9" },
  { id: "gas_giant_gold", name: "Altın Halkalı Dev", zone: "outer", radius: [3800, 4500], rings: true, color: "#e2c385", color2: "#9e7c48" },
  { id: "gas_giant_crimson", name: "Fırtınalı Kızıl Dev", zone: "outer", radius: [3700, 4500], rings: false, color: "#cc663d", color2: "#e6ccb0" },
  { id: "gas_giant_emerald", name: "Zümrüt Gaz Devi", zone: "outer", radius: [3600, 4400], rings: true, color: "#2eb88d", color2: "#125c4c" },

  { id: "ice_world", name: "Buzul Dünyası", zone: "cryo", radius: [1900, 2600], rings: false, color: "#a7cde0", color2: "#4d7f99" },
  { id: "methane_tundra", name: "Metan Tundrası", zone: "cryo", radius: [2200, 3000], rings: true, color: "#c8904a", color2: "#2c3448" },
  { id: "rocky_moon", name: "Kraterli Kaya Uydusu", zone: "moon", radius: [950, 1400], rings: false, color: "#8e887f", color2: "#57524c" },
];

export const STATION_ARCHETYPES = ["hub", "refinery", "research", "outpost", "mining", "shipyard"];

export const STATIONS = {
  merkez_limani: { id: "merkez_limani", name: "Merkez Limanı", system_id: "merkez", kind: "hub", pos: [0, 0, 2200], radius: 260, dock_r: 620, fuel_price: 1.5, has_shipyard: true, has_research: false },
  yorunge_pazari: { id: "yorunge_pazari", name: "Yörünge Pazarı", system_id: "merkez", kind: "outpost", pos: [4200, 240, 7400], radius: 190, dock_r: 550, fuel_price: 1.8, has_shipyard: false, has_research: false },
  merkez_tersanesi: { id: "merkez_tersanesi", name: "Merkez Yörünge Tersanesi", system_id: "merkez", kind: "shipyard", pos: [52600, 1180, -9200], radius: 270, dock_r: 760, fuel_price: 1.55, has_shipyard: true, has_research: false },
  kusak_rafinerisi: { id: "kusak_rafinerisi", name: "Kuşak Rafinerisi", system_id: "kusak", kind: "refinery", pos: [0, 0, 2400], radius: 280, dock_r: 640, fuel_price: 1.6, has_shipyard: true, has_research: false },
  maden_karakolu: { id: "maden_karakolu", name: "Maden Karakolu", system_id: "kusak", kind: "mining", pos: [-36800, -100, -9800], radius: 215, dock_r: 600, fuel_price: 2.0, has_shipyard: false, has_research: false },
  sinir_arastirma: { id: "sinir_arastirma", name: "Sınır Araştırma İstasyonu", system_id: "sinir", kind: "research", pos: [0, 0, 2300], radius: 250, dock_r: 620, fuel_price: 2.1, has_shipyard: true, has_research: true },
  derin_platform: { id: "derin_platform", name: "Derin Maden Platformu", system_id: "karanlik_kusak", kind: "mining", pos: [0, 0, 2400], radius: 220, dock_r: 600, fuel_price: 2.3, has_shipyard: false, has_research: false },
};

export const SYSTEMS = {
  merkez: { id: "merkez", name: "Merkez Sistemi", coords: [0, 0] },
  kusak: { id: "kusak", name: "Kuşak Sistemi", coords: [7.5, 2.5] },
  sinir: { id: "sinir", name: "Sınır Sistemi", coords: [14.0, -3.5] },
  karanlik_kusak: { id: "karanlik_kusak", name: "Karanlık Kuşak", coords: [21.5, 1.5] },
};

export const BODIES = {
  merkez_gunesi: { id: "merkez_gunesi", name: "Merkez Güneşi", system_id: "merkez", pos: [0, 0, -28000], radius: 4400, reward: 220, kind: "body", lane_id: null },
  kavruk_1: { id: "kavruk_1", name: "Kavruk I", system_id: "merkez", pos: [-11500, -900, -37600], radius: 1350, reward: 250, kind: "body", lane_id: null },
  anayurt: { id: "anayurt", name: "Anayurt", system_id: "merkez", pos: [-4600, -350, 2200], radius: 3200, reward: 260, kind: "body", lane_id: null },
  kaya: { id: "kaya", name: "Kaya Uydusu", system_id: "merkez", pos: [-11400, 260, 6800], radius: 1150, reward: 240, kind: "body", lane_id: null },
  merkez_kemeri: { id: "merkez_kemeri", name: "Merkez Asteroit Kuşağı", system_id: "merkez", pos: [31460, 220, -59460], radius: 1400, reward: 310, kind: "body", lane_id: null },
  altin_dev: { id: "altin_dev", name: "Altın Halka", system_id: "merkez", pos: [58920, 1450, -12210], radius: 4200, reward: 340, kind: "body", lane_id: null },

  kizil_cuce: { id: "kizil_cuce", name: "Kızıl Cüce", system_id: "kusak", pos: [0, 0, -26000], radius: 3800, reward: 320, kind: "body", lane_id: null },
  volkan_1: { id: "volkan_1", name: "Kor Çekirdek", system_id: "kusak", pos: [11880, -850, -34320], radius: 1650, reward: 360, kind: "body", lane_id: null },
  demirtasi: { id: "demirtasi", name: "Demirtaşı", system_id: "kusak", pos: [5600, -240, 2100], radius: 2800, reward: 380, kind: "body", lane_id: null },
  kusak_kemeri: { id: "kusak_kemeri", name: "Kuşak Kemeri", system_id: "kusak", pos: [-40400, -140, -11290], radius: 1350, reward: 400, kind: "body", lane_id: null },
  firtina_devi: { id: "firtina_devi", name: "Kızıl Fırtına", system_id: "kusak", pos: [-25360, 1650, -80380], radius: 3900, reward: 420, kind: "body", lane_id: null },

  sinir_yildizi: { id: "sinir_yildizi", name: "Sınır Yıldızı A", system_id: "sinir", pos: [-3800, 0, -28900], radius: 4400, reward: 420, kind: "body", lane_id: null },
  sinir_yildizi_b: { id: "sinir_yildizi_b", name: "Sınır Yıldızı B", system_id: "sinir", pos: [4600, 420, -27100], radius: 2900, reward: 440, kind: "body", lane_id: null },
  asit_dunya: { id: "asit_dunya", name: "Sülfür Bulutu", system_id: "sinir", pos: [16110, -920, -38070], radius: 1950, reward: 450, kind: "body", lane_id: null },
  mavi_dev: { id: "mavi_dev", name: "Mavi Dev", system_id: "sinir", pos: [-6800, 220, 2300], radius: 4400, reward: 520, kind: "body", lane_id: null },
  sinir_kemeri: { id: "sinir_kemeri", name: "Sınır Enkaz Kuşağı", system_id: "sinir", pos: [-39400, 320, -50750], radius: 1400, reward: 470, kind: "body", lane_id: null },
  buzul: { id: "buzul", name: "Buzul", system_id: "sinir", pos: [58260, -1450, -6800], radius: 2200, reward: 480, kind: "body", lane_id: null },
  sinir_anomali: { id: "sinir_anomali", name: "Karanlık Kuşak Warp İzi", system_id: "sinir", pos: [23480, 520, 44280], radius: 320, reward: 1100, kind: "route", lane_id: "sinir_karanlik" },

  solgun_yildiz: { id: "solgun_yildiz", name: "Solgun Yıldız", system_id: "karanlik_kusak", pos: [0, 0, -26000], radius: 3400, reward: 650, kind: "body", lane_id: null },
  alaca_dunya: { id: "alaca_dunya", name: "Alaca Dünya", system_id: "karanlik_kusak", pos: [-14290, -880, -17750], radius: 2600, reward: 690, kind: "body", lane_id: null },
  kristal_kemeri: { id: "kristal_kemeri", name: "Kristal Maden Sahası", system_id: "karanlik_kusak", pos: [6200, 120, 3800], radius: 1300, reward: 750, kind: "body", lane_id: null },
  metan_dunya: { id: "metan_dunya", name: "Karanlık Titan", system_id: "karanlik_kusak", pos: [37820, 1480, -55550], radius: 2900, reward: 780, kind: "body", lane_id: null },
  karanlik_anomali: { id: "karanlik_anomali", name: "Bilinmeyen Sınır Warp İzi", system_id: "karanlik_kusak", pos: [-33920, 620, 28270], radius: 320, reward: 1350, kind: "route", lane_id: null, frontier_discovery: true },
};

export const BASE_WORLD = { SYSTEMS, STATIONS, BODIES, COMMODITIES, PLANET_ARCHETYPES, STATION_ARCHETYPES };
