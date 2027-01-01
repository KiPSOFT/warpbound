// WARPBOUND — Cloudflare Worker + D1 (SQLite) + Static Assets Backend
// Zero external dependencies. 100% API-compatible with web/app.js.
import { skyObservation } from "./sky-observation.js";
import { recordPilotPresence, PILOT_ONLINE_SECONDS, GUEST_ONLINE_SECONDS } from "./pilot-presence.js";
import { convoyHealth, weaponDamage } from "./combat-balance.js";
import { COMMODITIES, STATIONS, SYSTEMS, BODIES, BASE_WORLD } from "./world-data.js";
import { PIRACY_SCHEMA, RAID_RANGE, RAID_MAX_TONS, WANTED_SECONDS,
  deniesSafeDock, eligibleRaid, piracyConvoys, refusesDemand, HAIL_RANGE, CONVOY_SHOT_COOLDOWN } from "./piracy.js";
import {
  getUniverseaConfig,
  loadDynamicUniverse,
  generateAutonomousMissions,
  handleFrontierDiscovery,
  runUniverseaDirectorCycle,
  runUniverseaTacticalTick,
  computeFoundersList,
} from "./universea.js";
import { CREATE_STATION_DEMAND_TABLE, recordStationServiceSignal } from "./station-demand.js";

import { ensurePilotRankSchema, pilotRank, rankColumns } from "./pilot-rank.js";

import { campaignConfig, campaignSnapshot, ensureKragorCampaign, kragorCampaignAction, resolveKragorDeadlines } from "./kragor-campaign.js";

const campaignSettings = new WeakMap();
const configForCampaign = db => campaignSettings.get(db) || campaignConfig();

import { flightTrack, sampleFlight, flightWire, dockingPort } from "./autopilot-path.js";
import { relocateFrontierStations } from "./frontier-station-layout.js";
import { ensurePilotEmailSchema, emailPreferences, handlePilotEmailLink, registerPilotEmail,
  runPilotEmailTick, setEmailPreferences, resendVerification } from "./pilot-email.js";

const APP_VERSION = "0.2.4";
const PRESENCE_TTL_SEC = GUEST_ONLINE_SECONDS;

const CORS_HEADERS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Headers": "Content-Type",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
};

const SHIPS = {
  mekik: { id: "mekik", name: "Kırlangıç M-1 (Mekik)", price: 0, base_cargo: 12, cargo_per_level: 6, base_fuel: 100, base_hull: 100, base_warp: 10.5, max_speed: 420, sensor_range: 15000, burn: 3.4 },
  yuk_gemisi: { id: "yuk_gemisi", name: "Kervan Y-4 (Yük Gemisi)", price: 14000, base_cargo: 72, cargo_per_level: 24, base_fuel: 170, base_hull: 220, base_warp: 12.0, max_speed: 310, sensor_range: 15000, burn: 4.2 },
  madenci: { id: "madenci", name: "Kazıcı D-3 (Madenci Gemisi)", price: 8500, base_cargo: 46, cargo_per_level: 14, base_fuel: 145, base_hull: 180, base_warp: 11.5, max_speed: 345, sensor_range: 15000, burn: 3.8 },
  poyraz: { id: "poyraz", name: "Poyraz P-2 (Ekspres Kurye)", price: 9500, base_cargo: 16, cargo_per_level: 7, base_fuel: 105, base_hull: 82, base_warp: 9.5, max_speed: 550, sensor_range: 15000, burn: 2.9 },
  siper: { id: "siper", name: "Siper S-6 (Sınır Destek)", price: 16500, base_cargo: 48, cargo_per_level: 15, base_fuel: 205, base_hull: 280, base_warp: 15.5, max_speed: 365, sensor_range: 19000, burn: 3.5 },
  atlas: { id: "atlas", name: "Atlas A-9 (Ağır Nakliye)", price: 21000, base_cargo: 96, cargo_per_level: 28, base_fuel: 185, base_hull: 245, base_warp: 10.5, max_speed: 275, sensor_range: 15000, burn: 5.2 },
  kesif: { id: "kesif", name: "Ufuk K-7 (Keşif Gemisi)", price: 36000, base_cargo: 24, cargo_per_level: 8, base_fuel: 220, base_hull: 150, base_warp: 20.0, max_speed: 470, sensor_range: 22000, burn: 2.5 },
};

const DEFAULT_MISSIONS = [
  { id: "cf_m1", title: "Yörünge Pazarı — Acil Gıda Erzakı Kuryesi", kind: "kurye", origin_station_id: "merkez_limani", target_station_id: "yorunge_pazari", target_system_id: "merkez", target_station_name: "Yörünge Pazarı", commodity_id: "gida", amount: 5, reward: 620, time_remaining: 900, cargo_provided: 1 },
  { id: "cf_m2", title: "Kuşak Rafinerisi — Ham Cevher Nakliye Sözleşmesi", kind: "nakliye", origin_station_id: "merkez_limani", target_station_id: "kusak_rafinerisi", target_system_id: "kusak", target_station_name: "Kuşak Rafinerisi", commodity_id: "cevher", amount: 8, reward: 1180, time_remaining: 1500, cargo_provided: 0 },
  { id: "cf_m3", title: "Maden Karakolu — Acil Tıbbi Malzeme Kuryesi", kind: "kurye", origin_station_id: "merkez_limani", target_station_id: "maden_karakolu", target_system_id: "kusak", target_station_name: "Maden Karakolu", commodity_id: "tibbi", amount: 4, reward: 980, time_remaining: 1400, cargo_provided: 1 },
  { id: "cf_m4", title: "Sınır Araştırma İstasyonu — Teknoloji Modülü Kuryesi", kind: "kurye", origin_station_id: "merkez_limani", target_station_id: "sinir_arastirma", target_system_id: "sinir", target_station_name: "Sınır Araştırma İstasyonu", commodity_id: "teknoloji", amount: 3, reward: 1640, time_remaining: 1800, cargo_provided: 1 },
  { id: "cf_m5", title: "Merkez Ticaret Limanı — İşlenmiş Metal Nakliyesi", kind: "nakliye", origin_station_id: "kusak_rafinerisi", target_station_id: "merkez_limani", target_system_id: "merkez", target_station_name: "Merkez Ticaret Limanı", commodity_id: "metal", amount: 6, reward: 1050, time_remaining: 1500, cargo_provided: 0 },
];

const nowUnix = () => Math.floor(Date.now() / 1000);
const FIRST_WARP_ID = "gorev_ilk_warp";
const FIRST_WARP = Object.freeze({
  id: FIRST_WARP_ID, title: "İlk Warp Teslimatı", kind: "kurye",
  origin_station_id: "yorunge_pazari", target_station_id: "kusak_rafinerisi",
  target_system_id: "kusak", target_station_name: "Kuşak Rafinerisi",
  commodity_id: "gida", amount: 2, reward: 360, time_remaining: 1200, cargo_provided: 1,
});
const STARTER_COURIER = {
  id: "gorev_ilk_kurye", title: "İlk Kurye Teslimatı: Yörünge Pazarı", kind: "kurye",
  origin_station_id: "merkez_limani", target_station_id: "yorunge_pazari",
  target_system_id: "merkez", target_station_name: "Yörünge Pazarı",
  commodity: "tibbi", commodity_name: "Tıbbi Malzeme", amount: 4,
  reward: 560, time_remaining: 480, cargo_provided: true,
};
async function firstWarpOffer(db, p, exp, missions) {
  if (p.docked_station_id !== FIRST_WARP.origin_station_id || exp.first_flight_job >= 2
      || missions.some(m => m.id === STARTER_COURIER.id || m.id === FIRST_WARP_ID)) return null;
  if (exp.first_flight_job === 1) return FIRST_WARP;
  // Cover existing pilots who stopped right after the starter delivery, but do
  // not add the tutorial to pilots who have already moved on to other work.
  if (missions.length) return null;
  const starter = await db.prepare(
    "SELECT COUNT(*) AS eligible FROM completed_missions WHERE pilot_name=?1 " +
    "HAVING COUNT(*) > 0 AND SUM(mission_id<>?2)=0"
  ).bind(p.pilot_name, STARTER_COURIER.id).first();
  return starter ? FIRST_WARP : null;
}

const MISSION_COMPLETION_SQL =
  "INSERT INTO completed_missions (mission_id,pilot_name,title,kind,target_station_id,target_station_name,commodity_id,amount,reward,completed_unix)";
async function recordMissionCompletion(db, p, mission, reward, now) {
  const params = [mission.id, p.pilot_name, mission.title, mission.kind, mission.target_station_id,
    mission.target_station_name, mission.commodity, mission.amount, reward, now];
  if (mission.id === FIRST_WARP_ID) {
    const exp = parseJsonSafe(p.exploration_json, {});
    if (Number(exp.first_flight_job) === 2) {
      exp.first_flight_job = 3;
      p.exploration_json = JSON.stringify(exp);
      p._firstFlightCompletion = params;
    }
    return;
  }
  if (p._hangarTarget) {
    (p._hangarCompletions ||= []).push(params);
    return;
  }
  await db.prepare(MISSION_COMPLETION_SQL + " VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)").bind(...params).run();
}

function isWarpAnomalyBody(b) {
  return Boolean(b && (b.kind === "route" || b.kind === "anomaly" || b.frontier_discovery || String(b.id || "").endsWith("_anomali")));
}

function checkAnomalyUnlocked(b, allBodies, exp) {
  if (!isWarpAnomalyBody(b)) return { unlocked: true };
  const scanned = Array.isArray(exp?.scanned_bodies) ? exp.scanned_bodies : [];
  if (scanned.includes(b.id)) return { unlocked: true };
  if (b.id === "sinir_anomali") {
    const nonAnomScanned = scanned.filter((id) => !isWarpAnomalyBody(allBodies[id])).length;
    const need = 2;
    if (nonAnomScanned >= need) return { unlocked: true };
    return {
      unlocked: false,
      error: `Şifreli warp sinyali! Rotayı çözmek için önce en az ${need} gök cismini tarayın (${nonAnomScanned}/${need}).`,
    };
  }
  const sysBodies = Object.values(allBodies).filter((x) => x.system_id === b.system_id && !isWarpAnomalyBody(x));
  const need = Math.max(1, Math.min(sysBodies.length, Math.max(3, Math.ceil(sysBodies.length * 0.75))));
  const have = sysBodies.filter((x) => scanned.includes(x.id)).length;
  if (have >= need) return { unlocked: true };
  return {
    unlocked: false,
    error: `Şifreli sınır warp sinyali! Bu sistemdeki gök cisimlerinden en az ${need} tanesini tarayarak sinyali çözün (${have}/${need}).`,
  };
}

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

function getOwnedShips(exp, activeShipId) {
  const set = new Set(["mekik"]);
  if (activeShipId && SHIPS[activeShipId]) set.add(activeShipId);
  if (exp && Array.isArray(exp.owned_ships)) {
    for (const sid of exp.owned_ships) {
      if (SHIPS[sid]) set.add(sid);
    }
  }
  return [...set];
}

function getShipLocations(exp, ownedShips, activeShipId) {
  const locs = {};
  const raw = exp && exp.ship_locations && typeof exp.ship_locations === "object" ? exp.ship_locations : {};
  for (const sid of ownedShips) {
    if (sid === activeShipId) continue;
    const stId = raw[sid];
    locs[sid] = stId && STATIONS[stId] ? stId : "merkez_limani";
  }
  return locs;
}

function shipCaps(pilot) {
  const sp = SHIPS[pilot.ship_id] || SHIPS.mekik;
  return {
    spec: sp,
    cargoCap: sp.base_cargo + (pilot.cargo_level || 0) * sp.cargo_per_level,
    maxFuel: sp.base_fuel + (pilot.fuel_level || 0) * 40,
    warpRange: sp.base_warp + (pilot.warp_level || 0) * 4.5,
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

// Cache by binding, not process: preview fixtures and workers can use
// distinct D1 databases while sharing this module.
const ensuredSchemas = new WeakSet();
// Bump this revision whenever runtime schema initialization changes.
const RUNTIME_SCHEMA_VERSION = 1;
const schemaMarkerSQL = "CREATE TABLE IF NOT EXISTS runtime_schema_revision (id INTEGER PRIMARY KEY CHECK(id=1),version INTEGER NOT NULL)";


const BLOCKED_NAME_TERMS = [
  "fuck", "shit", "bitch", "cunt", "nigger", "nigga", "faggot", "retard", "whore", "slut",
  "amk", "aq", "orospu", "piç", "siktir", "yarrak", "göt", "kahpe", "ibne", "pezevenk",
];

function validateCustomPlanetName(raw) {
  const clean = String(raw || "").trim().replace(/\s+/g, " ");
  if (clean.length < 2 || clean.length > 32) {
    return { ok: false, error: "Gezegen adı 2 ile 32 karakter arasında olmalıdır.", error_en: "Planet names must be 2–32 characters long." };
  }
  if (!/^[A-Za-zÇĞİÖŞÜçğıöşü0-9 '\-]+$/.test(clean)) {
    return { ok: false, error: "Gezegen adında yalnızca harf, rakam, boşluk, '-' ve \"'\" kullanılabilir.", error_en: "Use only letters, digits, spaces, hyphens and apostrophes." };
  }
  const lowerTokens = clean.toLowerCase().split(/[\s'\-]+/);
  if (lowerTokens.some((tok) => BLOCKED_NAME_TERMS.includes(tok))) {
    return { ok: false, error: "Lütfen uygunsuz ifadeler içermeyen bir gezegen adı seçin.", error_en: "Choose a planet name without inappropriate language." };
  }
  return { ok: true, name: clean };
}

function formatStationProject(proj, dynWorld) {
  const req = proj.requirements && typeof proj.requirements === "object" ? proj.requirements : {};
  const deliv = proj.delivered && typeof proj.delivered === "object" ? proj.delivered : {};
  const totalRequired = Object.values(req).reduce((a, b) => a + Math.max(0, Number(b) || 0), 0);
  const totalDelivered = Object.entries(req).reduce((a, [cid, need]) => {
    return a + Math.min(Math.max(0, Number(need) || 0), Math.max(0, Number(deliv[cid]) || 0));
  }, 0);
  const progressPct = totalRequired > 0 ? Math.min(100, Math.round((totalDelivered / totalRequired) * 100)) : 0;
  const sys = dynWorld?.allSystems?.[proj.system_id];
  const sysDyn = dynWorld?.dynamicSystems?.find((s) => s.id === proj.system_id);
  return {
    id: proj.id,
    system_id: proj.system_id,
    system_name: sys?.name || proj.system_id,
    system_name_en: sysDyn?.name_en || sys?.name_en || sys?.name || proj.system_id,
    name: proj.name,
    name_en: proj.name_en || proj.name,
    kind: proj.kind || "outpost",
    pos: Array.isArray(proj.pos) ? proj.pos : [Number(proj.pos_x) || 0, Number(proj.pos_y) || 0, Number(proj.pos_z) || 0],
    has_shipyard: Boolean(proj.has_shipyard),
    has_research: Boolean(proj.has_research),
    description: proj.description || "",
    status: proj.status || "active",
    requirements: req,
    delivered: deliv,
    total_required: totalRequired,
    total_delivered: totalDelivered,
    progress_pct: progressPct,
    max_perk_pct: Math.min(0.30, Math.max(0.05, Number(proj.max_perk_pct) || 0.25)),
    founders: Array.isArray(proj.founders) ? proj.founders : [],
    completed_unix: proj.completed_unix || null,
  };
}

function getPilotStationPerkRatio(dynWorld, stationId, pilotName) {
  if (!dynWorld || !stationId || !pilotName) return 0;
  const st = dynWorld.allStations?.[stationId];
  let founders = st && !st.under_construction && Array.isArray(st.founders) ? st.founders : null;
  if (!founders) {
    const proj = (dynWorld.stationProjects || []).find((pr) => pr.id === stationId && pr.status === "completed");
    founders = proj && Array.isArray(proj.founders) ? proj.founders : [];
  }
  const f = founders.find((x) => x && x.pilot_name === pilotName);
  if (!f) return 0;
  return Math.min(0.30, Math.max(0, Number(f.perk_ratio) || 0));
}

// Attach transaction ledger versions to authenticated pilot snapshots used by savePilot.
const PILOT_WITH_DELIVERY_SEQ = `SELECT pilots.*, COALESCE(
  (SELECT MAX(seq) FROM station_delivery_receipts WHERE pilot_name = pilots.pilot_name), 0
) AS delivery_seq, COALESCE(
  (SELECT MAX(seq) FROM convoy_raids WHERE pilot_name = pilots.pilot_name), 0
) AS piracy_seq, COALESCE(
  (SELECT wanted_until FROM convoy_raids WHERE pilot_name = pilots.pilot_name ORDER BY seq DESC LIMIT 1), 0
) AS wanted_until, COALESCE(json_extract(exploration_json,'$.first_flight_job'),0) AS first_flight_seq FROM pilots`;
const conflictResponse = () => jsonResp({
  ok: false, conflict: true,
  error: "Pilot veya şantiye durumu değişti. Güncel durumu kontrol edip tekrar deneyin.",
  error_en: "Pilot or construction state changed. Check the current state and try again.",
}, 409);

function parseStationDelivery(body, p) {
  const supplied = body.delivery_id !== undefined;
  if (supplied && (typeof body.delivery_id !== "string" || !/^[a-f0-9]{32}$/.test(body.delivery_id)
      || typeof body.project_id !== "string" || !body.project_id)) {
    return { error: jsonResp({ ok: false,
      error: "Geçersiz teslimat kimliği veya şantiye.",
      error_en: "Invalid delivery ID or construction site.",
    }, 400) };
  }
  const projectId = String(body.project_id || p.docked_station_id || "");
  const requested = body.commodity_id ? String(body.commodity_id) : "";
  const commodityId = !requested || requested === "all" ? "" : requested;
  const amount = commodityId && body.amount !== undefined
    ? Math.max(0, Math.floor(Number(body.amount) || 0)) : null;
  return {
    supplied, projectId, commodityId, amount,
    requestId: supplied ? body.delivery_id : randomHex(16),
    intent: JSON.stringify([projectId, commodityId, amount]),
  };
}

async function replayStationDelivery(db, p, delivery) {
  const receipt = await db.prepare(
    "SELECT intent_json, message FROM station_delivery_receipts WHERE pilot_name = ?1 AND request_id = ?2"
  ).bind(p.pilot_name, delivery.requestId).first();
  if (!receipt) return null;
  if (delivery.intent !== receipt.intent_json) {
    return jsonResp({ ok: false,
      error: "Bu teslimat kimliği başka bir teslimat için kullanıldı.",
      error_en: "This delivery ID has already been used for a different delivery.",
    }, 409);
  }
  // Replay the original outcome, not stale cargo or an earlier galactic snapshot.
  const currentPilot = await db.prepare(`${PILOT_WITH_DELIVERY_SEQ} WHERE pilot_name = ?1`)
    .bind(p.pilot_name).first();
  return jsonResp({ ok: true, message: receipt.message, replayed: true,
    sync: await buildSyncPayload(db, currentPilot, true),
  });
}

async function contributeToStation(db, env, ctx, p, delivery, dynWorld, now) {
  const { projectId, commodityId, amount, requestId, intent } = delivery;
  if (!projectId || p.docked_station_id !== projectId) {
    return jsonResp({ ok: false, error: "Malzeme teslim etmek için ilgili istasyon şantiyesine yanaşmalısınız.", error_en: "Dock at this construction site to deliver materials." }, 400);
  }
  const project = await db.prepare("SELECT * FROM station_projects WHERE id = ?1 AND status = 'active'").bind(projectId).first();
  if (!project) {
    return (delivery.supplied && await replayStationDelivery(db, p, delivery))
      || jsonResp({ ok: false, error: "Aktif istasyon inşaat projesi bulunamadı.", error_en: "This station project is no longer active." }, 400);
  }
  const requirements = parseJsonSafe(project.requirements_json, {});
  const delivered = parseJsonSafe(project.delivered_json, {});
  const contributions = parseJsonSafe(project.contributions_json, {});
  const summary = [];
  let cargo = parseJsonSafe(p.cargo_json, []);
  // Keep legacy 'deliver all' behavior; the server always caps against both outstanding
  // requirements and the authoritative cargo hold.
  for (const cid of commodityId ? [commodityId] : Object.keys(requirements)) {
    const have = Math.max(0, Number(delivered[cid]) || 0);
    const take = Math.min(cargoQty(cargo, cid), (Number(requirements[cid]) || 0) - have, amount ?? Infinity);
    if (take <= 0) continue;
    cargo = removeCargo(cargo, cid, take);
    delivered[cid] = have + take;
    contributions[p.pilot_name] = (Number(contributions[p.pilot_name]) || 0) + take;
    summary.push(`${take}t ${COMMODITIES[cid]?.name || cid}`);
  }
  if (!summary.length) {
    return (delivery.supplied && await replayStationDelivery(db, p, delivery))
      || jsonResp({ ok: false, error: "Ambarınızda bu şantiyenin ihtiyaç duyduğu malzemelerden yok.", error_en: "Your cargo hold has none of the required materials." }, 400);
  }

  const total = Object.values(requirements).reduce((a, b) => a + Math.max(0, Number(b) || 0), 0);
  const founders = computeFoundersList(contributions, total, project.max_perk_pct);
  const completed = Object.entries(requirements).every(([cid, need]) => (Number(delivered[cid]) || 0) >= Math.max(0, Number(need) || 0));
  const founder = founders.find((f) => f.pilot_name === p.pilot_name);
  const share = founder ? ` · Kurucu Payınız: %${founder.share_pct} (+%${founder.perk_pct} ayrıcalık)` : "";
  const recorded = `🏗️ Şantiyeye ${summary.join(", ")} teslim edildi. Katkınız kurucu kaydına işlendi${share}.`;
  const message = completed
    ? `${recorded} 🎉 İSTASYON TAMAMLANDI ve hizmete açıldı!`
    : recorded;

  // D1 batches are atomic. Claim the receipt only if *both* snapshots still match.
  // Every later write is conditional on this attempt winning that claim, not just on
  // the request ID (a competing/replayed attempt may already own that request ID).
  const attempt = randomHex(16);
  const owns = (a, b, c) => `EXISTS (SELECT 1 FROM station_delivery_receipts
    WHERE pilot_name = ?${a} AND request_id = ?${b} AND attempt_id = ?${c})`;
  const claim = db.prepare(
    `INSERT INTO station_delivery_receipts (pilot_name, request_id, attempt_id, intent_json, message)
     SELECT ?1, ?2, ?3, ?4, ?5
     WHERE EXISTS (
       SELECT 1 FROM station_projects WHERE id = ?6 AND status = 'active'
       AND requirements_json = ?7 AND delivered_json = ?8 AND contributions_json = ?9
       AND max_perk_pct = ?16
     ) AND EXISTS (
       SELECT 1 FROM pilots WHERE pilot_name = ?1 AND docked_station_id = ?6 AND system_id = ?10
         AND token = ?11 AND credits = ?12 AND json(cargo_json) = json(?13)
         AND json(exploration_json) = json(?14)
         AND COALESCE((SELECT MAX(seq) FROM station_delivery_receipts WHERE pilot_name = ?1), 0) = ?15
     )
     ON CONFLICT (pilot_name, request_id) DO NOTHING`
  ).bind(p.pilot_name, requestId, attempt, intent, message, projectId, project.requirements_json,
    project.delivered_json, project.contributions_json, p.system_id, p.token, p.credits,
    p.cargo_json, p.exploration_json, p.delivery_seq, project.max_perk_pct);

  const writes = [
    claim,
    db.prepare(`UPDATE station_projects SET delivered_json = ?1, contributions_json = ?2,
      founders_json = ?3, status = ?4, completed_unix = ?5 WHERE id = ?6 AND ${owns(7, 8, 9)}`)
      .bind(JSON.stringify(delivered), JSON.stringify(contributions), JSON.stringify(founders),
        completed ? "completed" : "active", completed ? now : null, projectId, p.pilot_name, requestId, attempt),
    db.prepare(`UPDATE pilots SET cargo_json = ?1, last_notice = ?2,
      last_seen_unix = MAX(last_seen_unix, ?3) WHERE pilot_name = ?4 AND ${owns(4, 5, 6)}`)
      .bind(JSON.stringify(cargo), message, now, p.pilot_name, requestId, attempt),
  ];
  if (completed) {
    writes.push(db.prepare(
      `INSERT OR REPLACE INTO dynamic_stations (id, system_id, name, kind, pos_x, pos_y, pos_z,
         radius, dock_r, fuel_price, has_shipyard, has_research, description, created_unix)
       SELECT id, system_id, name, kind, pos_x, pos_y, pos_z, radius, dock_r, fuel_price,
         has_shipyard, has_research, description, ?1 FROM station_projects WHERE id = ?2 AND ${owns(3, 4, 5)}`
    ).bind(now, projectId, p.pilot_name, requestId, attempt));
    for (const cid of Object.keys(COMMODITIES)) {
      writes.push(db.prepare(`INSERT OR IGNORE INTO markets (station_id, commodity_id, stock)
        SELECT ?1, ?2, 70 WHERE ${owns(3, 4, 5)}`).bind(projectId, cid, p.pilot_name, requestId, attempt));
    }
    const sysName = dynWorld.allSystems[project.system_id]?.name || project.system_id;
    const sysDyn = dynWorld.dynamicSystems?.find((s) => s.id === project.system_id);
    const sysNameEn = sysDyn?.name_en || sysName;
    const topFounders = founders.slice(0, 3).map((f) => `${f.pilot_name} %${f.share_pct}`).join(", ");
    const noticeTr = `🏛️ İSTASYON TAMAMLANDI: ${sysName} sisteminde '${project.name}' hizmete açıldı! Kurucu Ortaklar: ${topFounders}`;
    const noticeEn = `🏛️ STATION COMPLETED: '${project.name_en || project.name}' is now operational in ${sysNameEn}! Founders: ${topFounders}`;
    writes.push(db.prepare(`INSERT INTO global_notices (kind, text, text_en, ts_unix)
      SELECT 'station', ?1, ?2, ?3 WHERE ${owns(4, 5, 6)}`)
      .bind(noticeTr, noticeEn, now, p.pilot_name, requestId, attempt));
  }

  let transaction;
  try {
    transaction = await db.batch(writes);
  } catch (error) {
    console.error("Station delivery transaction failed", error);
    return jsonResp({ ok: false, retryable: true,
      error: "Teslimat doğrulanamadı. Güvenli yeniden deneme gerekiyor.",
      error_en: "The delivery could not be confirmed. It can be retried safely.",
    }, 503);
  }
  if (transaction[0].meta.changes !== 1) {
    return await replayStationDelivery(db, p, delivery) || conflictResponse();
  }
  if (completed) {
    // Supplemental mission generation is outside the delivery transaction: a failed
    // generator cannot roll back the station, and a replay never triggers it twice.
    const task = generateAutonomousMissions(env, db, BASE_WORLD, `station_completed:${projectId}`).catch(() => {});
    if (ctx && typeof ctx.waitUntil === "function") ctx.waitUntil(task);
    else await task;
  }
  const currentPilot = await db.prepare(`${PILOT_WITH_DELIVERY_SEQ} WHERE pilot_name = ?1`)
    .bind(p.pilot_name).first();
  return jsonResp({ ok: true, message, sync: await buildSyncPayload(db, currentPilot, true) });
}

async function raidNpcConvoy(db, p, body, world, cargo, capacity, now) {
  const fire = body.cmd === "fire_convoy";
  if ((!fire && body.confirm !== true) || typeof body.raid_key !== "string" || body.raid_key.length > 116) {
    return jsonResp({ ok: false, error: "Konvoy baskınını onaylayın.", error_en: "Confirm the convoy raid." }, 400);
  }
  const cfg = await getUniverseaConfig(db);
  const { convoy, ...failure } = eligibleRaid(piracyConvoys(cfg.npc_convoys, world, now), body.raid_key, p, now,
    fire ? RAID_RANGE : HAIL_RANGE);
  if (!convoy) return jsonResp({ok:false, ...failure}, 400);
  const cargoTaken = () => jsonResp({ok:false, error:"Konvoy daha önce basılmış.", error_en:"This convoy was already raided."}, 409);
  if (await db.prepare("SELECT 1 FROM convoy_raids WHERE raid_key=?1").bind(convoy.raid_key).first()) return cargoTaken();
  const commodity = Object.hasOwn(COMMODITIES, convoy.commodity) ? COMMODITIES[convoy.commodity] : null;
  const tons = Math.floor(Math.min(Number(convoy.amount) || 0, RAID_MAX_TONS, capacity - cargoUsed(cargo)));
  if (!commodity || tons <= 0) {
    return jsonResp({ ok: false, error: "Baskın için boş ambar gerekli.",
      error_en: "The raid requires space in your cargo hold." }, 400);
  }
  const pilotGuard = `EXISTS (SELECT 1 FROM pilots WHERE pilot_name=?2 AND token=?3 AND system_id=?4
    AND docked_station_id IS NULL AND autopilot_json IS NULL AND pos_x=?5 AND pos_y=?6 AND pos_z=?7)`;
  const guardArgs = [convoy.raid_key, p.pilot_name, p.token, p.system_id, p.pos_x, p.pos_y, p.pos_z];
  const respond = async (message, message_en) => {
    const current = await db.prepare(`${PILOT_WITH_DELIVERY_SEQ} WHERE pilot_name = ?1`).bind(p.pilot_name).first();
    return jsonResp({ok:true, message, message_en, sync: await buildSyncPayload(db, current, false)});
  };
  if (!fire && refusesDemand(convoy.raid_key)) {
    await db.batch([
      db.prepare("DELETE FROM convoy_damage WHERE expires_unix<=?1").bind(now),
      db.prepare("DELETE FROM convoy_encounters WHERE pilot_name=?1 AND expires_unix<=?2").bind(p.pilot_name,now),
      db.prepare(`INSERT INTO convoy_encounters(raid_key,pilot_name,expires_unix) SELECT ?1,?2,?8
        WHERE ${pilotGuard} AND NOT EXISTS (SELECT 1 FROM convoy_raids WHERE raid_key=?1)
        ON CONFLICT(raid_key,pilot_name) DO NOTHING`).bind(...guardArgs,convoy.expires_unix),
    ]);
    if (!await db.prepare("SELECT 1 FROM convoy_encounters WHERE raid_key=?1 AND pilot_name=?2")
      .bind(convoy.raid_key,p.pilot_name).first()) return conflictResponse();
    return respond("Konvoy kargo talebini reddetti. 1,8 km içinde ateş edebilirsin.",
      "The convoy refused your demand. You can fire within 1.8 km.");
  }
  let priorDamage = 0;
  if (fire) {
    const fight = await db.prepare(`SELECT e.last_shot,COALESCE(d.damage,0) AS damage
      FROM convoy_encounters e LEFT JOIN convoy_damage d USING(raid_key)
      WHERE e.raid_key=?1 AND e.pilot_name=?2 AND e.expires_unix>?3`)
      .bind(convoy.raid_key,p.pilot_name,now).first();
    if (!fight) return jsonResp({ok:false,error:"Önce konvoyu uyar; yalnızca reddederse ateş edebilirsin.",
      error_en:"Hail the convoy first. You can fire only if it refuses."},409);
    if (fight.last_shot > now - CONVOY_SHOT_COOLDOWN) return jsonResp({ok:false,error:"Fazer yeniden doluyor.",
      error_en:"Phaser recharging."},409);
    priorDamage = fight.damage;
    const hit = weaponDamage(p.ship_id,p.weapon_level);
    const remaining = convoyHealth(convoy.ship_id,priorDamage+hit);
    if (remaining.hp > 0) {
      // Compare the observed shared damage inside the batch; a racing
      // pilot can't overwrite the other shot or double-credit the cargo.
      const [mark] = await db.batch([
        db.prepare(`UPDATE convoy_encounters SET last_shot=?8
          WHERE raid_key=?1 AND pilot_name=?2 AND last_shot<=?9 AND ${pilotGuard}
          AND COALESCE((SELECT damage FROM convoy_damage WHERE raid_key=?1),0)=?10
          AND EXISTS (SELECT 1 FROM pilots WHERE pilot_name=?2 AND ship_id=?11 AND COALESCE(weapon_level,0)=?12)
          AND NOT EXISTS (SELECT 1 FROM convoy_raids WHERE raid_key=?1)`)
          .bind(...guardArgs,now,now-CONVOY_SHOT_COOLDOWN,priorDamage,p.ship_id,p.weapon_level || 0),
        db.prepare(`INSERT INTO convoy_damage(raid_key,damage,expires_unix)
          SELECT ?1,?2,?3 WHERE changes()=1
          ON CONFLICT(raid_key) DO UPDATE SET damage=convoy_damage.damage+excluded.damage`)
          .bind(convoy.raid_key,hit,convoy.expires_unix),
      ]);
      if (!mark.meta.changes) return conflictResponse();
      return respond(`Konvoy: -${hit} · ${remaining.shield}/${remaining.max_shield} kalkan · ${remaining.hp}/${remaining.max_hp} gövde.`,
        `Convoy: -${hit} · ${remaining.shield}/${remaining.max_shield} shield · ${remaining.hp}/${remaining.max_hp} hull.`);
    }
  }

  // One dispatch can be robbed once globally, whether it yields immediately
  // or is disabled. Keep the final shot and cargo credit in the same batch.
  const attemptId = (fire ? "force_" : "") + randomHex(16);
  const wantedUntil = now + WANTED_SECONDS;
  const message = `${fire ? "Konvoy etkisiz hale getirildi" : "Konvoy kargoyu bıraktı"}: +${tons} t ${commodity.name}. Merkez limanlarında 20 dakika aranıyorsunuz.`;
  const nextCargo = JSON.stringify(addCargo(cargo, convoy.commodity, tons));
  const finalShot = fire ? `AND EXISTS (SELECT 1 FROM convoy_encounters WHERE raid_key=?1 AND pilot_name=?3
    AND last_shot<=?15 AND expires_unix>?16)
    AND COALESCE((SELECT damage FROM convoy_damage WHERE raid_key=?1),0)=?17
    AND EXISTS (SELECT 1 FROM pilots WHERE pilot_name=?3 AND COALESCE(weapon_level,0)=?18)` : "";
  const raidArgs = [convoy.raid_key, attemptId, p.pilot_name, wantedUntil, p.token, p.system_id,
    p.pos_x, p.pos_y, p.pos_z, p.cargo_json, p.delivery_seq, p.piracy_seq, p.ship_id, p.cargo_level || 0];
  if (fire) raidArgs.push(now-CONVOY_SHOT_COOLDOWN,now,priorDamage,p.weapon_level || 0);
  const results = await db.batch([
    db.prepare(`INSERT INTO convoy_raids (raid_key, attempt_id, pilot_name, wanted_until)
      SELECT ?1, ?2, ?3, ?4 WHERE EXISTS (
        SELECT 1 FROM pilots WHERE pilot_name = ?3 AND token = ?5 AND system_id = ?6
          AND docked_station_id IS NULL AND autopilot_json IS NULL
          AND pos_x = ?7 AND pos_y = ?8 AND pos_z = ?9 AND json(cargo_json) = json(?10)
          AND ship_id = ?13 AND cargo_level = ?14
          AND COALESCE((SELECT MAX(seq) FROM station_delivery_receipts WHERE pilot_name = ?3), 0) = ?11
          AND COALESCE((SELECT MAX(seq) FROM convoy_raids WHERE pilot_name = ?3), 0) = ?12
      ) ${finalShot} ON CONFLICT (raid_key) DO NOTHING`).bind(...raidArgs),
    db.prepare(`UPDATE pilots SET cargo_json = ?1, last_notice = ?2, last_seen_unix = MAX(last_seen_unix, ?3)
      WHERE pilot_name = ?4 AND EXISTS (
        SELECT 1 FROM convoy_raids WHERE raid_key = ?5 AND attempt_id = ?6 AND pilot_name = ?4
      )`).bind(nextCargo, message, now, p.pilot_name, convoy.raid_key, attemptId),
  ]);
  if (results[0].meta.changes !== 1) {
    if (await db.prepare("SELECT 1 FROM convoy_raids WHERE raid_key=?1").bind(convoy.raid_key).first()) return cargoTaken();
    return conflictResponse();
  }
  return respond(message, `${fire ? "Convoy disabled" : "The convoy surrendered"}: +${tons} t of cargo. Merkez ports will refuse landing for 20 minutes.`);
}

async function convoyContacts(db, cfg, world, now, systemId, pilotName = null) {
  const convoys = piracyConvoys(cfg.npc_convoys, world, now).filter(c => c.system_id === systemId);
  const keys = convoys.map(c => c.raid_key).filter(Boolean);
  if (!keys.length) return convoys;
  const rows = await db.prepare(`SELECT raid_key, attempt_id FROM convoy_raids WHERE raid_key IN (${keys.map((_, index) => "?" + (index + 1)).join(",")})`)
    .bind(...keys).all();
  const damageRows = await db.prepare(`SELECT raid_key,damage FROM convoy_damage
    WHERE raid_key IN (${keys.map((_, index) => "?" + (index + 1)).join(",")})`).bind(...keys).all();
  const damage = new Map((damageRows.results || []).map(row => [row.raid_key,row.damage]));
  const fought = pilotName ? await db.prepare(`SELECT raid_key FROM convoy_encounters
    WHERE pilot_name=?1 AND expires_unix>?2`).bind(pilotName,now).all() : {results:[]};
  const encounters = new Set((fought.results || []).map(row => row.raid_key));
  const raided = new Map((rows.results || []).map(row => [row.raid_key,row.attempt_id]));
  return convoys.map(c => ({...c, ...convoyHealth(c.ship_id, raided.get(c.raid_key)?.startsWith("force_") ? Infinity : damage.get(c.raid_key)), raided: raided.has(c.raid_key),
    disabled: raided.get(c.raid_key)?.startsWith("force_") || false,
    ...(encounters.has(c.raid_key) && !raided.has(c.raid_key) ? { refused:true } : {})}));
}

async function ensureSeedData(db) {
  if (!ensuredSchemas.has(db)) {
    const marker=await (async()=>{try{return await db.prepare("SELECT version FROM runtime_schema_revision WHERE id=1").first();}catch{return null;}})();
    if (Number(marker?.version) === RUNTIME_SCHEMA_VERSION) {
      ensuredSchemas.add(db);
    } else {
    await ensureKragorCampaign(db);
    await db.prepare(
      `CREATE TABLE IF NOT EXISTS station_projects (
        id TEXT PRIMARY KEY,
        system_id TEXT NOT NULL,
        name TEXT NOT NULL,
        name_en TEXT NOT NULL DEFAULT '',
        kind TEXT NOT NULL DEFAULT 'outpost',
        pos_x REAL NOT NULL,
        pos_y REAL NOT NULL,
        pos_z REAL NOT NULL,
        radius REAL NOT NULL DEFAULT 225.0,
        dock_r REAL NOT NULL DEFAULT 620.0,
        fuel_price REAL NOT NULL DEFAULT 2.0,
        has_shipyard INTEGER NOT NULL DEFAULT 0,
        has_research INTEGER NOT NULL DEFAULT 0,
        description TEXT NOT NULL DEFAULT '',
        requirements_json TEXT NOT NULL DEFAULT '{}',
        delivered_json TEXT NOT NULL DEFAULT '{}',
        contributions_json TEXT NOT NULL DEFAULT '{}',
        max_perk_pct REAL NOT NULL DEFAULT 0.25,
        unit_pay_mult REAL NOT NULL DEFAULT 1.25,
        status TEXT NOT NULL DEFAULT 'active',
        founders_json TEXT NOT NULL DEFAULT '[]',
        created_unix INTEGER NOT NULL DEFAULT 0,
        completed_unix INTEGER
      )`
    ).run().catch(() => {});
    await db.batch([
      db.prepare(CREATE_STATION_DEMAND_TABLE),
      db.prepare(`CREATE TABLE IF NOT EXISTS station_delivery_receipts (
  seq INTEGER PRIMARY KEY,
  pilot_name TEXT NOT NULL,
  request_id TEXT NOT NULL,
  attempt_id TEXT NOT NULL,
  intent_json TEXT NOT NULL,
  message TEXT NOT NULL,
  UNIQUE (pilot_name, request_id)
)`),
      db.prepare(`CREATE INDEX IF NOT EXISTS idx_delivery_receipts_pilot_seq
  ON station_delivery_receipts(pilot_name, seq DESC)`),
    ]);
    for (const sql of PIRACY_SCHEMA) await db.prepare(sql).run();
    await ensurePilotRankSchema(db);
    await relocateFrontierStations(db);
    await ensurePilotEmailSchema(db);
    await db.prepare(schemaMarkerSQL).run();
    await db.prepare("INSERT OR REPLACE INTO runtime_schema_revision(id,version) VALUES(1,?1)").bind(RUNTIME_SCHEMA_VERSION).run();
    ensuredSchemas.add(db);
    }
  }
  const seed=await db.prepare("SELECT EXISTS(SELECT 1 FROM board_missions) AS missions, EXISTS(SELECT 1 FROM markets) AS markets").first();
  if (!seed?.missions) {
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
  if (!seed?.markets) {
    for (const st of Object.values(STATIONS)) {
      for (const c of Object.values(COMMODITIES)) {
        await db.prepare("INSERT OR IGNORE INTO markets (station_id, commodity_id, stock) VALUES (?1,?2,?3)")
          .bind(st.id, c.id, 60.0).run();
      }
    }
  }
}

function marketPrices(cid, stock, uniCfg = null) {
  const base = (COMMODITIES[cid] && COMMODITIES[cid].base) || 50;
  const ratio = Math.max(0.2, Math.min(2.0, 60.0 / Math.max(5.0, stock)));
  const globalMult = uniCfg && typeof uniCfg.price_multiplier === "number" ? uniCfg.price_multiplier : 1.0;
  const commMult = uniCfg && uniCfg.commodity_multipliers && typeof uniCfg.commodity_multipliers[cid] === "number"
    ? uniCfg.commodity_multipliers[cid]
    : 1.0;
  const buy = Math.max(10, Math.round(base * (0.72 + 0.35 * ratio) * globalMult * commMult));
  const sell = Math.max(8, Math.round(buy * 0.88));
  return { buy, sell };
}

async function advancePilotTimers(db, pilotRow) {
  const now = nowUnix();
  const elapsed = Math.max(0, Math.min(86400, now - (pilotRow.last_seen_unix || now)));
  let changed = false;
  let stoppedForFuel = false;
  let missions = parseJsonSafe(pilotRow.active_missions_json, []);
  let cargo = parseJsonSafe(pilotRow.cargo_json, []);
  let ap = parseJsonSafe(pilotRow.autopilot_json, null);

  // 1. Advance active mission timers & apply 25% timeout penalty + global notice
  if (elapsed > 0 && missions.length > 0) {
    const kept = [];
    for (const m of missions) {
      if (m.id === FIRST_WARP_ID) { kept.push(m); continue; }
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
    const flightNow = ap.track ? Date.now() / 1000 : now;
    const startUnix = ap.start_unix ?? (ap.arrive_unix - 10);
    const totalDur = Math.max(1, ap.arrive_unix - startUnix);
    const frac = Math.max(0, Math.min(1, (flightNow - startUnix) / totalDur));
    const hasFuelBudget = typeof ap.fuel_cost === "number" && ap.fuel_cost > 0 && typeof ap.start_fuel === "number";
    const burned = hasFuelBudget ? ap.fuel_cost * frac : 0;
    const remainingFuel = hasFuelBudget ? ap.start_fuel - burned : pilotRow.fuel;

    // Auto-stop autopilot immediately if fuel runs out mid-flight!
    if (remainingFuel <= 0.05) {
      if (ap.track && hasFuelBudget) {
        const stopAt = startUnix + totalDur * Math.max(0, Math.min(1, ap.start_fuel / ap.fuel_cost));
        const pose = sampleFlight(ap.track, stopAt);
        if (stopAt >= ap.track.approach_unix) pilotRow.system_id = ap.target_system_id;
        [pilotRow.pos_x, pilotRow.pos_y, pilotRow.pos_z] = pose.pos;
      } else if (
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
      stoppedForFuel = true;
      pilotRow.docked_station_id = null;
      pilotRow.last_notice = "YAKIT TÜKENDİ! Otopilot otomatik olarak durduruldu. Acil ikmal çağırın.";
      ap = null;
      pilotRow._apArrived = true;
      changed = true;
    } else if (flightNow >= ap.arrive_unix) {
      if (hasFuelBudget) pilotRow.fuel = Math.max(0, ap.start_fuel - ap.fuel_cost);
      pilotRow.system_id = ap.target_system_id || pilotRow.system_id;
      const exp = parseJsonSafe(pilotRow.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
      if (!Array.isArray(exp.visited_systems)) exp.visited_systems = ["merkez"];
      if (pilotRow.system_id && !exp.visited_systems.includes(pilotRow.system_id)) {
        exp.visited_systems.push(pilotRow.system_id);
        pilotRow.exploration_json = JSON.stringify(exp);
      }
      const dynWorld = await loadDynamicUniverse(db, BASE_WORLD);
      const requestedStation = ap.target_station_id ? dynWorld.allStations[ap.target_station_id] : null;
      const deniedDock = deniesSafeDock(pilotRow.wanted_until, requestedStation, now);
      // An inbound route owns a reservation already. Recheck only in case
      // another parked pilot returned online or guest presence changed.
      const fullDock = requestedStation && !deniedDock && await hangarFull(db,requestedStation,pilotRow.pilot_name,now);
      const st = deniedDock || fullDock ? null : requestedStation;
      const tb = ap.target_body_id ? dynWorld.allBodies[ap.target_body_id] : null;
      if (st) {
        pilotRow._hangarTarget=st;
        pilotRow.pos_x = st.pos[0];
        pilotRow.pos_y = st.pos[1];
        pilotRow.pos_z = st.pos[2];
        pilotRow.docked_station_id = st.id;
        pilotRow.last_notice = `${st.name} istasyonuna başarıyla yanaşıldı.`;
      } else if (fullDock) {
        [pilotRow.pos_x,pilotRow.pos_y,pilotRow.pos_z]=dockingPort(requestedStation).approach;
        pilotRow.docked_station_id=null;
        pilotRow.last_notice="Hangar dolu. Yanaşma izni verilmedi; boş yer açılmasını bekleyin.";
      } else if (deniedDock) {
        pilotRow.pos_x = requestedStation.pos[0];
        pilotRow.pos_y = requestedStation.pos[1] + (requestedStation.dock_r || 620) + 500;
        pilotRow.pos_z = requestedStation.pos[2];
        pilotRow.docked_station_id = null;
        pilotRow.last_notice = "Merkez güvenliği yanaşmayı reddetti: aranıyorsunuz.";
      } else if (tb) {
        const dest = Array.isArray(ap.target_pos) && ap.target_pos.length === 3
          ? ap.target_pos
          : [tb.pos[0], tb.pos[1], tb.pos[2] - (tb.radius + 950)];
        pilotRow.pos_x = dest[0];
        pilotRow.pos_y = dest[1];
        pilotRow.pos_z = dest[2];
        pilotRow.docked_station_id = null;
        pilotRow.last_notice = `${tb.name} hedefine ulaşıldı. Taramaya hazır!`;
      } else {
        [pilotRow.pos_x, pilotRow.pos_y, pilotRow.pos_z] = ap.track?.points?.at(-1) || [0,45,450];
        pilotRow.docked_station_id = null;
        pilotRow.last_notice = `${ap.target_name || pilotRow.system_id} sistemine ulaşıldı.`;
      }
      // Auto-deliver any active missions ready at this station (matches yorunge-core 1-to-1!)
      if (st && missions.length > 0) {
        const remainingMissions = [];
        for (const m of missions) {
          if (m.target_station_id === st.id && cargoQty(cargo, m.commodity) >= m.amount
              && (m.id !== FIRST_WARP_ID || pilotRow.first_flight_seq === 2)) {
            cargo = removeCargo(cargo, m.commodity, m.amount);
            const perk = getPilotStationPerkRatio(dynWorld, m.origin_station_id, pilotRow.pilot_name);
            const bonus = Math.round(m.reward * perk);
            const totalReward = m.reward + bonus;
            pilotRow.credits += totalReward;
            await recordMissionCompletion(db, pilotRow, m, totalReward, now);
            pilotRow.last_notice = bonus > 0
              ? `Görev teslim edildi: ${m.title} (+${totalReward} GPL · +${bonus} GPL Kurucu Payı)!`
              : `Görev teslim edildi: ${m.title} (+${totalReward} GPL)!`;
          } else {
            remainingMissions.push(m);
          }
        }
        missions = remainingMissions;
      }
      ap = null;
      pilotRow._apArrived = true;
      changed = true;
    } else {
      if (hasFuelBudget) {
        pilotRow.fuel = Math.max(0, remainingFuel);
        changed = true;
      }
      if (ap.track) {
        const pose = sampleFlight(ap.track, flightNow);
        if (flightNow >= ap.track.approach_unix) pilotRow.system_id = ap.target_system_id;
        [pilotRow.pos_x, pilotRow.pos_y, pilotRow.pos_z] = pose.pos;
        changed = true;
      } else if (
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
  if (changed && !await savePilot(db, pilotRow)) return false;
  if (stoppedForFuel) {
    await recordStationServiceSignal(db, pilotRow, "fuel_exhausted", now).catch(() => {});
  }
  return true;
}

// The capacity counts active guest/docked pilots plus already-cleared
// inbound registered pilots. Old parked accounts do not reserve a live slot.
const hangarCapacity = st => st.under_construction ? 2 : 6;
const HANGAR_OCCUPANTS = `
  SELECT docked_station_id AS station_id,pilot_name AS occupant FROM pilots
    WHERE docked_station_id IS NOT NULL AND last_seen_unix >= ?1
  UNION
  SELECT json_extract(autopilot_json,'$.target_station_id'),pilot_name FROM pilots
    WHERE autopilot_json IS NOT NULL
      AND json_extract(autopilot_json,'$.target_station_id') IS NOT NULL
      AND json_extract(autopilot_json,'$.arrive_unix') >= ?1
  UNION
  SELECT docked_station_id,guest_id FROM guests
    WHERE docked_station_id IS NOT NULL AND last_seen_unix >= ?1
`;
async function hangarSnapshot(db,world,now,exclude=null) {
  const {results} = await db.prepare(`SELECT station_id,COUNT(*) AS n FROM (${HANGAR_OCCUPANTS})
    WHERE occupant<>COALESCE(?2,'') GROUP BY station_id`).bind(now-PRESENCE_TTL_SEC,exclude).all();
  const counts = Object.fromEntries((results||[]).map(row=>[row.station_id,Number(row.n)]));
  return Object.fromEntries(Object.values(world.allStations).map(st=>{
    const capacity=hangarCapacity(st),used=counts[st.id]||0;
    return [st.id,{capacity,used,free:Math.max(0,capacity-used)}];
  }));
}
async function hangarFull(db,st,pilot,now) {
  const row=await db.prepare(`SELECT COUNT(*) AS n FROM (${HANGAR_OCCUPANTS})
    WHERE station_id=?2 AND occupant<>?3`).bind(now-PRESENCE_TTL_SEC,st.id,pilot).first();
  return Number(row?.n||0)>=hangarCapacity(st);
}
const fullHangarResponse=()=>jsonResp({ok:false,error:"Hangar dolu. Yanaşma izni verilmedi; boş yer açılmasını bekleyin.",
  error_en:"Hangar full. Docking clearance denied; wait outside until a berth is available.",code:"hangar_full"},409);

async function savePilot(db, p, create = false) {
  const maxHull = (SHIPS[p.ship_id] && SHIPS[p.ship_id].base_hull) || 100;
  const hullVal = typeof p.hull === "number" && Number.isFinite(p.hull) ? Math.max(0, Math.min(maxHull, p.hull)) : maxHull;
  // A gameplay request that read the pilot before a construction delivery committed
  // may not write an old cargo balance (or credit total) over that delivery.
  // Record both the new and pre-purchase balances atomically with the save.
  const capacityGuard = !create && p._hangarTarget;
  const stmt = db.prepare(
    `INSERT ${create ? "" : "OR REPLACE"} INTO pilots (
      pilot_name, email, pass_hash, token, system_id, pos_x, pos_y, pos_z,
      credits, fuel, hull, ship_id, cargo_level, fuel_level, warp_level, weapon_level,
      docked_station_id, cargo_json, active_missions_json, autopilot_json,
      exploration_json, last_notice, last_seen_unix, peak_credits
    ) SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,
      MAX(?9, COALESCE((SELECT MAX(credits, peak_credits) FROM pilots WHERE pilot_name = ?1),0))
    ${create ? "" : `WHERE COALESCE((SELECT MAX(seq) FROM station_delivery_receipts WHERE pilot_name = ?1), 0) = ?24
      AND COALESCE((SELECT MAX(seq) FROM convoy_raids WHERE pilot_name = ?1), 0) = ?25
      AND EXISTS (SELECT 1 FROM pilots WHERE pilot_name=?1 AND token=?4 AND pass_hash=?3
        AND COALESCE(json_extract(exploration_json,'$.first_flight_job'),0)=?26)
      ${capacityGuard ? `AND (SELECT COUNT(*) FROM (${HANGAR_OCCUPANTS.replaceAll("?1","?27")})
           WHERE station_id=?28 AND occupant<>?1) < ?29` : ""}`}`
  );
  const params = [
    p.pilot_name, p.email || "", p.pass_hash, p.token, p.system_id, p.pos_x, p.pos_y, p.pos_z,
    p.credits, p.fuel, hullVal, p.ship_id, p.cargo_level || 0, p.fuel_level || 0, p.warp_level || 0, p.weapon_level || 0,
    p.docked_station_id || null, p.cargo_json, p.active_missions_json, p.autopilot_json || null,
    p.exploration_json, p.last_notice || "", p.last_seen_unix || nowUnix(),
  ];
  if (!create) params.push(p.delivery_seq, p.piracy_seq || 0, p.first_flight_seq || 0);
  if (capacityGuard) params.push(p.last_seen_unix-PRESENCE_TTL_SEC,capacityGuard.id,hangarCapacity(capacityGuard));
  const write = stmt.bind(...params);
  const completions=[...(p._hangarCompletions||[]),...(p._firstFlightCompletion?[p._firstFlightCompletion]:[])];
  // The slot, cargo/credits and mission receipts commit together. In a
  // last-berth race, a rejected clearance cannot record a delivery.
  const [result] = completions.length
    ? await db.batch([write,...completions.map(params=>db.prepare(MISSION_COMPLETION_SQL +
      " SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10 WHERE changes()=1").bind(...params))])
    : [await write.run()];
  if (result.meta.changes === 1) {
    p.first_flight_seq = Number(parseJsonSafe(p.exploration_json, {}).first_flight_job) || 0;
    delete p._firstFlightCompletion;
    delete p._hangarTarget;
    delete p._hangarCompletions;
    return true;
  }
  return false;
}

// Retain the existing penalty, station selection and wanted-pilot rules.
// Authenticated clients keep their hull at zero until this recovery is saved.
async function rescueLostPilot(db, p, now, rescueId = null) {
  const dynW = await loadDynamicUniverse(db, BASE_WORLD);
  const st = Object.values(dynW.allStations).find((s) => s.system_id === p.system_id && !s.under_construction)
    || Object.values(dynW.allStations).find((s) => s.system_id === p.system_id)
    || dynW.allStations.merkez_limani;
  const maxHull = (SHIPS[p.ship_id] && SHIPS[p.ship_id].base_hull) || 100;
  const fee = Math.min(1500, Math.max(250, Math.floor((p.credits || 0) * 0.1)));
  p.credits = Math.max(0, (p.credits || 0) - fee);
  p.system_id = st.system_id;
  p.pos_x = st.pos[0];
  const denied = deniesSafeDock(p.wanted_until, st, now);
  p.pos_y = st.pos[1] + (denied ? (st.dock_r || 620) + 500 : 0);
  p.pos_z = st.pos[2];
  p.docked_station_id = denied ? null : st.id;
  p.autopilot_json = null;
  p.hull = Math.max(25, Math.round(maxHull * 0.35));
  p.last_notice = denied
    ? `🚨 GÖVDE KRİTİK! Acil kurtarma tamamlandı; Merkez güvenliği yanaşmayı reddetti (-${fee} GPL).`
    : `🚨 GÖVDE KRİTİK! Acil kurtarma ekibi gemiyi ${st.name} istasyonuna çekti (-${fee} GPL).`;
  if (rescueId) {
    const exp = parseJsonSafe(p.exploration_json, {});
    exp.last_rescue_id = rescueId;
    p.exploration_json = JSON.stringify(exp);
  }
  return savePilot(db, p);
}

function projectRemotePilotPose(op, dynWorld, now) {
  let sysId = op.system_id;
  let docked = op.docked_station_id || null;
  let pos = [op.pos_x, op.pos_y, op.pos_z];
  let vel = [0, 0, 0];
  let dir = null;
  const oap = parseJsonSafe(op.autopilot_json, null);
  if (oap) {
    const flightNow = oap.track ? Date.now() / 1000 : now;
    if (flightNow >= (oap.arrive_unix || 0)) {
      sysId = oap.target_system_id || sysId;
      if (oap.target_station_id && dynWorld.allStations[oap.target_station_id]) {
        const st = dynWorld.allStations[oap.target_station_id];
        sysId = st.system_id;
        docked = st.id;
        pos = [...st.pos];
      } else if (oap.target_body_id && dynWorld.allBodies[oap.target_body_id]) {
        const tb = dynWorld.allBodies[oap.target_body_id];
        pos = Array.isArray(oap.target_pos) && oap.target_pos.length === 3
          ? [...oap.target_pos]
          : [tb.pos[0], tb.pos[1], tb.pos[2] - (tb.radius + 950)];
        docked = null;
      } else {
        pos = Array.isArray(oap.target_pos) && oap.target_pos.length === 3
          ? [...oap.target_pos]
          : [0, 45, 450];
        docked = null;
      }
    } else if (oap.track) {
      pos = sampleFlight(oap.track, flightNow).pos;
      if (flightNow >= oap.track.approach_unix) {
        sysId = oap.target_system_id || sysId;
        const next = sampleFlight(oap.track, flightNow + 0.08).pos;
        vel = next.map((v,i)=>(v-pos[i])/0.08);
        const speed = Math.hypot(...vel);
        if (speed > 1) dir = vel.map(v=>v/speed);
      }
    } else if (oap.stage_code === "cruising" && Array.isArray(oap.start_pos) && Array.isArray(oap.target_pos)) {
      const dur = Math.max(1, (oap.arrive_unix || now) - (oap.start_unix || now));
      const frac = Math.max(0, Math.min(1, (now - (oap.start_unix || now)) / dur));
      const dx = oap.target_pos[0] - oap.start_pos[0];
      const dy = oap.target_pos[1] - oap.start_pos[1];
      const dz = oap.target_pos[2] - oap.start_pos[2];
      pos = [
        oap.start_pos[0] + dx * frac,
        oap.start_pos[1] + dy * frac,
        oap.start_pos[2] + dz * frac,
      ];
      vel = [dx / dur, dy / dur, dz / dur];
      const len = Math.hypot(dx, dy, dz);
      if (len > 1) dir = [dx / len, dy / len, dz / len];
    }
  }
  return { system_id: sysId, docked_station_id: docked, pos, vel, dir };
}

function enrichGalaxyChat(rows, dynWorld) {
  return (rows || []).slice().reverse().map((row) => {
    if (typeof row.ship_name === "string" && row.ship_name.startsWith("__sys__:")) {
      const sid = row.ship_name.slice(8);
      const sysObj = dynWorld?.allSystems?.[sid];
      return {
        ...row,
        system_id: sid,
        system_name: sysObj?.name || sid,
        system_name_en: sysObj?.name_en || "",
      };
    }
    return row;
  });
}

function pilotSyncWire(p,now,myRank) {
  const caps=shipCaps(p), cargo=parseJsonSafe(p.cargo_json,[]),activeMissions=parseJsonSafe(p.active_missions_json,[]);
  const ap=parseJsonSafe(p.autopilot_json,null),exp=parseJsonSafe(p.exploration_json,{});
  const flightNow=ap?.track?Date.now()/1000:now;
  const myFlight=ap?.track?sampleFlight(ap.track,flightNow):null;
  const mySystem=ap?.track&&flightNow>=ap.track.approach_unix?ap.target_system_id:p.system_id;
  const myPos=myFlight?.pos||[p.pos_x,p.pos_y,p.pos_z];
  const maxHull=caps.spec.base_hull||100;
  const curHull=typeof p.hull==="number"&&Number.isFinite(p.hull)?Math.max(0,Math.min(maxHull,p.hull)):maxHull;
  return {
      pilot_name: p.pilot_name,
      system_id: mySystem,
      pos: myPos,
      credits: p.credits,
      fuel: p.fuel,
      hull: curHull,
      max_hull: maxHull,
      rank: myRank,
      ship_id: p.ship_id,
      owned_ships: getOwnedShips(exp, p.ship_id),
      ship_locations: getShipLocations(exp, getOwnedShips(exp, p.ship_id), p.ship_id),
      upgrades: { cargo_level: p.cargo_level || 0, fuel_level: p.fuel_level || 0, warp_level: p.warp_level || 0, weapon_level: p.weapon_level || 0 },
      cargo,
      docked_station_id: p.docked_station_id || null,
      active_missions: activeMissions,
      autopilot: ap ? {
        target_name: ap.target_name,
        target_system_id: ap.target_system_id,
        target_station_id: ap.target_station_id || null,
        target_body_id: ap.target_body_id || null,
        stage_code: myFlight?.stage || (ap.stage_code === "warp_transit" && ap.start_unix && (now - ap.start_unix) < 2
          ? "warp_charging"
          : (ap.stage_code || "cruising")),
        eta_sec: Math.max(0, (ap.arrive_unix || flightNow) - flightNow),
        turbo: Boolean(ap.turbo),
        ...(ap.track ? { track: flightWire(ap, flightNow) } : {}),
      } : null,
      notice: p.last_notice || "",
    };
}
// Cache only plain snapshot data scoped to a D1 binding, pilot and current
// session; no pending Promise, request or response crosses invocations. The
// short TTL amortizes large galaxy/UI snapshots, never authority or actions.
const SYNC_METADATA_TTL = 8;
const SYNC_METADATA = new WeakMap();
function syncCacheKey(p) {
  const exp=parseJsonSafe(p.exploration_json,{});
  return p.pilot_name+"\0"+String(exp.active_session_id||"");
}
function invalidateSync(db,p) { SYNC_METADATA.get(db)?.delete(syncCacheKey(p)); }
function cacheSnapshot(p,dynWorld,uniCfg,payload,now,db) {
  let cache=SYNC_METADATA.get(db);
  if(!cache){cache=new Map();SYNC_METADATA.set(db,cache);}
  for(const [key,entry] of cache) if(now>=entry.expires) cache.delete(key);
  while(cache.size>=32) cache.delete(cache.keys().next().value);
  cache.set(syncCacheKey(p),{world:dynWorld,config:uniCfg,data:payload,expires:now+SYNC_METADATA_TTL,
    system:p.system_id,docked:p.docked_station_id||null});
}
function lookupSnapshot(p,now,db) {
  const k=syncCacheKey(p),cache=SYNC_METADATA.get(db),entry=cache?.get(k);
  if (!entry || now>=entry.expires||entry.system!==p.system_id||entry.docked!==(p.docked_station_id||null)) {
    if(entry)cache.delete(k);return null;
  }
  return entry;
}
async function fastSyncPayload(db,p,entry,now,compact=false) {
  // Keep live contacts, berth availability and authoritative pilot state
  // refreshed on every poll. Map/market/chat/campaign metadata can be up to
  // eight seconds old, but a gameplay action always returns a fresh snapshot.
  const [world,config]=entry?[entry.world,entry.config]:
    await Promise.all([loadDynamicUniverse(db,BASE_WORLD),getUniverseaConfig(db)]);
  const pilot=pilotSyncWire(p,now,entry?.data.pilot.rank);
  const caps=shipCaps(p);
  const [other,guests,hangars,npc_convoys]=await Promise.all([
    db.prepare("SELECT pilot_name,ship_id,system_id,pos_x,pos_y,pos_z,docked_station_id,last_seen_unix,autopilot_json FROM pilots WHERE pilot_name!=?1 AND (system_id=?2 OR autopilot_json IS NOT NULL)").bind(p.pilot_name,p.system_id).all(),
    db.prepare("SELECT guest_id,ship_name,system_id,pos_x,pos_y,pos_z,docked_station_id FROM guests WHERE system_id=?1 AND last_seen_unix>=?2").bind(p.system_id,now-PRESENCE_TTL_SEC).all(),
    hangarSnapshot(db,world,now),
    convoyContacts(db,config,world,now,p.system_id,p.pilot_name)
  ]);
  const remote_players=[];
  for(const op of other.results||[]) {
    if(now-(op.last_seen_unix||0)>PRESENCE_TTL_SEC&&!op.autopilot_json)continue;
    const proj=projectRemotePilotPose(op,world,now);
    if(proj.system_id!==p.system_id)continue;
    const d=dist3(pilot.pos,proj.pos);
    remote_players.push({pilot_name:op.pilot_name,ship_name:(SHIPS[op.ship_id]||SHIPS.mekik).name,system_id:proj.system_id,
      pos:proj.pos,vel:proj.vel,dir:proj.dir,docked_station_id:proj.docked_station_id,dist_m:Math.round(d),in_sensor_range:d<=caps.spec.sensor_range});
  }
  for(const g of guests.results||[]) {
    const pos=[g.pos_x,g.pos_y,g.pos_z],d=dist3(pilot.pos,pos);
    remote_players.push({pilot_name:g.guest_id,ship_name:g.ship_name,system_id:g.system_id,pos,
      docked_station_id:g.docked_station_id||null,dist_m:Math.round(d),in_sensor_range:d<=caps.spec.sensor_range});
  }
  const exp=parseJsonSafe(p.exploration_json,{});
  const data=entry?.data||{};
  const active_event=config.active_event&&(!config.active_event.expires_unix||config.active_event.expires_unix>now)?config.active_event:null;
  const live={ok:true,force_pose:false,pilot,remote_players,hangars,npc_convoys,server_unix:now,
    active_event,sky_observation:skyObservation(active_event,world,now),
    active_hazards:(config.active_hazards||[]).filter(h=>!h.expires_unix||h.expires_unix>now),
    kragor_zones:(config.kragor_zones||[]).filter(z=>!z.expires_unix||z.expires_unix>now),
    kragor_drops:(Array.isArray(exp.kragor_drops)?exp.kragor_drops:[]).filter(d=>d.until>now).map(d=>({...d,ttl:d.until-now})),
    piracy:{wanted_seconds:Math.max(0,(Number(p.wanted_until)||0)-now),raid_range:RAID_RANGE,hail_range:HAIL_RANGE,max_tons:RAID_MAX_TONS},
    exploration:{visited_systems:exp.visited_systems||["merkez"],scanned_bodies:exp.scanned_bodies||[],
      charted_routes:exp.charted_routes||[],pending_data:exp.pending_data||[]}};
  if(compact)return {...live,partial_sync:true};
  return {...data,...live,exploration:{...data.exploration,...live.exploration}};
}

async function buildSyncPayload(db, p, forcePose = false, world = null, cacheable = false, compact = false) {
  const now = nowUnix();
  if (cacheable && !forcePose) {
    const entry=lookupSnapshot(p,now,db);
    if(entry||compact) return fastSyncPayload(db,p,entry,now,compact);
  }
  const caps = shipCaps(p);
  const cargo = parseJsonSafe(p.cargo_json, []);
  const activeMissions = parseJsonSafe(p.active_missions_json, []);
  const ap = parseJsonSafe(p.autopilot_json, null);
  const exp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
  const flightNow = ap?.track ? Date.now() / 1000 : now;
  const myFlight = ap?.track ? sampleFlight(ap.track, flightNow) : null;
  const mySystem = ap?.track && flightNow >= ap.track.approach_unix ? ap.target_system_id : p.system_id;
  const myPos = myFlight?.pos || [p.pos_x, p.pos_y, p.pos_z];

  // Board missions, completed missions, global notices, markets, remote players, chats, credits leaderboard
  const [boardRes, compRes, gnRes, otherPilotsRes, guestsRes, stChatRes, galChatRes, dmRes, discRes, laneRes, dynWorld, uniCfg, topRichRes, pendingSysRes, myRankRow] = await Promise.all([
    p.docked_station_id
      ? db.prepare("SELECT * FROM board_missions WHERE origin_station_id=?1 AND target_station_id<>?1 AND time_remaining>0 LIMIT 20")
        .bind(p.docked_station_id).all()
      : db.prepare("SELECT * FROM board_missions LIMIT 20").all(),
    db.prepare("SELECT * FROM completed_missions ORDER BY id DESC LIMIT 30").all(),
    db.prepare("SELECT * FROM global_notices ORDER BY id DESC LIMIT 10").all(),
    db.prepare(`SELECT p.pilot_name, p.ship_id, p.system_id, p.pos_x, p.pos_y, p.pos_z, p.docked_station_id, p.last_seen_unix, p.autopilot_json, ${rankColumns} FROM pilots p WHERE p.pilot_name != ?1 AND (p.system_id = ?2 OR p.autopilot_json IS NOT NULL)`).bind(p.pilot_name, p.system_id).all(),
    db.prepare("SELECT * FROM guests WHERE system_id = ?1 AND last_seen_unix >= ?2").bind(p.system_id, now - PRESENCE_TTL_SEC).all(),
    p.docked_station_id
      ? db.prepare("SELECT id, pilot_name, ship_name, text, ts_unix as ts FROM station_chat WHERE station_id = ?1 ORDER BY id DESC LIMIT 30").bind(p.docked_station_id).all()
      : Promise.resolve({ results: [] }),
    db.prepare("SELECT id, pilot_name, ship_name, text, ts_unix as ts FROM station_chat WHERE (station_id = '__galaxy__' AND ship_name NOT IN ('__kragor__', '__npc__')) OR station_id = ?1 ORDER BY id DESC LIMIT 30").bind(`__system__:${p.system_id}`).all().catch(() => ({ results: [] })),
    db.prepare("SELECT id, from_pilot as 'from', to_pilot as 'to', text, ts_unix as ts FROM direct_messages WHERE from_pilot = ?1 OR to_pilot = ?1 ORDER BY id DESC LIMIT 50").bind(p.pilot_name).all(),
    db.prepare("SELECT discovery_id as id, name, kind, first_discoverer FROM shared_discoveries").all(),
    db.prepare("SELECT lane_id as id, discovered, discovered_by FROM warp_lanes").all(),
    world || loadDynamicUniverse(db, BASE_WORLD),
    getUniverseaConfig(db),
    db.prepare(`SELECT p.pilot_name, p.ship_id, p.system_id, p.last_seen_unix, ${rankColumns} FROM pilots p ORDER BY p.credits DESC LIMIT 15`).all().catch(() => ({ results: [] })),
    db.prepare("SELECT id, title, summary, created_unix FROM universea_proposals WHERE kind = 'new_system' AND status = 'pending' ORDER BY created_unix DESC LIMIT 5").all().catch(() => ({ results: [] })),
    db.prepare(`SELECT ${rankColumns} FROM pilots p WHERE p.pilot_name = ?1`).bind(p.pilot_name).first(),
  ]);

  let market = null;
  if (p.docked_station_id && !dynWorld.allStations[p.docked_station_id]?.under_construction) {
    const mkRows = await db.prepare("SELECT commodity_id as id, stock FROM markets WHERE station_id = ?1").bind(p.docked_station_id).all();
    market = (mkRows.results || []).map((r) => {
      const mp = marketPrices(r.id, r.stock, uniCfg);
      return { id: r.id, stock: r.stock, buy_price: mp.buy, sell_price: mp.sell };
    });
  }

  const scannedSet = new Set(Array.isArray(exp.scanned_bodies) ? exp.scanned_bodies : []);
  const namableBodies = Object.values(dynWorld.allBodies || {})
    .filter((b) => b && b.namable && !b.named_by && scannedSet.has(b.id))
    .map((b) => ({
      body_id: b.id,
      system_id: b.system_id,
      current_name: b.name,
      suggested_name: b.suggested_name || "",
      planet_type: b.planet_type || "planet",
    }));

  const remotePlayers = [];
  const dockedPilots = [];
  const myRank = pilotRank(myRankRow || p, true);
  if (p.docked_station_id) {
    const { icon, title, title_en } = myRank;
    dockedPilots.push({ pilot_name: p.pilot_name, ship_name: caps.spec.name, rank: { icon, title, title_en } });
  }
  for (const op of otherPilotsRes.results || []) {
    const active = now - (op.last_seen_unix || 0) <= PRESENCE_TTL_SEC || Boolean(op.autopilot_json);
    const proj = projectRemotePilotPose(op, dynWorld, now);
    if (proj.system_id !== p.system_id) continue;
    const sp = SHIPS[op.ship_id] || SHIPS.mekik;
    if (p.docked_station_id && proj.docked_station_id === p.docked_station_id) {
      dockedPilots.push({ pilot_name: op.pilot_name, ship_name: sp.name, rank: pilotRank(op) });
    }
    if (!active) continue;
    const d = dist3(myPos, proj.pos);
    remotePlayers.push({
      pilot_name: op.pilot_name, ship_name: sp.name, system_id: proj.system_id,
      pos: proj.pos, vel: proj.vel, dir: proj.dir,
      docked_station_id: proj.docked_station_id, dist_m: Math.round(d),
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

  const privateOffer = await firstWarpOffer(db, p, exp, activeMissions);
  const boardMissions = [...(privateOffer ? [privateOffer] : []), ...(boardRes.results || [])]
    .filter((m) => !p.docked_station_id || m.target_station_id !== p.docked_station_id)
    .map((m) => ({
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

  const maxHull = caps.spec.base_hull || 100;
  const curHull = typeof p.hull === "number" && Number.isFinite(p.hull) ? Math.max(0, Math.min(maxHull, p.hull)) : maxHull;
  const creditsLeaderboard = (topRichRes.results || []).map((row) => {
    const sp = SHIPS[row.ship_id] || SHIPS.mekik;
    return {
      pilot_name: row.pilot_name,
      credits: row.credits,
      ship_id: row.ship_id,
      ship_name: sp.name,
      system_id: row.system_id,
      online: now - (row.last_seen_unix || 0) <= PRESENCE_TTL_SEC,
      rank: pilotRank(row),
    };
  });

  const payload = {
    ok: true,
    force_pose: Boolean(forcePose),
    email_preferences: await emailPreferences(db,p.pilot_name),
    station_delivery_receipts: true,
    hangars: await hangarSnapshot(db,dynWorld,now),
    pilot: pilotSyncWire(p,now,myRank),
    board_missions: boardMissions,
    completed_missions: completedMissions,
    global_notices: (gnRes.results || []).reverse(),
    market,
    remote_players: remotePlayers,
    docked_pilots: dockedPilots,
    station_chat: (stChatRes.results || []).reverse(),
    galaxy_chat: enrichGalaxyChat(galChatRes.results, dynWorld),
    direct_messages: (dmRes.results || []).reverse(),
    pending_system_proposals: pendingSysRes.results || [],
    credits_leaderboard: creditsLeaderboard,
    warp_lanes: (laneRes.results || []).map((l) => ({ id: l.id, discovered: Boolean(l.discovered), discovered_by: l.discovered_by || null })),
    dynamic_systems: dynWorld.dynamicSystems,
    dynamic_stations: dynWorld.dynamicStations,
    station_projects: (dynWorld.stationProjects || []).map((pr) => formatStationProject(pr, dynWorld)),
    server_unix: now,
    active_event: uniCfg.active_event && (!uniCfg.active_event.expires_unix || uniCfg.active_event.expires_unix > now) ? uniCfg.active_event : null,
    sky_observation: skyObservation(uniCfg.active_event, dynWorld, now),
    active_hazards: uniCfg.active_hazards || [],
    kragor_campaign: await campaignSnapshot(db, now, configForCampaign(db), dynWorld, {...p, system_id: mySystem}),
    kragor_zones: uniCfg.kragor_zones || [],
    kragor_drops: (Array.isArray(exp.kragor_drops) ? exp.kragor_drops : [])
      .filter(d => d.until > now).map(d => ({...d, ttl: d.until - now})),
    npc_convoys: await convoyContacts(db, uniCfg, dynWorld, now, p.system_id, p.pilot_name),
    piracy: { wanted_seconds: Math.max(0, (Number(p.wanted_until) || 0) - now),
      raid_range: RAID_RANGE, hail_range: HAIL_RANGE, max_tons: RAID_MAX_TONS },
    economy_multipliers: {
      price: uniCfg.price_multiplier || 1.0,
      reward: uniCfg.reward_multiplier || 1.0,
      repair: uniCfg.repair_multiplier || 1.0,
      commodities: uniCfg.commodity_multipliers || {},
    },
    exploration: {
      visited_systems: exp.visited_systems || ["merkez"],
      scanned_bodies: exp.scanned_bodies || [],
      charted_routes: exp.charted_routes || [],
      pending_data: exp.pending_data || [],
      shared_records: discRes.results || [],
      namable_bodies: namableBodies,
    },
  };
  cacheSnapshot(p,dynWorld,uniCfg,payload,now,db);
  return payload;
}

const worker = {
  async scheduled(event, env, ctx) {
    try {
      const now = nowUnix();
      try {
        await recordPilotPresence(env.DB, now);
      } catch {
        console.error("Pilot presence sample failed");
      }
      await ensureSeedData(env.DB);
      const emailTick = runPilotEmailTick(env.DB,env,now).catch(() => console.error("Pilot mail tick failed"));
      if (ctx?.waitUntil) ctx.waitUntil(emailTick);
      else await emailTick;
      try {
        await resolveKragorDeadlines(env.DB, now, campaignConfig(env));
      } catch (error) {
        console.error("Kragor campaign tick failed:", error);
      }
      // 1. Every 5 minutes: if >=1 pilot is online, Universea updates live Kragor fleet locations & movement!
      await runUniverseaTacticalTick(env, env.DB, BASE_WORLD);
      // 2. Every 6 hours: full strategic Universea Director cycle (proposals, autonomous missions, news)
      const cfg = await getUniverseaConfig(env.DB);
      if (now - (cfg.last_cron_unix || 0) >= 6 * 3600) {
        await runUniverseaDirectorCycle(env, env.DB, BASE_WORLD, "cron");
      }
    } catch (err) {
      console.error("Universea cron error:", err);
    }
  },

  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    const path = url.pathname;

    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: CORS_HEADERS });
    }

    if (!path.startsWith("/api/")) {
      return env.ASSETS.fetch(request);
    }

    if (path === "/api/email/verify" || path === "/api/email/unsubscribe" || path === "/api/email/reset") {
      return handlePilotEmailLink(request,env,nowUnix(),passwordHash);
    }

    if (request.method === "GET" && path === "/api/health") {
      return jsonResp({ ok: true, online: true, version: APP_VERSION, engine: "cloudflare-d1", universea: true });
    }

    if (request.method === "GET" && path === "/api/pano") {
      const db = env.DB;
      campaignSettings.set(db, campaignConfig(env));
      await ensureSeedData(db);
      const now = nowUnix();
      const [
        creditsRes,
        missionsRes,
        discRes,
        noticesRes,
        dynWorld,
        uniCfg,
        totalPilotsRow,
        onlinePilotsRow,
        totalCompRow,
        totalDiscRow,
      ] = await Promise.all([
        db.prepare("SELECT pilot_name, credits, ship_id, system_id, exploration_json, last_seen_unix FROM pilots ORDER BY credits DESC LIMIT 25").all().catch(() => ({ results: [] })),
        db.prepare("SELECT pilot_name, COUNT(*) as completed_count, SUM(reward) as total_reward FROM completed_missions GROUP BY pilot_name ORDER BY completed_count DESC, total_reward DESC LIMIT 25").all().catch(() => ({ results: [] })),
        db.prepare("SELECT first_discoverer as pilot_name, COUNT(*) as discovery_count FROM shared_discoveries GROUP BY first_discoverer ORDER BY discovery_count DESC LIMIT 25").all().catch(() => ({ results: [] })),
        db.prepare("SELECT id, kind, text, text_en, ts_unix FROM global_notices ORDER BY id DESC LIMIT 50").all().catch(() => ({ results: [] })),
        loadDynamicUniverse(db, BASE_WORLD),
        getUniverseaConfig(db),
        db.prepare("SELECT COUNT(*) as c FROM pilots").first().catch(() => ({ c: 0 })),
        db.prepare("SELECT COUNT(*) as c FROM pilots WHERE last_seen_unix >= ?1").bind(now - PILOT_ONLINE_SECONDS).first().catch(() => ({ c: 0 })),
        db.prepare("SELECT COUNT(*) as c FROM completed_missions").first().catch(() => ({ c: 0 })),
        db.prepare("SELECT COUNT(*) as c FROM shared_discoveries").first().catch(() => ({ c: 0 })),
      ]);

      const byCredits = (creditsRes.results || []).map((row) => {
        const exp = parseJsonSafe(row.exploration_json, {});
        const sp = SHIPS[row.ship_id] || SHIPS.mekik;
        const sys = dynWorld.allSystems[row.system_id];
        return {
          pilot_name: row.pilot_name,
          credits: row.credits || 0,
          ship_id: row.ship_id || "mekik",
          ship_name: sp.name,
          system_id: row.system_id || "merkez",
          system_name: sys ? sys.name : (row.system_id || "merkez"),
          owned_ships_count: getOwnedShips(exp, row.ship_id).length,
          online: now - (row.last_seen_unix || 0) <= 90,
        };
      });

      const byMissions = (missionsRes.results || []).map((row) => ({
        pilot_name: row.pilot_name,
        completed_count: row.completed_count || 0,
        total_reward: row.total_reward || 0,
      }));

      const byDiscoveries = (discRes.results || []).map((row) => ({
        pilot_name: row.pilot_name,
        discovery_count: row.discovery_count || 0,
      }));

      const allPilotBountiesRes = await db
        .prepare("SELECT pilot_name, ship_id, system_id, exploration_json, last_seen_unix FROM pilots")
        .all()
        .catch(() => ({ results: [] }));
      let totalKragorKills = 0;
      const byBounties = (allPilotBountiesRes.results || [])
        .map((row) => {
          const exp = parseJsonSafe(row.exploration_json, {});
          const kills = Number(exp.kragor_kills) || 0;
          totalKragorKills += kills;
          const sp = SHIPS[row.ship_id] || SHIPS.mekik;
          return {
            pilot_name: row.pilot_name,
            ship_id: row.ship_id || "mekik",
            ship_name: sp.name,
            kragor_kills: kills,
            online: now - (row.last_seen_unix || 0) <= 90,
          };
        })
        .filter((r) => r.kragor_kills > 0)
        .sort((a, b) => b.kragor_kills - a.kragor_kills)
        .slice(0, 25);

      return jsonResp({
        ok: true,
        version: APP_VERSION,
        stats: {
          total_pilots: totalPilotsRow?.c || 0,
          online_pilots: onlinePilotsRow?.c || 0,
          total_systems: Object.keys(dynWorld.allSystems).length,
          dynamic_systems_count: dynWorld.dynamicSystems.length,
          completed_missions_total: totalCompRow?.c || 0,
          total_discoveries: totalDiscRow?.c || 0,
          total_kragor_kills: totalKragorKills,
        },
        server_unix: now,
        active_event: uniCfg.active_event && (!uniCfg.active_event.expires_unix || uniCfg.active_event.expires_unix > now) ? uniCfg.active_event : null,
        sky_observation: skyObservation(uniCfg.active_event, dynWorld, now),
        announcements: noticesRes.results || [],
        kragor_campaign: await campaignSnapshot(db, now, configForCampaign(db), dynWorld),
        leaderboard: {
          by_credits: byCredits,
          by_missions: byMissions,
          by_discoveries: byDiscoveries,
          by_bounties: byBounties,
        },
        dynamic_systems: dynWorld.dynamicSystems.map((s) => ({
          id: s.id,
          name: s.name,
          name_en: s.name_en || s.name,
          subtitle: s.subtitle,
          subtitle_en: s.subtitle_en || s.subtitle,
          sky_type: s.sky_type,
          lore: s.lore,
          lore_en: s.lore_en || s.lore,
          discovered_by: s.discovered_by,
          discovered_unix: s.discovered_unix,
          distance_ly: s.distance_ly,
        })),
        station_projects: (dynWorld.stationProjects || []).map((pr) => formatStationProject(pr, dynWorld)),
      });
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
    campaignSettings.set(db, campaignConfig(env));
    await ensureSeedData(db);
    const now = nowUnix();

    // --- 0. Instant Disconnect / Tab Close (/api/leave) ---
    if (path === "/api/leave") {
      const tok = typeof body.token === "string" && /^[0-9a-f]{64}$/.test(body.token) ? body.token : null;
      const clientSid = typeof body.client_session_id === "string" ? body.client_session_id.slice(0, 64) : "";
      const gid = await guestName(body.guest_secret);
      if (tok) {
        const prow = await db.prepare("SELECT pilot_name, exploration_json FROM pilots WHERE token = ?1").bind(tok).first().catch(() => null);
        if (prow) {
          const pexp = parseJsonSafe(prow.exploration_json, {});
          if (!clientSid || !pexp.active_session_id || pexp.active_session_id === clientSid) {
            await db.prepare("UPDATE pilots SET last_seen_unix = 0 WHERE pilot_name = ?1").bind(prow.pilot_name).run().catch(() => {});
          }
        }
      }
      if (gid) {
        await db.prepare("DELETE FROM guests WHERE guest_id = ?1").bind(gid).run().catch(() => {});
      }
      return jsonResp({ ok: true });
    }

    // --- 1. Ephemeral Guest Presence (/api/guest_sync) ---
    if (path === "/api/guest_sync") {
      const gid = await guestName(body.guest_secret);
      if (!gid) return jsonResp({ ok: false, error: "Geçersiz misafir kimliği." }, 400);
      const sysId = String(body.system_id || "merkez");
      const shipName = String(body.ship_name || "Kırlangıç M-1 (Mekik)");
      const docked = body.docked_station_id ? String(body.docked_station_id) : null;
      const pos = Array.isArray(body.pos) && body.pos.length === 3 ? body.pos.map(Number) : [0, 20, 1120];

      await db.prepare("DELETE FROM guests WHERE last_seen_unix < ?1").bind(now - PRESENCE_TTL_SEC).run();
      await db.prepare(
        "INSERT OR REPLACE INTO guests (guest_id, system_id, pos_x, pos_y, pos_z, ship_name, docked_station_id, last_seen_unix) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)"
      ).bind(gid, sysId, pos[0], pos[1], pos[2], shipName, docked, now).run();

      const [pilotsRes, guestsRes, stChatRes, galChatRes, dmRes, dynWorld, uniCfg] = await Promise.all([
        db.prepare("SELECT pilot_name, ship_id, system_id, pos_x, pos_y, pos_z, docked_station_id, last_seen_unix, autopilot_json FROM pilots WHERE system_id = ?1 OR autopilot_json IS NOT NULL").bind(sysId).all(),
        db.prepare("SELECT * FROM guests WHERE system_id = ?1 AND guest_id != ?2 AND last_seen_unix >= ?3").bind(sysId, gid, now - PRESENCE_TTL_SEC).all(),
        docked ? db.prepare("SELECT id, pilot_name, ship_name, text, ts_unix as ts FROM station_chat WHERE station_id = ?1 ORDER BY id DESC LIMIT 30").bind(docked).all() : Promise.resolve({ results: [] }),
        db.prepare("SELECT id, pilot_name, ship_name, text, ts_unix as ts FROM station_chat WHERE (station_id = '__galaxy__' AND ship_name NOT IN ('__kragor__', '__npc__')) OR station_id = ?1 ORDER BY id DESC LIMIT 30").bind(`__system__:${sysId}`).all().catch(() => ({ results: [] })),
        db.prepare("SELECT id, from_pilot as 'from', to_pilot as 'to', text, ts_unix as ts FROM direct_messages WHERE from_pilot = ?1 OR to_pilot = ?1 ORDER BY id DESC LIMIT 50").bind(gid).all(),
        loadDynamicUniverse(db, BASE_WORLD),
        getUniverseaConfig(db),
      ]);

      const remotePlayers = [];
      const dockedPilots = [];
      for (const op of pilotsRes.results || []) {
        const proj = projectRemotePilotPose(op, dynWorld, now);
        if (proj.system_id !== sysId) continue;
        const sp = SHIPS[op.ship_id] || SHIPS.mekik;
        if (docked && proj.docked_station_id === docked) dockedPilots.push({ pilot_name: op.pilot_name, ship_name: sp.name });
        if (now - (op.last_seen_unix || 0) > PRESENCE_TTL_SEC && !op.autopilot_json) continue;
        const d = dist3(pos, proj.pos);
        remotePlayers.push({
          pilot_name: op.pilot_name, ship_name: sp.name, system_id: proj.system_id,
          pos: proj.pos, vel: proj.vel, dir: proj.dir,
          docked_station_id: proj.docked_station_id, dist_m: Math.round(d), in_sensor_range: d <= 15000,
        });
      }
      for (const g of guestsRes.results || []) {
        if (docked && g.docked_station_id === docked) dockedPilots.push({ pilot_name: g.guest_id, ship_name: g.ship_name });
        const gpos = [g.pos_x, g.pos_y, g.pos_z];
        const d = dist3(pos, gpos);
        remotePlayers.push({ pilot_name: g.guest_id, ship_name: g.ship_name, system_id: g.system_id, pos: gpos, docked_station_id: g.docked_station_id || null, dist_m: Math.round(d), in_sensor_range: d <= 15000 });
      }
      return jsonResp({
        ok: true,
        self_name: gid,
        hangars: await hangarSnapshot(db,dynWorld,now),
        remote_players: remotePlayers,
        docked_pilots: dockedPilots,
        station_chat: (stChatRes.results || []).reverse(),
        galaxy_chat: enrichGalaxyChat(galChatRes.results, dynWorld),
        direct_messages: (dmRes.results || []).reverse(),
        dynamic_systems: dynWorld.dynamicSystems,
        dynamic_stations: dynWorld.dynamicStations,
        station_projects: (dynWorld.stationProjects || []).map((pr) => formatStationProject(pr, dynWorld)),
        server_unix: now,
        active_event: uniCfg.active_event && (!uniCfg.active_event.expires_unix || uniCfg.active_event.expires_unix > now) ? uniCfg.active_event : null,
        sky_observation: skyObservation(uniCfg.active_event, dynWorld, now),
        active_hazards: uniCfg.active_hazards || [],
        kragor_zones: uniCfg.kragor_zones || [],
        npc_convoys: await convoyContacts(db, uniCfg, dynWorld, now, sysId),
      });
    }

    // --- 2. Register (Name + Email + Password + Guest Migration) ---
    if (path === "/api/register") {
      const name = String(body.pilot_name || "").trim();
      const email = String(body.email || "").trim().toLowerCase();
      const pass = String(body.password || "").trim();
      if (/^guest-/i.test(name) || name.length < 2 || name.length > 24) return jsonResp({ ok: false, error: "İsim 2-24 karakter olmalıdır." }, 400);
      if (!email.includes("@") || !email.includes(".") || email.length < 5) return jsonResp({ ok: false, error: "Geçerli bir e-posta adresi girin." }, 400);
      if (pass.length < 6) return jsonResp({ ok: false, error: "Şifre en az 6 karakter olmalıdır." }, 400);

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
            let pid = pd.id;
            let frontierDiscovery = Boolean(pd.frontier_discovery || pid.startsWith("frontier:"));
            let bodyId = pd.body_id || null;
            if (!frontierDiscovery && pid.startsWith("body:")) {
              const rawBid = pid.slice(5);
              if (rawBid.endsWith("_anomali") && rawBid !== "sinir_anomali") {
                pid = `frontier:${rawBid}`;
                frontierDiscovery = true;
                bodyId = rawBid;
              }
            }
            pendingMigrated.push({
              id: pid,
              name: pd.name,
              kind: frontierDiscovery ? "route" : (pd.kind || "body"),
              reward: Math.max(0, Math.min(10000, Math.round(pd.reward))),
              lane_id: pd.lane_id || null,
              ...(frontierDiscovery ? { frontier_discovery: true, body_id: bodyId } : {}),
            });
          }
        }
      }
      const ownedShipSet = new Set(["mekik", shipId]);
      if (gs && Array.isArray(gs.owned_ships)) {
        for (const sid of gs.owned_ships) if (SHIPS[sid]) ownedShipSet.add(sid);
      }
      const migratedShipLocs = getShipLocations({ ship_locations: gs && gs.ship_locations }, [...ownedShipSet], shipId);
      const guestMissions = (Array.isArray(gs?.active_missions) ? gs.active_missions : [STARTER_COURIER])
        .filter(m => m && typeof m === "object" && m.id !== FIRST_WARP_ID);
      const guestAccepted = gs?.first_flight_job === 2 && Array.isArray(gs.active_missions)
        && gs.active_missions.some(m => m && m.id === FIRST_WARP_ID);
      if (guestAccepted) {
        const { commodity_id, ...job } = FIRST_WARP;
        guestMissions.push({ ...job, commodity: commodity_id, commodity_name: COMMODITIES[commodity_id].name,
          cargo_provided: true });
      }
      const firstFlightJob = guestAccepted ? 2 : gs?.first_flight_job === 3 ? 3 : gs?.first_flight_job === 1 ? 1 : 0;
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
        weapon_level: Math.min(4, Math.max(0, u.weapon_level || 0)),
        docked_station_id: gs && gs.docked_station_id && STATIONS[gs.docked_station_id] ? gs.docked_station_id : null,
        cargo_json: JSON.stringify(gs && Array.isArray(gs.cargo) ? gs.cargo : [{ id: "tibbi", amount: 4 }]),
        active_missions_json: JSON.stringify(guestMissions),
        autopilot_json: null,
        exploration_json: JSON.stringify({
          visited_systems: [...visitedSet],
          scanned_bodies: [...scannedSet],
          charted_routes: [...chartedSet],
          pending_data: pendingMigrated,
          owned_ships: [...ownedShipSet],
          ship_locations: migratedShipLocs,
          ...(firstFlightJob ? { first_flight_job: firstFlightJob } : {}),
          ...(typeof body.client_session_id === "string" && body.client_session_id.trim()
            ? { active_session_id: body.client_session_id.trim().slice(0, 64) }
            : {}),
        }),
        last_notice: migrated ? `Hoş geldin ${name}! Anonim ilerlemen hesabına aktarıldı.` : `Hoş geldin ${name}!`,
        last_seen_unix: now,
      };
      await savePilot(db, pilotRow, true);
      // Do not prevent gameplay/account creation if mail setup is unavailable.
      await registerPilotEmail(db,env,request,pilotRow,body,now).catch(() => console.error("Could not initialize pilot mail"));
      const sync = await buildSyncPayload(db, pilotRow, true);
      return jsonResp({ ok: true, token: tok, pilot_name: name, email, migrated, sync });
    }

    // --- 3. Login (Email + Password) ---
    if (path === "/api/login") {
      const email = String(body.email || "").trim().toLowerCase();
      const pass = String(body.password || "").trim();
      if (!email || !pass) return jsonResp({ ok: false, error: "E-posta ve şifre gerekli." }, 400);
      const row = await db.prepare(`${PILOT_WITH_DELIVERY_SEQ} WHERE email = ?1 OR lower(pilot_name) = ?1`).bind(email).first();
      if (!row) return jsonResp({ ok: false, error: "Bu e-posta ile kayıtlı hesap bulunamadı." }, 401);
      const key = row.email || row.pilot_name;
      const legacy = /^[0-9a-f]{16}$/.test(row.pass_hash);
      const expected = legacy ? fnv1aHex(`yorunge-v1:${String(key).toLowerCase()}:${pass}`) : await passwordHash(pass, row.pass_hash.split("$")[1]);
      if (row.pass_hash !== expected) return jsonResp({ ok: false, error: "Şifre hatalı." }, 403);
      if (legacy) {
        row.pass_hash = await passwordHash(pass);
        row.token = randomHex(32);
        const upgraded = await db.prepare("UPDATE pilots SET pass_hash=?1, token=?2 WHERE pilot_name=?3 AND pass_hash=?4")
          .bind(row.pass_hash, row.token, row.pilot_name, expected).run();
        if (Number(upgraded.meta?.changes||0)!==1) return jsonResp({ ok:false, error:"Oturum değişti. Tekrar giriş yapın." }, 409);
      }
      const loginSid = typeof body.client_session_id === "string" ? body.client_session_id.trim().slice(0, 64) : "";
      if (loginSid) {
        const lexp = parseJsonSafe(row.exploration_json, {});
        lexp.active_session_id = loginSid;
        row.exploration_json = JSON.stringify(lexp);
        const session = await db.prepare("UPDATE pilots SET exploration_json=json_set(exploration_json, '$.active_session_id', ?1) WHERE pilot_name=?2 AND token=?3")
          .bind(loginSid, row.pilot_name, row.token).run();
        if (Number(session.meta?.changes||0)!==1) return conflictResponse();
      }
      if (!await db.prepare("SELECT 1 AS valid FROM pilots WHERE pilot_name=?1 AND token=?2")
          .bind(row.pilot_name,row.token).first()) return conflictResponse();
      if (!await advancePilotTimers(db, row)) return conflictResponse();
      const sync = await buildSyncPayload(db, row, true);
      return jsonResp({ ok: true, token: row.token, pilot_name: row.pilot_name, email: row.email, sync });
    }

    // --- 4. Station Chat, Galaxy Chat & Direct Messages (Registered + Guests) ---
    if (path === "/api/chat/station" || path === "/api/chat/galaxy" || path === "/api/chat/direct") {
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

      if (path === "/api/chat/galaxy") {
        await db.prepare("INSERT INTO station_chat (station_id, pilot_name, ship_name, text, ts_unix) VALUES ('__galaxy__',?1,?2,?3,?4)")
          .bind(sender.name, `__sys__:${sender.sys}`, text, now).run();
        if (isReg) return jsonResp({ ok: true, sync: await buildSyncPayload(db, sender.row, false) });
        return jsonResp({ ok: true, guest_sent: true });
      }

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
        tInfo = await db.prepare("SELECT guest_id as name, system_id as sys, pos_x, pos_y, pos_z FROM guests WHERE lower(guest_id) = ?1 AND last_seen_unix >= ?2").bind(tLow, now - PRESENCE_TTL_SEC).first();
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
    const p = /^[0-9a-f]{64}$/.test(token) ? await db.prepare(`${PILOT_WITH_DELIVERY_SEQ} WHERE token = ?1`).bind(token).first() : null;
    if (!p) return jsonResp({ ok: false, error: "Oturum geçersiz. Tekrar giriş yapın." }, 401);

    // Single-active-session enforcement across tabs & devices
    const clientSid = typeof body.client_session_id === "string" ? body.client_session_id.trim().slice(0, 64) : "";
    if (clientSid) {
      const sExp = parseJsonSafe(p.exploration_json, {});
      if (path === "/api/sync" && Boolean(body.initial)) {
        if (sExp.active_session_id !== clientSid) {
          sExp.active_session_id = clientSid;
          p.exploration_json = JSON.stringify(sExp);
          await db.prepare("UPDATE pilots SET exploration_json=json_set(exploration_json, '$.active_session_id', ?1) WHERE pilot_name=?2")
            .bind(clientSid, p.pilot_name).run();
        }
      } else if (sExp.active_session_id && sExp.active_session_id !== clientSid) {
        return jsonResp({
          ok: false,
          _session_replaced: true,
          error: "Bu hesap başka bir sekmede veya cihazda açıldı.",
        }, 409);
      }
    }

    // A committed response can be retried after the site closes or the pilot departs.
    // Check the durable receipt before timers or any new action are applied.
    const delivery = path === "/api/action" && body.cmd === "contribute_station"
      ? parseStationDelivery(body, p) : null;
    if (delivery?.error) return delivery.error;
    if (delivery?.supplied) {
      const replay = await replayStationDelivery(db, p, delivery);
      if (replay) return replay;
    }
    if (!await advancePilotTimers(db, p)) return conflictResponse();

    if (path === "/api/sync") {
      const isInitial = Boolean(body.initial);
      const isResuming = Boolean(body.resuming);
      const apJustArrived = Boolean(p._apArrived);
      // A loss request is a zero-hull report, not a teleport command. Unlike
      // normal pose reports it is also valid during local autopilot combat:
      // the destination and fee are still calculated solely by the Worker.
      if (body.rescue_id !== undefined) {
        const rescueId = typeof body.rescue_id === "string" && /^[0-9a-f]{32}$/.test(body.rescue_id)
          ? body.rescue_id : null;
        if (!rescueId || typeof body.hull !== "number" || body.hull < 0 || body.hull > 0.1 || isInitial || isResuming) {
          return jsonResp({ok:false,error:"Geçersiz kurtarma isteği.",error_en:"Invalid rescue request."},400);
        }
        const exp = parseJsonSafe(p.exploration_json, {});
        // A late response or a retry, including a safe-dock-denial response
        // where the pilot is still undocked, must never charge twice.
        if (exp.last_rescue_id !== rescueId && !p.docked_station_id) {
          if (!await rescueLostPilot(db, p, now, rescueId)) return conflictResponse();
        }
        return jsonResp({...await buildSyncPayload(db, p, true),rescue_id:rescueId});
      }
      let posUpdated = false;
      if (!isInitial && !isResuming && !apJustArrived && !p.docked_station_id && !p.autopilot_json) {
        if (Array.isArray(body.pos) && body.pos.length === 3) {
          p.pos_x = Number(body.pos[0]) || p.pos_x;
          p.pos_y = Number(body.pos[1]) || p.pos_y;
          p.pos_z = Number(body.pos[2]) || p.pos_z;
          posUpdated = true;
        }
        if (typeof body.fuel === "number" && body.fuel >= 0 && body.fuel <= p.fuel) {
          p.fuel = body.fuel;
          posUpdated = true;
        }
        const maxHull = (SHIPS[p.ship_id] && SHIPS[p.ship_id].base_hull) || 100;
        const curHull = typeof p.hull === "number" && Number.isFinite(p.hull) ? p.hull : maxHull;
        if (typeof body.hull === "number" && body.hull >= 0 && body.hull < curHull) {
          p.hull = body.hull;
          posUpdated = true;
          if (p.hull <= 0.1) {
            if (!await rescueLostPilot(db, p, now)) return conflictResponse();
            return jsonResp(await buildSyncPayload(db, p, true));
          }
        }
      }
      p.last_seen_unix = now;
      // Targeted UPDATE only (NEVER full-row INSERT OR REPLACE in /api/sync!) so concurrent /api/action
      // writes (deliver_mission, buy/sell, complete_scan) can NEVER be overwritten by a stale /api/sync!
      if (posUpdated) {
        const saveHull = typeof p.hull === "number" && Number.isFinite(p.hull) ? p.hull : ((SHIPS[p.ship_id] && SHIPS[p.ship_id].base_hull) || 100);
        await db.prepare(
          "UPDATE pilots SET pos_x = ?1, pos_y = ?2, pos_z = ?3, fuel = ?4, hull = ?5, last_seen_unix = ?6 WHERE pilot_name = ?7"
        ).bind(p.pos_x, p.pos_y, p.pos_z, p.fuel, saveHull, now, p.pilot_name).run();
      } else {
        await db.prepare(
          "UPDATE pilots SET last_seen_unix = ?1 WHERE pilot_name = ?2"
        ).bind(now, p.pilot_name).run();
      }
      const syncExp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
      if (!Array.isArray(syncExp.visited_systems)) syncExp.visited_systems = ["merkez"];
      if (p.system_id && !syncExp.visited_systems.includes(p.system_id)) {
        syncExp.visited_systems.push(p.system_id);
        p.exploration_json = JSON.stringify(syncExp);
        await db.prepare("UPDATE pilots SET exploration_json=json_set(exploration_json, '$.visited_systems', json(?1)) WHERE pilot_name=?2").bind(JSON.stringify(syncExp.visited_systems), p.pilot_name).run();
      }
      const compact=body.compact_sync===true && body.snapshot_system_id===p.system_id
        && (body.snapshot_docked_station_id||null)===(p.docked_station_id||null);
      const legacyOrCompact=body.compact_sync===undefined||compact;
      return jsonResp(await buildSyncPayload(db, p, isInitial || isResuming || apJustArrived, null, legacyOrCompact,compact));
    }

    if (path === "/api/action") {
      invalidateSync(db,p);
      const cmd = String(body.cmd || "");
      if (cmd === "email_preferences") {
        if (!await setEmailPreferences(db,p,body,now)) return jsonResp({ok:false,error:"Geçerli e-posta adresi gerekli.",error_en:"A valid email address is required."},400);
        return jsonResp({ok:true,message:"E-posta tercihleri kaydedildi.",message_en:"Email preferences saved.",sync:await buildSyncPayload(db,p)});
      }
      if (cmd === "resend_verification") {
        const result = await resendVerification(db,env,request,p,body,now);
        if(!result.ok) return jsonResp({ok:false,error:result.message,error_en:result.message_en},result.status);
        return jsonResp({...result,sync:await buildSyncPayload(db,p)});
      }
      if (cmd === "scan_kragor_base" || cmd === "strike_kragor_base") {
        const world = await loadDynamicUniverse(db, BASE_WORLD);
        const result = await kragorCampaignAction(db, body, p, now, configForCampaign(db), world, Date.now());
        if (!result.ok) return jsonResp({ ok: false, error: result.error, error_en: result.error_en }, result.status);
        return jsonResp({ ok: true, message: result.message, message_en: result.message_en, sync: await buildSyncPayload(db, p, false, world) });
      }
      const caps = shipCaps(p);
      const dynWorld = await loadDynamicUniverse(db, BASE_WORLD);
      const allSystems = dynWorld.allSystems;
      const allStations = dynWorld.allStations;
      const allBodies = dynWorld.allBodies;
      let cargo = parseJsonSafe(p.cargo_json, []);
      let missions = parseJsonSafe(p.active_missions_json, []);
      let exp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
      let msg = "";
      let emergencyShortfall = 0;

      if (cmd === "raid_convoy" || cmd === "fire_convoy") {
        return raidNpcConvoy(db, p, body, dynWorld, cargo, caps.cargoCap, now);
      } else if (cmd === "dock") {
        // Use client's latest flight position if within reasonable sync drift (prevents 1.5s sync lag rejecting valid dock!)
        let dockPos = [p.pos_x, p.pos_y, p.pos_z];
        if (Array.isArray(body.pos) && body.pos.length === 3) {
          const cp = body.pos.map(Number);
          if (cp.every(Number.isFinite) && dist3(dockPos, cp) <= 2600) {
            dockPos = cp;
          }
        }
        const st = Object.values(allStations).find((s) => s.system_id === p.system_id && dist3(dockPos, s.pos) <= s.dock_r + 220);
        if (!st) return jsonResp({ ok: false, error: "Yanaşma menzilinde istasyon yok." }, 400);
        if (deniesSafeDock(p.wanted_until, st, now)) {
          return jsonResp({ok:false, error:"Merkez güvenliği yanaşmayı reddetti: aranıyorsunuz.", error_en:"Merkez security denied docking: you are wanted."}, 400);
        }
        if (await hangarFull(db,st,p.pilot_name,now)) return fullHangarResponse();
        p._hangarTarget=st;
        p.docked_station_id = st.id;
        [p.pos_x, p.pos_y, p.pos_z] = st.pos;
        p.autopilot_json = null;
        msg = `${st.name} istasyonuna yanaşıldı.`;
        // Auto-deliver any missions ready at this station (keeps D1 cargo/missions in sync with WASM!)
        if (missions.length > 0) {
          const remaining = [];
          for (const m of missions) {
            if (m.target_station_id === st.id && cargoQty(cargo, m.commodity) >= m.amount
                && (m.id !== FIRST_WARP_ID || p.first_flight_seq === 2)) {
              cargo = removeCargo(cargo, m.commodity, m.amount);
              const perk = getPilotStationPerkRatio(dynWorld, m.origin_station_id, p.pilot_name);
              const bonus = Math.round(m.reward * perk);
              const totalReward = m.reward + bonus;
              p.credits += totalReward;
              await recordMissionCompletion(db, p, m, totalReward, now);
              if (m.id === FIRST_WARP_ID) exp.first_flight_job = 3;
              msg = bonus > 0
                ? `Görev teslim edildi: ${m.title} (+${totalReward} GPL · +${bonus} GPL Kurucu Payı)!`
                : `Görev teslim edildi: ${m.title} (+${totalReward} GPL)!`;
            } else {
              remaining.push(m);
            }
          }
          missions = remaining;
        }
      } else if (cmd === "undock") {
        const st = p.docked_station_id ? allStations[p.docked_station_id] : null;
        p.docked_station_id = null;
        if (st) {
          [p.pos_x,p.pos_y,p.pos_z]=dockingPort(st).approach;
        }
        msg = st ? `${st.name} istasyonundan ayrılındı.` : "İstasyondan ayrılındı.";
      } else if (cmd === "refuel") {
        const st = p.docked_station_id ? allStations[p.docked_station_id] : null;
        if (!st) return jsonResp({ ok: false, error: "İstasyona yanaşın." }, 400);
        if (st.under_construction) {
          return jsonResp({ ok: false, error: "Bu istasyon henüz inşa halinde! Görevler sekmesinden şantiyeye malzeme teslim edebilirsiniz." }, 400);
        }
        const missing = Math.max(0, caps.maxFuel - p.fuel);
        if (missing < 0.5) return jsonResp({ ok: true, message: "Yakıt deposu zaten dolu.", sync: await buildSyncPayload(db, p, true) });
        let cost = Math.ceil(missing * st.fuel_price);
        const perk = getPilotStationPerkRatio(dynWorld, st.id, p.pilot_name);
        if (perk > 0) cost = Math.max(1, Math.round(cost * (1.0 - perk)));
        // Only fuel refuel is allowed to go negative (debt)
        p.credits -= cost;
        p.fuel = caps.maxFuel;
        msg = perk > 0
          ? `Yakıt dolduruldu (-${cost} GPL · -%${Math.round(perk * 100)} Kurucu İndirimi).`
          : `Yakıt dolduruldu (-${cost} GPL).`;
      } else if (cmd === "repair_hull") {
        const st = p.docked_station_id ? allStations[p.docked_station_id] : null;
        if (!st) return jsonResp({ ok: false, error: "Gövde tamiri için bir istasyona yanaşın." }, 400);
        if (st.under_construction) {
          return jsonResp({ ok: false, error: "Bu istasyon henüz inşa halinde! Görevler sekmesinden şantiyeye malzeme teslim edebilirsiniz." }, 400);
        }
        const uniCfg = await getUniverseaConfig(db);
        const maxHull = caps.spec.base_hull || 100;
        const curHull = typeof p.hull === "number" && Number.isFinite(p.hull) ? p.hull : maxHull;
        const missing = Math.max(0, maxHull - curHull);
        if (missing < 0.5) return jsonResp({ ok: true, message: "Gövde bütünlüğü zaten %100.", sync: await buildSyncPayload(db, p, false) });
        let cost = Math.ceil(missing * 4.0 * (uniCfg.repair_multiplier || 1.0));
        const perk = getPilotStationPerkRatio(dynWorld, st.id, p.pilot_name);
        if (perk > 0) cost = Math.max(1, Math.round(cost * (1.0 - perk)));
        if (p.credits < cost) return jsonResp({ ok: false, error: `Yetersiz kredi! Tamir için ${cost} GPL gerekiyor.` }, 400);
        p.credits -= cost;
        p.hull = maxHull;
        msg = perk > 0
          ? `Gövde tamir edildi (+${Math.round(missing)} bütünlük, -${cost} GPL · -%${Math.round(perk * 100)} Kurucu İndirimi).`
          : `Gövde tamir edildi (+${Math.round(missing)} bütünlük, -${cost} GPL).`;
      } else if (cmd === "emergency_refuel") {
        const missing = Math.max(0, caps.maxFuel - p.fuel);
        if (missing < 0.5) return jsonResp({ ok: true, message: "Yakıt deposu zaten dolu.", sync: await buildSyncPayload(db, p, true) });
        const cost = Math.ceil(missing * 2.2);
        p.credits -= cost;
        emergencyShortfall = missing;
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
        const isTraining = mid === FIRST_WARP_ID;
        const bm = isTraining ? await firstWarpOffer(db, p, exp, missions)
          : await db.prepare("SELECT * FROM board_missions WHERE id = ?1").bind(mid).first();
        if (!bm) return jsonResp({ ok: false, error: "Görev bulunamadı." }, 400);
        if (p.docked_station_id && p.docked_station_id === bm.target_station_id) {
          return jsonResp({ ok: false, error: "Bulunduğunuz istasyonun kendi teslimat görevi buradan alınamaz." }, 400);
        }
        if (bm.cargo_provided && caps.cargoCap - cargoUsed(cargo) < bm.amount) {
          return jsonResp({ ok: false, error: "Ambar kapasitesi yetersiz." }, 400);
        }
        if (isTraining) {
          exp.first_flight_job = 2;
        } else {
          await db.prepare("DELETE FROM board_missions WHERE id = ?1").bind(mid).run();
          const remBoard = await db.prepare("SELECT COUNT(*) as c FROM board_missions").first().catch(() => ({ c: 4 }));
          if ((remBoard?.c || 0) < 3) {
            const replenish = generateAutonomousMissions(env, db, BASE_WORLD, "board_low").catch(() => {});
            if (ctx && typeof ctx.waitUntil === "function") ctx.waitUntil(replenish);
            else await replenish;
          }
        }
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
        if (m.id === FIRST_WARP_ID && p.first_flight_seq !== 2) {
          return jsonResp({ ok: false, error: "İlk warp görevi aktif değil." }, 400);
        }
        if (p.docked_station_id !== m.target_station_id) return jsonResp({ ok: false, error: "Hedef istasyona yanaşın." }, 400);
        if (cargoQty(cargo, m.commodity) < m.amount) return jsonResp({ ok: false, error: "Yetersiz yük." }, 400);
        cargo = removeCargo(cargo, m.commodity, m.amount);
        const perk = getPilotStationPerkRatio(dynWorld, m.origin_station_id, p.pilot_name);
        const bonus = Math.round(m.reward * perk);
        const totalReward = m.reward + bonus;
        p.credits += totalReward;
        missions.splice(idx, 1);
        await recordMissionCompletion(db, p, m, totalReward, now);
        if (m.id === FIRST_WARP_ID) exp.first_flight_job = 3;
        msg = bonus > 0
          ? `Görev teslim edildi: ${m.title} (+${totalReward} GPL · +${bonus} GPL Kurucu Payı)!`
          : `Görev teslim edildi: ${m.title} (+${totalReward} GPL)!`;
      } else if (cmd === "buy_commodity" || cmd === "sell_commodity") {
        const st = p.docked_station_id ? allStations[p.docked_station_id] : null;
        if (!st) return jsonResp({ ok: false, error: "İstasyona yanaşın." }, 400);
        if (st.under_construction) {
          return jsonResp({ ok: false, error: "Bu istasyon henüz inşa halinde! Görevler sekmesinden şantiyeye malzeme teslim edebilirsiniz." }, 400);
        }
        const cid = String(body.commodity || "");
        if (!COMMODITIES[cid]) return jsonResp({ ok: false, error: "Geçersiz mal." }, 400);
        const amt = Math.max(1, Number(body.amount) || 1);
        const mkRow = await db.prepare("SELECT stock FROM markets WHERE station_id = ?1 AND commodity_id = ?2").bind(st.id, cid).first();
        const stock = mkRow ? mkRow.stock : 60;
        const uniCfg = await getUniverseaConfig(db);
        const { buy, sell } = marketPrices(cid, stock, uniCfg);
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
        const st = p.docked_station_id ? allStations[p.docked_station_id] : null;
        if (st && st.under_construction) {
          return jsonResp({ ok: false, error: "Bu istasyon henüz inşa halinde! Görevler sekmesinden şantiyeye malzeme teslim edebilirsiniz." }, 400);
        }
        if (!st || !st.has_shipyard) return jsonResp({ ok: false, error: "Tersaneli istasyona yanaşın." }, 400);
        const kind = String(body.kind || "");
        const col = kind === "cargo" ? "cargo_level" : kind === "fuel" ? "fuel_level" : kind === "warp" ? "warp_level" : kind === "weapon" ? "weapon_level" : null;
        if (!col || (p[col] || 0) >= 4) return jsonResp({ ok: false, error: "Yükseltme yapılamıyor." }, 400);
        const curLvl = p[col] || 0;
        const cost = kind === "weapon"
          ? 800 + curLvl * 950
          : kind === "warp"
          ? 900 + curLvl * 1100
          : kind === "fuel"
          ? 500 + curLvl * 600
          : 650 + curLvl * 750;
        if (p.credits < cost) return jsonResp({ ok: false, error: "Yetersiz kredi." }, 400);
        p.credits -= cost;
        p[col] = curLvl + 1;
        msg = kind === "weapon"
          ? `⚡ Lazer Silahı Seviye ${p[col]} yükseltildi (${weaponDamage(p.ship_id,p[col])} hasar, -${cost} GPL).`
          : `Gemi yükseltmesi tamamlandı (-${cost} GPL).`;
      } else if (cmd === "collect_loot") {
        const drops = Array.isArray(exp.kragor_drops) ? exp.kragor_drops : [];
        const drop = drops.find(d => d.id === body.drop_id && d.system === p.system_id && d.until > now);
        const pos = body.pos;
        if (!drop || p.docked_station_id || !Array.isArray(pos) || pos.length !== 3 ||
            !pos.every(Number.isFinite) || dist3(pos, [p.pos_x,p.pos_y,p.pos_z]) > 2600 ||
            dist3(pos, drop.pos) > 120 || cargoUsed(cargo) + drop.tons > caps.cargoCap) {
          return jsonResp({ok:false, error:"Ganimet alınamadı. Mesafeyi ve ambarı kontrol et."}, 400);
        }
        cargo = addCargo(cargo, drop.loot, drop.tons);
        exp.kragor_drops = drops.filter(d => d.id !== drop.id && d.until > now);
        msg = `Ganimet +${drop.tons} t ${COMMODITIES[drop.loot].name}`;
      } else if (cmd === "claim_bounty") {
        const uniCfg = await getUniverseaConfig(db);
        const baseBounty = Math.max(250, Math.min(750, Math.round(Number(body.bounty) || 350)));
        const rewardMult = Number(uniCfg.reward_multiplier) || 1.0;
        const bounty = Math.max(250, Math.min(1200, Math.round(baseBounty * rewardMult)));
        const rId = String(body.raider_id || "kragor").slice(0, 64);
        const rName = String(body.raider_name || "Kragor Akıncısı").slice(0, 60);
        const recent = (exp.recent_bounties && typeof exp.recent_bounties === "object") ? exp.recent_bounties : {};
        // Dedup same raider_id within 15s (respawn is 45s) while allowing rapid multi-kills of different raiders!
        if (recent[rId] && now - Number(recent[rId]) < 15) {
          return jsonResp({ ok: true, message: "" });
        }
        const cleaned = {};
        for (const [k, ts] of Object.entries(recent)) {
          if (now - Number(ts) < 60) cleaned[k] = ts;
        }
        cleaned[rId] = now;
        exp.recent_bounties = cleaned;
        // Snapshot the fleet's cargo at destruction, even if Universea rotates the fleet before pickup.
        const zone = uniCfg.kragor_zones.find(z => z.system_id === p.system_id);
        if (zone && !p.docked_station_id && typeof body.drop_id === "string" &&
            body.drop_id.startsWith(rId + ":") && body.drop_id.length <= 96 &&
            Array.from({length: Math.min(5, zone.count)}, (_, i) => `kragor_${p.system_id}_${i+1}`).includes(rId) &&
            Array.isArray(body.pos) && body.pos.length === 3 && body.pos.every(Number.isFinite) &&
            dist3(body.pos, [p.pos_x,p.pos_y,p.pos_z]) < 10000) {
          const live = (Array.isArray(exp.kragor_drops) ? exp.kragor_drops : [])
            .filter(d => d.until > now && d.id !== body.drop_id).slice(-31);
          live.push({id:body.drop_id, system:p.system_id, pos:body.pos, until:now+90,
                     loot:zone.loot, tons:zone.tons});
          exp.kragor_drops = live;
        }
        exp.kragor_kills = (Number(exp.kragor_kills) || 0) + 1;
        p.credits += bounty;
        p.exploration_json = JSON.stringify(exp);

        // Log rolling 20-minute kill heatmap in universea_config so Universea detects camping & adapts fleets!
        const killsRow = await db.prepare("SELECT value FROM universea_config WHERE key = 'recent_kragor_kills_json'").first().catch(() => null);
        const recentKills = parseJsonSafe(killsRow?.value, []);
        const updatedKills = (Array.isArray(recentKills) ? recentKills : [])
          .filter((k) => k && now - (Number(k.ts) || 0) <= 1200)
          .slice(-39);
        updatedKills.push({ system_id: p.system_id, pilot: p.pilot_name, ts: now });
        await db.prepare("INSERT OR REPLACE INTO universea_config (key, value) VALUES ('recent_kragor_kills_json', ?1)")
          .bind(JSON.stringify(updatedKills)).run().catch(() => {});

        msg = rewardMult !== 1.0
          ? `💥 ${rName} yok edildi! (+${bounty} GPL av ödülü · ${rewardMult.toFixed(2)}x)`
          : `💥 ${rName} yok edildi! (+${bounty} GPL av ödülü)`;
      } else if (cmd === "buy_ship") {
        const st = p.docked_station_id ? allStations[p.docked_station_id] : null;
        if (!st) return jsonResp({ ok: false, error: "Gemi satın almak veya değiştirmek için bir istasyona yanaşın." }, 400);
        if (st.under_construction) {
          return jsonResp({ ok: false, error: "Bu istasyon henüz inşa halinde! Görevler sekmesinden şantiyeye malzeme teslim edebilirsiniz." }, 400);
        }
        const target = SHIPS[String(body.ship_id || "")];
        if (!target) return jsonResp({ ok: false, error: "Geçersiz gemi." }, 400);
        if (p.ship_id === target.id) {
          return jsonResp({ ok: false, error: "Zaten bu gemiyi kullanıyorsunuz." }, 400);
        }
        const owned = getOwnedShips(exp, p.ship_id);
        const shipLocs = getShipLocations(exp, owned, p.ship_id);
        const isOwned = owned.includes(target.id);
        if (isOwned) {
          const parkedId = shipLocs[target.id] || "merkez_limani";
          if (parkedId !== st.id) {
            const parkedSt = allStations[parkedId];
            return jsonResp({
              ok: false,
              error: `Bu gemi ${parkedSt ? parkedSt.name : parkedId} istasyonunda park halinde. Kullanmak için oraya yanaşın.`,
            }, 400);
          }
        } else if (!st.has_shipyard) {
          return jsonResp({ ok: false, error: "Yeni gemi satın almak için tersaneli bir istasyona yanaşın." }, 400);
        }
        const targetCaps = shipCaps({
          ship_id: target.id,
          cargo_level: p.cargo_level || 0,
          fuel_level: p.fuel_level || 0,
          warp_level: p.warp_level || 0,
        });
        const targetCap = targetCaps.cargoCap;
        if (cargoUsed(cargo) > targetCap) {
          return jsonResp({ ok: false, error: `Mevcut yük (${cargoUsed(cargo)}t) yeni geminin kapasitesini (${targetCap}t) aşıyor.` }, 400);
        }
        const oldShipId = p.ship_id;
        const oldSpec = SHIPS[oldShipId] || SHIPS.mekik;
        const targetMaxFuel = targetCaps.maxFuel;
        if (isOwned) {
          shipLocs[oldShipId] = st.id;
          delete shipLocs[target.id];
          p.ship_id = target.id;
          p.fuel = Math.min(p.fuel, targetMaxFuel);
          p.hull = Math.min(typeof p.hull === "number" ? p.hull : target.base_hull, target.base_hull);
          exp.owned_ships = owned;
          exp.ship_locations = shipLocs;
          msg = `Gemi değiştirildi: ${target.name} artık aktif! (${oldSpec.name} ${st.name} istasyonuna park edildi.)`;
        } else {
          if (p.credits < target.price) return jsonResp({ ok: false, error: "Yetersiz Latinum (GPL)." }, 400);
          p.credits -= target.price;
          shipLocs[oldShipId] = st.id;
          delete shipLocs[target.id];
          p.ship_id = target.id;
          p.fuel = targetMaxFuel;
          p.hull = target.base_hull;
          owned.push(target.id);
          exp.owned_ships = owned;
          exp.ship_locations = shipLocs;
          msg = `Yeni gemi satın alındı: ${target.name} (-${target.price} GPL)! (${oldSpec.name} ${st.name} istasyonuna park edildi.)`;
        }
      } else if (cmd === "start_autopilot") {
        const tSys = allSystems[String(body.system_id || p.system_id)] || allSystems.merkez;
        const tSt = body.station_id ? allStations[body.station_id] : null;
        if (deniesSafeDock(p.wanted_until, tSt, now)) {
          return jsonResp({ok:false, error:"Merkez güvenliği yanaşmayı reddetti: aranıyorsunuz.", error_en:"Merkez security denied docking: you are wanted."}, 400);
        }
        const tBody = body.body_id ? allBodies[body.body_id] : null;
        if (tBody) {
          const lockCheck = checkAnomalyUnlocked(tBody, allBodies, exp);
          if (!lockCheck.unlocked) {
            return jsonResp({ ok: false, error: lockCheck.error }, 400);
          }
        }
        const curSys = allSystems[p.system_id] || allSystems.merkez;
        const ly = dist2(curSys.coords, tSys.coords);
        const warp = curSys.id !== tSys.id;
        if ((tSt && tSt.system_id !== tSys.id) || (tBody && tBody.system_id !== tSys.id)) {
          return jsonResp({ ok:false, error:"Hedef belirtilen sistemde değil.", error_en:"The destination is not in the selected system." }, 400);
        }
        let startPos = [p.pos_x, p.pos_y, p.pos_z];
        const departurePort = p.docked_station_id && allStations[p.docked_station_id];
        if (departurePort) {
          // Use the same outside-hangar position as an ordinary departure.
          startPos = dockingPort(departurePort).approach;
        }
        if (!p.docked_station_id && Array.isArray(body.pos) && body.pos.length === 3) {
          const cp = body.pos.map(Number);
          if (cp.every(Number.isFinite) && dist3(startPos, cp) <= 2600) {
            startPos = cp;
            [p.pos_x, p.pos_y, p.pos_z] = cp;
          }
        }
        let targetPos = startPos;
        if (tSt) {
          targetPos = tSt.pos;
        } else if (tBody) {
          // Safe orbit & scan distance outside the star/planet collision sphere
          const dx = startPos[0] - tBody.pos[0];
          const dy = startPos[1] - tBody.pos[1];
          const dz = startPos[2] - tBody.pos[2];
          const len = Math.hypot(dx, dy, dz);
          const safeDist = tBody.radius + (tBody.planet_type === "star" || /yildiz|gunes|kizil_cuce/.test(tBody.id) ? 1600 : 950);
          targetPos = warp || len < 1
            ? [tBody.pos[0], tBody.pos[1], tBody.pos[2] - safeDist]
            : [tBody.pos[0] + (dx / len) * safeDist, tBody.pos[1] + (dy / len) * safeDist,
                tBody.pos[2] + (dz / len) * safeDist];
        }
        if (!tSt && !tBody) targetPos = warp ? [0, 45, 450] : startPos;
        const inSysDist = warp ? 0 : dist3(startPos, targetPos);
        const cruiseSpeed = (caps.spec.max_speed || 420) * 1.15;
        const track = flightTrack({
          from:p.system_id, start:startPos, destination:targetPos, sameSystem:!warp,
          bodies:Object.values(allBodies).filter(b=>b.system_id===tSys.id), speed:cruiseSpeed,
          warpSeconds:Math.max(6,Math.min(15,Math.round(6.4+ly*0.4))), station:tSt,
          now:Date.now()/1000,
        });
        if (!track) return jsonResp({ ok:false, error:"Güvenli otopilot rotası bulunamadı.", error_en:"No safe autopilot approach was found." }, 400);
        const fuelCost = warp
          ? Math.ceil(ly * caps.spec.burn + 1.9 * 0.9)
          : Math.ceil(Math.max(1, (inSysDist / 1000) * 0.85));
        if (p.fuel <= 0.5) {
          return jsonResp({ ok: false, error: "Yakıt tükendi! Otopilot başlatılamaz. Acil ikmal çağırın." }, 400);
        }
        const lowFuelWarn = p.fuel + 1e-6 < fuelCost;
        if (tSt) {
          if (await hangarFull(db,tSt,p.pilot_name,now)) return fullHangarResponse();
          p._hangarTarget=tSt;
        }
        p.docked_station_id = null;
        [p.pos_x, p.pos_y, p.pos_z] = startPos;
        const targetName = tSt ? tSt.name : (tBody ? tBody.name : tSys.name);
        p.autopilot_json = JSON.stringify({
          target_name: targetName,
          target_system_id: tSys.id,
          target_station_id: tSt ? tSt.id : null,
          target_body_id: tBody ? tBody.id : null,
          start_unix: track.start_unix,
          start_pos: startPos,
          target_pos: targetPos,
          start_fuel: p.fuel,
          fuel_cost: fuelCost,
          stage_code: warp ? "warp_transit" : "cruising",
          arrive_unix: track.arrive_unix,
          turbo: false,
          track,
        });
        msg = lowFuelWarn
          ? `⚠️ Uyarı: Yakıt bu rota için yetersiz (${fuelCost} gerekli, mevcut ${Math.round(p.fuel)})! Yakıt bitince otopilot otomatik duracak.`
          : `Otopilot sunucuda başlatıldı: ${targetName}`;
      } else if (cmd === "cancel_autopilot") {
        p.autopilot_json = null;
        msg = "Otopilot iptal edildi.";
      } else if (cmd === "toggle_autopilot_turbo") {
        const ap = parseJsonSafe(p.autopilot_json, null);
        if (!ap) return jsonResp({ ok: false, error: "Aktif otopilot yok." }, 400);
        if (ap.stage_code !== "cruising") {
          return jsonResp({ ok: false, error: "Turbo yalnızca sistem içi seyirde kullanılabilir." }, 400);
        }
        const nextTurbo = !ap.turbo;
        if (nextTurbo && p.fuel <= 1.0) {
          return jsonResp({ ok: false, error: "Turbo için yeterli yakıt yok." }, 400);
        }
        const curPos = [p.pos_x, p.pos_y, p.pos_z];
        const targetPos = Array.isArray(ap.target_pos) && ap.target_pos.length === 3 ? ap.target_pos : curPos;
        const remDist = dist3(curPos, targetPos);
        const cruiseSpeed = (caps.spec.max_speed || 420) * 1.15 * (nextTurbo ? 2.2 : 1.0);
        const track = flightTrack({
          from:p.system_id,start:curPos,destination:targetPos,sameSystem:true,
          bodies:Object.values(allBodies).filter(b=>b.system_id===p.system_id),speed:cruiseSpeed,
          station:ap.target_station_id ? allStations[ap.target_station_id] : null,now:Date.now()/1000,
        });
        if (!track) return jsonResp({ok:false,error:"Güvenli turbo rotası bulunamadı.",error_en:"No safe turbo approach was found."},400);
        const eta = Math.ceil(track.arrive_unix-track.start_unix);
        const fuelCost = Math.ceil(Math.max(1, (remDist / 1000) * 0.85 * (nextTurbo ? 1.85 : 1.0)));
        ap.turbo = nextTurbo;
        ap.start_unix = track.start_unix;
        ap.start_pos = curPos;
        ap.start_fuel = p.fuel;
        ap.fuel_cost = fuelCost;
        ap.arrive_unix = track.arrive_unix;
        ap.track = track;
        p.autopilot_json = JSON.stringify(ap);
        msg = nextTurbo
          ? `⚡ Otopilot Turbo AÇIK (2.2x hız · ETA ~${eta}s)`
          : `Otopilot Turbo kapatıldı (normal seyir · ETA ~${eta}s)`;
      } else if (cmd === "complete_scan") {
        const bid = String(body.body_id || "");
        const b = allBodies[bid];
        if (!b) return jsonResp({ ok: false, error: "Taranabilir cisim bulunamadı." }, 400);
        const lockCheck = checkAnomalyUnlocked(b, allBodies, exp);
        if (!lockCheck.unlocked) {
          return jsonResp({ ok: false, error: lockCheck.error }, 400);
        }
        if (!Array.isArray(exp.visited_systems)) exp.visited_systems = ["merkez"];
        if (!Array.isArray(exp.scanned_bodies)) exp.scanned_bodies = [];
        if (!Array.isArray(exp.charted_routes)) exp.charted_routes = [];
        if (!Array.isArray(exp.pending_data)) exp.pending_data = [];
        if (p.system_id && !exp.visited_systems.includes(p.system_id)) exp.visited_systems.push(p.system_id);
        if (!exp.scanned_bodies.includes(bid)) {
          exp.scanned_bodies.push(bid);
          const isFrontier = Boolean(b.frontier_discovery);
          const discId = b.lane_id ? `route:${b.lane_id}` : isFrontier ? `frontier:${b.id}` : `body:${b.id}`;
          const discName = b.lane_id || isFrontier ? `Warp Rotası: ${b.name}` : b.name;
          exp.pending_data.push({
            id: discId,
            name: discName,
            kind: b.lane_id || isFrontier ? "route" : "body",
            reward: b.reward,
            lane_id: b.lane_id || null,
            frontier_discovery: isFrontier,
            parent_system_id: isFrontier ? b.system_id : null,
            body_id: b.id,
          });
        }
        msg = `Tarama kaydedildi: ${b.name} (${b.reward} GPL). Araştırma istasyonuna teslim edin!`;
      } else if (cmd === "deliver_discoveries") {
        const st = p.docked_station_id ? allStations[p.docked_station_id] : null;
        if (st && st.under_construction) {
          return jsonResp({ ok: false, error: "Bu istasyon henüz inşa halinde! Görevler sekmesinden şantiyeye malzeme teslim edebilirsiniz." }, 400);
        }
        if (!st || !st.has_research) return jsonResp({ ok: false, error: "Keşif verileri yalnızca Araştırma İstasyonlarına teslim edilebilir." }, 400);
        if (!Array.isArray(exp.charted_routes)) exp.charted_routes = [];
        if (!Array.isArray(exp.pending_data) || exp.pending_data.length === 0) {
          return jsonResp({ ok: false, error: "Teslim edilecek keşif verisi yok." }, 400);
        }
        const deliverTask = (async () => {
          let total = 0;
          const unlockedNames = [];
          const universeaNotes = [];
          const keptPending = [];
          for (const pd of exp.pending_data) {
            const isFrontier = Boolean(pd.frontier_discovery || (pd.id && String(pd.id).startsWith("frontier:")));
            if (isFrontier) {
              const parentSysId = pd.parent_system_id || (allBodies[pd.body_id]?.system_id) || "karanlik_kusak";
              const uRes = await handleFrontierDiscovery(env, db, BASE_WORLD, {
                pilotName: p.pilot_name,
                parentSystemId: parentSysId,
                anomalyId: pd.body_id || pd.id,
              });
              if (uRes.ok && uRes.auto_approved) {
                unlockedNames.push(uRes.system.name);
              } else if (uRes.ok) {
                universeaNotes.push(`🌌 Universea "${uRes.system.name}" sistemini çözümledi ve Galaktik Konsey onayına sundu!`);
              } else if (uRes.skipped && !uRes.already_discovered) {
                keptPending.push(pd);
                if (uRes.reason) universeaNotes.push(`${uRes.reason} (Veri gemide korundu, sonra tekrar teslim edebilirsiniz.)`);
                continue;
              } else if (uRes.reason) {
                universeaNotes.push(uRes.reason);
              }
            }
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
          exp.pending_data = keptPending;
          p.credits += total;
          const extra = [
            unlockedNames.length > 0 ? `Yeni rota/sistem açıldı: ${unlockedNames.join(", ")}!` : "",
            ...universeaNotes,
          ].filter(Boolean).join(" ");
          const finalMsg = total > 0
            ? (extra ? `Keşif verileri teslim edildi (+${total} GPL) — ${extra}` : `Keşif verileri teslim edildi (+${total} GPL)!`)
            : (extra || "Keşif verisi şu an teslim edilemedi ve gemide korundu.");
          p.cargo_json = JSON.stringify(cargo);
          p.active_missions_json = JSON.stringify(missions);
          p.exploration_json = JSON.stringify(exp);
          p.last_notice = finalMsg;
          p.last_seen_unix = now;
          const syncExp = parseJsonSafe(p.exploration_json, { visited_systems: ["merkez"], scanned_bodies: [], charted_routes: [], pending_data: [] });
          if (!Array.isArray(syncExp.visited_systems)) syncExp.visited_systems = ["merkez"];
          if (p.system_id && !syncExp.visited_systems.includes(p.system_id)) {
            syncExp.visited_systems.push(p.system_id);
            p.exploration_json = JSON.stringify(syncExp);
          }
          if (!await savePilot(db, p)) return null;
          return finalMsg;
        })();
        if (ctx && typeof ctx.waitUntil === "function") {
          ctx.waitUntil(deliverTask.catch(() => {}));
        }
        msg = await deliverTask;
        if (msg === null) return conflictResponse();
        return jsonResp({ ok: true, message: msg, sync: await buildSyncPayload(db, p, true) });
      } else if (cmd === "contribute_station") {
        return contributeToStation(db, env, ctx, p, delivery, dynWorld, now);
      } else if (cmd === "name_planet") {
        const bodyId = String(body.body_id || "").trim();
        if (!bodyId) return jsonResp({ ok: false, error: "Geçersiz gök cismi ID'si.", error_en: "Invalid celestial body ID." }, 400);
        const nameCheck = validateCustomPlanetName(body.custom_name);
        if (!nameCheck.ok) return jsonResp({ ok: false, error: nameCheck.error, error_en: nameCheck.error_en }, 400);
        const cleanName = nameCheck.name;

        const scanned = Array.isArray(exp.scanned_bodies) ? exp.scanned_bodies : [];
        if (!scanned.includes(bodyId)) {
          return jsonResp({ ok: false, error: "Bir gök cismine isim verebilmek için önce onu taramış [T] olmalısınız.", error_en: "Scan the planet [T] before naming it." }, 400);
        }

        const targetMeta = allBodies[bodyId];
        const sysQuery = targetMeta?.system_id
          ? await db.prepare("SELECT id, name, bodies_json FROM dynamic_systems WHERE id = ?1").bind(targetMeta.system_id).first()
          : null;
        let sysRow = sysQuery;
        if (!sysRow) {
          const allDyn = await db.prepare("SELECT id, name, bodies_json FROM dynamic_systems").all().catch(() => ({ results: [] }));
          for (const row of allDyn.results || []) {
            const bs = parseJsonSafe(row.bodies_json, []);
            if (Array.isArray(bs) && bs.some((b) => b && b.id === bodyId)) {
              sysRow = row;
              break;
            }
          }
        }
        if (!sysRow) {
          return jsonResp({ ok: false, error: "İsimlendirilebilir dinamik gök cismi bulunamadı.", error_en: "No nameable planet was found." }, 404);
        }

        const bodiesArr = parseJsonSafe(sysRow.bodies_json, []);
        const targetBody = bodiesArr.find((b) => b && b.id === bodyId);
        if (!targetBody) {
          return jsonResp({ ok: false, error: "Gök cismi kaydı bulunamadı.", error_en: "The planet record could not be found." }, 404);
        }
        if (targetBody.named_by) {
          return jsonResp({ ok: false, error: `Bu gök cismi daha önce '${targetBody.named_by}' tarafından '${targetBody.name}' olarak isimlendirildi.`, error_en: `This planet was already named '${targetBody.name}' by ${targetBody.named_by}.` }, 400);
        }
        if (!targetBody.namable) {
          return jsonResp({ ok: false, error: "Bu gök cismi isimlendirilebilir değil.", error_en: "This planet cannot be named." }, 400);
        }

        targetBody.name = cleanName;
        targetBody.name_en = cleanName;
        targetBody.named_by = p.pilot_name;
        targetBody.namable = false;

        const updated = await db.prepare("UPDATE dynamic_systems SET bodies_json = ?1 WHERE id = ?2 AND bodies_json = ?3")
          .bind(JSON.stringify(bodiesArr), sysRow.id, sysRow.bodies_json).run();
        if (updated.meta.changes !== 1) {
          return jsonResp({
            ok: false,
            conflict: true,
            error: "Gezegen kaydı güncellendi. Keşif sekmesini kontrol edip tekrar deneyin.",
            error_en: "Planet records changed. Check the Exploration tab and try again.",
          }, 409);
        }

        if (Array.isArray(exp.pending_data)) {
          for (const pd of exp.pending_data) {
            if (pd && (pd.id === `body:${bodyId}` || pd.body_id === bodyId)) {
              pd.name = cleanName;
            }
          }
        }

        await db.prepare(
          `INSERT INTO shared_discoveries (discovery_id, name, kind, first_discoverer)
           VALUES (?1, ?2, ?3, ?4)
           ON CONFLICT(discovery_id) DO UPDATE SET name = excluded.name`
        ).bind(`body:${bodyId}`, cleanName, targetBody.kind || "body", p.pilot_name).run();

        const starMeta = bodiesArr.find((b) => b && b.kind === "star");
        const sysNameEn = starMeta?.system_name_en || sysRow.name;
        await db.prepare("INSERT INTO global_notices (kind, text, text_en, ts_unix) VALUES (?1,?2,?3,?4)")
          .bind(
            "discovery",
            `🪐 YENİ GEZEGEN İSMİ: ${p.pilot_name}, ${sysRow.name} sisteminde keşfettiği gezegene '${cleanName}' adını verdi!`,
            `🪐 NEW PLANET NAMED: ${p.pilot_name} named their newly discovered world in ${sysNameEn} '${cleanName}'!`,
            now
          ).run();

        msg = `🪐 Gök cismine '${cleanName}' adı verildi ve galaktik arşive kaydedildi!`;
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
      if (!await savePilot(db, p)) {
        if (p._hangarTarget && await hangarFull(db,p._hangarTarget,p.pilot_name,now)) return fullHangarResponse();
        return conflictResponse();
      }
      if (cmd === "emergency_refuel" && emergencyShortfall >= caps.maxFuel * 0.30 && !p.docked_station_id) {
        await recordStationServiceSignal(db, p, "emergency_refuel", now).catch(() => {});
      }
      return jsonResp({ ok: true, message: msg, sync: await buildSyncPayload(db, p, true) });
    }

    return jsonResp({ ok: false, error: "Bilinmeyen uç nokta" }, 404);
  },
};

// Failed API requests should still return a JSON error where possible.
// Cloudflare resource-limit terminations occur outside JavaScript and are
// handled by the client timeout/backoff instead.
export default {
  scheduled:worker.scheduled,
  async fetch(request,env,ctx) {
    try {return await worker.fetch(request,env,ctx);}
    catch(error) {
      const pathname=new URL(request.url).pathname;
      console.error("Warpbound API exception",pathname,String(error?.name||"Error"));
      if(pathname.startsWith("/api/")) return jsonResp({ok:false,error:"Sunucu geçici olarak işlemi tamamlayamadı. Lütfen tekrar deneyin.",
        error_en:"The server temporarily could not complete the request. Please try again.",code:"temporary_server_error"},503);
      throw error;
    }
  }
};
