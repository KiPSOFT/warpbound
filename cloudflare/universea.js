// UNIVERSEA — WARPBOUND AI Game Master & Galactic Director (OpenRouter)
// Autonomously generates missions & drafts newly discovered star systems;
// approves bounded strategic changes; leaves exceptions with the Council.

import {
  CREATE_STATION_DEMAND_TABLE,
  loadStationServiceSignals,
  stationServiceCandidates,
  stationServicePosition,
  stationPositionIsClear,
} from "./station-demand.js";

import {
  campaignConfig,
  ensureKragorCampaign,
  kragorConstructionOptions,
  kragorDefenseOptions,
  applyKragorDefense,
  resolveKragorDeadlines,
  startChosenKragorConstruction,
} from "./kragor-campaign.js";

import {
  AUTO_APPROVAL_NOTE,
  STRATEGIC_KINDS,
  STRATEGIC_WINDOW_SEC,
  commitStrategicDecision,
  strategicProposalTextIsSafe,
  strategicReviewReason,
  validSkyEvent,
} from "./strategic-approval.js";

export const DEFAULT_UNIVERSEA_MODEL = "google/gemini-2.5-flash";

// System prompt is stored in D1 (universea_config.system_prompt) and configured via the Admin Console.
export const DEFAULT_UNIVERSEA_PROMPT = "";

const fleetChoices = 'Her filo için class (scout hızlı, raider dengeli, heavy ağır kalkanlı), loot (cevher, metal, gida, teknoloji, yakit_hucresi veya tibbi) ve tons (gemi başına 1–3 ton) seç. Tehlike ile yerel pazar ihtiyacını birlikte değerlendir.';
export function fleetLoadout(zone) {
  return {
    class: ["scout", "raider", "heavy"].includes(zone.class) ? zone.class : "raider",
    loot: ["cevher", "metal", "gida", "teknoloji", "yakit_hucresi", "tibbi"].includes(zone.loot) ? zone.loot : "cevher",
    tons: Math.min(3, Math.max(1, Math.round(Number(zone.tons) || 1))),
  };
}

const nowUnix = () => Math.floor(Date.now() / 1000);
const slugify = (s) =>
  String(s || "")
    .toLowerCase()
    .replace(/ğ/g, "g").replace(/ü/g, "u").replace(/ş/g, "s")
    .replace(/ı/g, "i").replace(/ö/g, "o").replace(/ç/g, "c")
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .slice(0, 28) || `sys_${nowUnix() % 100000}`;

function parseJsonSafe(str, fallback) {
  if (!str) return fallback;
  try { return JSON.parse(str); } catch { return fallback; }
}

function extractJsonObject(text) {
  if (!text || typeof text !== "string") return null;
  let s = text.trim();
  const fence = s.match(/```(?:json)?\s*([\s\S]*?)```/i);
  if (fence) s = fence[1].trim();
  const start = s.indexOf("{");
  const end = s.lastIndexOf("}");
  if (start === -1 || end === -1 || end <= start) return null;
  try { return JSON.parse(s.slice(start, end + 1)); } catch { return null; }
}

export async function getUniverseaConfig(db) {
  const rows = await db.prepare("SELECT key, value FROM universea_config").all().catch(() => ({ results: [] }));
  const map = {};
  for (const r of rows.results || []) map[r.key] = r.value;
  const now = nowUnix();
  const rawHazards = parseJsonSafe(map.active_hazards_json, []);
  const activeHazards = Array.isArray(rawHazards)
    ? rawHazards.filter((h) => h && h.system_id && (!h.expires_unix || Number(h.expires_unix) > now))
    : [];
  const rawKragor = parseJsonSafe(map.kragor_zones_json, null);
  const kragorZones = Array.isArray(rawKragor)
    ? rawKragor.filter((z) => z && z.system_id && (!z.expires_unix || Number(z.expires_unix) > now)).map(z => ({ ...z, ...fleetLoadout(z) }))
    : [];
  const rawConvoys = parseJsonSafe(map.npc_convoys_json, null);
  const npcConvoys = Array.isArray(rawConvoys)
    ? rawConvoys.filter((c) => c && c.system_id && (!c.expires_unix || Number(c.expires_unix) > now))
    : [];
  const rawCommMult = parseJsonSafe(map.commodity_multipliers_json, {});
  const commMult = rawCommMult && typeof rawCommMult === "object" && !Array.isArray(rawCommMult) ? rawCommMult : {};
  const rawRecentKills = parseJsonSafe(map.recent_kragor_kills_json, []);
  const recentKragorKills = Array.isArray(rawRecentKills)
    ? rawRecentKills.filter((k) => k && k.system_id && now - (Number(k.ts) || 0) <= 1200)
    : [];
  return {
    model: map.model || DEFAULT_UNIVERSEA_MODEL,
    system_prompt: String(map.system_prompt || "").trim(),
    daily_system_limit: Math.max(1, Math.min(20, parseInt(map.daily_system_limit || "2", 10) || 2)),
    auto_approve_systems: map.auto_approve_systems === "1",
    price_multiplier: Math.max(0.5, Math.min(2.5, parseFloat(map.price_multiplier || "1.0") || 1.0)),
    reward_multiplier: Math.max(0.5, Math.min(3.0, parseFloat(map.reward_multiplier || "1.0") || 1.0)),
    repair_multiplier: Math.max(0.5, Math.min(2.5, parseFloat(map.repair_multiplier || "1.0") || 1.0)),
    commodity_multipliers: commMult,
    active_hazards: activeHazards,
    kragor_zones: kragorZones,
    npc_convoys: npcConvoys,
    recent_kragor_kills: recentKragorKills,
    active_event: parseJsonSafe(map.active_event_json, null),
    last_cron_unix: parseInt(map.last_cron_unix || "0", 10) || 0,
  };
}

export async function setUniverseaConfig(db, updates) {
  for (const [k, v] of Object.entries(updates)) {
    if (v === undefined) continue;
    await db.prepare("INSERT OR REPLACE INTO universea_config (key, value) VALUES (?1, ?2)")
      .bind(k, String(v)).run();
  }
}

// Store per-system sky metadata on the primary star, alongside localized lore.
const SKY_TYPES = ["clear", "nebula", "aurora", "comet", "meteor_shower"];
const AURORA_WORLDS = new Set(["hot_jupiter", "terran", "ocean_world", "jungle_super", "savanna_steppe", "biolum_world", "eyeball_locked", "gas_giant_blue", "gas_giant_gold", "gas_giant_crimson", "gas_giant_emerald"]);
const METEOR_WORLDS = new Set([...AURORA_WORLDS, "iron_rust", "venusian_haze", "desert_dune", "methane_tundra"]);
function skyType(value, id, bodies) {
  const supports = types => bodies.some(b => b?.kind === "planet" && types.has(b.planet_type));
  // Stable for pre-existing discoveries and offline model fallbacks.
  let hash = 2166136261;
  for (const c of id) hash = Math.imul(hash ^ c.charCodeAt(0), 16777619);
  const choice = SKY_TYPES.includes(value) ? value : SKY_TYPES[(hash >>> 0) % SKY_TYPES.length];
  if (choice === "aurora" && !supports(AURORA_WORLDS)) return "clear";
  if (choice === "meteor_shower" && !supports(METEOR_WORLDS)) return "clear";
  return choice;
}

const VALID_CONSTRUCTION_COMMODITIES = ["metal", "teknoloji", "yakit_hucresi", "cevher", "tibbi", "gida"];

function makePrng(seedStr) {
  let h = 2166136261;
  const str = String(seedStr || "warpbound");
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  let a = h >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function computeFoundersList(contributionsObj, totalRequiredTons, maxPerkPct) {
  const cap = Math.max(0.05, Math.min(0.30, Number(maxPerkPct) || 0.25));
  const contrib = contributionsObj && typeof contributionsObj === "object" ? contributionsObj : {};
  const entries = Object.entries(contrib)
    .map(([pilot_name, tons]) => [pilot_name, Math.max(0, Number(tons) || 0)])
    .filter(([pilot_name, tons]) => Boolean(pilot_name) && tons > 0);
  const deliveredTotal = entries.reduce((a, [, t]) => a + t, 0);
  const reqTotal = Math.max(0, Number(totalRequiredTons) || 0);
  const denom = Math.max(1, reqTotal, deliveredTotal);
  return entries
    .map(([pilot_name, tons]) => {
      const shareRatio = Math.min(1.0, tons / denom);
      const perkRatio = Math.min(0.30, shareRatio * cap);
      return {
        pilot_name,
        tons,
        share_pct: Number((shareRatio * 100).toFixed(1)),
        perk_pct: Number((perkRatio * 100).toFixed(1)),
        perk_ratio: Number(perkRatio.toFixed(6)),
      };
    })
    .sort((a, b) => (b.tons - a.tons) || a.pilot_name.localeCompare(b.pilot_name));
}

function sanitizeProjectRequirements(rawReq, seedOffset = 0) {
  const cleaned = {};
  if (rawReq && typeof rawReq === "object" && !Array.isArray(rawReq)) {
    for (const [k, v] of Object.entries(rawReq)) {
      if (!VALID_CONSTRUCTION_COMMODITIES.includes(k)) continue;
      const tons = Math.max(20, Math.min(100, Math.round(Number(v) || 0)));
      if (tons >= 20) cleaned[k] = tons;
      if (Object.keys(cleaned).length >= 3) break;
    }
  }
  const fallbackTemplates = [
    { metal: 65, teknoloji: 40, yakit_hucresi: 35 },
    { metal: 75, cevher: 55, tibbi: 30 },
    { teknoloji: 50, metal: 60, gida: 40 },
  ];
  if (Object.keys(cleaned).length < 2) {
    return { ...fallbackTemplates[Math.abs(seedOffset) % fallbackTemplates.length] };
  }
  let total = Object.values(cleaned).reduce((a, b) => a + b, 0);
  if (total < 90) {
    const keys = Object.keys(cleaned);
    let idx = 0;
    while (total < 90 && idx < 12) {
      const k = keys[idx % keys.length];
      if (cleaned[k] < 100) {
        const add = Math.min(100 - cleaned[k], 90 - total);
        cleaned[k] += add;
        total += add;
      }
      idx++;
    }
  } else if (total > 210) {
    const scale = 210 / total;
    for (const k of Object.keys(cleaned)) {
      cleaned[k] = Math.max(20, Math.round(cleaned[k] * scale));
    }
  }
  return cleaned;
}

export async function loadDynamicUniverse(db, baseWorld) {
  const [sysRes, stRes, projRes] = await Promise.all([
    db.prepare("SELECT * FROM dynamic_systems ORDER BY discovered_unix ASC").all().catch(() => ({ results: [] })),
    db.prepare("SELECT * FROM dynamic_stations ORDER BY created_unix ASC").all().catch(() => ({ results: [] })),
    db.prepare("SELECT * FROM station_projects ORDER BY created_unix ASC").all().catch(() => ({ results: [] })),
  ]);

  const allSystems = { ...baseWorld.SYSTEMS };
  const allStations = { ...baseWorld.STATIONS };
  const allBodies = { ...baseWorld.BODIES };

  const dynamicSystems = [];
  for (const row of sysRes.results || []) {
    const bodies = parseJsonSafe(row.bodies_json, []);
    const stations = parseJsonSafe(row.stations_json, []);
    const starMeta = bodies.find((b) => b && b.kind === "star") || {};
    const ds = {
      id: row.id,
      name: row.name,
      name_en: starMeta.system_name_en || row.name,
      subtitle: row.subtitle || "Universea Keşif Sistemi",
      subtitle_en: starMeta.system_subtitle_en || row.subtitle || "Universea Frontier System",
      lore: row.lore || "",
      lore_en: starMeta.system_lore_en || row.lore || "",
      map_x: Number(row.map_x) || 28,
      map_y: Number(row.map_y) || 0,
      sky_type: skyType(starMeta.sky_type, row.id, bodies),
      sun_color: row.sun_color || "#ffdca8",
      parent_system_id: row.parent_system_id,
      lane_id: row.lane_id,
      distance_ly: Number(row.distance_ly) || 8.5,
      discovered_by: row.discovered_by || "Universea",
      discovered_unix: row.discovered_unix || 0,
      bodies,
      stations,
    };
    dynamicSystems.push(ds);
    allSystems[ds.id] = { id: ds.id, name: ds.name, coords: [ds.map_x, ds.map_y], dynamic: true };
    for (const b of bodies) {
      if (b && b.id) {
        allBodies[b.id] = {
          id: b.id,
          name: b.name || b.id,
          name_en: b.name_en || b.name || b.id,
          system_id: ds.id,
          pos: Array.isArray(b.pos) && b.pos.length === 3 ? b.pos : [0, 0, 12000],
          radius: Number(b.radius) || 2000,
          reward: Number(b.reward) || 450,
          kind: b.kind === "anomaly" || b.kind === "route" ? "route" : "body",
          planet_type: b.planet_type || null,
          lane_id: b.lane_id || null,
          frontier_discovery: Boolean(b.frontier_discovery || b.kind === "anomaly" || b.kind === "route"),
          namable: Boolean(b.namable),
          named_by: b.named_by || null,
          suggested_name: b.suggested_name || null,
          suggested_name_en: b.suggested_name_en || null,
        };
      }
    }
    for (const st of stations) {
      if (st && st.id) {
        allStations[st.id] = {
          id: st.id,
          name: st.name || st.id,
          system_id: ds.id,
          kind: st.kind || "outpost",
          pos: Array.isArray(st.pos) && st.pos.length === 3 ? st.pos : [0, 0, 2400],
          radius: Number(st.radius) || 220,
          dock_r: Number(st.dock_r) || 580,
          fuel_price: Number(st.fuel_price) || 2.1,
          has_shipyard: Boolean(st.has_shipyard),
          has_research: Boolean(st.has_research),
        };
      }
    }
  }

  const dynamicStations = [];
  for (const row of stRes.results || []) {
    const st = {
      id: row.id,
      system_id: row.system_id,
      name: row.name,
      kind: row.kind || "outpost",
      pos: [Number(row.pos_x) || 2600, Number(row.pos_y) || 120, Number(row.pos_z) || 3800],
      radius: Number(row.radius) || 220,
      dock_r: Number(row.dock_r) || 580,
      fuel_price: Number(row.fuel_price) || 1.9,
      has_shipyard: Boolean(row.has_shipyard),
      has_research: Boolean(row.has_research),
      description: row.description || "",
    };
    dynamicStations.push(st);
    allStations[st.id] = st;
  }

  const stationProjects = [];
  for (const proj of projRes.results || []) {
    const requirements = parseJsonSafe(proj.requirements_json, {});
    const delivered = parseJsonSafe(proj.delivered_json, {});
    const contributions = parseJsonSafe(proj.contributions_json, {});
    const totalReq = Object.values(requirements).reduce((a, b) => a + (Math.max(0, Number(b) || 0)), 0);
    const maxPerkPct = Math.max(0.05, Math.min(0.30, Number(proj.max_perk_pct) || 0.25));
    const parsedFounders = parseJsonSafe(proj.founders_json, null);
    const founders = proj.status === "completed" && Array.isArray(parsedFounders)
      ? parsedFounders.map((f) => ({
        ...f,
        perk_ratio: Math.min(0.30, Math.max(0, Number(f.perk_ratio) || 0)),
        perk_pct: Math.min(30.0, Math.max(0, Number(f.perk_pct) || 0)),
      }))
      : computeFoundersList(contributions, totalReq, maxPerkPct);

    const projectEntry = {
      id: proj.id,
      system_id: proj.system_id,
      name: proj.name,
      name_en: proj.name_en || proj.name,
      kind: proj.kind || "outpost",
      pos: [Number(proj.pos_x) || 2600, Number(proj.pos_y) || 120, Number(proj.pos_z) || 3800],
      radius: Number(proj.radius) || 225,
      dock_r: Number(proj.dock_r) || 620,
      fuel_price: Number(proj.fuel_price) || 2.0,
      has_shipyard: Boolean(proj.has_shipyard),
      has_research: Boolean(proj.has_research),
      description: proj.description || "",
      requirements,
      delivered,
      contributions,
      max_perk_pct: maxPerkPct,
      status: proj.status || "active",
      founders,
      created_unix: Number(proj.created_unix) || 0,
      completed_unix: proj.completed_unix || null,
    };
    stationProjects.push(projectEntry);

    if (projectEntry.status === "completed") {
      if (allStations[proj.id]) {
        allStations[proj.id].founders = founders;
        allStations[proj.id].max_perk_pct = maxPerkPct;
        if (proj.name_en) allStations[proj.id].name_en = proj.name_en;
      }
      const dsMatch = dynamicStations.find((s) => s.id === proj.id);
      if (dsMatch) {
        dsMatch.founders = founders;
        dsMatch.max_perk_pct = maxPerkPct;
        if (proj.name_en) dsMatch.name_en = proj.name_en;
      }
    } else if (projectEntry.status === "active") {
      const rawName = String(proj.name || proj.id);
      const rawNameEn = String(proj.name_en || rawName);
      const siteObj = {
        id: proj.id,
        project_id: proj.id,
        system_id: proj.system_id,
        name: rawName.startsWith("🏗️") ? rawName : `🏗️ ${rawName}`,
        name_en: rawNameEn.startsWith("🏗️") ? rawNameEn : `🏗️ ${rawNameEn}`,
        kind: projectEntry.kind,
        pos: projectEntry.pos,
        radius: projectEntry.radius,
        dock_r: projectEntry.dock_r,
        fuel_price: projectEntry.fuel_price,
        has_shipyard: false,
        has_research: false,
        under_construction: true,
        description: projectEntry.description,
        requirements,
        delivered,
        founders,
        max_perk_pct: maxPerkPct,
      };
      dynamicStations.push(siteObj);
      allStations[proj.id] = siteObj;
    }
  }

  return { dynamicSystems, dynamicStations, stationProjects, allSystems, allStations, allBodies };
}

function fmtRelativeAge(tsUnix, now) {
  const diff = Math.max(0, now - (Number(tsUnix) || now));
  if (diff < 60) return "az önce";
  if (diff < 3600) return `${Math.floor(diff / 60)} dk önce`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} sa önce`;
  return `${Math.floor(diff / 86400)} gün önce`;
}

// Shared live galaxy memory injected into EVERY Universea LLM prompt:
// approved events/decisions, Universea-opened systems/stations, and pilots' active/completed/board missions.
export async function buildUniverseaLiveContext(db, baseWorld, worldIn = null, cfgIn = null) {
  const now = nowUnix();
  const cfg = cfgIn || await getUniverseaConfig(db);
  const world = worldIn || await loadDynamicUniverse(db, baseWorld);

  const [approvedRes, activePilotsRes, completedRes, boardRes] = await Promise.all([
    db.prepare(
      `SELECT kind, title, summary, payload_json, decided_unix, admin_note
       FROM universea_proposals
       WHERE status = 'approved'
       ORDER BY COALESCE(decided_unix, created_unix) DESC
       LIMIT 10`
    ).all().catch(() => ({ results: [] })),
    db.prepare(
      `SELECT pilot_name, system_id, docked_station_id, active_missions_json
       FROM pilots
       WHERE active_missions_json IS NOT NULL
         AND active_missions_json != '[]'
         AND active_missions_json != ''
       ORDER BY last_seen_unix DESC
       LIMIT 20`
    ).all().catch(() => ({ results: [] })),
    db.prepare(
      `SELECT pilot_name, title, kind, target_station_name, commodity_id, amount, reward, completed_unix
       FROM completed_missions
       ORDER BY completed_unix DESC
       LIMIT 15`
    ).all().catch(() => ({ results: [] })),
    db.prepare(
      `SELECT title, origin_station_id, target_station_id, commodity_id, amount, reward
       FROM board_missions
       ORDER BY updated_unix DESC
       LIMIT 10`
    ).all().catch(() => ({ results: [] })),
  ]);

  const lines = ["=== CANLI GALAKSİ HAFIZASI (UNIVERSEA BAĞLAMI) ==="];

  // 1. Active Galactic Event, Hazards & Economic Multipliers
  const ev = cfg.active_event;
  if (ev && ev.title && (!ev.expires_unix || ev.expires_unix > now)) {
    const remHrs = ev.expires_unix ? Math.max(0.1, (ev.expires_unix - now) / 3600).toFixed(1) : "?";
    lines.push(`Aktif Galaktik Olay: ${ev.title} (kalan ~${remHrs} sa) — ${ev.summary || ""}`);
  } else {
    lines.push("Aktif Galaktik Olay: Yok");
  }
  const commStr = Object.entries(cfg.commodity_multipliers || {})
    .map(([k, v]) => `${k}:${Number(v).toFixed(2)}x`)
    .join(", ");
  lines.push(
    `Aktif Ekonomi Çarpanları: fiyat=${cfg.price_multiplier.toFixed(2)}x, ödül=${cfg.reward_multiplier.toFixed(2)}x, tamir=${cfg.repair_multiplier.toFixed(2)}x${commStr ? ` | emtia: ${commStr}` : ""}`
  );
  if (cfg.active_hazards && cfg.active_hazards.length > 0) {
    lines.push(
      `Aktif Sektör Tehlikeleri: ${cfg.active_hazards
        .map((h) => `${h.system_id}: ${h.label || h.type} (${h.dps} hasar/sn)`)
        .join(" | ")}`
    );
  } else {
    lines.push("Aktif Sektör Tehlikeleri: Yok (tüm sektörler sakin)");
  }
  if (cfg.kragor_zones && cfg.kragor_zones.length > 0) {
    lines.push(
      `Aktif Kragor Akıncı Bölgeleri: ${cfg.kragor_zones
        .map((z) => `${z.system_id} (${z.count} gemi, ${z.hp} HP, ${z.bounty} GPL taban × ${cfg.reward_multiplier.toFixed(2)}x)`)
        .join(" | ")}`
    );
  } else {
    lines.push("Aktif Kragor Akıncı Bölgeleri: Yok (henüz Kragor akını konuşlandırılmadı)");
  }
  if (cfg.npc_convoys && cfg.npc_convoys.length > 0) {
    lines.push(
      `Aktif Universea NPC Ticaret Konvoyları: ${cfg.npc_convoys
        .map((c) => `${c.name} [${c.system_id}, ${c.ship_id}, ${c.commodity}]`)
        .join(" | ")}`
    );
  }
  const killCounts = {};
  for (const k of cfg.recent_kragor_kills || []) {
    if (now - (Number(k.ts) || 0) <= 900) {
      if (!killCounts[k.system_id]) killCounts[k.system_id] = { count: 0, pilots: new Set() };
      killCounts[k.system_id].count += 1;
      if (k.pilot) killCounts[k.system_id].pilots.add(k.pilot);
    }
  }
  const killHeat = Object.entries(killCounts).map(([sid, info]) => {
    const flag = info.count >= 3 ? " ⚠️ YOĞUN KAMP / AV BASKISI" : "";
    return `${sid}: ${info.count} imha (${Array.from(info.pilots).join(", ")})${flag}`;
  });
  lines.push(
    `Son 15 dk Kragor İmha Yoğunluğu (Kamp/Farm Isı Haritası): ${killHeat.length > 0 ? killHeat.join(" | ") : "Henüz imha yok"}`
  );

  // 1.5 Live System -> Station Topology (includes all base + Universea dynamic systems & stations!)
  const sysStationsMap = {};
  for (const st of Object.values(world.allStations || {})) {
    if (!sysStationsMap[st.system_id]) sysStationsMap[st.system_id] = [];
    sysStationsMap[st.system_id].push(`${st.name} [${st.id}]`);
  }
  const topologyLines = Object.values(world.allSystems || {}).map((s) => {
    const sts = sysStationsMap[s.id] || [];
    return `${s.name} [${s.id}]: ${sts.length > 0 ? sts.join(", ") : "istasyon yok"}`;
  });
  lines.push(`Sistem → İstasyon Haritası (her istasyonu mutlaka kendi sistem adıyla an): ${topologyLines.join(" | ")}`);

  // 2. Approved Events & Council Decisions
  const approved = approvedRes.results || [];
  if (approved.length > 0) {
    lines.push("Onaylanan Son Olaylar & Konsey Kararları:");
    for (const pr of approved) {
      const p = parseJsonSafe(pr.payload_json, {});
      const details = [];
      if (p.commodity_shock?.commodity_id) {
        details.push(`stok şoku: ${p.commodity_shock.commodity_id} ${p.commodity_shock.stock_delta > 0 ? "+" : ""}${p.commodity_shock.stock_delta}`);
      }
      if (typeof p.reward_multiplier === "number") details.push(`ödül çarpanı: ${p.reward_multiplier}x`);
      if (typeof p.price_multiplier === "number") details.push(`fiyat çarpanı: ${p.price_multiplier}x`);
      if (p.duration_hours) details.push(`süre: ${p.duration_hours} sa`);
      const detailStr = details.length ? ` [${details.join(", ")}]` : "";
      const ago = fmtRelativeAge(pr.decided_unix, now);
      lines.push(`- [${pr.kind}] ${pr.title} (${ago})${detailStr}: ${String(pr.summary || "").slice(0, 140)}`);
    }
  } else {
    lines.push("Onaylanan Son Olaylar & Konsey Kararları: Henüz onaylanan kayıt yok.");
  }

  // 3. Systems & Stations Opened by Universea
  if (world.dynamicSystems.length > 0) {
    lines.push("Universea'nın Açtığı Yıldız Sistemleri:");
    for (const ds of world.dynamicSystems) {
      const stNames = (ds.stations || []).map((s) => s.name).filter(Boolean).join(", ") || "istasyon yok";
      const ago = ds.discovered_unix ? `, ${fmtRelativeAge(ds.discovered_unix, now)}` : "";
      lines.push(`- ${ds.name} (${ds.id}) — bağlı sistem: ${ds.parent_system_id}, mesafe: ${ds.distance_ly} LY, kaşif: ${ds.discovered_by}${ago}, istasyonlar: ${stNames}`);
    }
  } else {
    lines.push("Universea'nın Açtığı Yıldız Sistemleri: Henüz yeni sistem açılmadı (temel 4 sistem aktif).");
  }

  if (world.dynamicStations.length > 0) {
    lines.push(
      `Universea'nın Ek İstasyonları & Şantiyeleri: ${world.dynamicStations
        .map((st) => `${st.name} (${st.system_id}, ${st.kind}${st.under_construction ? ", İNŞAAT HALİNDE" : ""})`)
        .join(", ")}`
    );
  }

  // 4. Pilots' Active (Taken) Missions
  const activeMissionLines = [];
  for (const row of activePilotsRes.results || []) {
    const ms = parseJsonSafe(row.active_missions_json, []);
    if (!Array.isArray(ms)) continue;
    for (const m of ms) {
      if (!m || !m.title) continue;
      const remMin = typeof m.time_remaining === "number" ? `${Math.max(0, Math.ceil(m.time_remaining / 60))} dk` : "?";
      const target = m.target_station_name || m.target_station_id || "?";
      const comm = m.commodity || m.commodity_id || "?";
      activeMissionLines.push(
        `- ${row.pilot_name} (${row.system_id}): "${m.title}" → ${target} (${m.amount || "?"}t ${comm}, ${m.reward || "?"} GPL, kalan ${remMin})`
      );
      if (activeMissionLines.length >= 15) break;
    }
    if (activeMissionLines.length >= 15) break;
  }
  if (activeMissionLines.length > 0) {
    lines.push("Pilotların Aldığı (Devam Eden) Görevler:");
    lines.push(...activeMissionLines);
  } else {
    lines.push("Pilotların Aldığı (Devam Eden) Görevler: Şu an aktif görev yok.");
  }

  // 5. Pilots' Completed Missions
  const completed = completedRes.results || [];
  if (completed.length > 0) {
    lines.push("Pilotların Bitirdiği Son Görevler:");
    for (const cm of completed) {
      const ago = fmtRelativeAge(cm.completed_unix, now);
      lines.push(
        `- ${cm.pilot_name}: "${cm.title}" → ${cm.target_station_name} (${cm.amount}t ${cm.commodity_id}, +${cm.reward} GPL, ${ago})`
      );
    }
  } else {
    lines.push("Pilotların Bitirdiği Son Görevler: Henüz tamamlanan görev yok.");
  }

  // 6. Current Open Board Missions (to avoid duplicates)
  const board = boardRes.results || [];
  if (board.length > 0) {
    lines.push(
      `Panodaki Mevcut Açık Görevler (${board.length}): ${board
        .map((b) => `"${b.title}" (${b.origin_station_id}→${b.target_station_id}, ${b.amount}t ${b.commodity_id})`)
        .join(" | ")}`
    );
  }

  lines.push("=== CANLI GALAKSİ HAFIZASI SONU ===");
  return lines.join("\n");
}

export async function callOpenRouter(env, db, { trigger, systemPrompt, userPrompt, model, timeoutMs = 22000 }) {
  const now = nowUnix();
  const apiKey = env && env.OPENROUTER_API_KEY ? String(env.OPENROUTER_API_KEY).trim() : "";
  if (!apiKey) {
    await db.prepare(
      "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,0,?5,?6)"
    ).bind(trigger, model, userPrompt.slice(0, 240), "fallback_used", "OPENROUTER_API_KEY not configured", now).run().catch(() => {});
    return { ok: false, fallback: true, error: "OPENROUTER_API_KEY tanımlı değil (yerel yedek üretici kullanıldı)." };
  }
  const sysPrompt = String(systemPrompt || "").trim();
  if (!sysPrompt) {
    await db.prepare(
      "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,0,?5,?6)"
    ).bind(trigger, model, userPrompt.slice(0, 240), "fallback_used", "system_prompt missing in DB (universea_config)", now).run().catch(() => {});
    return { ok: false, fallback: true, error: "system_prompt veritabanında (universea_config) tanımlı değil (yerel yedek üretici kullanıldı)." };
  }

  try {
    const res = await fetch("https://openrouter.ai/api/v1/chat/completions", {
      method: "POST",
      signal: AbortSignal.timeout(timeoutMs),
      headers: {
        "Content-Type": "application/json",
        "Authorization": `Bearer ${apiKey}`,
        "HTTP-Referer": "https://warpbound.newkipsoftware.workers.dev",
        "X-Title": "WARPBOUND - Universea AI Director",
      },
      body: JSON.stringify({
        model,
        temperature: 0.85,
        response_format: { type: "json_object" },
        messages: [
          { role: "system", content: systemPrompt },
          { role: "user", content: userPrompt },
        ],
      }),
    });
    const rawText = await res.text();
    if (!res.ok) {
      const errMsg = `OpenRouter HTTP ${res.status}: ${rawText.slice(0, 240)}`;
      await db.prepare(
        "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,0,?5,?6)"
      ).bind(trigger, model, userPrompt.slice(0, 240), "", errMsg, now).run().catch(() => {});
      return { ok: false, fallback: true, error: errMsg };
    }
    const parsedResp = parseJsonSafe(rawText, null);
    const content = parsedResp?.choices?.[0]?.message?.content || "";
    const json = extractJsonObject(content);
    if (!json) {
      const errMsg = `OpenRouter geçersiz JSON döndürdü: ${content.slice(0, 200)}`;
      await db.prepare(
        "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,0,?5,?6)"
      ).bind(trigger, model, userPrompt.slice(0, 240), "", errMsg, now).run().catch(() => {});
      return { ok: false, fallback: true, error: errMsg };
    }
    await db.prepare(
      "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,1,'',?5)"
    ).bind(trigger, model, userPrompt.slice(0, 240), JSON.stringify(json).slice(0, 320), now).run().catch(() => {});
    return { ok: true, data: json };
  } catch (err) {
    const errMsg = String(err && err.message ? err.message : err);
    await db.prepare(
      "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,0,?5,?6)"
    ).bind(trigger, model, userPrompt.slice(0, 240), "", errMsg.slice(0, 240), now).run().catch(() => {});
    return { ok: false, fallback: true, error: errMsg };
  }
}

// --- 1. Autonomous Mission Generation ---
export async function generateAutonomousMissions(env, db, baseWorld, trigger = "auto_missions") {
  const cfg = await getUniverseaConfig(db);
  const world = await loadDynamicUniverse(db, baseWorld);
  const liveContext = await buildUniverseaLiveContext(db, baseWorld, world, cfg);
  const stationsList = Object.values(world.allStations).filter((s) => !s.under_construction);
  const commodityIds = Object.keys(baseWorld.COMMODITIES);

  const userPrompt = `Mevcut istasyonlar: ${stationsList.map((s) => `${s.id} (${s.name}, sistem: ${s.system_id})`).join(", ")}.
Ödül çarpanı: ${cfg.reward_multiplier}.

${liveContext}

Yukarıdaki onaylanan olayları, açılan sistemleri ve pilotların aktif/tamamlanan görevlerini dikkate alarak (panodaki mevcut görevleri tekrar etmeden) 3 adet yeni ticaret/kurye görevi üret. Her görevin origin_station_id ve target_station_id değerleri FARKLI ve yukarıdaki istasyonlardan olsun.
JSON formatı:
{
  "missions": [
    {
      "title": "Kısa atmosferik görev başlığı",
      "kind": "kurye" | "nakliye",
      "origin_station_id": "...",
      "target_station_id": "...",
      "commodity_id": "cevher|metal|gida|teknoloji|yakit_hucresi|tibbi",
      "amount": 3-12,
      "reward": 550-2400,
      "time_remaining": 900-1800,
      "cargo_provided": true | false
    }
  ]
}`;

  const ai = await callOpenRouter(env, db, {
    trigger,
    systemPrompt: cfg.system_prompt,
    userPrompt,
    model: cfg.model,
  });

  let candidates = ai.ok && Array.isArray(ai.data?.missions) ? ai.data.missions : [];

  // Deterministic procedural fallback if AI unavailable or returned empty
  if (candidates.length === 0 && stationsList.length >= 2) {
    const seed = nowUnix();
    for (let i = 0; i < 3; i++) {
      const orig = stationsList[(seed + i) % stationsList.length];
      const targ = stationsList[(seed + i + 1 + (i % (stationsList.length - 1))) % stationsList.length];
      if (orig.id === targ.id) continue;
      const cid = commodityIds[(seed + i * 2) % commodityIds.length];
      const cname = baseWorld.COMMODITIES[cid].name;
      const isCourier = i % 2 === 0;
      const amount = isCourier ? 3 + (i % 4) : 6 + (i % 5);
      const reward = Math.round((isCourier ? 780 : 1240) * cfg.reward_multiplier);
      candidates.push({
        title: `${targ.name} — ${isCourier ? "Acil " : ""}${cname} ${isCourier ? "Kuryesi" : "Nakliyesi"}`,
        kind: isCourier ? "kurye" : "nakliye",
        origin_station_id: orig.id,
        target_station_id: targ.id,
        commodity_id: cid,
        amount,
        reward,
        time_remaining: isCourier ? 1100 : 1600,
        cargo_provided: isCourier,
      });
    }
  }

  const now = nowUnix();
  const inserted = [];
  for (let i = 0; i < candidates.length && inserted.length < 4; i++) {
    const m = candidates[i];
    const orig = world.allStations[m.origin_station_id];
    const targ = world.allStations[m.target_station_id];
    const cid = baseWorld.COMMODITIES[m.commodity_id] ? m.commodity_id : "gida";
    if (!orig || !targ || orig.id === targ.id || orig.under_construction || targ.under_construction) continue;
    const mid = `uni_m_${now}_${i}_${Math.floor(Math.random() * 999)}`;
    const kind = m.kind === "nakliye" ? "nakliye" : "kurye";
    const amount = Math.max(2, Math.min(18, Math.round(Number(m.amount) || 5)));
    const reward = Math.max(350, Math.min(4500, Math.round((Number(m.reward) || 950) * cfg.reward_multiplier)));
    const timeRem = Math.max(600, Math.min(2400, Math.round(Number(m.time_remaining) || 1200)));
    const cargoProvided = m.cargo_provided ? 1 : 0;
    const title = String(m.title || `${targ.name} — ${baseWorld.COMMODITIES[cid].name} Görevi`).slice(0, 96);

    await db.prepare(
      `INSERT OR IGNORE INTO board_missions
       (id,title,kind,origin_station_id,target_station_id,target_system_id,target_station_name,commodity_id,amount,reward,time_remaining,cargo_provided,updated_unix)
       VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)`
    ).bind(mid, title, kind, orig.id, targ.id, targ.system_id, targ.name, cid, amount, reward, timeRem, cargoProvided, now).run();
    inserted.push({ id: mid, title, target: targ.name, reward });
  }

  return { ok: true, used_ai: Boolean(ai.ok), count: inserted.length, missions: inserted, error: ai.error || null };
}

// --- 2. Frontier Anomaly Discovery -> New Star System Proposal ---
export async function handleFrontierDiscovery(env, db, baseWorld, { pilotName, parentSystemId, anomalyId, force = false }) {
  const cfg = await getUniverseaConfig(db);
  const world = await loadDynamicUniverse(db, baseWorld);
  const parentSys = world.allSystems[parentSystemId] || world.allSystems.karanlik_kusak;
  const now = nowUnix();

  // Atomic per-parent D1 lock to prevent duplicate systems from rapid/concurrent clicks while LLM runs
  const lockKey = `frontier_lock:${parentSys.id}`;
  await db.prepare("DELETE FROM universea_config WHERE key = ?1 AND CAST(value AS INTEGER) < ?2")
    .bind(lockKey, now - 30).run().catch(() => {});
  const lockRes = await db.prepare("INSERT OR IGNORE INTO universea_config (key, value) VALUES (?1, ?2)")
    .bind(lockKey, String(now)).run().catch(() => ({ meta: { changes: 0 } }));
  if (!lockRes?.meta?.changes) {
    return { ok: false, skipped: true, reason: "Bu sınır sinyali şu an Universea tarafından çözümleniyor, lütfen birkaç saniye bekleyin." };
  }

  try {
    if (!force) {
      // Rate-limit: count dynamic systems + pending new_system proposals in last 24h
      const since = now - 86400;
      const [sysCnt, propCnt, dupProp, existingChild] = await Promise.all([
        db.prepare("SELECT COUNT(*) as c FROM dynamic_systems WHERE discovered_unix >= ?1").bind(since).first().catch(() => ({ c: 0 })),
        db.prepare("SELECT COUNT(*) as c FROM universea_proposals WHERE kind = 'new_system' AND status = 'pending' AND created_unix >= ?1").bind(since).first().catch(() => ({ c: 0 })),
        db.prepare("SELECT id FROM universea_proposals WHERE kind = 'new_system' AND status = 'pending' AND payload_json LIKE ?1 LIMIT 1")
          .bind(`%"parent_system_id":"${parentSys.id}"%`).first().catch(() => null),
        db.prepare("SELECT id, name FROM dynamic_systems WHERE parent_system_id = ?1 LIMIT 1")
          .bind(parentSys.id).first().catch(() => null),
      ]);
      if (existingChild) {
        return { ok: false, skipped: true, already_discovered: true, reason: `Bu sınır bölgesinden "${existingChild.name}" sistemi zaten keşfedilmiş. Yeni keşif için daha uzak sistemlerdeki sınır sinyallerini çözün!` };
      }
      if (dupProp) {
        return { ok: false, skipped: true, reason: "Bu sınır bölgesi için bekleyen bir sistem keşif taslağı zaten Konsey onayında." };
      }
      if ((sysCnt?.c || 0) + (propCnt?.c || 0) >= cfg.daily_system_limit) {
        return { ok: false, skipped: true, reason: `Günlük yeni sistem keşif limiti (${cfg.daily_system_limit}) doldu. Yarın yeni warp izleri çözümlenebilir.` };
      }
    }

    // Place new system along a realistic logarithmic galactic spiral arm wrapping smoothly around the core (0, 0)
    const existingCoords = Object.values(world.allSystems).map((s) => s.coords);
    const parentR = Math.max(8.0, Math.hypot(parentSys.coords[0], parentSys.coords[1]));
    const parentTheta = Math.atan2(parentSys.coords[1], parentSys.coords[0]);
    const targetHop = 9.0; // stays cleanly within 8.2–9.8 LY warpable hop range
    const radialStep = 3.4; // gentle outward expansion per step -> logarithmic spiral arm
    const arcStep = Math.sqrt(Math.max(16, targetHop * targetHop - radialStep * radialStep));
    const baseNextR = parentR + radialStep;
    const baseDeltaTheta = arcStep / Math.max(12.0, (parentR + baseNextR) * 0.5);

    let chosenX = Number((baseNextR * Math.cos(parentTheta + baseDeltaTheta)).toFixed(1));
    let chosenY = Number((baseNextR * Math.sin(parentTheta + baseDeltaTheta)).toFixed(1));
    for (let attempt = 0; attempt < 12; attempt++) {
      const rOff = attempt === 0 ? 0 : (attempt % 2 === 0 ? 1 : -1) * Math.ceil(attempt / 2) * 1.1;
      const thOff = attempt === 0 ? 0 : (attempt % 2 === 1 ? 1 : -1) * Math.ceil(attempt / 2) * 0.08;
      const candR = Math.max(parentR + 1.5, baseNextR + rOff);
      const candTheta = parentTheta + baseDeltaTheta + thOff;
      const tx = Number((candR * Math.cos(candTheta)).toFixed(1));
      const ty = Number((candR * Math.sin(candTheta)).toFixed(1));
      const hop = Math.hypot(tx - parentSys.coords[0], ty - parentSys.coords[1]);
      const tooClose = existingCoords.some((c) => Math.hypot(c[0] - tx, c[1] - ty) < 5.6);
      if (!tooClose && hop >= 7.6 && hop <= 10.4) {
        chosenX = tx;
        chosenY = ty;
        break;
      }
    }
    const distLy = Number(Math.hypot(chosenX - parentSys.coords[0], chosenY - parentSys.coords[1]).toFixed(1));

  const archetypes = baseWorld.PLANET_ARCHETYPES || [];
  const archetypeMap = Object.fromEntries(archetypes.map((a) => [a.id, a]));
  const stationKinds = baseWorld.STATION_ARCHETYPES || ["hub", "refinery", "research", "outpost", "mining", "shipyard"];
  const liveContext = await buildUniverseaLiveContext(db, baseWorld, world, cfg);

  const userPrompt = `Pilot "${pilotName}", "${parentSys.name}" (${parentSys.id}) sistemindeki sınır warp anomalisini (${anomalyId || "frontier"}) tarayıp teslim etti!
Mevcut sistemler: ${Object.values(world.allSystems).map((s) => s.name).join(", ")}.

${liveContext}

Bu keşif için mevcut galaksi tarihiyle tutarlı (önceki açılan sistem isimlerini tekrar etmeyen) ve KESİN ASTROFİZİK KURALLARINA UYGUN yeni bir yıldız sistemi tasarla!
KURALLAR:
1. Her gezegen AYRI, BENZERSİZ bir yörüngede yer alır (asla aynı yörüngede 2 gezegen olmaz; gezegenler tek bir hat üzerinde dizilmez, 360 derece doğal yörünge yayılımı olur).
2. Sistem sıralaması termal fizikle uyumludur ve "zone" alanı aşağıdaki bölgelerden biri olmalıdır:
   - "inner" (İç Sıcak Bölge): lava_world, scorched_rock, sulfur_volcanic, venusian_haze, hot_jupiter
   - "habitable" (Yaşanabilir Bölge): terran, ocean_world, desert_dune, jungle_super, savanna_steppe, iron_rust, biolum_world, eyeball_locked
   - ORTA BÖLGE (Donma Çizgisi): Daima iç kayalık gezegenlerle dış gaz devleri arasında bir Asteroit Kuşağı bulunur!
   - "outer" (Dış Gaz Devleri & Buzul Sınırı): gas_giant_blue, gas_giant_gold, gas_giant_crimson, gas_giant_emerald, ice_world, methane_tundra
   - "deep_space" (Uzak Dış Sınır / Kuiper Derin Uzay Bölgesi): En az 1–2 adet çok uzak (85.000–150.000 m) gizemli dış sınır dünyası (ice_world, methane_tundra, gas_giant_blue, iron_rust vb.) tasarla!
3. İkili Yıldız Sistemi ("is_binary": true) tasarlayabilirsin (ör. G+K veya B+M çifti); gezegenler bu ikili yıldızın ortak kütle merkezi etrafında geniş yörüngelerde döner.
4. Yeni sistem HAZIR İSTASYONLA AÇILMAZ. Yalnızca ölçülen ikmal açığı varsa kullanılacak şantiye taslağını "station_project" alanına yaz:
   - Tip (${stationKinds.join(", ")}) ve hedef yörünge seç ("planet" veya "belt").
   - "requirements": 2-3 emtia seç (metal, teknoloji, yakit_hucresi, cevher, tibbi, gida) ve toplamı 90–210 ton arasında olsun (her biri 20–100 ton).
   - "max_perk_pct": 0.15 ile 0.30 arasında kurucu ortaklık maksimum ayrıcalık oranı seç (asla 0.30'u geçmez).
5. 4 ile 7 arasında gezegen seç ("inner", "habitable", "outer" ve mutlaka 1–2 adet "deep_space" dahil). Her isim ve açıklama hem Türkçe hem İngilizce ("_en") olsun!
6. Sistemin hikâyesine uygun tek bir görsel gök olayı seç: clear (sakin yıldızlar), nebula (gaz ve toz), aurora (yalnızca manyetik alanlı gezegenlerin üst atmosferinde kutup ışıkları), comet (kuyruğu ana yıldızdan uzağa yönelen kuyruklu yıldız) veya meteor_shower (uzayda ışıksız meteoroitler, atmosferde meteor izleri). Aurora için şu türlerden en az biri gerekli: ${[...AURORA_WORLDS].join(", ")}. Meteor için atmosferli bir gezegen gerekli: ${[...METEOR_WORLDS].join(", ")}. Yıldız rüzgârlarını görünür ışık olarak betimleme. Sakin gökyüzü de geçerli bir seçimdir. Yakın keşiflerdeki seçimleri çeşitlendir: ${world.dynamicSystems.slice(-5).map(s => s.sky_type).join(", ") || "yok"}. Bu seçim hasar vermez.

JSON formatı:
{
  "name": "Türkçe Sistem Adı (ör. Aurelia Sürgünü)",
  "name_en": "English System Name (e.g. Aurelia Drift)",
  "subtitle": "Türkçe kısa alt başlık",
  "subtitle_en": "English short subtitle",
  "lore": "Türkçe 2 cümlelik galaktik hikaye",
  "lore_en": "English 2-sentence galactic lore",
  "is_binary": true | false,
  "star_class": "G" | "K" | "M" | "A" | "B",
  "sun_name": "Türkçe birincil yıldız adı",
  "sun_name_en": "English primary star name",
  "sun_color": "#hexrenk",
  "sky_type": ${SKY_TYPES.map(t => JSON.stringify(t)).join(" | ")},
  "companion_star_class": "K" | "M" | "G" | null,
  "companion_sun_name": "İkili sistemse Türkçe ikinci yıldız adı, değilse null",
  "companion_sun_name_en": "English companion star name or null",
  "belt_name": "Orta asteroit kuşağı Türkçe adı",
  "belt_name_en": "Mid-system asteroid belt English name",
  "planets": [
    {
      "name": "Türkçe gezegen adı önerisi",
      "name_en": "English planet name suggestion",
      "zone": "inner" | "habitable" | "outer" | "deep_space",
      "planet_type": "yukarıdaki 20 tipten biri",
      "has_rings": true | false,
      "moon_name": "Opsiyonel Türkçe uydu adı önerisi veya null",
      "moon_name_en": "Optional English moon name suggestion or null",
      "description": "Türkçe 1 cümlelik açıklama"
    }
  ],
  "station_project": {
    "name": "Türkçe istasyon şantiyesi adı",
    "name_en": "English station project name",
    "kind": "hub|refinery|research|outpost|mining|shipyard",
    "orbit_target": "planet" | "belt",
    "orbit_planet_index": 0,
    "has_shipyard": true | false,
    "has_research": true | false,
    "description": "Türkçe 1 cümlelik açıklama",
    "max_perk_pct": 0.25,
    "requirements": { "metal": 65, "teknoloji": 40, "yakit_hucresi": 35 }
  },
  "reasoning": "Universea'nın bu sistemi neden bu yıldız/gezegen/kuşak/şantiye düzeniyle tasarladığına dair 1 cümlelik admin notu"
}`;

  const ai = await callOpenRouter(env, db, {
    trigger: "frontier_discovery",
    systemPrompt: cfg.system_prompt,
    userPrompt,
    model: cfg.model,
  });

  const d = ai.ok && ai.data ? ai.data : {};
  const fallbackPairs = [
    ["Aurelia Sürgünü", "Aurelia Drift"],
    ["Vega Kalıntısı", "Vega Remnant"],
    ["Kızıl Nebula", "Crimson Nebula"],
    ["Nyx Çukuru", "Nyx Hollow"],
    ["Siren Boğazı", "Siren Strait"],
    ["Orion Eşiği", "Orion Threshold"],
  ];
  const fbPair = fallbackPairs[existingCoords.length % fallbackPairs.length];
  const sysName = String(d.name || fbPair[0]).slice(0, 48);
  const sysNameEn = String(d.name_en || fbPair[1]).slice(0, 48);
  let sysId = slugify(sysName);
  if (world.allSystems[sysId]) sysId = `${sysId}_${now % 1000}`;

  const laneId = `${parentSys.id}_${sysId}`;
  const starTable = {
    M: { color: "#ff8c52", radius: 3200, lumScale: 0.90 },
    K: { color: "#ffbe73", radius: 3700, lumScale: 0.96 },
    G: { color: "#ffe6a3", radius: 4200, lumScale: 1.00 },
    A: { color: "#dceeff", radius: 4500, lumScale: 1.07 },
    B: { color: "#a8d4ff", radius: 4900, lumScale: 1.14 },
  };
  const starClass = starTable[d.star_class] ? d.star_class : "G";
  const starSpecs = starTable[starClass];
  const sunColor = /^#[0-9a-f]{6}$/i.test(d.sun_color || "") ? d.sun_color : starSpecs.color;
  const isBinary = d.is_binary !== undefined ? Boolean(d.is_binary) : (existingCoords.length % 3 === 1);
  const barycenter = [0, 0, -28000];

  // Build physically ordered planet list (4–7 planets, Inner -> Habitable -> Outer -> Cryo -> Deep Space)
  let rawPlanets = Array.isArray(d.planets) && d.planets.length >= 2 ? d.planets.slice(0, 7) : null;
  if (!rawPlanets) {
    const seed = existingCoords.length + (now % 7);
    const innerPool = ["lava_world", "scorched_rock", "sulfur_volcanic", "venusian_haze"];
    const habPool = ["terran", "ocean_world", "desert_dune", "jungle_super", "savanna_steppe", "biolum_world", "eyeball_locked"];
    const outerPool = ["gas_giant_blue", "gas_giant_gold", "gas_giant_crimson", "gas_giant_emerald"];
    const cryoPool = ["ice_world", "methane_tundra"];
    rawPlanets = [
      { name: `${sysName} I`, name_en: `${sysNameEn} I`, zone: "inner", planet_type: innerPool[seed % innerPool.length], has_rings: false, description: "Yıldıza yakın sıcak iç yörünge gezegeni." },
      { name: `${sysName} II`, name_en: `${sysNameEn} II`, zone: "habitable", planet_type: habPool[(seed + 1) % habPool.length], has_rings: false, moon_name: `${sysName} II-a`, moon_name_en: `${sysNameEn} II-a`, description: "Yıldızın yaşanabilir bölgesindeki ana dünya." },
      { name: `${sysName} III`, name_en: `${sysNameEn} III`, zone: "outer", planet_type: outerPool[(seed + 2) % outerPool.length], has_rings: true, description: "Asteroit kuşağının ötesindeki dev gaz gezegeni." },
      { name: `${sysName} IV`, name_en: `${sysNameEn} IV`, zone: "deep_space", planet_type: cryoPool[(seed + 3) % cryoPool.length], has_rings: false, description: "Sistemin uzak derin uzay sınırındaki donmuş gezegen." },
      { name: `${sysName} V`, name_en: `${sysNameEn} V`, zone: "deep_space", planet_type: cryoPool[(seed + 4) % cryoPool.length], has_rings: true, description: "Kuiper kuşağı ötesinde dönen gizemli dış gezegen." },
    ];
  }

  const zoneOrder = { inner: 0, habitable: 1, outer: 2, cryo: 3, deep_space: 4, moon: 1 };
  const normalizedPlanets = rawPlanets.map((p, idx) => {
    const pType = archetypeMap[p.planet_type] ? p.planet_type : "terran";
    const arch = archetypeMap[pType] || { zone: "habitable", radius: [2400, 3200], rings: false, color: "#5a8ec9", color2: "#2c4b75" };
    const reqZone = p.zone === "deep_space" || p.orbit_zone === "deep_space" ? "deep_space" : arch.zone;
    return {
      idx,
      name: String(p.name || `${sysName} ${idx + 1}`).slice(0, 48),
      name_en: String(p.name_en || p.name || `${sysNameEn} ${idx + 1}`).slice(0, 48),
      planet_type: pType,
      zone: reqZone,
      is_deep_space: reqZone === "deep_space",
      radius: Math.round((arch.radius[0] + arch.radius[1]) * 0.5),
      has_rings: p.has_rings !== undefined ? Boolean(p.has_rings) : Boolean(arch.rings),
      color: arch.color,
      secondary_color: arch.color2,
      moon_name: p.moon_name && typeof p.moon_name === "string" ? p.moon_name.slice(0, 42) : null,
      moon_name_en: p.moon_name_en && typeof p.moon_name_en === "string" ? p.moon_name_en.slice(0, 42) : (p.moon_name ? `${sysNameEn} ${idx + 1}-a` : null),
      description: String(p.description || "Universea tarafından haritalanan gezegen.").slice(0, 180),
    };
  }).sort((a, b) => (zoneOrder[a.zone] ?? 1) - (zoneOrder[b.zone] ?? 1));

  // Ensure 1-2 distant deep_space planets (85,000 - 150,000 m) exist in every new system
  const deepCount = normalizedPlanets.filter((p) => p.is_deep_space).length;
  const targetDeepCount = normalizedPlanets.length >= 5 ? 2 : 1;
  if (deepCount < targetDeepCount && normalizedPlanets.length >= 2) {
    let needed = targetDeepCount - deepCount;
    for (let i = normalizedPlanets.length - 1; i >= 1 && needed > 0; i--) {
      if (!normalizedPlanets[i].is_deep_space) {
        normalizedPlanets[i].is_deep_space = true;
        normalizedPlanets[i].zone = "deep_space";
        needed--;
      }
    }
  }

  // Build Central Star(s) — Single or Binary pair orbiting barycenter!
  const bodies = [];
  if (isBinary) {
    const compClass = starTable[d.companion_star_class] ? d.companion_star_class : (starClass === "M" ? "K" : "M");
    const compSpecs = starTable[compClass];
    const compR = Math.round(compSpecs.radius * 0.82);
    // Guarantee wide physical clearance between binary stars (surfaces >= 5,000 m apart!)
    const sep = Math.round(starSpecs.radius + compR + 5200);
    bodies.push({
      id: `${sysId}_yildiz_a`,
      name: String(d.sun_name || `${sysName} A`).slice(0, 48),
      name_en: String(d.sun_name_en || `${sysNameEn} A`).slice(0, 48),
      system_name_en: sysNameEn,
      system_subtitle_en: String(d.subtitle_en || "Binary Star Frontier System").slice(0, 80),
      system_lore_en: String(d.lore_en || `Binary star system discovered by ${pilotName}.`).slice(0, 280),
      kind: "star",
      planet_type: "star",
      pos: [barycenter[0] - Math.round(sep * 0.45), barycenter[1], barycenter[2] - 800],
      radius: starSpecs.radius,
      color: sunColor,
      secondary_color: "#ff9b42",
      has_rings: false,
      namable: false,
      reward: 680,
      description: `${starClass}-tipi ikili sistem birincil yıldızı.`,
    });
    bodies.push({
      id: `${sysId}_yildiz_b`,
      name: String(d.companion_sun_name || `${sysName} B`).slice(0, 48),
      name_en: String(d.companion_sun_name_en || `${sysNameEn} B`).slice(0, 48),
      kind: "star",
      planet_type: "star",
      pos: [barycenter[0] + Math.round(sep * 0.55), barycenter[1] + 420, barycenter[2] + 900],
      radius: compR,
      color: compSpecs.color,
      secondary_color: "#d94524",
      has_rings: false,
      namable: false,
      reward: 640,
      description: `${compClass}-tipi eşlikçi yıldız. Birincil yıldızla ortak kütle merkezi etrafında döner.`,
    });
  } else {
    bodies.push({
      id: `${sysId}_yildizi`,
      name: String(d.sun_name || `${sysName} Yıldızı`).slice(0, 48),
      name_en: String(d.sun_name_en || `${sysNameEn} Star`).slice(0, 48),
      system_name_en: sysNameEn,
      system_subtitle_en: String(d.subtitle_en || "Universea Frontier Sector").slice(0, 80),
      system_lore_en: String(d.lore_en || `Remote frontier star system discovered by ${pilotName}.`).slice(0, 280),
      kind: "star",
      planet_type: "star",
      pos: barycenter,
      radius: starSpecs.radius,
      color: sunColor,
      secondary_color: "#ff9b42",
      has_rings: false,
      namable: false,
      reward: 680,
      description: `${starClass}-tipi ana yıldız. ${String(d.lore || "").slice(0, 140)}`,
    });
  }

  // Organic 360-degree 3D planetary layout (Golden Angle + deterministic per-system jitter + distant deep-space planets!)
  const innerGroup = normalizedPlanets.filter((p) => !p.is_deep_space && (p.zone === "inner" || p.zone === "habitable"));
  const outerGroup = normalizedPlanets.filter((p) => !p.is_deep_space && p.zone !== "inner" && p.zone !== "habitable");
  const deepSpaceGroup = normalizedPlanets.filter((p) => p.is_deep_space);

  const prng = makePrng(`${sysId}:${parentSys.id}:${existingCoords.length}`);
  const code = sysName.split(/\s+/).map((w) => w[0] || "").join("").toUpperCase().slice(0, 3) || "UFK";
  const startAngle = prng() * Math.PI * 2;
  const placedPlanets = [];
  let currentOrbitR = Math.round((isBinary ? 21000 : 16500) * starSpecs.lumScale + prng() * 2600);
  let slotIdx = 0;

  const placePlanetOnUniqueOrbit = (pl, overrideOrbitR = null) => {
    const orbitR = overrideOrbitR !== null ? overrideOrbitR : currentOrbitR;
    if (overrideOrbitR === null) {
      currentOrbitR = Math.round(orbitR + 12000 + prng() * 4800 + slotIdx * 1200);
    } else {
      currentOrbitR = Math.max(currentOrbitR, orbitR + 15000);
    }
    const angle = startAngle + 2.399963 * slotIdx + (prng() * 2 - 1) * 0.85;
    const px = Math.round(barycenter[0] + Math.cos(angle) * orbitR);
    const pz = Math.round(barycenter[2] + Math.sin(angle) * orbitR);
    const py = Math.round((prng() * 2 - 1) * 4200);
    const pNum = placedPlanets.length + 1;
    const reward = pl.is_deep_space
      ? Math.round(950 + prng() * 350)
      : 520 + placedPlanets.length * 70;
    const pObj = {
      id: `${sysId}_p${pNum}`,
      name: `${code}-${pNum} (İsimsiz Gezegen)`,
      name_en: `${code}-${pNum} (Uncharted Planet)`,
      suggested_name: pl.name,
      suggested_name_en: pl.name_en,
      namable: true,
      named_by: null,
      kind: "planet",
      planet_type: pl.planet_type,
      pos: [px, py, pz],
      radius: pl.radius,
      color: pl.color,
      secondary_color: pl.secondary_color,
      has_rings: pl.has_rings,
      reward,
      description: pl.description,
    };
    bodies.push(pObj);
    placedPlanets.push(pObj);

    if (pl.moon_name) {
      // Keep moons cleanly outside the Roche limit and well beyond planetary ring systems (~2.2x radius)
      const moonRadius = Math.max(680, Math.min(980, Math.round(pl.radius * 0.27)));
      const moonOrbit = pl.has_rings
        ? Math.round(pl.radius * 2.85 + 2600)
        : Math.round(pl.radius * 2.35 + 2400);
      const moonAngle = angle + 0.7 + prng() * 1.6;
      const moonPy = Math.max(-4200, Math.min(4200, py + Math.round((prng() * 2 - 1) * 650)));
      bodies.push({
        id: `${pObj.id}_moon`,
        name: `${code}-${pNum}m (İsimsiz Uydu)`,
        name_en: `${code}-${pNum}m (Uncharted Moon)`,
        suggested_name: pl.moon_name,
        suggested_name_en: pl.moon_name_en || pl.moon_name,
        namable: true,
        named_by: null,
        kind: "moon",
        planet_type: "rocky_moon",
        pos: [px + Math.round(Math.cos(moonAngle) * moonOrbit), moonPy, pz + Math.round(Math.sin(moonAngle) * moonOrbit)],
        radius: moonRadius,
        color: "#8e887f",
        secondary_color: "#57524c",
        has_rings: false,
        reward: 460,
        description: `${code}-${pNum} yörüngesindeki kraterli doğal uydu.`,
      });
    }
    slotIdx++;
  };

  // 1. Place Inner Rocky & Habitable Planets (each on its own distinct orbit)
  for (const pl of innerGroup) placePlanetOnUniqueOrbit(pl);

  // 2. Place MID-SYSTEM ASTEROID BELT right at the Frost Line (between rocky & gas giants!)
  const beltOrbitR = Math.round(currentOrbitR + prng() * 2500);
  currentOrbitR = Math.round(beltOrbitR + 13500 + prng() * 3500);
  const beltAngle = startAngle + 2.399963 * slotIdx + (prng() * 2 - 1) * 0.65;
  const beltObj = {
    id: `${sysId}_kemer`,
    name: String(d.belt_name || `${sysName} Asteroit Kuşağı`).slice(0, 48),
    name_en: String(d.belt_name_en || `${sysNameEn} Asteroid Belt`).slice(0, 48),
    kind: "asteroid_belt",
    planet_type: "belt",
    pos: [
      Math.round(barycenter[0] + Math.cos(beltAngle) * beltOrbitR),
      Math.round((prng() * 2 - 1) * 900),
      Math.round(barycenter[2] + Math.sin(beltAngle) * beltOrbitR),
    ],
    radius: 1400,
    color: "#b09980",
    secondary_color: "#6e5c4a",
    has_rings: false,
    namable: false,
    reward: 640,
    description: "İç kayalık gezegenler ile dış gaz devleri arasındaki donma çizgisi asteroit kuşağı.",
  };
  bodies.push(beltObj);
  slotIdx++;

  // 3. Place Outer Gas Giants & Cryo Worlds (each on its own distinct orbit beyond the belt)
  for (const pl of outerGroup) placePlanetOnUniqueOrbit(pl);

  // 3b. Place 1-2 Distant Deep-Space Planets (85,000 - 150,000 m from barycenter)
  let lastDeepR = Math.max(85000, currentOrbitR + 16000);
  for (let di = 0; di < deepSpaceGroup.length; di++) {
    const deepR = di === 0
      ? Math.min(deepSpaceGroup.length > 1 ? 118000 : 148000, Math.max(85000, Math.round(86000 + prng() * 28000), currentOrbitR + 15000))
      : Math.min(150000, Math.max(lastDeepR + 16000, Math.round(115000 + prng() * 34000)));
    lastDeepR = deepR;
    placePlanetOnUniqueOrbit(deepSpaceGroup[di], deepR);
  }

  // 4. Place Frontier Warp Anomaly at the outermost rim
  const anomR = Math.max(currentOrbitR + 12000, lastDeepR + 14000);
  const anomAngle = startAngle + 2.399963 * slotIdx + (prng() * 2 - 1) * 0.7;
  bodies.push({
    id: `${sysId}_anomali`,
    name: `${sysName} Sınır Warp İzi`,
    name_en: `${sysNameEn} Frontier Warp Signature`,
    kind: "anomaly",
    planet_type: "anomaly",
    pos: [
      Math.round(barycenter[0] + Math.cos(anomAngle) * anomR),
      Math.round((prng() * 2 - 1) * 1400),
      Math.round(barycenter[2] + Math.sin(anomAngle) * anomR),
    ],
    radius: 320,
    color: "#7fffe4",
    secondary_color: "#c084ff",
    has_rings: false,
    namable: false,
    reward: 1450,
    frontier_discovery: true,
    description: "Bu sistemin ötesine uzanan bilinmeyen warp sinyali. Taranıp teslim edildiğinde Universea bir sonraki sistemi çözümler!",
  });

  // New systems start without ports. Only a measurable gap warrants a starter construction site.
  const chartRows = await db.prepare("SELECT lane_id, discovered FROM warp_lanes").all();
  const expandedWorld = {
    ...world,
    allSystems: { ...world.allSystems, [sysId]: { id: sysId } },
    dynamicSystems: [...world.dynamicSystems, { id: sysId, parent_system_id: parentSys.id, lane_id: laneId, distance_ly: distLy }],
  };
  const firstProjectNeed = stationServiceCandidates(expandedWorld, chartRows.results)
    .find(candidate => candidate.systemId === sysId);
  const rawSp = (d.station_project && typeof d.station_project === "object")
    ? d.station_project
    : (Array.isArray(d.stations) && d.stations[0] ? d.stations[0] : {});
  const spKind = stationKinds.includes(rawSp.kind)
    ? rawSp.kind
    : stationKinds[existingCoords.length % stationKinds.length];
  const spUseBelt = rawSp.orbit_target === "belt" || spKind === "mining";
  const spHostIdx = Math.max(0, Math.min(placedPlanets.length - 1, Number(rawSp.orbit_planet_index) || (placedPlanets.length > 1 ? 1 : 0)));
  const spHost = spUseBelt ? beltObj : placedPlanets[spHostIdx];
  const spOrbitOff = spHost ? spHost.radius + 2700 : 2400;
  const spPos = spHost
    ? [Math.round(spHost.pos[0] - spOrbitOff * 0.72), Math.round(spHost.pos[1] + 220), Math.round(spHost.pos[2] - spOrbitOff * 0.68)]
    : [3200, 120, 2400];
  const firstProjectBlueprint = {
    id: `${sysId}_st1`,
    system_id: sysId,
    name: String(rawSp.name || `${sysName} İleri İstasyonu`).slice(0, 48),
    name_en: String(rawSp.name_en || rawSp.name || `${sysNameEn} Frontier Outpost`).slice(0, 48),
    kind: spKind,
    pos: spPos,
    radius: spKind === "shipyard" || spKind === "hub" ? 260 : 225,
    dock_r: spKind === "shipyard" ? 760 : 620,
    fuel_price: 2.0,
    has_shipyard: Boolean(rawSp.has_shipyard || spKind === "shipyard" || spKind === "hub"),
    has_research: Boolean(rawSp.has_research || spKind === "research"),
    description: firstProjectNeed?.reasonTr || "",
    reason_en: firstProjectNeed?.reasonEn || "",
    requirements: sanitizeProjectRequirements(rawSp.requirements, existingCoords.length),
    max_perk_pct: Number(Math.max(0.10, Math.min(0.30, Number(rawSp.max_perk_pct) || 0.25)).toFixed(2)),
  };

  const payload = {
    id: sysId,
    name: sysName,
    name_en: sysNameEn,
    subtitle: String(d.subtitle || "Universea Sınır Keşif Sektörü").slice(0, 80),
    subtitle_en: String(d.subtitle_en || "Universea Frontier Sector").slice(0, 80),
    lore: String(d.lore || `${pilotName} tarafından keşfedilen uzak sınır yıldız sistemi.`).slice(0, 280),
    lore_en: String(d.lore_en || `Remote frontier star system discovered by ${pilotName}.`).slice(0, 280),
    map_x: chosenX,
    map_y: chosenY,
    sun_color: sunColor,
    sky_type: skyType(d.sky_type, sysId, bodies),
    parent_system_id: parentSys.id,
    lane_id: laneId,
    distance_ly: distLy,
    discovered_by: pilotName,
    bodies,
    stations: [],
    station_projects: firstProjectNeed ? [firstProjectBlueprint] : [],
  };

  const propId = `prop_sys_${now}_${Math.floor(Math.random() * 999)}`;
  const proposal = {
    id: propId,
    kind: "new_system",
    title: `Yeni Yıldız Sistemi: ${sysName} / ${sysNameEn}`,
    summary: `${pilotName} pilotunun ${parentSys.name} anomalisi taraması sonucu keşfedildi (${distLy} IY).${firstProjectNeed ? ` ${firstProjectNeed.reasonTr}` : ""}`,
    reasoning: firstProjectNeed?.reasonTr || String(d.reasoning || "Sınır keşif kuralı tetiklendi; ikmal açığı yoksa yeni şantiye açılmaz."),
    payload_json: JSON.stringify(payload),
    status: "pending",
    triggered_by: `discovery:${pilotName}`,
    created_unix: now,
  };

  await db.prepare(
    `INSERT INTO universea_proposals (id, kind, title, summary, reasoning, payload_json, status, triggered_by, created_unix)
     VALUES (?1,?2,?3,?4,?5,?6,'pending',?7,?8)`
  ).bind(proposal.id, proposal.kind, proposal.title, proposal.summary, proposal.reasoning, proposal.payload_json, proposal.triggered_by, now).run();

  if (cfg.auto_approve_systems) {
    const applied = await applyProposal(env, db, baseWorld, proposal, "Otomatik onaylandı (auto_approve_systems=1)", { skipMissions: true });
    return { ok: true, auto_approved: true, proposal_id: propId, system: payload, applied, used_ai: Boolean(ai.ok) };
  }

  return { ok: true, auto_approved: false, proposal_id: propId, system: payload, used_ai: Boolean(ai.ok) };
  } finally {
    await db.prepare("DELETE FROM universea_config WHERE key = ?1").bind(lockKey).run().catch(() => {});
  }
}

// Shared by the cron and the admin Director. This decision does not depend on the LLM
// or on anyone being connected. One new cooperative project per evaluation at most.
export async function launchDemandStation(env, db, baseWorld, world, now = nowUnix()) {
  await db.prepare(CREATE_STATION_DEMAND_TABLE).run();
  const [lanes, signals, control] = await Promise.all([
    db.prepare("SELECT lane_id, discovered FROM warp_lanes").all(),
    loadStationServiceSignals(db, now),
    db.prepare("SELECT system_id FROM kragor_control WHERE owner = 'kragor'").all()
      .catch(() => ({ results: [] })),
  ]);
  const excluded = new Set((control.results || []).map(s => s.system_id));
  for (const candidate of stationServiceCandidates(world, lanes.results, signals, excluded)) {
    const sitePos = stationServicePosition(world, candidate);
    if (!sitePos) continue;
    const s = world.dynamicSystems.find(row => row.id === candidate.systemId) || world.allSystems[candidate.systemId];
    const key = `station_demand_${s.id}`;
    const generation = (world.stationProjects || []).filter(project => project.system_id === s.id
      && (project.id === key || project.id.startsWith(`${key}_`))).length;
    const proposal = {
      id: generation ? `${key}_${generation + 1}` : key,
      kind: "new_station",
      title: `${s.name} İkmal İstasyonu`,
      summary: candidate.reasonTr,
      payload_json: JSON.stringify({
        system_id: s.id,
        name: `${s.name} İkmal İstasyonu`,
        name_en: `${s.name_en || s.name} Supply Station`,
        description: candidate.reasonTr,
      }),
    };
    const result = await applyProposal(env, db, baseWorld, proposal, "", {
      automaticStation: { pos: sitePos, reasonEn: candidate.reasonEn },
      stationWorld: world,
    });
    // A conflicting strategic tick should not start a second project.
    return result.station_started ? { ...candidate, id: result.station_id } : null;
  }
  return null;
}

// --- 3. Periodic / Manual Universea Director Cycle (Strategic Proposals + Mission Top-up) ---
export async function runUniverseaDirectorCycle(env, db, baseWorld, trigger = "cron") {
  const cfg = await getUniverseaConfig(db);
  const world = await loadDynamicUniverse(db, baseWorld);
  const now = nowUnix();

  const [pilotStats, missionCnt, completedCnt, pendingPropCnt] = await Promise.all([
    db.prepare("SELECT COUNT(*) as cnt, AVG(credits) as avg_cr FROM pilots").first().catch(() => ({ cnt: 0, avg_cr: 1200 })),
    db.prepare("SELECT COUNT(*) as cnt FROM board_missions").first().catch(() => ({ cnt: 0 })),
    db.prepare("SELECT COUNT(*) as cnt FROM completed_missions WHERE completed_unix >= ?1").bind(now - 86400).first().catch(() => ({ cnt: 0 })),
    db.prepare("SELECT COUNT(*) as cnt FROM universea_proposals WHERE status = 'pending'").first().catch(() => ({ cnt: 0 })),
  ]);

  const demandStation = await launchDemandStation(env, db, baseWorld, world, now);

  // Autonomous mission replenishment if board is low
  let missionResult = null;
  if ((missionCnt?.cnt || 0) < 4) {
    missionResult = await generateAutonomousMissions(env, db, baseWorld, `${trigger}:missions`);
  }
  // Autonomous Universea galactic news bulletin
  const announcementResult = await generateUniverseaAnnouncement(env, db, baseWorld, `${trigger}:news`).catch(() => null);

  const kragorCfg = campaignConfig(env);
  const kragorOptions = await (async () => {
    await ensureKragorCampaign(db);
    await resolveKragorDeadlines(db, now, kragorCfg);
    const currentWorld = demandStation ? await loadDynamicUniverse(db, baseWorld) : world;
    return kragorConstructionOptions(db, now, kragorCfg, currentWorld);
  })().catch(error => {
    console.error("Unable to list Kragor construction options:", error);
    return [];
  });

  const defenseOptions = await kragorDefenseOptions(db).catch(error => {
    console.error("Unable to list Kragor bases for defense:", error);
    return [];
  });

  // Generate strategic proposals for bounded auto-approval or Council review.
  const liveContext = await buildUniverseaLiveContext(db, baseWorld, world, cfg);
  const userPrompt = `WARPBOUND Evren Durumu Özeti:
- Toplam kayıtlı pilot: ${pilotStats?.cnt || 0} (Ortalama bakiye: ${Math.round(pilotStats?.avg_cr || 1200)} GPL)
- Son 24 saatte tamamlanan görev: ${completedCnt?.cnt || 0}
- Aktif sistemler: ${Object.values(world.allSystems).map((s) => `${s.id} (${s.name})`).join(", ")}
- Aktif istasyonlar (sistemleriyle): ${Object.values(world.allStations).map((s) => `${s.id} (${s.name} @ ${world.allSystems[s.system_id]?.name || s.system_id})`).join(", ")}
- Mevcut bekleyen öneri sayısı: ${pendingPropCnt?.cnt || 0}
- Gizli Kragor inşaatı için kullanılabilir sistemler (koordinatlar oyun motorunda kalır): ${JSON.stringify(kragorOptions)}
- Mevcut üslerin savunma durumu (kesin koordinat yok): ${JSON.stringify(defenseOptions)}

${liveContext}

Yukarıdaki onaylanan olayları, açılan sistemleri, aktif tehlikeleri, ekonomi çarpanlarını ve pilotların aktif/tamamlanan görevlerini dikkate alarak **oyuncuların motivasyonunu, heyecanını ve ilerleme isteğini sıcak tutacak** 2 adet stratejik öneri üret ("galactic_event" ve "economy_balance"). İstasyon projeleri ölçülen ikmal açığına göre ayrı bir kuralla başlatılır.
- Otomatik sınırlar: olay 1–12 saat, en fazla ±20 t stok, tehlike 0,5–2,5 DPS veya en fazla iki Kragor (60–125 gövde, 250–500 GPL ödül, 1–2 t yük, clear_others=false). Tehlike ile akını aynı olaya koyma; Merkez'i hedefleme.
- Çarpanlar: görev ödülü 0,85–1,20; fiyat ve tamir 0,90–1,15; en çok iki emtia 0,90–1,20. Uygulanmayacak alanları tamamen çıkar.
- Başlıklar (TR/EN) en fazla 90 karakter, özetler en fazla 240, duyurular (announcement ve announcement_en) her dilde en fazla 240 karakter ve TEK SATIR olmalı. Bağlantı, HTML, kontrol karakteri veya izin verilmeyen alan ekleme. Yüzde, ödül ve miktar iddiaları yalnızca payload'da gerçekten uygulanan değerlere uygun olmalı; ödül iki katına çıkmıyorsa öyle söyleme.
- Seyir ve gözlem için bazen yalnızca görsel bir galaktik olay seç: payload.sky_event = {"system_id":"listeden geçerli sistem kimliği","kind":"comet_passage | meteor_outburst | solar_flare_display"}. Bir türü seç. Olay 1–12 saat sürer ve sistemdeki bütün pilotlara görünür. Hasar, ödül, madencilik, fiyat veya düşman etkisi yoktur; hazard, commodity_shock ve kragor_raid ile birleştirme. Merkez'de güvenli görsel olay olabilir.
- Kragor akını alanları yalnızca system_id, count, hp, bounty, class (scout/raider/heavy), loot (emtia kimliği), tons, label (en fazla 60 karakter), clear_others (false). bounty_gpl, cargo_tons ve commodity_id akın alanları değildir. Tehlike type: ion_storm / solar_flare / radiation_belt.
- Bir sektöre tehlike ("hazard") veya Kragor düşman akını ("kragor_raid") koyduğunda, cesur pilotları ödüllendirmek için o sektörde kârlı ticaret/fiyat veya av ödülü fırsatı da oluştur!
- Varsa en fazla bir uygun sistemi yeni gizli Kragor üssü için seç; listeden tam sistem kimliğini kullan. Önceki üsler, sistem sahipliği ve işleyen limanlara göre karar ver. Yeni bir üs uygun değilse veya liste boşsa null döndür. Konum seçme.
- Listelenen mevcut üslerin önemini Kragor açısından sırala: 1 rutin, 5 kritik. Sistemin kontrolü, mevcut üsler, yerel limanlar ve üssün aşamasını dikkate al. Tam üs kimliğini kullan. Her değerlendirdiğin üs için önceliği ve muhafız sayısını seç: 1 → 2, 2 → 2–3, 3 → 3–4, 4 → 4–5, 5 → 5. Yeni bir üs seçersen onun için de aynı kuralla savunma kararı ver.
JSON formatı:
{
  "kragor_construction_system_id": "uygun sistem kimliği" | null,
  "kragor_new_defense": {"priority": 2, "guard_count": 3} | null,
  "kragor_base_defense": [{"base_id":"listeden tam üs kimliği", "priority": 4, "guard_count": 5}],
  "proposals": [
    {
      "kind": "galactic_event" | "economy_balance",
      "title": "Kısa Türkçe başlık",
      "title_en": "Short English title",
      "summary": "Oyunculara ve evrene etkisi (Türkçe 1-2 cümle)",
      "summary_en": "Effect on players and galaxy (English 1-2 sentences)",
      "reasoning": "Universea'nın bu öneriyi oyuncuların motivasyonunu sıcak tutmak için neden sunduğu (1 cümle)",
      "payload": {
        // galactic_event örneği: { "announcement": "Sınır’da iki akıncı görüldü.", "announcement_en": "Two raiders spotted in Frontier.", "duration_hours": 6, "commodity_shock": { "commodity_id": "gida", "stock_delta": -15 }, "kragor_raid": { "system_id": "sinir", "count": 2, "hp": 110, "bounty": 480, "class": "raider", "loot": "cevher", "tons": 2, "clear_others": false } }
        // economy_balance örneği: { "reward_multiplier": 1.15, "price_multiplier": 1.05, "repair_multiplier": 1.0, "commodity_multipliers": { "yakit_hucresi": 1.15, "cevher": 0.9 }, "announcement": "Görev ödülleri %15 arttı.", "announcement_en": "Mission rewards up 15%." }
      }
    }
  ]
}`;

  // Strategic responses include both economic/event proposals and defense
  // rankings. They need more time than interactive/tactical requests.
  const requestStrategy = (prompt, requestTrigger) => callOpenRouter(env, db, {
    trigger: requestTrigger,
    systemPrompt: cfg.system_prompt,
    userPrompt: prompt,
    model: cfg.model,
    timeoutMs: 60000,
  });
  let ai = await requestStrategy(userPrompt, trigger);
  const reviewDraft = pr => {
    if (!pr || typeof pr !== "object" || Array.isArray(pr)) return "Öneri nesnesi geçersiz.";
    if (!strategicProposalTextIsSafe(pr)) return "Başlık veya özet yayın sınırına uygun değil.";
    const p = pr.payload;
    const payload = p && typeof p === "object" && !Array.isArray(p)
      ? { ...p, ...(typeof pr.title_en === "string" && pr.title_en.trim() ? { title_en: pr.title_en.trim() } : {}),
        ...(typeof pr.summary_en === "string" && pr.summary_en.trim() ? { summary_en: pr.summary_en.trim() } : {}) }
      : p;
    return strategicReviewReason(pr.kind, payload, world, baseWorld);
  };
  const drafts = Array.isArray(ai.data?.proposals) ? ai.data.proposals.slice(0, 3) : [];
  const reasons = drafts.map(reviewDraft);
  const timedOut = !ai.ok && /timeout|timed out|zaman aşımı/i.test(ai.error || "");
  const noEligibleDraft = ai.ok && (!drafts.length || reasons.every(Boolean));
  if (timedOut || noEligibleDraft) {
    // One bounded retry. Never approve fallback content or relax game validators.
    const retry = await requestStrategy(userPrompt + "\n\nÖnceki deneme geçerli stratejik öneri üretemedi. " +
      (timedOut ? "Yanıtı kısa tut." : "Doğrulama hataları: " + (reasons.join("; ") || "Öneri listesi boş.")) +
      " Yalnızca izin verilen alanlarla, kısa tek satırlı duyurularla yeni geçerli JSON üret.", `${trigger}:strategy_retry`);
    const retryDrafts = Array.isArray(retry.data?.proposals) ? retry.data.proposals.slice(0, 3) : [];
    if (retry.ok && retryDrafts.some(pr => !reviewDraft(pr))) {
      // Keep the original independent construction/defense choices if the
      // first model response succeeded; only repair its strategic proposals.
      ai = ai.ok ? { ...ai, data: { ...ai.data, proposals: retry.data.proposals } } : retry;
    }
  }

  // Failed, missing, or invalid model output never starts a random base.
  const chosenSystem = ai.ok ? ai.data?.kragor_construction_system_id : null;
  const kragorConstruction = kragorOptions.some(option => option.system_id === chosenSystem)
    ? await (async () => {
        const currentWorld = await loadDynamicUniverse(db, baseWorld);
        const selectedAt = nowUnix();
        const currentOptions = await kragorConstructionOptions(db, selectedAt, kragorCfg, currentWorld);
        return startChosenKragorConstruction(db, selectedAt, kragorCfg, currentWorld, chosenSystem, currentOptions, ai.data?.kragor_new_defense);
      })().catch(error => {
        console.error("Unable to start chosen Kragor construction:", error);
        return null;
      })
    : null;

  const kragorDefenseChanges = ai.ok ? await applyKragorDefense(
    db, now, ai.data?.kragor_base_defense, defenseOptions,
  ).catch(error => {
    console.error("Unable to apply Kragor defense priorities:", error);
    return 0;
  }) : 0;

  let proposals = ai.ok && Array.isArray(ai.data?.proposals) ? ai.data.proposals : [];
  if (proposals.length === 0) {
    proposals = [
      {
        kind: "galactic_event",
        title: "Kuşak Sektöründe Cevher Patlaması",
        summary: "Asteroit kuşağında yüksek verimli damarlar tespit edildi; Kuşak ve Merkez arasında nakliye talebi artıyor.",
        reasoning: "Ticaret hareketliliğini ve madencilik motivasyonunu canlandırmak için önerildi.",
        payload: {
          announcement: "⚡ GALAKTİK OLAY: Kuşak sektöründe zengin cevher damarları tespit edildi! Rafineri teslimatları hız kazandı.",
          duration_hours: 12,
          commodity_shock: { commodity_id: "cevher", stock_delta: 40 },
        },
      },
      {
        kind: "economy_balance",
        title: "Sınır Keşif Teşvik Primi (+%15 Görev Ödülü)",
        summary: "Görev panosu ödül çarpanı 1.15x seviyesine çıkarılarak yeni pilotların gemi yükseltmesi desteklenir.",
        reasoning: "Pilotların ortalama bakiyesini dengede tutmak ve uzak sistemlere geçişi hızlandırmak için.",
        payload: {
          reward_multiplier: 1.15,
          price_multiplier: 1.0,
          announcement: "💰 GALAKTİK KONSEY KARARI: Tüm sözleşme ödüllerine +%15 keşif teşvik primi eklendi!",
        },
      },
    ];
  }

  const created = [];
  const cycle = Math.floor(now / STRATEGIC_WINDOW_SEC);
  const generated = ai.ok && Array.isArray(ai.data?.proposals) && ai.data.proposals.length > 0;
  for (const [slot, pr] of proposals.slice(0, 3).entries()) {
    if (!pr || typeof pr !== "object" || Array.isArray(pr)) continue;
    const kind = ["galactic_event", "economy_balance", "new_station"].includes(pr.kind) ? pr.kind : "unsupported";
    const id = `strategy_${cycle}_${generated ? "model" : "fallback"}_${kind}_${slot}`;
    const title = String(pr.title || "Universea Evren Önerisi").slice(0, 96);
    const summary = String(pr.summary || "").slice(0, 320);
    const reasoning = String(pr.reasoning || "").slice(0, 280);
    const plainPayload = pr.payload && typeof pr.payload === "object" && !Array.isArray(pr.payload);
    const payloadObj = plainPayload ? { ...pr.payload } : {};
    if (typeof pr.title_en === "string" && pr.title_en.trim()) payloadObj.title_en = pr.title_en.trim().slice(0, 96);
    if (typeof pr.summary_en === "string" && pr.summary_en.trim()) payloadObj.summary_en = pr.summary_en.trim().slice(0, 320);
    const payloadJson = JSON.stringify(plainPayload ? payloadObj : pr.payload ?? null);
    const initialReason = !generated ? "Modelden geçerli öneri alınamadı; yerel yedek öneri."
      : !strategicProposalTextIsSafe({title: pr.title, summary: pr.summary})
        ? "Öneri başlığı veya özeti yayın sınırına uygun değil."
        : strategicReviewReason(kind, plainPayload ? payloadObj : pr.payload, world, baseWorld);
    const reviewNote = initialReason ? `Otomatik uygulanmadı: ${initialReason}` : "";
    const stored = await db.prepare(
      `INSERT OR IGNORE INTO universea_proposals (id, kind, title, summary, reasoning, payload_json, status, triggered_by, created_unix, admin_note)
       VALUES (?1,?2,?3,?4,?5,?6,'pending',?7,?8,?9)`
    ).bind(id, kind, title, summary, reasoning, payloadJson, trigger, now, reviewNote).run();
    const proposal = stored.meta.changes === 1
      ? { id, kind, title, summary, payload_json: payloadJson, status: "pending", admin_note: reviewNote }
      : await db.prepare("SELECT * FROM universea_proposals WHERE id=?1").bind(id).first();
    // Retry a newly stored valid draft only. Never reinterpret an older model
    // response, retry a final decision, or automatically drain legacy rows.
    let approved = proposal?.status === "approved" && proposal.admin_note === AUTO_APPROVAL_NOTE;
    if (proposal?.status === "pending" && !proposal.admin_note) {
      let reason = "";
      if (env?.UNIVERSEA_AUTO_APPROVE_STRATEGY === "0") {
        reason = "Otomatik strateji onayı kapalı.";
      } else {
        try {
          const result = await applyProposal(env, db, baseWorld, proposal, AUTO_APPROVAL_NOTE, { automaticStrategy: true });
          approved = result.ok;
          if (!approved) reason = result.error;
        } catch (error) {
          // Transaction rollback leaves this exact draft eligible for a safe retry.
          console.error("Universea automatic strategy transaction failed", error);
        }
      }
      if (reason) {
        await db.prepare("UPDATE universea_proposals SET admin_note=?2 WHERE id=?1 AND status='pending'")
          .bind(id, `Otomatik uygulanmadı: ${reason}`).run();
      }
    }
    created.push({ id, kind: proposal?.kind || kind, title: proposal?.title || title, auto_approved: approved });
  }

  await setUniverseaConfig(db, { last_cron_unix: now });
  return { ok: true, used_ai: Boolean(ai.ok), created_proposals: created, demand_station: demandStation, kragor_construction: kragorConstruction, kragor_defense_changes: kragorDefenseChanges, mission_result: missionResult, announcement_result: announcementResult, error: ai.error || null };
}

// --- 3b. Autonomous Universea Galactic Announcement / News Bulletin ---
export async function generateUniverseaAnnouncement(env, db, baseWorld, trigger = "news") {
  const cfg = await getUniverseaConfig(db);
  const world = await loadDynamicUniverse(db, baseWorld);
  const now = nowUnix();

  const [topPilot, recentDisc, pilotStats, liveContext] = await Promise.all([
    db.prepare("SELECT pilot_name, credits, ship_id FROM pilots ORDER BY credits DESC LIMIT 1").first().catch(() => null),
    db.prepare("SELECT name, first_discoverer FROM shared_discoveries ORDER BY rowid DESC LIMIT 3").all().catch(() => ({ results: [] })),
    db.prepare("SELECT COUNT(*) as cnt FROM pilots").first().catch(() => ({ cnt: 0 })),
    buildUniverseaLiveContext(db, baseWorld, world, cfg),
  ]);

  const userPrompt = `WARPBOUND Galaktik Pano için çift dilli (Türkçe + İngilizce) kısa, etkileyici bir Universea Haber Bülteni / Duyuru yaz!
Canlı galaksi bilgileri:
- Kayıtlı pilot sayısı: ${pilotStats?.cnt || 0}
- Lider pilot: ${topPilot ? `${topPilot.pilot_name} (${topPilot.credits} GPL)` : "Henüz yok"}
- Aktif sistem sayısı: ${Object.keys(world.allSystems).length}
- Son keşifler: ${(recentDisc.results || []).map((d) => `${d.name} (${d.first_discoverer})`).join(", ") || "Sınır keşifleri devam ediyor"}

${liveContext}

Haber bülteninde mümkünse yukarıdaki onaylanan olaylara, yeni açılan sistemlere veya pilotların son aldığı/bitirdiği görevlere doğal biçimde atıf yap!

JSON formatı:
{
  "headline": "Türkçe kısa haber başlığı (max 60 karakter)",
  "body": "Türkçe 1-2 cümlelik galaktik duyuru (max 200 karakter)",
  "headline_en": "English short headline (max 60 chars)",
  "body_en": "English 1-2 sentence galactic announcement (max 200 chars)"
}`;

  const ai = await callOpenRouter(env, db, {
    trigger,
    systemPrompt: cfg.system_prompt,
    userPrompt,
    model: cfg.model,
  });

  const d = ai.ok && ai.data ? ai.data : null;
  const fallbackList = [
    {
      headline: "Galaktik Ticaret Hatlarında Hareketlilik",
      body: topPilot
        ? `Merkez ve Kuşak arasındaki nakliye trafiği hızlandı. ${topPilot.pilot_name} (${topPilot.credits} GPL) liderlik tablosunun zirvesinde!`
        : "Merkez ve Kuşak arasındaki nakliye trafiği hızlandı. Sınır Araştırma İstasyonu yeni keşif verileri için yüksek ödül veriyor.",
      headline_en: "Galactic Trade Lanes Surging",
      body_en: topPilot
        ? `Freight traffic between Merkez and Kuşak is booming. ${topPilot.pilot_name} (${topPilot.credits} GPL) leads the galactic rankings!`
        : "Freight traffic between Merkez and Kuşak is booming. Frontier Research Station is paying top bonuses for exploration data.",
    },
    {
      headline: "Derin Uzay Sensörlerinde Yeni Sinyaller",
      body: "Karanlık Kuşak sınırındaki warp anomalileri titreşim yayıyor. Keşif gemileri yeni yıldız sistemlerinin izini sürüyor.",
      headline_en: "New Deep-Space Warp Signatures Detected",
      body_en: "Frontier warp anomalies beyond Dark Belt are pulsing. Explorer vessels are racing to chart new star systems.",
    },
    {
      headline: "Tersane & Filo Güncellemesi",
      body: "Tersaneli istasyonlarda yeni gemi stokları yenilendi. Pilotlar sahip oldukları gemileri park ettikleri limanlardan ücretsiz değiştirebiliyor.",
      headline_en: "Shipyard & Fleet Hangar Update",
      body_en: "Orbital shipyards have restocked all vessels. Pilots can freely swap to any owned ship at the station where it is parked.",
    },
  ];
  const fb = fallbackList[Math.floor(now / 60) % fallbackList.length];
  const headline = String(d?.headline || fb.headline).slice(0, 72);
  const body = String(d?.body || fb.body).slice(0, 220);
  const headlineEn = String(d?.headline_en || fb.headline_en).slice(0, 72);
  const bodyEn = String(d?.body_en || fb.body_en).slice(0, 220);
  const textTr = `🌌 [UNIVERSEA] ${headline} — ${body}`;
  const textEn = `🌌 [UNIVERSEA] ${headlineEn} — ${bodyEn}`;

  await db.prepare("INSERT INTO global_notices (kind, text, text_en, ts_unix) VALUES (?1,?2,?3,?4)")
    .bind("universea_news", textTr, textEn, now).run();

  return { ok: true, used_ai: Boolean(ai.ok), headline, body, text: textTr, text_en: textEn };
}

// --- 4. Apply an Approved Admin Proposal ---
export async function applyProposal(env, db, baseWorld, proposal, adminNote = "", opts = {}) {
  const now = nowUnix();
  const payload = parseJsonSafe(proposal.payload_json, {});
  const world = opts.stationWorld || await loadDynamicUniverse(db, baseWorld);
  let effectSummary = "";
  let stationResult = {};
  const autoStrategy = opts.automaticStrategy === true;
  if (autoStrategy) {
    const invalid = !strategicProposalTextIsSafe(proposal)
      ? "Öneri başlığı veya özeti yayın sınırına uygun değil."
      : strategicReviewReason(proposal.kind, parseJsonSafe(proposal.payload_json, null), world, baseWorld);
    if (invalid) return { ok: false, error: invalid };
  }
  if (!["new_system", "new_station"].includes(proposal.kind) && !STRATEGIC_KINDS.has(proposal.kind)) {
    return { ok: false, error: "Öneri türü desteklenmiyor." };
  }

  if (proposal.kind === "new_system") {
    const sysId = payload.id || slugify(payload.name || proposal.title);
    const primary = payload.bodies?.find(b => b?.kind === "star");
    if (primary) primary.sky_type = skyType(payload.sky_type ?? primary.sky_type, sysId, payload.bodies);
    const hasProjects = Array.isArray(payload.station_projects) && payload.station_projects.length > 0;
    const stationsJson = hasProjects ? "[]" : JSON.stringify(payload.stations || []);
    await db.prepare(
      `INSERT OR REPLACE INTO dynamic_systems
       (id, name, subtitle, lore, map_x, map_y, sun_color, parent_system_id, lane_id, distance_ly, discovered_by, discovered_unix, bodies_json, stations_json)
       VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)`
    ).bind(
      sysId,
      payload.name || sysId,
      payload.subtitle || "Universea Keşif Sistemi",
      payload.lore || "",
      Number(payload.map_x) || 28,
      Number(payload.map_y) || 0,
      payload.sun_color || "#ffdca8",
      payload.parent_system_id || "karanlik_kusak",
      payload.lane_id || `${payload.parent_system_id || "karanlik_kusak"}_${sysId}`,
      Number(payload.distance_ly) || 8.5,
      payload.discovered_by || "Universea",
      now,
      JSON.stringify(payload.bodies || []),
      stationsJson
    ).run();

    const laneId = payload.lane_id || `${payload.parent_system_id || "karanlik_kusak"}_${sysId}`;
    await db.prepare(
      "INSERT OR REPLACE INTO warp_lanes (lane_id, discovered, discovered_by) VALUES (?1, 1, ?2)"
    ).bind(laneId, payload.discovered_by || "Universea").run();

    if (hasProjects) {
      for (const bp of payload.station_projects) {
        if (!bp || !bp.id) continue;
        const bpPos = Array.isArray(bp.pos) && bp.pos.length === 3 ? bp.pos : [3200, 120, 2400];
        const bpReq = sanitizeProjectRequirements(bp.requirements, 0);
        const bpMaxPerk = Number(Math.max(0.10, Math.min(0.30, Number(bp.max_perk_pct) || 0.25)).toFixed(2));
        const site = await db.prepare(
          `INSERT OR IGNORE INTO station_projects
           (id, system_id, name, name_en, kind, pos_x, pos_y, pos_z, radius, dock_r, fuel_price, has_shipyard, has_research, description, requirements_json, delivered_json, contributions_json, max_perk_pct, status, founders_json, created_unix, completed_unix)
           SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,'{}','{}',?16,'active','[]',?17,NULL
           WHERE NOT EXISTS (SELECT 1 FROM station_projects WHERE system_id=?2 AND status='active')`
        ).bind(
          bp.id, sysId, bp.name || bp.id, bp.name_en || bp.name || bp.id, bp.kind || "outpost",
          Number(bpPos[0]) || 3200, Number(bpPos[1]) || 120, Number(bpPos[2]) || 2400,
          Number(bp.radius) || 225, Number(bp.dock_r) || 620, Number(bp.fuel_price) || 2.0,
          bp.has_shipyard ? 1 : 0, bp.has_research ? 1 : 0, bp.description || "",
          JSON.stringify(bpReq), bpMaxPerk, now
        ).run();
        if (site.meta.changes !== 1) continue;

        const noticeTr = `🏗️ İSTASYON İNŞAATI BAŞLADI: ${payload.name} sisteminde '${bp.name}' şantiyesi kuruldu! ${bp.description || ""} Görevler sekmesinden malzeme taşıyarak kurucu ortak olun (maks +%${Math.round(bpMaxPerk * 100)} ayrıcalık)!`;
        const noticeEn = `🏗️ STATION CONSTRUCTION STARTED: '${bp.name_en || bp.name}' site established in ${payload.name_en || payload.name}! ${bp.reason_en || ""} Deliver materials via Missions to become a Founder (up to +${Math.round(bpMaxPerk * 100)}% perk)!`;
        await db.prepare("INSERT INTO global_notices (kind, text, text_en, ts_unix) VALUES (?1,?2,?3,?4)")
          .bind("station", noticeTr, noticeEn, now).run().catch(() => {});
      }
    } else {
      // Backward compatibility for legacy station payloads
      for (const st of payload.stations || []) {
        for (const cid of Object.keys(baseWorld.COMMODITIES)) {
          await db.prepare("INSERT OR IGNORE INTO markets (station_id, commodity_id, stock) VALUES (?1,?2,?3)")
            .bind(st.id, cid, 70).run();
        }
      }
    }

    await db.prepare("INSERT INTO global_notices (kind, text, text_en, ts_unix) VALUES (?1,?2,?3,?4)")
      .bind(
        "discovery",
        `🌌 YENİ SİSTEM AÇILDI: ${payload.name} (${payload.distance_ly || 8.5} LY) — İlk Keşfeden: ${payload.discovered_by || "Universea"}!`,
        `🌌 NEW SYSTEM DISCOVERED: ${payload.name_en || payload.name} (${payload.distance_ly || 8.5} LY) — First Discoverer: ${payload.discovered_by || "Universea"}!`,
        now
      ).run();

    // Seed fresh missions involving the newly opened system (skipped during interactive player delivery to avoid 2x LLM latency)
    if (!opts.skipMissions) {
      await generateAutonomousMissions(env, db, baseWorld, `system_opened:${sysId}`).catch(() => {});
    }
    effectSummary = `Yeni sistem '${payload.name}' galaksiye açıldı ve warp rotası eklendi.`;
  } else if (proposal.kind === "new_station") {
    const sysId = world.allSystems[payload.system_id] ? payload.system_id : "merkez";
    const auto = opts.automaticStation;
    const stName = String(payload.name || "Yeni İleri Karakol").slice(0, 48);
    const stNameEn = String(payload.name_en || stName).slice(0, 48);
    const stId = auto ? proposal.id : `${slugify(stName)}_${now % 1000}`;
    const kind = ["hub", "outpost", "refinery", "mining", "research", "shipyard"].includes(payload.kind) ? payload.kind : "outpost";
    const existingInSys = Object.values(world.allStations).filter(s => s.system_id === sysId);
    const position = auto?.pos || stationServicePosition(world, {systemId:sysId,anchor:[0,45,450]});
    if (!stationPositionIsClear(world, sysId, position)) {
      return {ok:false, error:"Bu sistemde güvenli ve yeterince ayrık istasyon konumu bulunamadı."};
    }
    const [px,py,pz] = position;
    const reqs = sanitizeProjectRequirements(payload.requirements || { metal: 70, teknoloji: 45, yakit_hucresi: 35 }, existingInSys.length);
    const maxPerkPct = Number(Math.max(0.10, Math.min(0.30, Number(payload.max_perk_pct) || 0.25)).toFixed(2));
    const reasonTr = String(payload.description || "").slice(0, 200);
    const sysName = world.allSystems[sysId]?.name || sysId;
    const sysNameEn = world.dynamicSystems?.find(s => s.id === sysId)?.name_en || sysName;

    // Guard duplicate active sites and announcement replay in one SQLite transaction.
    const [inserted] = await db.batch([
      db.prepare(
        `INSERT OR IGNORE INTO station_projects
         (id, system_id, name, name_en, kind, pos_x, pos_y, pos_z, radius, dock_r, fuel_price, has_shipyard, has_research, description, requirements_json, delivered_json, contributions_json, max_perk_pct, status, founders_json, created_unix, completed_unix)
         SELECT ?1,?2,?3,?4,?5,?6,?7,?8,225,620,?9,?10,?11,?12,?13,'{}','{}',?14,'active','[]',?15,NULL
         WHERE NOT EXISTS (SELECT 1 FROM station_projects WHERE system_id=?2 AND status='active')`
      ).bind(
        stId, sysId, stName, stNameEn, kind, px, py, pz, Number(payload.fuel_price) || 1.9,
        payload.has_shipyard ? 1 : 0, payload.has_research ? 1 : 0,
        reasonTr || "Universea tarafından başlatılan yeni istasyon şantiyesi.",
        JSON.stringify(reqs), maxPerkPct, now,
      ),
      db.prepare("INSERT INTO global_notices (kind, text, text_en, ts_unix) SELECT ?1,?2,?3,?4 WHERE changes() = 1")
        .bind(
          "station",
          `🏗️ İSTASYON İNŞAATI BAŞLADI: ${sysName} sisteminde '${stName}' şantiyesi kuruldu! ${auto ? reasonTr : ""} Malzemeyle kurucu payı kazanın.`,
          `🏗️ STATION CONSTRUCTION STARTED: '${stNameEn}' site established in ${sysNameEn}! ${auto?.reasonEn || ""} Deliver cargo to earn a founder share.`,
          now,
        ),
    ]);
    const started = inserted.meta.changes === 1;
    stationResult = { station_id: stId, station_started: started };
    effectSummary = started ? `Yeni istasyon inşaat projesi '${stName}' (${sysId}) başlatıldı.`
      : "Bu sistemde zaten bir şantiye var; ikinci şantiye açılmadı.";
    if (auto) return { ok: true, effect: effectSummary, ...stationResult };
  } else if (proposal.kind === "galactic_event") {
    if (payload.sky_event !== undefined && (!validSkyEvent(payload.sky_event, world)
        || payload.commodity_shock !== undefined || payload.hazard !== undefined || payload.kragor_raid !== undefined
        || !Number.isInteger(payload.duration_hours) || payload.duration_hours < 1 || payload.duration_hours > 12)) {
      return { ok:false, error:"Geçersiz, görsel olmayan veya 1–12 saat sınırı dışında gökyüzü olayı." };
    }
    const durHrs = Math.max(1, Math.min(72, Number(payload.duration_hours) || 12));
    const titleEn = String(payload.title_en || "").trim().slice(0, 96);
    const summaryEn = String(payload.summary_en || "").trim().slice(0, 320);
    const evObj = {
      title: proposal.title,
      title_en: titleEn,
      summary: proposal.summary,
      summary_en: summaryEn,
      started_unix: now,
      expires_unix: now + durHrs * 3600,
      ...(payload.sky_event ? { sky_event: {
        system_id: payload.sky_event.system_id, kind: payload.sky_event.kind,
        system_name: world.allSystems[payload.sky_event.system_id].name,
        system_name_en: world.allSystems[payload.sky_event.system_id].name_en || "",
      } } : {}),
    };
    const evUpdates = { active_event_json: JSON.stringify(evObj) };
    if (payload.hazard && payload.hazard.system_id && world.allSystems[payload.hazard.system_id]) {
      const cfgNow = await getUniverseaConfig(db);
      const keptHazards = (cfgNow.active_hazards || []).filter((h) => h.system_id !== payload.hazard.system_id);
      keptHazards.push({
        system_id: payload.hazard.system_id,
        type: String(payload.hazard.type || "ion_storm").slice(0, 32),
        label: String(payload.hazard.label || proposal.title).slice(0, 64),
        label_en: String(payload.hazard.label_en || titleEn || "").slice(0, 64),
        dps: Math.max(0.5, Math.min(7.5, Number(payload.hazard.dps) || 2.5)),
        expires_unix: now + durHrs * 3600,
      });
      evUpdates.active_hazards_json = JSON.stringify(keptHazards);
    }
    if (payload.kragor_raid && payload.kragor_raid.system_id && world.allSystems[payload.kragor_raid.system_id]) {
      const kr = payload.kragor_raid;
      const cfgNow = await getUniverseaConfig(db);
      const keptZones = kr.clear_others
        ? []
        : (cfgNow.kragor_zones || []).filter((z) => z.system_id !== kr.system_id);
      keptZones.push({
        ...fleetLoadout(kr),
        system_id: kr.system_id,
        count: Math.max(1, Math.min(5, Math.round(Number(kr.count) || 2))),
        hp: Math.max(60, Math.min(220, Math.round(Number(kr.hp) || 110))),
        bounty: Math.max(250, Math.min(750, Math.round(Number(kr.bounty) || 450))),
        label: String(kr.label || proposal.title).slice(0, 64),
        expires_unix: now + durHrs * 3600,
      });
      evUpdates.kragor_zones_json = JSON.stringify(keptZones);
    }
    let stock = null;
    if (payload.commodity_shock && Object.hasOwn(baseWorld.COMMODITIES, payload.commodity_shock.commodity_id)) {
      const delta = Math.max(-60, Math.min(80, Number(payload.commodity_shock.stock_delta) || 0));
      if (delta !== 0) stock = { delta, commodityId: payload.commodity_shock.commodity_id };
    }
    const text = payload.announcement || `⚡ GALAKTİK OLAY: ${proposal.title} — ${proposal.summary}`;
    const textEn = payload.announcement_en || (titleEn ? `⚡ GALACTIC EVENT: ${titleEn}${summaryEn ? ` — ${summaryEn}` : ""}` : "");
    const applied = await commitStrategicDecision(db, proposal, now, adminNote, autoStrategy, {
      updates: evUpdates, stock, notice: { kind: "event", text, textEn },
    });
    return applied ? { ok: true, effect: `Galaktik olay '${proposal.title}' yürürlüğe girdi (${durHrs} saat).` }
      : { ok: false, error: autoStrategy ? "Aktif olay veya son 6 saatlik otomatik onay sınırı var." : "Öneri artık beklemede değil." };
  } else if (proposal.kind === "economy_balance") {
    const updates = {};
    if (typeof payload.reward_multiplier === "number") {
      updates.reward_multiplier = Math.max(0.5, Math.min(3.0, payload.reward_multiplier)).toFixed(2);
    }
    if (typeof payload.price_multiplier === "number") {
      updates.price_multiplier = Math.max(0.5, Math.min(2.5, payload.price_multiplier)).toFixed(2);
    }
    if (typeof payload.repair_multiplier === "number") {
      updates.repair_multiplier = Math.max(0.5, Math.min(2.5, payload.repair_multiplier)).toFixed(2);
    }
    if (payload.commodity_multipliers && typeof payload.commodity_multipliers === "object") {
      const cfgNow = await getUniverseaConfig(db);
      const merged = { ...(cfgNow.commodity_multipliers || {}) };
      for (const [cid, val] of Object.entries(payload.commodity_multipliers)) {
        if (baseWorld.COMMODITIES[cid] && typeof val === "number" && Number.isFinite(val)) {
          merged[cid] = Number(Math.max(0.5, Math.min(2.5, val)).toFixed(2));
        }
      }
      updates.commodity_multipliers_json = JSON.stringify(merged);
    }
    const text = payload.announcement || `📊 EKONOMİ GÜNCELLEMESİ: ${proposal.title} — ${proposal.summary}`;
    const textEn = payload.announcement_en || (payload.title_en ? `📊 ECONOMY UPDATE: ${payload.title_en}${payload.summary_en ? ` — ${payload.summary_en}` : ""}` : "");
    const applied = await commitStrategicDecision(db, proposal, now, adminNote, autoStrategy, {
      updates, notice: { kind: "economy", text, textEn },
    });
    return applied ? { ok: true, effect: `Ekonomi dengesi güncellendi (${JSON.stringify(updates)}).` }
      : { ok: false, error: autoStrategy ? "Son 6 saatlik otomatik ekonomi onayı sınırı var." : "Öneri artık beklemede değil." };
  }

  await db.prepare(
    "UPDATE universea_proposals SET status = 'approved', decided_unix = ?1, admin_note = ?2 WHERE id = ?3"
  ).bind(now, adminNote || "", proposal.id).run();

  return { ok: true, effect: effectSummary, ...stationResult };
}

// --- 5. Admin Console Interactive Chat with Universea ---
export async function ensureUniverseaChatTable(db) {
  await db.prepare(
    "CREATE TABLE IF NOT EXISTS universea_chat (id INTEGER PRIMARY KEY AUTOINCREMENT, role TEXT NOT NULL, content TEXT NOT NULL, model TEXT NOT NULL DEFAULT '', ts_unix INTEGER NOT NULL DEFAULT 0)"
  ).run().catch(() => {});
}

export async function getUniverseaChatHistory(db, limit = 40) {
  await ensureUniverseaChatTable(db);
  const res = await db.prepare(
    "SELECT id, role, content, model, ts_unix FROM universea_chat ORDER BY id DESC LIMIT ?1"
  ).bind(Math.max(1, Math.min(100, limit))).all().catch(() => ({ results: [] }));
  return (res.results || []).reverse();
}

export async function clearUniverseaChatHistory(db) {
  await ensureUniverseaChatTable(db);
  await db.prepare("DELETE FROM universea_chat").run();
}

export async function chatWithUniversea(env, db, baseWorld, userMessage) {
  const text = String(userMessage || "").trim().slice(0, 2000);
  if (!text) return { ok: false, error: "Mesaj boş olamaz." };

  await ensureUniverseaChatTable(db);
  const now = nowUnix();
  const cfg = await getUniverseaConfig(db);
  const apiKey = env && env.OPENROUTER_API_KEY ? String(env.OPENROUTER_API_KEY).trim() : "";
  if (!apiKey) {
    return { ok: false, error: "OPENROUTER_API_KEY tanımlı değil; Universea sohbeti için OpenRouter API anahtarı gerekli." };
  }
  const sysPrompt = String(cfg.system_prompt || "").trim();
  if (!sysPrompt) {
    return { ok: false, error: "system_prompt veritabanında (universea_config) tanımlı değil. Aşağıdaki ayarlardan bir prompt kaydedin." };
  }

  const [history, liveContext] = await Promise.all([
    getUniverseaChatHistory(db, 16),
    buildUniverseaLiveContext(db, baseWorld, null, cfg),
  ]);

  const messages = [
    {
      role: "system",
      content: `${sysPrompt}\n\n[Admin Konsolu sohbet modu: düz metin yanıt ver, JSON formatı zorunlu değil.]\n\n${liveContext}`,
    },
    ...history.map((m) => ({
      role: m.role === "assistant" ? "assistant" : "user",
      content: String(m.content || ""),
    })),
    { role: "user", content: text },
  ];

  try {
    const res = await fetch("https://openrouter.ai/api/v1/chat/completions", {
      method: "POST",
      signal: AbortSignal.timeout(22000),
      headers: {
        "Content-Type": "application/json",
        "Authorization": `Bearer ${apiKey}`,
        "HTTP-Referer": "https://warpbound.newkipsoftware.workers.dev",
        "X-Title": "WARPBOUND - Universea Council Chat",
      },
      body: JSON.stringify({
        model: cfg.model,
        temperature: 0.75,
        messages,
      }),
    });
    const rawText = await res.text();
    if (!res.ok) {
      const errMsg = `OpenRouter HTTP ${res.status}: ${rawText.slice(0, 240)}`;
      await db.prepare(
        "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,0,?5,?6)"
      ).bind("admin_chat", cfg.model, text.slice(0, 240), "", errMsg, now).run().catch(() => {});
      return { ok: false, error: errMsg };
    }
    const parsed = parseJsonSafe(rawText, null);
    const reply = String(parsed?.choices?.[0]?.message?.content || "").trim();
    if (!reply) {
      return { ok: false, error: "Universea boş yanıt döndürdü." };
    }

    const replyTs = nowUnix();
    await db.prepare(
      "INSERT INTO universea_chat (role, content, model, ts_unix) VALUES (?1,?2,?3,?4)"
    ).bind("user", text, "", now).run();
    await db.prepare(
      "INSERT INTO universea_chat (role, content, model, ts_unix) VALUES (?1,?2,?3,?4)"
    ).bind("assistant", reply, cfg.model, replyTs).run();
    await db.prepare(
      "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,1,'',?5)"
    ).bind("admin_chat", cfg.model, text.slice(0, 240), reply.slice(0, 320), replyTs).run().catch(() => {});

    const updated = await getUniverseaChatHistory(db, 40);
    return { ok: true, reply, model: cfg.model, messages: updated };
  } catch (err) {
    const errMsg = String(err && err.message ? err.message : err);
    await db.prepare(
      "INSERT INTO universea_logs (trigger_name, model, prompt_summary, result_summary, ok, error_text, ts_unix) VALUES (?1,?2,?3,?4,0,?5,?6)"
    ).bind("admin_chat", cfg.model, text.slice(0, 240), "", errMsg.slice(0, 240), now).run().catch(() => {});
    return { ok: false, error: errMsg };
  }
}

// --- 6. Live 5-Minute Tactical Kragor Fleet Movement (runs ONLY when >=1 active pilot is online!) ---
export async function runUniverseaTacticalTick(env, db, baseWorld) {
  const now = nowUnix();
  const [activePilotsRes, activeGuestsRes] = await Promise.all([
    db.prepare(
      "SELECT pilot_name, system_id, docked_station_id, ship_id FROM pilots WHERE last_seen_unix >= ?1 ORDER BY last_seen_unix DESC LIMIT 20"
    ).bind(now - 600).all().catch(() => ({ results: [] })),
    db.prepare(
      "SELECT guest_id, system_id FROM guests WHERE last_seen_unix >= ?1 LIMIT 20"
    ).bind(now - 120).all().catch(() => ({ results: [] })),
  ]);
  const activePilots = activePilotsRes.results || [];
  const activeGuests = activeGuestsRes.results || [];
  if (activePilots.length === 0 && activeGuests.length === 0) {
    return { ok: true, skipped: true, reason: "no_active_pilots" };
  }

  const cfg = await getUniverseaConfig(db);
  const world = await loadDynamicUniverse(db, baseWorld);
  const liveContext = await buildUniverseaLiveContext(db, baseWorld, world, cfg);

  const onlineSummary = [
    ...activePilots.map((p) => `${p.pilot_name} (${world.allSystems[p.system_id]?.name || p.system_id}${p.docked_station_id ? ", limanda" : ", uçuşta"})`),
    ...activeGuests.map((g) => `Misafir (${world.allSystems[g.system_id]?.name || g.system_id})`),
  ].join(", ");

  const nonMerkezIds = Object.keys(world.allSystems).filter((id) => id !== "merkez");
  const prevZones = cfg.kragor_zones || [];

  const userPrompt = `CANLI 5 DAKİKALIK TAKTİK KRAGOR FİLO GÜNCELLEMESİ
Şu an çevrimiçi pilotlar: ${onlineSummary}
Mevcut Kragor filoları: ${prevZones.length > 0 ? prevZones.map((z) => `${z.system_id} (${z.count} gemi, sonraki hedef: ${z.next_target_system_id || "belirsiz"})`).join(" | ") : "Yok"}
Kullanılabilir sistem ID'leri (merkez güvenli başlangıç bölgesi olarak kalmalı): ${nonMerkezIds.join(", ")}

${liveContext}

Görev: Kragor savaş filolarının şu an hangi 1-3 sistemde konuşlu olacağına ve bir sonraki 5 dakikada hangi sisteme doğru hareket edeceğine karar ver.
Kurallar:
- "merkez" sistemine Kragor koyma (yeni oyuncular için güvenli kalsın).
- Aktif pilotların bulunduğu veya komşu olduğu dış sistemlerde gerilim ve av fırsatı oluştur ama filoları her 5 dakikada mantıklı bir rota izleyerek kaydır.
- ${fleetChoices}
- ANTİ-KAMP / DİNAMİK TEPKİ: Yukarıdaki "Son 15 dk Kragor İmha Yoğunluğu"nda bir sistemde 3+ imha (YOĞUN KAMP / AV BASKISI) görüyorsan, Kragor komutanlığı buna mutlaka tepki versin:
  1) Ya o sistemdeki Kragor filosunu tamamen geri çekip başka bir dış sisteme kaydır (pilotun tek noktada bekleyip kolay puan kasmasını boz) VE intel_notice ile "Kragorlar ağır kayıp verip X sisteminden çekildi, Y sistemine kayıyor" duyur;
  2) Ya da çok yüksek HP'li (155-190 HP) kısa bir elit misilleme filosu gönderip ardından rotasyon başlat.
- Ödül çarpanı (${cfg.reward_multiplier.toFixed(2)}x) artık Kragor av ödüllerine de doğrudan uygulanır; tehlikesiz bölgelerde taban ödülü düşük (300-440 GPL), tehlikeli bölgelerde yüksek (500-700 GPL) tut.
- Sadece geçerli JSON döndür:
{
  "kragor_zones": [
    {
      "system_id": "kusak|sinir|karanlik_kusak|sarnic_kirigi|...",
      "count": 2,
      "hp": 105,
      "bounty": 450,
      "class": "scout", "loot": "tibbi", "tons": 1,
      "next_target_system_id": "hedef_sistem_id",
      "label": "Kısa filo adı/durumu",
      "hail_tr": "Kragor korsanından pilota 1 kısa tehdit/telsiz repliği (en fazla 12 kelime)",
      "hail_en": "1 short Kragor raider radio threat to the pilot (max 12 words)"
    }
  ],
  "npc_convoys": [
    {
      "name": "Kısa konvoy adı (ör. Merkez İkmal Konvoyu)",
      "ship_id": "yuk_gemisi|madenci|kesif|mekik",
      "system_id": "merkez|kusak|sinir|...",
      "commodity": "cevher|metal|gida|teknoloji|yakit_hucresi|tibbi",
      "amount": 18,
      "hail_tr": "Konvoy kaptanından pilota 1 kısa dostane telsiz repliği (en fazla 12 kelime)",
      "hail_en": "1 short friendly convoy captain radio hail to the pilot (max 12 words)"
    }
  ],
  "intel_notice": "Filolar sektör değiştirdiyse 1 kısa Türkçe cümlelik radar istihbaratı (değişmediyse boş bırak)",
  "intel_notice_en": "If fleets moved sectors, 1 short English radar intel sentence (empty if unchanged)"
}`;

  const ai = await callOpenRouter(env, db, {
    trigger: "tactical_kragor_5m",
    systemPrompt: cfg.system_prompt,
    userPrompt,
    model: cfg.model,
  });

  let nextZones = [];
  if (ai.ok && Array.isArray(ai.data?.kragor_zones)) {
    const seen = new Set();
    for (const z of ai.data.kragor_zones) {
      const sid = String(z?.system_id || "");
      if (!sid || sid === "merkez" || !world.allSystems[sid] || seen.has(sid)) continue;
      seen.add(sid);
      const nextSid = String(z?.next_target_system_id || "");
      nextZones.push({
        ...fleetLoadout(z),
        system_id: sid,
        count: Math.max(1, Math.min(4, Math.round(Number(z.count) || 2))),
        hp: Math.max(70, Math.min(190, Math.round(Number(z.hp) || 105))),
        bounty: Math.max(280, Math.min(700, Math.round(Number(z.bounty) || 440))),
        next_target_system_id: world.allSystems[nextSid] && nextSid !== "merkez" ? nextSid : null,
        label: String(z.label || "Kragor Akıncı Filosu").slice(0, 64),
        hail_tr: String(z.hail_tr || "Motorlarını kapat pilot, bu sektör artık Kragor toprağı!").slice(0, 140),
        hail_en: String(z.hail_en || "Cut your engines pilot, this sector belongs to the Kragor!").slice(0, 140),
        expires_unix: now + 3600,
      });
      if (nextZones.length >= 3) break;
    }
  }

  // Fallback rotation if OpenRouter unavailable
  if (nextZones.length === 0 && nonMerkezIds.length > 0) {
    const idx = Math.floor(now / 300) % nonMerkezIds.length;
    const s1 = nonMerkezIds[idx];
    const s2 = nonMerkezIds[(idx + 1) % nonMerkezIds.length];
    nextZones = [
      { ...fleetLoadout(prevZones.find(z => z.system_id === s1) || {class:"scout", loot:"metal"}), system_id: s1, count: 2, hp: 100, bounty: 420, next_target_system_id: s2, label: "Kragor Akıncı Devriyesi", hail_tr: "Kargonu bırak ya da kalkanlarınla vedalaş pilot!", hail_en: "Drop your cargo or say goodbye to your shields, pilot!", expires_unix: now + 3600 },
    ];
    if (s2 !== s1) {
      nextZones.push({ ...fleetLoadout(prevZones.find(z => z.system_id === s2) || {class:"raider", loot:"yakit_hucresi"}), system_id: s2, count: 2, hp: 115, bounty: 480, next_target_system_id: nonMerkezIds[(idx + 2) % nonMerkezIds.length], label: "Kragor Öncü Filosu", hail_tr: "Kragor öncü filosu menzilde. Kaçacak yerin yok!", hail_en: "Kragor vanguard in range. Nowhere to run!", expires_unix: now + 3600 });
    }
  }

  // Do not replace a dispatch (or reset its piracy state) on each tactical
  // tick. Let existing convoys finish their published hour-long circuit.
  const nextConvoys = cfg.npc_convoys.filter(c => Number(c.expires_unix) > now).slice(0,6);
  const hasDispatch = id => nextConvoys.some(convoy => convoy.id === id);
  const validShips = new Set(["yuk_gemisi", "madenci", "kesif", "mekik"]);
  const validComms = new Set(["cevher", "metal", "gida", "teknoloji", "yakit_hucresi", "tibbi"]);
  if (ai.ok && Array.isArray(ai.data?.npc_convoys)) {
    for (let i = 0; i < ai.data.npc_convoys.length && nextConvoys.length < 6; i++) {
      const c = ai.data.npc_convoys[i];
      const sid = String(c?.system_id || "");
      if (!sid || !world.allSystems[sid]) continue;
      const dispatchId = `uni_npc_${sid}_${i + 1}`;
      if (hasDispatch(dispatchId)) continue;
      const shipId = validShips.has(String(c?.ship_id || "")) ? String(c.ship_id) : "yuk_gemisi";
      const comm = validComms.has(String(c?.commodity || "")) ? String(c.commodity) : "yakit_hucresi";
      nextConvoys.push({
        id: dispatchId,
        name: String(c?.name || "Universea Ticaret Konvoyu").slice(0, 48),
        ship_id: shipId,
        system_id: sid,
        commodity: comm,
        amount: Math.max(6, Math.min(40, Math.round(Number(c?.amount) || 16))),
        hail_tr: String(c?.hail_tr || "Selam kaptan, rotamız açık. İyi uçuşlar!").slice(0, 140),
        hail_en: String(c?.hail_en || "Greetings captain, our lane is clear. Safe travels!").slice(0, 140),
        expires_unix: now + 3600,
      });
    }
  }
  if (nextConvoys.length === 0) {
    const activeSysIds = [...new Set([
      ...activePilots.map((p) => p.system_id),
      ...activeGuests.map((g) => g.system_id),
      "merkez",
      "kusak",
    ])].filter((sid) => world.allSystems[sid]);
    const templates = [
      { name: "Lonca İkmal Konvoyu", ship_id: "yuk_gemisi", commodity: "yakit_hucresi", amount: 22, hail_tr: "İkmal konvoyundan selam kaptan, yakıt hücreleri yolda!", hail_en: "Supply convoy hailing, captain. Fuel cells are on the way!" },
      { name: "Sektör Maden Taşıyıcısı", ship_id: "madenci", commodity: "cevher", amount: 18, hail_tr: "Kuşakta cevher damarları bereketli, dikkatli uç kaptan.", hail_en: "Rich ore veins in the belt today, fly safe captain." },
      { name: "Hızlı Tıbbi Kurye", ship_id: "mekik", commodity: "tibbi", amount: 10, hail_tr: "Acil tıbbi kargo taşıyoruz, koridoru açık tut kaptan.", hail_en: "Carrying urgent medical supplies, keep the lane clear captain." },
      { name: "Sınır Keşif Eskortu", ship_id: "kesif", commodity: "teknoloji", amount: 12, hail_tr: "Sınır sensörleri temiz görünüyor, iyi yolculuklar pilot.", hail_en: "Frontier sensors look clear, safe journey pilot." },
    ];
    for (let i = 0; i < activeSysIds.length && nextConvoys.length < 6; i++) {
      const sid = activeSysIds[i];
      const t = templates[i % templates.length];
      nextConvoys.push({
        id: `uni_npc_${sid}_1`,
        name: t.name,
        ship_id: t.ship_id,
        system_id: sid,
        commodity: t.commodity,
        amount: t.amount,
        hail_tr: t.hail_tr,
        hail_en: t.hail_en,
        expires_unix: now + 3600,
      });
    }
  }

  const prevSig = prevZones.map((z) => z.system_id).sort().join(",");
  const nextSig = nextZones.map((z) => z.system_id).sort().join(",");

  await setUniverseaConfig(db, {
    kragor_zones_json: JSON.stringify(nextZones),
    npc_convoys_json: JSON.stringify(nextConvoys),
    last_tactical_unix: now,
  });

  const trimClean = (s, max) => {
    const t = String(s || "").trim();
    if (t.length <= max) return t;
    const cut = t.slice(0, max);
    const lastSpace = cut.lastIndexOf(" ");
    return (lastSpace > max * 0.6 ? cut.slice(0, lastSpace) : cut).replace(/[,;:\-]+$/, "") + "…";
  };
  const intel = ai.ok && typeof ai.data?.intel_notice === "string" ? trimClean(ai.data.intel_notice, 420) : "";
  const intelEn = ai.ok && typeof ai.data?.intel_notice_en === "string" ? trimClean(ai.data.intel_notice_en, 420) : "";
  if (nextSig !== prevSig && nextZones.length > 0) {
    const fallbackIntel = `⚔️ KRAGOR FİLO HAREKETİ: ${nextZones
      .map((z) => {
        const curN = world.allSystems[z.system_id]?.name || z.system_id;
        const nxtN = z.next_target_system_id ? (world.allSystems[z.next_target_system_id]?.name || z.next_target_system_id) : null;
        return `${curN} (${z.count} gemi${nxtN ? ` → ${nxtN} yönüne` : ""})`;
      })
      .join(" · ")}`;
    const fallbackIntelEn = `⚔️ KRAGOR FLEET MOVEMENT: ${nextZones
      .map((z) => {
        const curN = world.allSystems[z.system_id]?.name || z.system_id;
        const nxtN = z.next_target_system_id ? (world.allSystems[z.next_target_system_id]?.name || z.next_target_system_id) : null;
        return `${curN} (${z.count} ships${nxtN ? ` → heading to ${nxtN}` : ""})`;
      })
      .join(" · ")}`;
    await db.prepare("INSERT INTO global_notices (kind, text, text_en, ts_unix) VALUES (?1,?2,?3,?4)")
      .bind("kragor", intel ? `⚔️ ${intel}` : fallbackIntel, intelEn ? `⚔️ ${intelEn}` : fallbackIntelEn, now).run().catch(() => {});
  }

  const activeSysSet = new Set([
    ...activePilots.map((p) => p.system_id),
    ...activeGuests.map((g) => g.system_id),
  ].filter(Boolean));
  const preferKragor = nextSig !== prevSig || Math.floor(now / 300) % 2 === 0;
  for (const sid of activeSysSet) {
    const z = nextZones.find((zone) => zone.system_id === sid);
    const c = nextConvoys.find((conv) => conv.system_id === sid);
    let radioMsg = null;
    if (z && (preferKragor || !c) && (z.hail_tr || z.hail_en)) {
      radioMsg = {
        pilot_name: z.label || "Kragor Akıncı Filosu",
        ship_name: "__kragor__",
        text: `${z.hail_tr || z.hail_en}  |  EN: ${z.hail_en || z.hail_tr}`,
      };
    } else if (c && (c.hail_tr || c.hail_en)) {
      radioMsg = {
        pilot_name: c.name || "Lonca Konvoyu",
        ship_name: "__npc__",
        text: `${c.hail_tr || c.hail_en}  |  EN: ${c.hail_en || c.hail_tr}`,
      };
    }
    if (!radioMsg) continue;
    const chanId = `__system__:${sid}`;
    const latest = await db
      .prepare("SELECT pilot_name, text FROM station_chat WHERE station_id = ?1 ORDER BY id DESC LIMIT 1")
      .bind(chanId)
      .first()
      .catch(() => null);
    if (!latest || latest.pilot_name !== radioMsg.pilot_name || latest.text !== radioMsg.text) {
      await db
        .prepare("INSERT INTO station_chat (station_id, pilot_name, ship_name, text, ts_unix) VALUES (?1, ?2, ?3, ?4, ?5)")
        .bind(chanId, radioMsg.pilot_name, radioMsg.ship_name, radioMsg.text, now)
        .run()
        .catch(() => {});
    }
  }

  return { ok: true, used_ai: Boolean(ai.ok), active_pilots: activePilots.length + activeGuests.length, zones: nextZones };
}
