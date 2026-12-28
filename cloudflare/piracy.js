export const RAID_RANGE = 1800;
export const HAIL_RANGE = 3600;
export const CONVOY_SHOT_COOLDOWN = 2;
export const WANTED_SECONDS = 20 * 60;
export const RAID_MAX_TONS = 5;

const speeds = { yuk_gemisi: 215, madenci: 195, kesif: 255, mekik: 275 };

export const PIRACY_SCHEMA = [
  `CREATE TABLE IF NOT EXISTS convoy_raids (
    seq INTEGER PRIMARY KEY,
    raid_key TEXT NOT NULL UNIQUE,
    attempt_id TEXT NOT NULL,
    pilot_name TEXT NOT NULL,
    wanted_until INTEGER NOT NULL
  )`,
  `CREATE TABLE IF NOT EXISTS convoy_encounters (
    raid_key TEXT NOT NULL, pilot_name TEXT NOT NULL, expires_unix INTEGER NOT NULL,
    last_shot INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (raid_key, pilot_name)
  )`,
  `CREATE TABLE IF NOT EXISTS convoy_damage (
    raid_key TEXT PRIMARY KEY, damage INTEGER NOT NULL, expires_unix INTEGER NOT NULL
  )`,
  "CREATE INDEX IF NOT EXISTS idx_convoy_damage_expiry ON convoy_damage(expires_unix)",
  "CREATE INDEX IF NOT EXISTS idx_convoy_encounters_pilot ON convoy_encounters(pilot_name, expires_unix)",
  "CREATE INDEX IF NOT EXISTS idx_convoy_raids_pilot_seq ON convoy_raids(pilot_name, seq DESC)",
];

export function deniesSafeDock(wantedUntil, station, now) {
  return Number(wantedUntil) > now && station?.system_id === "merkez";
}

// Exact distance to the full horizontal circle. Sampling polygon chords can
// miss the small arcs between samples; every point of each dispatch must stay
// outside station and celestial clearance spheres.
export function orbitClearance(center, radius, point) {
  const radial = Math.hypot(point[0]-center[0], point[2]-center[2]);
  return Math.hypot(radial-radius, point[1]-center[1]);
}

const hash = text => [...text].reduce((h, ch) => (Math.imul(h, 31) + ch.charCodeAt(0)) >>> 0, 17);

// Dispatch temperament is stable and server-owned: retrying the radio call
// or switching pilots does not reroll a refusal.
export const refusesDemand = raidKey => hash(raidKey) % 100 < 45;

function patrol(convoy, world, now) {
  const system = convoy.system_id;
  const stations = Object.values(world.allStations).filter(s => s.system_id === system);
  const ports = stations.filter(s => !s.under_construction).sort((a, b) => a.id.localeCompare(b.id));
  if (!ports.length) return null;
  const obstacles = [
    ...stations.map(s => ({ pos: s.pos, radius: (s.dock_r || 620) + RAID_RANGE + 650 })),
    ...Object.values(world.allBodies).filter(b => b.system_id === system)
      .map(b => ({ pos: b.pos, radius: (b.radius || 0) + 550 })),
  ];
  const seed = hash(convoy.id);
  const speed = (speeds[convoy.ship_id] || speeds.yuk_gemisi) * 0.72;
  const tau = 2 * Math.PI;
  // Keep the original near-port routes first. If a planet occupies those
  // lanes, try higher/lower orbital planes before dropping the dispatch.
  const elevations = [850, -1100, 1750, -1950, 3000, -3000, 4500, -4500, 6500, -6500, 8500, -8500];
  for (let index = 0; index < elevations.length * 3; index++) {
    const anchor = ports[(seed + index) % ports.length];
    const radius = [5200, 7000, 8800][index % 3];
    const center = [anchor.pos[0], anchor.pos[1] + elevations[Math.floor(index / 3)], anchor.pos[2]];
    const point = theta => [center[0] + radius * Math.cos(theta), center[1], center[2] + radius * Math.sin(theta)];
    // Validate the complete continuous corridor, including the orbit seam.
    if (obstacles.some(o => o.pos?.length === 3 && orbitClearance(center, radius, o.pos) < o.radius)) continue;
    const angular_speed = speed / radius;
    const phase = (now % (tau / angular_speed)) * angular_speed + (seed % 360) * Math.PI / 180;
    const pos = point(phase);
    return { pos, origin_pos: point(phase - 0.02), target_pos: point(phase + 0.02), target_station_id: anchor.id,
      route_port_name: anchor.name, route_port_name_en: anchor.name_en || anchor.name,
      orbit: { center, radius, phase, angular_speed } };
  }
  return null;
}

// Only these synchronized Universea NPCs are actionable. Decorative/local AI
// and player contact IDs never enter the server's convoy namespace.
export function piracyConvoys(configured, world, now) {
  const convoys = (Array.isArray(configured) ? configured : []).filter(c =>
    c && typeof c.id === "string" && /^uni_npc_[a-z0-9_]{1,80}$/.test(c.id)
    && world.allSystems[c.system_id] && Number(c.expires_unix) > now);
  if (!convoys.some(c => c.system_id === "kusak") && world.allSystems.kusak) {
    convoys.push({
      id: "uni_npc_kusak_patrol", system_id: "kusak",
      name: "Kuşak Ticaret Konvoyu", name_en: "Belt Trade Convoy",
      ship_id: "yuk_gemisi", commodity: "metal", amount: 12,
      expires_unix: (Math.floor(now / 3600) + 1) * 3600,
    });
  }
  return convoys.flatMap(c => {
    const motion = patrol(c, world, now);
    if (!motion) return [];
    if (c.system_id === "merkez") return [{ ...c, ...motion }];
    // Identity is stable within this dispatch; one pilot can seize its cargo.
    return { ...c, ...motion, raid_key: `${c.id}:${c.expires_unix}` };
  });
}

export function eligibleRaid(convoys, raidKey, pilot, now, range = RAID_RANGE) {
  if (!pilot.system_id || pilot.system_id === "merkez" || pilot.docked_station_id || pilot.autopilot_json) {
    return { error: "Korsanlık yalnızca güvenli bölge dışında, serbest uçuşta yapılabilir.",
      error_en: "Piracy is available only in free flight outside the safe system." };
  }
  if (Number(pilot.wanted_until) > now) return {
    error: "Aranma süresi dolmadan yeni bir baskın yapamazsınız.",
    error_en: "Wait for your wanted status to expire before raiding again.",
  };
  const convoy = convoys.find(c => c.system_id === pilot.system_id && c.raid_key && c.raid_key === raidKey);
  const pos = [pilot.pos_x, pilot.pos_y, pilot.pos_z];
  if (!convoy || !pos.every(Number.isFinite)
      || Math.hypot(...convoy.pos.map((v, i) => v - pos[i])) > range) {
    return { error: range === HAIL_RANGE ? "Konvoy artık bu sistemde değil veya 3,6 km telsiz menzili dışında." : "Konvoy artık bu sistemde değil veya 1,8 km baskın menzili dışında.",
      error_en: range === HAIL_RANGE ? "The convoy has left the system or is outside the 3.6 km radio range." : "The convoy has left the system or is outside the 1.8 km raid range." };
  }
  return { convoy };
}
