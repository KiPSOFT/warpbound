export const RAID_RANGE = 1800;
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
  "CREATE INDEX IF NOT EXISTS idx_convoy_raids_pilot_seq ON convoy_raids(pilot_name, seq DESC)",
];

export function deniesSafeDock(wantedUntil, station, now) {
  return Number(wantedUntil) > now && station?.system_id === "merkez";
}

function distanceToLeg(point, from, to) {
  const delta = to.map((v, i) => v - from[i]);
  const dot = delta.reduce((sum, x, i) => sum + x * (point[i] - from[i]), 0);
  const scale = Math.min(1, Math.max(0, dot / delta.reduce((sum, x) => sum + x * x, 0)));
  return Math.hypot(...point.map((v, i) => v - from[i] - delta[i] * scale));
}

function patrol(convoy, world, now) {
  const system = convoy.system_id;
  const stations = Object.values(world.allStations).filter(s => s.system_id === system);
  const ports = stations.filter(s => !s.under_construction).sort((a, b) => a.id.localeCompare(b.id));
  if (!ports.length) return null;
  const nearbyBodies = Object.values(world.allBodies).filter(b => b.system_id === system);
  const obstacles = [
    ...stations.map(s => ({ pos: s.pos, radius: (s.dock_r || 620) + RAID_RANGE + 600 })),
    ...nearbyBodies.map(b => ({ pos: b.pos, radius: (b.radius || 0) + 500 })),
  ];
  const seed = [...convoy.id].reduce((h, ch) => (Math.imul(h, 31) + ch.charCodeAt(0)) >>> 0, 17);
  const anchor = ports[seed % ports.length];
  const speed = speeds[convoy.ship_id] || speeds.yuk_gemisi;
  for (let index = 0; index < 8; index++) {
    const theta = ((seed % 8) + index) * Math.PI / 4;
    const offset = (length, y, angle) => [anchor.pos[0] + Math.cos(angle) * length,
      anchor.pos[1] + y, anchor.pos[2] + Math.sin(angle) * length];
    const a = offset(4600, 900, theta);
    const b = offset(7800, 1100, theta + 0.55);
    if (obstacles.some(o => o.pos?.length === 3 && distanceToLeg(o.pos, a, b) < o.radius)) continue;
    const leg = Math.hypot(...a.map((v, i) => v - b[i])) / speed;
    const phase = (now + seed % 60) % (2 * leg);
    const [from, to, fraction] = phase < leg
      ? [a, b, phase / leg] : [b, a, (phase - leg) / leg];
    return { pos: from.map((v, i) => v + (to[i] - v) * fraction),
      origin_pos: from, target_pos: to, target_station_id: anchor.id };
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
  return convoys.map(c => {
    if (c.system_id === "merkez") return c;
    const motion = patrol(c, world, now);
    if (!motion) return c;
    // Identity is stable within this dispatch; one pilot can seize its cargo.
    return { ...c, ...motion, raid_key: `${c.id}:${c.expires_unix}` };
  });
}

export function eligibleRaid(convoys, raidKey, pilot, now) {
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
      || Math.hypot(...convoy.pos.map((v, i) => v - pos[i])) > RAID_RANGE) {
    return { error: "Konvoy artık bu sistemde değil veya 1,8 km baskın menzili dışında.",
      error_en: "The convoy has left the system or is outside the 1.8 km raid range." };
  }
  return { convoy };
}

