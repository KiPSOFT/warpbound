// WARPBOUND — Cloudflare Worker + D1 (SQLite) + Static Assets Backend
// Zero external dependencies. 100% API-compatible with web/app.js.

const CORS_HEADERS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Headers": "Content-Type",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
};

const SHIPS = {
  mekik: { id: "mekik", name: "Kırlangıç M-1 (Mekik)", price: 0, base_cargo: 12, base_fuel: 100, base_warp: 10.5, sensor_range: 15000, burn: 3.4 },
  yuk_gemisi: { id: "yuk_gemisi", name: "Kervan Y-4 (Yük Gemisi)", price: 4200, base_cargo: 72, base_fuel: 170, base_warp: 12.0, sensor_range: 15000, burn: 4.2 },
  madenci: { id: "madenci", name: "Kazıcı D-3 (Madenci Gemisi)", price: 3600, base_cargo: 46, base_fuel: 145, base_warp: 11.5, sensor_range: 15000, burn: 3.8 },
  kesif: { id: "kesif", name: "Ufuk K-7 (Keşif Gemisi)", price: 5400, base_cargo: 24, base_fuel: 220, base_warp: 20.0, sensor_range: 22000, burn: 2.5 },
};

const COMMODITIES = {
  cevher: { id: "cevher", name: "Ham Cevher", base: 48 },
  metal: { id: "metal", name: "İşlenmiş Metal", base: 95 },
  gida: { id: "gida", name: "Gıda Erzakı", base: 42 },
  teknoloji: { id: "teknoloji", name: "Teknoloji Modülü", base: 165 },
  yakit_hucresi: { id: "yakit_hucresi", name: "Yakıt Hücresi", base: 68 },
  tibbi: { id: "tibbi", name: "Tıbbi Malzeme", base: 115 },
};

const STATIONS = {
  merkez_limani: { id: "merkez_limani", name: "Merkez Limanı", system_id: "merkez", pos: [0, 0, 2200], dock_r: 720, fuel_price: 1.4, has_shipyard: true, has_research: false },
  yorunge_pazari: { id: "yorunge_pazari", name: "Yörünge Pazarı", system_id: "merkez", pos: [5200, 180, 3200], dock_r: 680, fuel_price: 1.6, has_shipyard: false, has_research: false },
  kusak_rafinerisi: { id: "kusak_rafinerisi", name: "Kuşak Rafinerisi", system_id: "kusak", pos: [-1800, 120, 2600], dock_r: 720, fuel_price: 1.5, has_shipyard: true, has_research: false },
  maden_karakolu: { id: "maden_karakolu", name: "Maden Karakolu", system_id: "kusak", pos: [3400, -140, 4200], dock_r: 680, fuel_price: 1.7, has_shipyard: false, has_research: false },
  sinir_arastirma: { id: "sinir_arastirma", name: "Sınır Araştırma İstasyonu", system_id: "sinir", pos: [1200, 240, 3100], dock_r: 740, fuel_price: 1.9, has_shipyard: false, has_research: true },
  derin_platform: { id: "derin_platform", name: "Derin Maden Platformu", system_id: "karanlik_kusak", pos: [-1200, 90, 2900], dock_r: 700, fuel_price: 2.2, has_shipyard: false, has_research: false },
};

const SYSTEMS = {
  merkez: { id: "merkez", name: "Merkez Sistemi", coords: [0, 0] },
  kusak: { id: "kusak", name: "Kuşak Sistemi", coords: [6.4, 3.2] },
  sinir: { id: "sinir", name: "Sınır Sistemi", coords: [11.8, -5.4] },
  karanlik_kusak: { id: "karanlik_kusak", name: "Karanlık Kuşak", coords: [19.5, -9.8] },
};

const BODIES = {
  merkez_gunesi: { id: "merkez_gunesi", name: "Merkez Güneşi", system_id: "merkez", pos: [-38000, 21000, 42000], radius: 4200, reward: 220, kind: "body", lane_id: null },
  anayurt: { id: "anayurt", name: "Anayurt", system_id: "merkez", pos: [-4200, -1400, 12500], radius: 3200, reward: 260, kind: "body", lane_id: null },
  kaya: { id: "kaya", name: "Kaya Uydusu", system_id: "merkez", pos: [5600, 1100, 11200], radius: 1150, reward: 240, kind: "body", lane_id: null },
  kizil_cuce: { id: "kizil_cuce", name: "Kızıl Cüce", system_id: "kusak", pos: [42000, 15000, 34000], radius: 3600, reward: 320, kind: "body", lane_id: null },
  demirtasi: { id: "demirtasi", name: "Demirtaşı", system_id: "kusak", pos: [5800, -1800, 14500], radius: 2800, reward: 380, kind: "body", lane_id: null },
  kusak_kemeri: { id: "kusak_kemeri", name: "Kuşak Kemeri", system_id: "kusak", pos: [-2400, -120, 3900], radius: 1350, reward: 400, kind: "body", lane_id: null },
  sinir_yildizi: { id: "sinir_yildizi", name: "Sınır Yıldızı", system_id: "sinir", pos: [-22000, 36000, 42000], radius: 4000, reward: 420, kind: "body", lane_id: null },
  mavi_dev: { id: "mavi_dev", name: "Mavi Dev", system_id: "sinir", pos: [-6400, 1800, 16500], radius: 4400, reward: 520, kind: "body", lane_id: null },
  buzul: { id: "buzul", name: "Buzul", system_id: "sinir", pos: [6200, -900, 12800], radius: 2000, reward: 480, kind: "body", lane_id: null },
  sinir_anomali: { id: "sinir_anomali", name: "Karanlık Kuşak Warp İzi", system_id: "sinir", pos: [3800, 420, 6200], radius: 320, reward: 1100, kind: "route", lane_id: "sinir_karanlik" },
  solgun_yildiz: { id: "solgun_yildiz", name: "Solgun Yıldız", system_id: "karanlik_kusak", pos: [28000, 26000, 46000], radius: 3400, reward: 650, kind: "body", lane_id: null },
  kristal_kemeri: { id: "kristal_kemeri", name: "Kristal Maden Sahası", system_id: "karanlik_kusak", pos: [2200, 120, 4600], radius: 1300, reward: 750, kind: "body", lane_id: null },
};

const DEFAULT_MISSIONS = [
  { id: "cf_m1", title: "Yörünge Pazarı — Acil Gıda Erzakı Kuryesi", kind: "kurye", origin_station_id: "merkez_limani", target_station_id: "yorunge_pazari", target_system_id: "merkez", target_station_name: "Yörünge Pazarı", commodity_id: "gida", amount: 5, reward: 620, time_remaining: 900, cargo_provided: 1 },
  { id: "cf_m2", title: "Kuşak Rafinerisi — Ham Cevher Nakliye Sözleşmesi", kind: "nakliye", origin_station_id: "merkez_limani", target_station_id: "kusak_rafinerisi", target_system_id: "kusak", target_station_name: "Kuşak Rafinerisi", commodity_id: "cevher", amount: 8, reward: 1180, time_remaining: 1500, cargo_provided: 0 },
  { id: "cf_m3", title: "Maden Karakolu — Acil Tıbbi Malzeme Kuryesi", kind: "kurye", origin_station_id: "merkez_limani", target_station_id: "maden_karakolu", target_system_id: "kusak", target_station_name: "Maden Karakolu", commodity_id: "tibbi", amount: 4, reward: 980, time_remaining: 1400, cargo_provided: 1 },
  { id: "cf_m4", title: "Sınır Araştırma İstasyonu — Teknoloji Modülü Kuryesi", kind: "kurye", origin_station_id: "merkez_limani", target_station_id: "sinir_arastirma", target_system_id: "sinir", target_station_name: "Sınır Araştırma İstasyonu", commodity_id: "teknoloji", amount: 3, reward: 1640, time_remaining: 1800, cargo_provided: 1 },
];

const nowUnix = () => Math.floor(Date.now() / 1000);
const dist3 = (a, b) => Math.hypot((a[0] || 0) - (b[0] || 0), (a[1] || 0) - (b[1] || 0), (a[2] || 0) - (b[2] || 0));
const dist2 = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1]);

function fnv1aHex(str) {
  let h = 0xcbf29ce484222325n;
  const prime = 0x100000001b3n;
  const mask = 0xffffffffffffffffn;
  const bytes = new TextEncoder().encode(str);
  for (const b of bytes) {
    h ^= BigInt(b);
    h = (h * prime) & mask;
  }
  return h.toString(16).padStart(16, "0");
}

const hex = bytes => Array.from(new Uint8Array(bytes), b => b.toString(16).padStart(2, "0")).join("");
const randomHex = n => hex(crypto.getRandomValues(new Uint8Array(n)));

async function passwordHash(pass, salt = randomHex(16)) {
  const encoder = new TextEncoder();
  const key = await crypto.subtle.importKey("raw", encoder.encode(pass), "PBKDF2", false, ["deriveBits"]);
  const bits = await crypto.subtle.deriveBits({ name: "PBKDF2", hash: "SHA-256", salt: encoder.encode(salt), iterations: 100000 }, key, 256);
  return `pbkdf2-v1$${salt}$${hex(bits)}`;
}

async function guestName(secret) {
  if (typeof secret !== "string" || !/^[0-9a-f]{48}$/.test(secret)) return null;
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret));
  return "Guest-" + hex(digest).slice(0, 24);
}

function shipCaps(pilot) {
  const sp = SHIPS[pilot.ship_id] || SHIPS.mekik;
  return {
    spec: sp,
    cargoCap: sp.base_cargo + (pilot.cargo_level || 0) * 14,
    maxFuel: sp.base_fuel + (pilot.fuel_level || 0) * 40,
    warpRange: sp.base_warp + (pilot.warp_level || 0) * 2.5,
  };
}

function cargoUsed(cargo) {
  return (cargo || []).reduce((s, c) => s + (c.amount || 0), 0);
}
function cargoQty(cargo, cid) {
  const it = (cargo || []).find((c) => c.id === cid);
  return it ? it.amount : 0;
}
function addCargo(cargo, cid, amt) {
  if (amt <= 0) return cargo;
  const out = (cargo || []).map((c) => ({ ...c }));
  const ex = out.find((c) => c.id === cid);
  if (ex) ex.amount += amt;
  else out.push({ id: cid, amount: amt });
  return out;
}
function removeCargo(cargo, cid, amt) {
  const out = [];
  for (const c of cargo || []) {
    if (c.id === cid) {
      const rem = c.amount - amt;
      if (rem > 0) out.push({ id: c.id, amount: rem });
    } else {
      out.push({ ...c });
    }
  }
  return out;
}

function parseJsonSafe(s, fallback) {
  try { return s ? JSON.parse(s) : fallback; } catch { return fallback; }
}

function jsonResp(obj, status = 200) {
  return new Response(JSON.stringify(obj), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", ...CORS_HEADERS },
  });
}

async function ensureSeedData(db) {
  const mCount = await db.prepare("SELECT COUNT(*) as c FROM board_missions").first();
  if (!mCount || mCount.c === 0) {
    const now = nowUnix();
    for (const m of DEFAULT_MISSIONS) {
      await db.prepare(
        `INSERT OR IGNORE INTO board_missions
         (id,title,kind,origin_station_id,target_station_id,target_system_id,target_station_name,commodity_id,amount,reward,time_remaining,cargo_provided,updated_unix)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)`
      ).bind(
        m.id, m.title, m.kind, m.origin_station_id, m.target_station_id, m.target_system_id,
        m.target_station_name, m.commodity_id, m.amount, m.reward, m.time_remaining, m.cargo_provided, now
      ).run();
    }
  }
  const mkCount = await db.prepare("SELECT COUNT(*) as c FROM markets").first();
  if (!mkCount || mkCount.c === 0) {
    for (const st of Object.values(STATIONS)) {
      for (const c of Object.values(COMMODITIES)) {
        await db.prepare("INSERT OR IGNORE INTO markets (station_id, commodity_id, stock) VALUES (?1,?2,?3)")
          .bind(st.id, c.id, 60.0).run();
      }
    }
  }
}

function marketPrices(cid, stock) {
  const base = (COMMODITIES[cid] && COMMODITIES[cid].base) || 50;
  const ratio = Math.max(0.2, Math.min(2.0, 60.0 / Math.max(5.0, stock)));
  const buy = Math.max(10, Math.round(base * (0.72 + 0.35 * ratio)));
  const sell = Math.max(8, Math.round(buy * 0.88));
  return { buy, sell };
}

async function advancePilotTimers(db, pilotRow) {
  const now = nowUnix();
  const elapsed = Math.max(0, Math.min(86400, now - (pilotRow.last_seen_unix || now)));
  let changed = false;
  let missions = parseJsonSafe(pilotRow.active_missions_json, []);
  let cargo = parseJsonSafe(pilotRow.cargo_json, []);
  let ap = parseJsonSafe(pilotRow.autopilot_json, null);

  // 1. Advance active mission timers & apply 25% timeout penalty + global notice
  if (elapsed > 0 && missions.length > 0) {
    const kept = [];
    for (const m of missions) {
      const rem = (m.time_remaining || 0) - elapsed;
      if (rem <= 0) {
        const penalty = Math.max(50, Math.round((m.reward || 200) * 0.25));
        pilotRow.credits = Math.max(0, (pilotRow.credits || 0) - penalty);
        if (m.cargo_provided) {
          const reclaim = Math.min(cargoQty(cargo, m.commodity), m.amount || 0);
          if (reclaim > 0) cargo = removeCargo(cargo, m.commodity, reclaim);
        }
        pilotRow.last_notice = `Sözleşme süresi doldu: ${m.title} (-${penalty} Kr ceza)!`;
        await db.prepare("INSERT INTO global_notices (kind, text, ts_unix) VALUES (?1,?2,?3)")
          .bind("penalty", `${pilotRow.pilot_name} pilotunun '${m.title}' sözleşmesi zaman aşımına uğradı (-${penalty} Kr ceza)!`, now).run();
        changed = true;
      } else {
        kept.push({ ...m, time_remaining: rem });
      }
    }
    missions = kept;
    if (elapsed >= 2) changed = true;
  }

  // 2. Advance offline/online autopilot!
  if (ap && ap.arrive_unix) {
    const startUnix = ap.start_unix || (ap.arrive_unix - 10);
    const totalDur = Math.max(1, ap.arrive_unix - startUnix);
    const frac = Math.max(0, Math.min(1, (now - startUnix) / totalDur));
    const hasFuelBudget = typeof ap.fuel_cost === "number" && ap.fuel_cost > 0 && typeof ap.start_fuel === "number";
    const burned = hasFuelBudget ? ap.fuel_cost * frac : 0;
    const remainingFuel = hasFuelBudget ? ap.start_fuel - burned : pilotRow.fuel;

    // Auto-stop autopilot immediately if fuel runs out mid-flight!
    if (remainingFuel <= 0.05) {
      if (
        ap.stage_code === "cruising" &&
        Array.isArray(ap.start_pos) &&
        Array.isArray(ap.target_pos) &&
        hasFuelBudget
      ) {
        const stopFrac = Math.max(0, Math.min(1, ap.start_fuel / Math.max(0.1, ap.fuel_cost)));
        pilotRow.pos_x = ap.start_pos[0] + (ap.target_pos[0] - ap.start_pos[0]) * stopFrac;
        pilotRow.pos_y = ap.start_pos[1] + (ap.target_pos[1] - ap.start_pos[1]) * stopFrac;
        pilotRow.pos_z = ap.start_pos[2] + (ap.target_pos[2] - ap.start_pos[2]) * stopFrac;
      }
      pilotRow.fuel = 0;
      pilotRow.docked_station_id = null;
      pilotRow.last_notice = "YAKIT TÜKENDİ! Otopilot otomatik olarak durduruldu. Acil ikmal çağırın.";
      ap = null;
      pilotRow._apArrived = true;
      changed = true;
    } else if (now >= ap.arrive_unix) {
      if (hasFuelBudget) pilotRow.fuel = Math.max(0, ap.start_fuel - ap.fuel_cost);
      pilotRow.system_id = ap.target_system_id || pilotRow.system_id;
      const exp = parseJsonSafe(pilotRow.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
      if (!Array.isArray(exp.visited_systems)) exp.visited_systems = ["merkez"];
      if (pilotRow.system_id && !exp.visited_systems.includes(pilotRow.system_id)) {
        exp.visited_systems.push(pilotRow.system_id);
        pilotRow.exploration_json = JSON.stringify(exp);
      }
      const st = ap.target_station_id ? STATIONS[ap.target_station_id] : null;
      const tb = ap.target_body_id ? BODIES[ap.target_body_id] : null;
      if (st) {
        pilotRow.pos_x = st.pos[0];
        pilotRow.pos_y = st.pos[1];
        pilotRow.pos_z = st.pos[2];
        pilotRow.docked_station_id = st.id;
        pilotRow.last_notice = `${st.name} istasyonuna başarıyla yanaşıldı.`;
      } else if (tb) {
        const dest = Array.isArray(ap.target_pos) && ap.target_pos.length === 3
          ? ap.target_pos
          : [tb.pos[0], tb.pos[1], tb.pos[2] - (tb.radius + 950)];
        pilotRow.pos_x = dest[0];
        pilotRow.pos_y = dest[1];
        pilotRow.pos_z = dest[2];
        pilotRow.docked_station_id = null;
        pilotRow.last_notice = `${tb.name} hedefine ulaşıldı. Taramaya hazır!`;
      }
      ap = null;
      pilotRow._apArrived = true;
      changed = true;
    } else {
      if (hasFuelBudget) {
        pilotRow.fuel = Math.max(0, remainingFuel);
        changed = true;
      }
      if (
        ap.stage_code === "cruising" &&
        Array.isArray(ap.start_pos) &&
        Array.isArray(ap.target_pos)
      ) {
        pilotRow.pos_x = ap.start_pos[0] + (ap.target_pos[0] - ap.start_pos[0]) * frac;
        pilotRow.pos_y = ap.start_pos[1] + (ap.target_pos[1] - ap.start_pos[1]) * frac;
        pilotRow.pos_z = ap.start_pos[2] + (ap.target_pos[2] - ap.start_pos[2]) * frac;
        changed = true;
      }
    }
  }

  pilotRow.active_missions_json = JSON.stringify(missions);
  pilotRow.cargo_json = JSON.stringify(cargo);
  pilotRow.autopilot_json = ap ? JSON.stringify(ap) : null;
  pilotRow.last_seen_unix = now;
  if (changed) {
    await savePilot(db, pilotRow);
  }
  return pilotRow;
}

async function savePilot(db, p, create = false) {
  await db.prepare(
    `INSERT ${create ? "" : "OR REPLACE"} INTO pilots (
      pilot_name, email, pass_hash, token, system_id, pos_x, pos_y, pos_z,
      credits, fuel, ship_id, cargo_level, fuel_level, warp_level,
      docked_station_id, cargo_json, active_missions_json, autopilot_json,
      exploration_json, last_notice, last_seen_unix
    ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21)`
  ).bind(
    p.pilot_name, p.email || "", p.pass_hash, p.token, p.system_id, p.pos_x, p.pos_y, p.pos_z,
    p.credits, p.fuel, p.ship_id, p.cargo_level || 0, p.fuel_level || 0, p.warp_level || 0,
    p.docked_station_id || null, p.cargo_json, p.active_missions_json, p.autopilot_json || null,
    p.exploration_json, p.last_notice || "", p.last_seen_unix || nowUnix()
  ).run();
}

async function buildSyncPayload(db, p, forcePose = false) {
  const now = nowUnix();
  const caps = shipCaps(p);
  const cargo = parseJsonSafe(p.cargo_json, []);
  const activeMissions = parseJsonSafe(p.active_missions_json, []);
  const ap = parseJsonSafe(p.autopilot_json, null);
  const exp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
  const myPos = [p.pos_x, p.pos_y, p.pos_z];

  // Board missions, completed missions, global notices, markets, remote players, chats
  const [boardRes, compRes, gnRes, otherPilotsRes, guestsRes, stChatRes, dmRes, discRes, laneRes] = await Promise.all([
    db.prepare("SELECT * FROM board_missions LIMIT 20").all(),
    db.prepare("SELECT * FROM completed_missions ORDER BY id DESC LIMIT 30").all(),
    db.prepare("SELECT * FROM global_notices ORDER BY id DESC LIMIT 10").all(),
    db.prepare("SELECT pilot_name, ship_id, system_id, pos_x, pos_y, pos_z, docked_station_id, last_seen_unix, autopilot_json FROM pilots WHERE pilot_name != ?1 AND system_id = ?2").bind(p.pilot_name, p.system_id).all(),
    db.prepare("SELECT * FROM guests WHERE system_id = ?1 AND last_seen_unix >= ?2").bind(p.system_id, now - 35).all(),
    p.docked_station_id
      ? db.prepare("SELECT pilot_name, ship_name, text, ts_unix as ts FROM station_chat WHERE station_id = ?1 ORDER BY id DESC LIMIT 30").bind(p.docked_station_id).all()
      : Promise.resolve({ results: [] }),
    db.prepare("SELECT from_pilot as 'from', to_pilot as 'to', text, ts_unix as ts FROM direct_messages WHERE from_pilot = ?1 OR to_pilot = ?1 ORDER BY id DESC LIMIT 50").bind(p.pilot_name).all(),
    db.prepare("SELECT discovery_id as id, name, kind, first_discoverer FROM shared_discoveries").all(),
    db.prepare("SELECT lane_id as id, discovered, discovered_by FROM warp_lanes").all(),
  ]);

  let market = null;
  if (p.docked_station_id) {
    const mkRows = await db.prepare("SELECT commodity_id as id, stock FROM markets WHERE station_id = ?1").bind(p.docked_station_id).all();
    market = (mkRows.results || []).map((r) => ({ id: r.id, stock: r.stock }));
  }

  const remotePlayers = [];
  const dockedPilots = [];
  if (p.docked_station_id) {
    dockedPilots.push({ pilot_name: p.pilot_name, ship_name: caps.spec.name });
  }
  for (const op of otherPilotsRes.results || []) {
    const active = now - (op.last_seen_unix || 0) <= 45 || Boolean(op.autopilot_json);
    const sp = SHIPS[op.ship_id] || SHIPS.mekik;
    if (p.docked_station_id && op.docked_station_id === p.docked_station_id) {
      dockedPilots.push({ pilot_name: op.pilot_name, ship_name: sp.name });
    }
    if (!active) continue;
    const pos = [op.pos_x, op.pos_y, op.pos_z];
    const d = dist3(myPos, pos);
    remotePlayers.push({
      pilot_name: op.pilot_name, ship_name: sp.name, system_id: op.system_id,
      pos, docked_station_id: op.docked_station_id || null, dist_m: Math.round(d),
      in_sensor_range: d <= caps.spec.sensor_range,
    });
  }
  for (const g of guestsRes.results || []) {
    if (p.docked_station_id && g.docked_station_id === p.docked_station_id) {
      dockedPilots.push({ pilot_name: g.guest_id, ship_name: g.ship_name });
    }
    const pos = [g.pos_x, g.pos_y, g.pos_z];
    const d = dist3(myPos, pos);
    remotePlayers.push({
      pilot_name: g.guest_id, ship_name: g.ship_name, system_id: g.system_id,
      pos, docked_station_id: g.docked_station_id || null, dist_m: Math.round(d),
      in_sensor_range: d <= caps.spec.sensor_range,
    });
  }

  const boardMissions = (boardRes.results || []).map((m) => ({
    id: m.id, title: m.title, kind: m.kind, origin_station_id: m.origin_station_id,
    target_station_id: m.target_station_id, target_system_id: m.target_system_id,
    target_station_name: m.target_station_name, commodity: m.commodity_id,
    commodity_name: (COMMODITIES[m.commodity_id] && COMMODITIES[m.commodity_id].name) || m.commodity_id,
    amount: m.amount, reward: m.reward, time_remaining: m.time_remaining, cargo_provided: Boolean(m.cargo_provided),
  }));

  const completedMissions = (compRes.results || []).map((cm) => ({
    mission_id: cm.mission_id, pilot_name: cm.pilot_name, title: cm.title, kind: cm.kind,
    target_station_id: cm.target_station_id, target_station_name: cm.target_station_name,
    commodity: cm.commodity_id,
    commodity_name: (COMMODITIES[cm.commodity_id] && COMMODITIES[cm.commodity_id].name) || cm.commodity_id,
    amount: cm.amount, reward: cm.reward, completed_unix: cm.completed_unix,
  }));

  return {
    ok: true,
    force_pose: Boolean(forcePose),
    pilot: {
      pilot_name: p.pilot_name,
      system_id: p.system_id,
      pos: myPos,
      credits: p.credits,
      fuel: p.fuel,
      ship_id: p.ship_id,
      upgrades: { cargo_level: p.cargo_level || 0, fuel_level: p.fuel_level || 0, warp_level: p.warp_level || 0 },
      cargo,
      docked_station_id: p.docked_station_id || null,
      active_missions: activeMissions,
      autopilot: ap ? {
        target_name: ap.target_name,
        target_system_id: ap.target_system_id,
        target_station_id: ap.target_station_id || null,
        target_body_id: ap.target_body_id || null,
        stage_code: ap.stage_code || "cruising",
        eta_sec: Math.max(0, (ap.arrive_unix || now) - now),
      } : null,
      notice: p.last_notice || "",
    },
    board_missions: boardMissions,
    completed_missions: completedMissions,
    global_notices: (gnRes.results || []).reverse(),
    market,
    remote_players: remotePlayers,
    docked_pilots: dockedPilots,
    station_chat: (stChatRes.results || []).reverse(),
    direct_messages: (dmRes.results || []).reverse(),
    warp_lanes: (laneRes.results || []).map((l) => ({ id: l.id, discovered: Boolean(l.discovered), discovered_by: l.discovered_by || null })),
    exploration: {
      visited_systems: exp.visited_systems || ["merkez"],
      scanned_bodies: exp.scanned_bodies || [],
      charted_routes: exp.charted_routes || [],
      pending_data: exp.pending_data || [],
      shared_records: discRes.results || [],
    },
  };
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const path = url.pathname;

    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: CORS_HEADERS });
    }

    if (!path.startsWith("/api/")) {
      return env.ASSETS.fetch(request);
    }

    if (request.method === "GET" && path === "/api/health") {
      return jsonResp({ ok: true, online: true, engine: "cloudflare-d1" });
    }

    if (request.method !== "POST") {
      return jsonResp({ ok: false, error: "Method not allowed" }, 405);
    }

    let body;
    try {
      body = await request.json();
    } catch {
      return jsonResp({ ok: false, error: "Geçersiz JSON" }, 400);
    }

    const db = env.DB;
    await ensureSeedData(db);
    const now = nowUnix();

    // --- 1. Ephemeral Guest Presence (/api/guest_sync) ---
    if (path === "/api/guest_sync") {
      const gid = await guestName(body.guest_secret);
      if (!gid) return jsonResp({ ok: false, error: "Geçersiz misafir kimliği." }, 400);
      const sysId = String(body.system_id || "merkez");
      const shipName = String(body.ship_name || "Kırlangıç M-1 (Mekik)");
      const docked = body.docked_station_id ? String(body.docked_station_id) : null;
      const pos = Array.isArray(body.pos) && body.pos.length === 3 ? body.pos.map(Number) : [0, 20, 1120];

      await db.prepare("DELETE FROM guests WHERE last_seen_unix < ?1").bind(now - 35).run();
      await db.prepare(
        "INSERT OR REPLACE INTO guests (guest_id, system_id, pos_x, pos_y, pos_z, ship_name, docked_station_id, last_seen_unix) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)"
      ).bind(gid, sysId, pos[0], pos[1], pos[2], shipName, docked, now).run();

      const [pilotsRes, guestsRes, stChatRes, dmRes] = await Promise.all([
        db.prepare("SELECT pilot_name, ship_id, system_id, pos_x, pos_y, pos_z, docked_station_id, last_seen_unix, autopilot_json FROM pilots WHERE system_id = ?1").bind(sysId).all(),
        db.prepare("SELECT * FROM guests WHERE system_id = ?1 AND guest_id != ?2 AND last_seen_unix >= ?3").bind(sysId, gid, now - 35).all(),
        docked ? db.prepare("SELECT pilot_name, ship_name, text, ts_unix as ts FROM station_chat WHERE station_id = ?1 ORDER BY id DESC LIMIT 30").bind(docked).all() : Promise.resolve({ results: [] }),
        db.prepare("SELECT from_pilot as 'from', to_pilot as 'to', text, ts_unix as ts FROM direct_messages WHERE from_pilot = ?1 OR to_pilot = ?1 ORDER BY id DESC LIMIT 50").bind(gid).all(),
      ]);

      const remotePlayers = [];
      const dockedPilots = [];
      for (const op of pilotsRes.results || []) {
        const sp = SHIPS[op.ship_id] || SHIPS.mekik;
        if (docked && op.docked_station_id === docked) dockedPilots.push({ pilot_name: op.pilot_name, ship_name: sp.name });
        if (now - (op.last_seen_unix || 0) > 45 && !op.autopilot_json) continue;
        const opos = [op.pos_x, op.pos_y, op.pos_z];
        const d = dist3(pos, opos);
        remotePlayers.push({ pilot_name: op.pilot_name, ship_name: sp.name, system_id: op.system_id, pos: opos, docked_station_id: op.docked_station_id || null, dist_m: Math.round(d), in_sensor_range: d <= 15000 });
      }
      for (const g of guestsRes.results || []) {
        if (docked && g.docked_station_id === docked) dockedPilots.push({ pilot_name: g.guest_id, ship_name: g.ship_name });
        const gpos = [g.pos_x, g.pos_y, g.pos_z];
        const d = dist3(pos, gpos);
        remotePlayers.push({ pilot_name: g.guest_id, ship_name: g.ship_name, system_id: g.system_id, pos: gpos, docked_station_id: g.docked_station_id || null, dist_m: Math.round(d), in_sensor_range: d <= 15000 });
      }
      return jsonResp({
        ok: true,
        remote_players: remotePlayers,
        docked_pilots: dockedPilots,
        station_chat: (stChatRes.results || []).reverse(),
        direct_messages: (dmRes.results || []).reverse(),
      });
    }

    // --- 2. Register (Name + Email + Password + Guest Migration) ---
    if (path === "/api/register") {
      const name = String(body.pilot_name || "").trim();
      const email = String(body.email || "").trim().toLowerCase();
      const pass = String(body.password || "").trim();
      if (/^guest-/i.test(name) || name.length < 2 || name.length > 24) return jsonResp({ ok: false, error: "İsim 2-24 karakter olmalıdır." }, 400);
      if (!email.includes("@") || !email.includes(".") || email.length < 5) return jsonResp({ ok: false, error: "Geçerli bir e-posta adresi girin." }, 400);
      if (pass.length < 4) return jsonResp({ ok: false, error: "Şifre en az 4 karakter olmalıdır." }, 400);

      const exName = await db.prepare("SELECT pilot_name FROM pilots WHERE pilot_name = ?1").bind(name).first();
      if (exName) return jsonResp({ ok: false, error: "Bu pilot ismi zaten kullanılıyor." }, 409);
      const exEmail = await db.prepare("SELECT pilot_name FROM pilots WHERE email = ?1").bind(email).first();
      if (exEmail) return jsonResp({ ok: false, error: "Bu e-posta adresi zaten kayıtlı." }, 409);

      const gs = body.guest_save && typeof body.guest_save === "object" ? body.guest_save : null;
      const migrated = Boolean(gs);
      const tok = randomHex(32);
      const ph = await passwordHash(pass);
      const shipId = gs && SHIPS[gs.ship_id] ? gs.ship_id : "mekik";
      const pos = gs && Array.isArray(gs.pos) && gs.pos.length === 3 ? gs.pos.map(Number) : [0, 20, 1120];
      const u = (gs && gs.upgrades) || {};
      const gsExp = gs && gs.exploration && typeof gs.exploration === "object" ? gs.exploration : null;
      const startSys = gs && SYSTEMS[gs.system_id] ? gs.system_id : "merkez";
      const visitedSet = new Set(["merkez", startSys]);
      if (gsExp && Array.isArray(gsExp.visited_systems)) {
        for (const s of gsExp.visited_systems) if (SYSTEMS[s]) visitedSet.add(s);
      }
      const scannedSet = new Set();
      if (gsExp && Array.isArray(gsExp.scanned_bodies)) {
        for (const b of gsExp.scanned_bodies) if (BODIES[b]) scannedSet.add(b);
      }
      const chartedSet = new Set();
      if (gsExp && Array.isArray(gsExp.charted_routes)) {
        for (const r of gsExp.charted_routes) if (typeof r === "string" && r.length > 0) chartedSet.add(r);
      }
      const pendingMigrated = [];
      if (gsExp && Array.isArray(gsExp.pending_data)) {
        for (const pd of gsExp.pending_data) {
          if (pd && typeof pd.id === "string" && typeof pd.name === "string" && typeof pd.reward === "number") {
            pendingMigrated.push({
              id: pd.id,
              name: pd.name,
              kind: pd.kind || "body",
              reward: Math.max(0, Math.min(10000, Math.round(pd.reward))),
              lane_id: pd.lane_id || null,
            });
          }
        }
      }
      const pilotRow = {
        pilot_name: name,
        email,
        pass_hash: ph,
        token: tok,
        system_id: startSys,
        pos_x: pos[0],
        pos_y: pos[1],
        pos_z: pos[2],
        credits: gs && typeof gs.credits === "number" ? Math.max(-50000, Math.min(5000000, Math.round(gs.credits))) : 1200,
        fuel: gs && typeof gs.fuel === "number" ? Math.max(0, gs.fuel) : 100,
        ship_id: shipId,
        cargo_level: Math.min(4, Math.max(0, u.cargo_level || 0)),
        fuel_level: Math.min(4, Math.max(0, u.fuel_level || 0)),
        warp_level: Math.min(4, Math.max(0, u.warp_level || 0)),
        docked_station_id: gs && gs.docked_station_id && STATIONS[gs.docked_station_id] ? gs.docked_station_id : null,
        cargo_json: JSON.stringify(gs && Array.isArray(gs.cargo) ? gs.cargo : [{ id: "tibbi", amount: 4 }]),
        active_missions_json: JSON.stringify(gs && Array.isArray(gs.active_missions) ? gs.active_missions : []),
        autopilot_json: null,
        exploration_json: JSON.stringify({
          visited_systems: [...visitedSet],
          scanned_bodies: [...scannedSet],
          charted_routes: [...chartedSet],
          pending_data: pendingMigrated,
        }),
        last_notice: migrated ? `Hoş geldin ${name}! Anonim ilerlemen hesabına aktarıldı.` : `Hoş geldin ${name}!`,
        last_seen_unix: now,
      };
      await savePilot(db, pilotRow, true);
      const sync = await buildSyncPayload(db, pilotRow, true);
      return jsonResp({ ok: true, token: tok, pilot_name: name, email, migrated, sync });
    }

    // --- 3. Login (Email + Password) ---
    if (path === "/api/login") {
      const email = String(body.email || "").trim().toLowerCase();
      const pass = String(body.password || "").trim();
      if (!email || !pass) return jsonResp({ ok: false, error: "E-posta ve şifre gerekli." }, 400);
      const row = await db.prepare("SELECT * FROM pilots WHERE email = ?1 OR lower(pilot_name) = ?1").bind(email).first();
      if (!row) return jsonResp({ ok: false, error: "Bu e-posta ile kayıtlı hesap bulunamadı." }, 401);
      const key = row.email || row.pilot_name;
      const legacy = /^[0-9a-f]{16}$/.test(row.pass_hash);
      const expected = legacy ? fnv1aHex(`yorunge-v1:${String(key).toLowerCase()}:${pass}`) : await passwordHash(pass, row.pass_hash.split("$")[1]);
      if (row.pass_hash !== expected) return jsonResp({ ok: false, error: "Şifre hatalı." }, 403);
      if (legacy) {
        row.pass_hash = await passwordHash(pass);
        row.token = randomHex(32);
        await db.prepare("UPDATE pilots SET pass_hash=?1, token=?2 WHERE pilot_name=?3").bind(row.pass_hash, row.token, row.pilot_name).run();
      }
      await advancePilotTimers(db, row);
      const sync = await buildSyncPayload(db, row, true);
      return jsonResp({ ok: true, token: row.token, pilot_name: row.pilot_name, email: row.email, sync });
    }

    // --- 4. Station Chat & Direct Messages (Registered + Guests) ---
    if (path === "/api/chat/station" || path === "/api/chat/direct") {
      const text = String(body.text || "").trim();
      if (!text || text.length > 240) return jsonResp({ ok: false, error: "Mesaj 1-240 karakter olmalıdır." }, 400);
      let sender = null;
      let isReg = false;
      if (body.token && /^[0-9a-f]{64}$/.test(body.token)) {
        const p = await db.prepare("SELECT * FROM pilots WHERE token = ?1").bind(body.token).first();
        if (p) {
          isReg = true;
          const sp = SHIPS[p.ship_id] || SHIPS.mekik;
          sender = { name: p.pilot_name, sys: p.system_id, pos: [p.pos_x, p.pos_y, p.pos_z], ship: sp.name, docked: p.docked_station_id, range: sp.sensor_range, row: p };
        }
      } else if (body.guest_secret) {
        const g = await db.prepare("SELECT * FROM guests WHERE guest_id = ?1").bind(await guestName(body.guest_secret)).first();
        if (g) {
          sender = { name: g.guest_id, sys: g.system_id, pos: [g.pos_x, g.pos_y, g.pos_z], ship: g.ship_name, docked: g.docked_station_id, range: 15000 };
        }
      }
      if (!sender) return jsonResp({ ok: false, error: "Oturum bulunamadı." }, 401);

      if (path === "/api/chat/station") {
        if (!sender.docked) return jsonResp({ ok: false, error: "Liman kanalında yazışmak için bir istasyona yanaşmış olmalısınız." }, 400);
        await db.prepare("INSERT INTO station_chat (station_id, pilot_name, ship_name, text, ts_unix) VALUES (?1,?2,?3,?4,?5)")
          .bind(sender.docked, sender.name, sender.ship, text, now).run();
        if (isReg) return jsonResp({ ok: true, sync: await buildSyncPayload(db, sender.row, false) });
        return jsonResp({ ok: true, guest_sent: true });
      }

      const targetRaw = String(body.target_pilot || "").trim();
      if (!targetRaw) return jsonResp({ ok: false, error: "Hedef pilot adını girin veya listeden seçin." }, 400);
      const tLow = targetRaw.toLowerCase();
      let tInfo = await db.prepare("SELECT pilot_name as name, system_id as sys, pos_x, pos_y, pos_z FROM pilots WHERE lower(pilot_name) = ?1").bind(tLow).first();
      if (!tInfo) {
        tInfo = await db.prepare("SELECT guest_id as name, system_id as sys, pos_x, pos_y, pos_z FROM guests WHERE lower(guest_id) = ?1 AND last_seen_unix >= ?2").bind(tLow, now - 35).first();
      }
      if (!tInfo) return jsonResp({ ok: false, error: "Hedef pilot bulunamadı." }, 404);
      if (tInfo.sys !== sender.sys) return jsonResp({ ok: false, error: "Özel mesaj gönderilemedi: Hedef pilot farklı bir yıldız sisteminde." }, 400);
      const d = dist3(sender.pos, [tInfo.pos_x, tInfo.pos_y, tInfo.pos_z]);
      if (d > sender.range) return jsonResp({ ok: false, error: `Özel mesaj gönderilemedi: Hedef pilot sensör menzili dışında (${Math.round(d)} m > ${Math.round(sender.range)} m).` }, 400);

      await db.prepare("INSERT INTO direct_messages (from_pilot, to_pilot, text, ts_unix) VALUES (?1,?2,?3,?4)")
        .bind(sender.name, tInfo.name, text, now).run();
      if (isReg) return jsonResp({ ok: true, sync: await buildSyncPayload(db, sender.row, false) });
      return jsonResp({ ok: true, guest_sent: true });
    }

    // --- Authenticated Pilot Routes (/api/sync, /api/action) ---
    const token = String(body.token || "");
    const p = /^[0-9a-f]{64}$/.test(token) ? await db.prepare("SELECT * FROM pilots WHERE token = ?1").bind(token).first() : null;
    if (!p) return jsonResp({ ok: false, error: "Oturum geçersiz. Tekrar giriş yapın." }, 401);

    await advancePilotTimers(db, p);

    if (path === "/api/sync") {
      const isInitial = Boolean(body.initial);
      const apJustArrived = Boolean(p._apArrived);
      if (!isInitial && !apJustArrived && !p.docked_station_id && !p.autopilot_json) {
        if (Array.isArray(body.pos) && body.pos.length === 3) {
          p.pos_x = Number(body.pos[0]) || p.pos_x;
          p.pos_y = Number(body.pos[1]) || p.pos_y;
          p.pos_z = Number(body.pos[2]) || p.pos_z;
        }
        if (typeof body.fuel === "number" && body.fuel >= 0 && body.fuel <= p.fuel) {
          p.fuel = body.fuel;
        }
      }
      p.last_seen_unix = now;
      const syncExp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
      if (!Array.isArray(syncExp.visited_systems)) syncExp.visited_systems = ["merkez"];
      if (p.system_id && !syncExp.visited_systems.includes(p.system_id)) {
        syncExp.visited_systems.push(p.system_id);
        p.exploration_json = JSON.stringify(syncExp);
      }
      await savePilot(db, p);
      return jsonResp(await buildSyncPayload(db, p, isInitial || apJustArrived));
    }

    if (path === "/api/action") {
      const cmd = String(body.cmd || "");
      const caps = shipCaps(p);
      let cargo = parseJsonSafe(p.cargo_json, []);
      let missions = parseJsonSafe(p.active_missions_json, []);
      let exp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
      let msg = "";

      if (cmd === "dock") {
        const st = Object.values(STATIONS).find((s) => s.system_id === p.system_id && dist3([p.pos_x, p.pos_y, p.pos_z], s.pos) <= s.dock_r + 160);
        if (!st) return jsonResp({ ok: false, error: "Yanaşma menzilinde istasyon yok." }, 400);
        p.docked_station_id = st.id;
        [p.pos_x, p.pos_y, p.pos_z] = st.pos;
        p.autopilot_json = null;
        msg = `${st.name} istasyonuna yanaşıldı.`;
      } else if (cmd === "undock") {
        const st = p.docked_station_id ? STATIONS[p.docked_station_id] : null;
        p.docked_station_id = null;
        if (st) p.pos_z = st.pos[2] - 420;
        msg = st ? `${st.name} istasyonundan ayrılındı.` : "İstasyondan ayrılındı.";
      } else if (cmd === "refuel") {
        const st = p.docked_station_id ? STATIONS[p.docked_station_id] : null;
        if (!st) return jsonResp({ ok: false, error: "İstasyona yanaşın." }, 400);
        const missing = Math.max(0, caps.maxFuel - p.fuel);
        if (missing < 0.5) return jsonResp({ ok: true, message: "Yakıt deposu zaten dolu.", sync: await buildSyncPayload(db, p, true) });
        const cost = Math.ceil(missing * st.fuel_price);
        // Only fuel refuel is allowed to go negative (debt)
        p.credits -= cost;
        p.fuel = caps.maxFuel;
        msg = `Yakıt dolduruldu (-${cost} GPL).`;
      } else if (cmd === "emergency_refuel") {
        const missing = Math.max(0, caps.maxFuel - p.fuel);
        if (missing < 0.5) return jsonResp({ ok: true, message: "Yakıt deposu zaten dolu.", sync: await buildSyncPayload(db, p, true) });
        const cost = Math.ceil(missing * 2.2);
        p.credits -= cost;
        p.fuel = caps.maxFuel;
        msg = `Acil ikmal servisi tamamlandı (+${Math.round(missing)} yakıt, -${cost} GPL).`;
      } else if (cmd === "mine_ore") {
        if (p.docked_station_id) return jsonResp({ ok: false, error: "Maden kazmak için istasyondan ayrılın." }, 400);
        const free = Math.max(0, caps.cargoCap - cargoUsed(cargo));
        if (free === 0) {
          msg = "Ambar dolu! Cevheri satmak için rafineriye dönün.";
        } else {
          const add = Math.min(free, Math.max(1, Math.min(5, Number(body.amount) || 1)));
          cargo = addCargo(cargo, "cevher", add);
          msg = `Asteroitten +${add}t Ham Cevher çıkarıldı (Ambar: ${cargoUsed(cargo)}/${caps.cargoCap}).`;
        }
      } else if (cmd === "accept_mission") {
        const mid = String(body.id || "");
        const bm = await db.prepare("SELECT * FROM board_missions WHERE id = ?1").bind(mid).first();
        if (!bm) return jsonResp({ ok: false, error: "Görev bulunamadı." }, 400);
        if (bm.cargo_provided && caps.cargoCap - cargoUsed(cargo) < bm.amount) {
          return jsonResp({ ok: false, error: "Ambar kapasitesi yetersiz." }, 400);
        }
        await db.prepare("DELETE FROM board_missions WHERE id = ?1").bind(mid).run();
        if (bm.cargo_provided) cargo = addCargo(cargo, bm.commodity_id, bm.amount);
        missions.push({
          id: bm.id, title: bm.title, kind: bm.kind, origin_station_id: bm.origin_station_id,
          target_station_id: bm.target_station_id, target_system_id: bm.target_system_id,
          target_station_name: bm.target_station_name, commodity: bm.commodity_id,
          commodity_name: (COMMODITIES[bm.commodity_id] && COMMODITIES[bm.commodity_id].name) || bm.commodity_id,
          amount: bm.amount, reward: bm.reward, time_remaining: bm.time_remaining, cargo_provided: Boolean(bm.cargo_provided),
        });
        msg = `Görev alındı: ${bm.title}`;
      } else if (cmd === "deliver_mission") {
        const mid = String(body.id || "");
        const idx = missions.findIndex((m) => m.id === mid);
        if (idx === -1) return jsonResp({ ok: false, error: "Görev bulunamadı." }, 400);
        const m = missions[idx];
        if (p.docked_station_id !== m.target_station_id) return jsonResp({ ok: false, error: "Hedef istasyona yanaşın." }, 400);
        if (cargoQty(cargo, m.commodity) < m.amount) return jsonResp({ ok: false, error: "Yetersiz yük." }, 400);
        cargo = removeCargo(cargo, m.commodity, m.amount);
        p.credits += m.reward;
        missions.splice(idx, 1);
        await db.prepare(
          "INSERT INTO completed_missions (mission_id,pilot_name,title,kind,target_station_id,target_station_name,commodity_id,amount,reward,completed_unix) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)"
        ).bind(m.id, p.pilot_name, m.title, m.kind, m.target_station_id, m.target_station_name, m.commodity, m.amount, m.reward, now).run();
        msg = `Görev teslim edildi: ${m.title} (+${m.reward} Kr)!`;
      } else if (cmd === "buy_commodity" || cmd === "sell_commodity") {
        const st = p.docked_station_id ? STATIONS[p.docked_station_id] : null;
        if (!st) return jsonResp({ ok: false, error: "İstasyona yanaşın." }, 400);
        const cid = String(body.commodity || "");
        if (!COMMODITIES[cid]) return jsonResp({ ok: false, error: "Geçersiz mal." }, 400);
        const amt = Math.max(1, Number(body.amount) || 1);
        const mkRow = await db.prepare("SELECT stock FROM markets WHERE station_id = ?1 AND commodity_id = ?2").bind(st.id, cid).first();
        const stock = mkRow ? mkRow.stock : 60;
        const { buy, sell } = marketPrices(cid, stock);
        if (cmd === "buy_commodity") {
          if (caps.cargoCap - cargoUsed(cargo) < amt) return jsonResp({ ok: false, error: "Ambarda yeterli yer yok." }, 400);
          if (stock < amt) return jsonResp({ ok: false, error: "İstasyon stoğu yetersiz." }, 400);
          const cost = buy * amt;
          if (p.credits < cost) return jsonResp({ ok: false, error: "Yetersiz kredi." }, 400);
          p.credits -= cost;
          cargo = addCargo(cargo, cid, amt);
          await db.prepare("INSERT OR REPLACE INTO markets (station_id, commodity_id, stock) VALUES (?1,?2,?3)").bind(st.id, cid, Math.max(0, stock - amt)).run();
          msg = `${amt}t ${COMMODITIES[cid].name} alındı (-${cost} Kr).`;
        } else {
          const sellAmt = Math.min(amt, cargoQty(cargo, cid));
          if (sellAmt <= 0) return jsonResp({ ok: false, error: "Ambarda bu maldan yok." }, 400);
          const rev = sell * sellAmt;
          p.credits += rev;
          cargo = removeCargo(cargo, cid, sellAmt);
          await db.prepare("INSERT OR REPLACE INTO markets (station_id, commodity_id, stock) VALUES (?1,?2,?3)").bind(st.id, cid, stock + sellAmt).run();
          msg = `${sellAmt}t ${COMMODITIES[cid].name} satıldı (+${rev} Kr).`;
        }
      } else if (cmd === "buy_upgrade") {
        const st = p.docked_station_id ? STATIONS[p.docked_station_id] : null;
        if (!st || !st.has_shipyard) return jsonResp({ ok: false, error: "Tersaneli istasyona yanaşın." }, 400);
        const kind = String(body.kind || "");
        const col = kind === "cargo" ? "cargo_level" : kind === "fuel" ? "fuel_level" : kind === "warp" ? "warp_level" : null;
        if (!col || (p[col] || 0) >= 4) return jsonResp({ ok: false, error: "Yükseltme yapılamıyor." }, 400);
        const cost = 650 + (p[col] || 0) * 750;
        if (p.credits < cost) return jsonResp({ ok: false, error: "Yetersiz kredi." }, 400);
        p.credits -= cost;
        p[col] = (p[col] || 0) + 1;
        msg = `Gemi yükseltmesi tamamlandı (-${cost} Kr).`;
      } else if (cmd === "buy_ship") {
        const st = p.docked_station_id ? STATIONS[p.docked_station_id] : null;
        if (!st || !st.has_shipyard) return jsonResp({ ok: false, error: "Tersaneli istasyona yanaşın." }, 400);
        const target = SHIPS[String(body.ship_id || "")];
        if (!target) return jsonResp({ ok: false, error: "Geçersiz gemi." }, 400);
        const tradeIn = Math.round(caps.spec.price * 0.65);
        const net = Math.max(0, target.price - tradeIn);
        if (p.credits < net) return jsonResp({ ok: false, error: "Yetersiz kredi." }, 400);
        p.credits -= net;
        p.ship_id = target.id;
        p.fuel = Math.min(p.fuel, target.base_fuel + (p.fuel_level || 0) * 40);
        msg = `Yeni gemi alındı: ${target.name}`;
      } else if (cmd === "start_autopilot") {
        const tSys = SYSTEMS[String(body.system_id || p.system_id)] || SYSTEMS.merkez;
        const tSt = body.station_id ? STATIONS[body.station_id] : null;
        const tBody = body.body_id ? BODIES[body.body_id] : null;
        const curSys = SYSTEMS[p.system_id] || SYSTEMS.merkez;
        const ly = dist2(curSys.coords, tSys.coords);
        const startPos = [p.pos_x, p.pos_y, p.pos_z];
        let targetPos = startPos;
        if (tSt) {
          targetPos = tSt.pos;
        } else if (tBody) {
          // Safe orbit & scan distance outside the star/planet collision sphere
          const dx = startPos[0] - tBody.pos[0];
          const dy = startPos[1] - tBody.pos[1];
          const dz = startPos[2] - tBody.pos[2];
          const len = Math.hypot(dx, dy, dz) || 1;
          const safeDist = tBody.radius + 950;
          targetPos = [
            tBody.pos[0] + (dx / len) * safeDist,
            tBody.pos[1] + (dy / len) * safeDist,
            tBody.pos[2] + (dz / len) * safeDist,
          ];
        }
        const inSysDist = ly <= 0.1 ? dist3(startPos, targetPos) : 0;
        const eta = ly > 0.1
          ? Math.max(12, Math.round(ly * 4))
          : Math.max(6, Math.min(24, Math.round(inSysDist / 2400)));
        const fuelCost = ly > 0.1
          ? Math.ceil(ly * caps.spec.burn + 1.9 * 0.9)
          : Math.ceil(Math.max(1, (inSysDist / 1000) * 0.85));
        if (p.fuel <= 0.5) {
          return jsonResp({ ok: false, error: "Yakıt tükendi! Otopilot başlatılamaz. Acil ikmal çağırın." }, 400);
        }
        const lowFuelWarn = p.fuel + 1e-6 < fuelCost;
        p.docked_station_id = null;
        const targetName = tSt ? tSt.name : (tBody ? tBody.name : tSys.name);
        p.autopilot_json = JSON.stringify({
          target_name: targetName,
          target_system_id: tSys.id,
          target_station_id: tSt ? tSt.id : null,
          target_body_id: tBody ? tBody.id : null,
          start_unix: now,
          start_pos: startPos,
          target_pos: targetPos,
          start_fuel: p.fuel,
          fuel_cost: fuelCost,
          stage_code: ly > 0.1 ? "warp_transit" : "cruising",
          arrive_unix: now + eta,
        });
        msg = lowFuelWarn
          ? `⚠️ Uyarı: Yakıt bu rota için yetersiz (${fuelCost} gerekli, mevcut ${Math.round(p.fuel)})! Yakıt bitince otopilot otomatik duracak.`
          : `Otopilot sunucuda başlatıldı: ${targetName}`;
      } else if (cmd === "cancel_autopilot") {
        p.autopilot_json = null;
        msg = "Otopilot iptal edildi.";
      } else if (cmd === "complete_scan") {
        const bid = String(body.body_id || "");
        const b = BODIES[bid];
        if (!b) return jsonResp({ ok: false, error: "Taranabilir cisim bulunamadı." }, 400);
        if (!Array.isArray(exp.visited_systems)) exp.visited_systems = ["merkez"];
        if (!Array.isArray(exp.scanned_bodies)) exp.scanned_bodies = [];
        if (!Array.isArray(exp.charted_routes)) exp.charted_routes = [];
        if (!Array.isArray(exp.pending_data)) exp.pending_data = [];
        if (p.system_id && !exp.visited_systems.includes(p.system_id)) exp.visited_systems.push(p.system_id);
        if (!exp.scanned_bodies.includes(bid)) {
          exp.scanned_bodies.push(bid);
          const discId = b.lane_id ? `route:${b.lane_id}` : `body:${b.id}`;
          const discName = b.lane_id ? `Warp Rotası: ${b.name}` : b.name;
          exp.pending_data.push({
            id: discId,
            name: discName,
            kind: b.lane_id ? "route" : "body",
            reward: b.reward,
            lane_id: b.lane_id || null,
          });
        }
        msg = `Tarama kaydedildi: ${b.name} (${b.reward} GPL). Araştırma istasyonuna teslim edin!`;
      } else if (cmd === "deliver_discoveries") {
        const st = p.docked_station_id ? STATIONS[p.docked_station_id] : null;
        if (!st || !st.has_research) return jsonResp({ ok: false, error: "Keşif verileri yalnızca Araştırma İstasyonlarına teslim edilebilir." }, 400);
        if (!Array.isArray(exp.charted_routes)) exp.charted_routes = [];
        if (!Array.isArray(exp.pending_data) || exp.pending_data.length === 0) {
          return jsonResp({ ok: false, error: "Teslim edilecek keşif verisi yok." }, 400);
        }
        let total = 0;
        const unlockedNames = [];
        for (const pd of exp.pending_data) {
          const ex = await db.prepare("SELECT first_discoverer FROM shared_discoveries WHERE discovery_id = ?1").bind(pd.id).first();
          const bonus = ex ? 1.0 : 1.5;
          total += Math.round((pd.reward || 200) * bonus);
          if (!ex) {
            await db.prepare("INSERT OR IGNORE INTO shared_discoveries (discovery_id, name, kind, first_discoverer) VALUES (?1,?2,?3,?4)")
              .bind(pd.id, pd.name, pd.kind || "body", p.pilot_name).run();
          }
          if (pd.lane_id) {
            if (!exp.charted_routes.includes(pd.lane_id)) exp.charted_routes.push(pd.lane_id);
            const laneRow = await db.prepare("SELECT discovered FROM warp_lanes WHERE lane_id = ?1").bind(pd.lane_id).first();
            if (!laneRow || !laneRow.discovered) {
              await db.prepare("INSERT OR REPLACE INTO warp_lanes (lane_id, discovered, discovered_by) VALUES (?1, 1, ?2)")
                .bind(pd.lane_id, p.pilot_name).run();
              unlockedNames.push(pd.name);
              await db.prepare("INSERT INTO global_notices (kind, text, ts_unix) VALUES (?1,?2,?3)")
                .bind("discovery", `${p.pilot_name} yeni bir warp rotası açtı: ${pd.name}!`, now).run();
            }
          }
        }
        exp.pending_data = [];
        p.credits += total;
        msg = unlockedNames.length > 0
          ? `Keşif verileri teslim edildi (+${total} GPL) — Yeni rota açıldı: ${unlockedNames.join(", ")}!`
          : `Keşif verileri teslim edildi (+${total} GPL)!`;
      } else {
        return jsonResp({ ok: false, error: `Bilinmeyen sunucu komutu: ${cmd}` }, 400);
      }

      p.cargo_json = JSON.stringify(cargo);
      p.active_missions_json = JSON.stringify(missions);
      p.exploration_json = JSON.stringify(exp);
      p.last_notice = msg;
      p.last_seen_unix = now;
      const syncExp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
      if (!Array.isArray(syncExp.visited_systems)) syncExp.visited_systems = ["merkez"];
      if (p.system_id && !syncExp.visited_systems.includes(p.system_id)) {
        syncExp.visited_systems.push(p.system_id);
        p.exploration_json = JSON.stringify(syncExp);
      }
      await savePilot(db, p);
      return jsonResp({ ok: true, message: msg, sync: await buildSyncPayload(db, p, true) });
    }

    return jsonResp({ ok: false, error: "Bilinmeyen uç nokta" }, 404);
  },
};
