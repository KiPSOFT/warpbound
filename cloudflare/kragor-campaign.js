// Persistent in-game campaign. Mobile Kragor raids and their tactical tick are independent.
import { BASE_HULL, baseStrikeDamage, weaponCooldownMs } from "./combat-balance.js";
import { chartedSystemGraph } from "./station-demand.js";
const integer = (value, fallback, min, max) => {
  const n = Number.parseInt(value, 10);
  return Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : fallback;
};

const SCAN_RANGE = 8000;
const STRIKE_RANGE = 1800;
// Legacy rows store a 0–120 hull scale. Preserve their existing health
// percentage and record new actual damage separately, without rewriting D1.
const LEGACY_HULL = 120;
const maxHull = `(CASE WHEN b.active_unix IS NULL THEN ${BASE_HULL.construction_hull} ELSE ${BASE_HULL.active_hull} END)`;
const currentHull = `MAX(0, b.hp * ${maxHull} / ${LEGACY_HULL} - COALESCE(d.damage,0))`;
const safeSystem = "merkez";
// Starting new construction (not existing work) is blocked after a loss.
// These use durable destruction/control timestamps, never a transient AI choice.
const REBUILD_SECONDS = 12 * 60 * 60;
const LIBERATION_SECONDS = 24 * 60 * 60;

function rebuildBlocked(rows, control, now) {
  const live = rows.some(b => b.destroyed_unix == null);
  const delay = live ? REBUILD_SECONDS : LIBERATION_SECONDS;
  return rows.some(b => b.destroyed_unix != null && b.destroyed_unix > now - delay)
    || (control?.owner === "federation" && control.changed_unix > now - LIBERATION_SECONDS);
}

export function campaignConfig(env = {}) {
  const constructionSeconds = integer(env.KRAGOR_CONSTRUCTION_SECONDS, 86400, 60, 604800);
  const allowedSystems = String(env.KRAGOR_CAMPAIGN_SYSTEMS || "").trim();
  return {
    constructionSeconds,
    spawnInterval: integer(env.KRAGOR_SPAWN_SECONDS, constructionSeconds, 60, 604800),
    threshold: integer(env.KRAGOR_BASE_THRESHOLD, 3, 1, 8),
    restrictSystems: Boolean(allowedSystems),
    systems: [...new Set(allowedSystems
      .split(",").map(s => s.trim()).filter(s => /^[a-z0-9_:-]{1,64}$/.test(s) && s !== safeSystem))].slice(0, 8),
  };
}

const migrated = new WeakSet();
export async function ensureKragorCampaign(db) {
  if (migrated.has(db)) return;
  // Idempotent DDL is safe if two requests hit a fresh binding at once.
  // Never share a pending D1 I/O promise across different Worker requests.
  await installKragorTables(db);
  migrated.add(db);
}

async function installKragorTables(db) {
  await db.batch([
    db.prepare(`CREATE TABLE IF NOT EXISTS kragor_bases (
      id TEXT PRIMARY KEY, system_id TEXT NOT NULL, anchor_id TEXT NOT NULL,
      x REAL NOT NULL, y REAL NOT NULL, z REAL NOT NULL, hp INTEGER NOT NULL,
      created_unix INTEGER NOT NULL, ready_unix INTEGER NOT NULL, active_unix INTEGER,
      destroyed_unix INTEGER, CHECK (hp BETWEEN 0 AND 120)
    )`),
    db.prepare(`CREATE TABLE IF NOT EXISTS kragor_base_damage (
      base_id TEXT PRIMARY KEY, damage INTEGER NOT NULL
    )`),
    db.prepare(`CREATE TABLE IF NOT EXISTS kragor_base_defense (
      base_id TEXT PRIMARY KEY, priority INTEGER NOT NULL CHECK (priority BETWEEN 1 AND 5),
      guard_count INTEGER NOT NULL CHECK (guard_count BETWEEN 2 AND 5), decided_unix INTEGER NOT NULL
    )`),
    db.prepare(`CREATE TABLE IF NOT EXISTS kragor_control (
      system_id TEXT PRIMARY KEY, owner TEXT NOT NULL CHECK (owner IN ('federation','kragor')),
      changed_unix INTEGER NOT NULL
    )`),
    db.prepare(`CREATE TABLE IF NOT EXISTS kragor_surveys (
      base_id TEXT NOT NULL, pilot_name TEXT NOT NULL, PRIMARY KEY(base_id, pilot_name)
    )`),
    db.prepare(`CREATE TABLE IF NOT EXISTS kragor_strikes (
      id TEXT PRIMARY KEY, base_id TEXT NOT NULL, pilot_name TEXT NOT NULL,
      damage INTEGER NOT NULL, ts_unix REAL NOT NULL
    )`),
  ]);
  await db.batch([
    db.prepare("CREATE INDEX IF NOT EXISTS kragor_base_system ON kragor_bases(system_id, created_unix)"),
    db.prepare("CREATE INDEX IF NOT EXISTS kragor_base_destroyed_system ON kragor_bases(system_id, destroyed_unix) WHERE destroyed_unix IS NOT NULL"),
    db.prepare("CREATE INDEX IF NOT EXISTS kragor_base_deadline ON kragor_bases(ready_unix) WHERE destroyed_unix IS NULL AND active_unix IS NULL"),
    db.prepare("CREATE INDEX IF NOT EXISTS kragor_strike_pilot ON kragor_strikes(pilot_name, ts_unix)"),
    db.prepare("CREATE INDEX IF NOT EXISTS kragor_strike_base ON kragor_strikes(base_id, pilot_name)"),
  ]);
}

function updateControl(db, now, threshold, system = null) {
  const filter = system ? " AND system_id = ?3" : "";
  const current = system ? " AND kragor_control.system_id = ?3" : "";
  const filterBy = query => {
    const stmt = db.prepare(query);
    return system ? stmt.bind(now, threshold, system) : stmt.bind(now, threshold);
  };
  return [
    filterBy(`INSERT INTO kragor_control (system_id, owner, changed_unix)
      SELECT system_id, 'kragor', ?1 FROM kragor_bases
      WHERE active_unix IS NOT NULL AND destroyed_unix IS NULL AND system_id != 'merkez'${filter}
      GROUP BY system_id HAVING COUNT(*) >= ?2
      ON CONFLICT(system_id) DO UPDATE SET owner = excluded.owner, changed_unix = excluded.changed_unix
      WHERE kragor_control.owner != 'kragor'`),
    filterBy(`UPDATE kragor_control SET owner = 'federation', changed_unix = ?1
      WHERE owner = 'kragor' AND ?2 > 0${current} AND NOT EXISTS (
        SELECT 1 FROM kragor_bases WHERE kragor_bases.system_id = kragor_control.system_id
          AND active_unix IS NOT NULL AND destroyed_unix IS NULL
      )`),
  ];
}

// Timestamp-based, not presence-based. We retain an explicit owner to distinguish
// a system with two active bases that has been captured from one not yet captured.
export async function resolveKragorDeadlines(db, now, config) {
  const due = await db.prepare(`SELECT 1 AS due FROM kragor_bases
    WHERE active_unix IS NULL AND destroyed_unix IS NULL AND ready_unix <= ?1 LIMIT 1`).bind(now).first();
  if (!due) return;
  await db.batch([
    db.prepare(`UPDATE kragor_bases SET active_unix = ready_unix
      WHERE active_unix IS NULL AND destroyed_unix IS NULL AND ready_unix <= ?1`).bind(now),
    ...updateControl(db, now, config.threshold),
  ]);
}

const usableLocation = p => Array.isArray(p) && p.length === 3 && p.every(Number.isFinite);
const normalizedSystem = (world, id) => (world.allSystems || world.SYSTEMS)[id];
const listBodies = world => Object.values(world.allBodies || world.BODIES);
function candidate(world, system, used) {
  const bodies = listBodies(world);
  const anchors = bodies.filter(b => b.system_id === system && !b.lane_id && b.kind !== "star"
    && b.planet_type !== "star" && !b.namable && b.radius < 4600 && usableLocation(b.pos));
  const pool = anchors.filter(a => used[a.id] !== true);
  const stations = Object.values(world.allStations || world.STATIONS).filter(s => s.system_id === system);
  if (!pool.length) return null;
  for (let i = 0; i < 12; i++) {
    const r = crypto.getRandomValues(new Uint32Array(4));
    const anchor = pool[r[0] % pool.length];
    // The game's normal body approach arrives on the -Z side. Keep a site
    // in scanner reach of that arrival while not publishing its exact offset.
    const angle = -Math.PI / 2 + (r[1] / 2 ** 32 - 0.5) * Math.PI * 0.65;
    const d = Number(anchor.radius) + 1650 + (r[3] % 651);
    const point = [anchor.pos[0] + Math.cos(angle) * d, anchor.pos[1] + (r[2] % 801) - 400,
      anchor.pos[2] + Math.sin(angle) * d];
    const clear = (obj, margin) => !usableLocation(obj.pos) || Math.hypot(
      ...point.map((p, j) => p - obj.pos[j])) > Number(obj.radius || 0) + margin;
    if (bodies.every(b => b.system_id !== system || clear(b, 1200)) && stations.every(s => clear(s, 4600))) {
      return { anchor: anchor.id, point };
    }
  }
  return null;
}

// Send only viable IDs and strategic aggregates to Universea. Neither
// untrusted model text nor the model itself determines the exact coordinates.
export async function kragorConstructionOptions(db, now, config, world) {
  const allSystems = world.allSystems || world.SYSTEMS;
  const laneRows = await db.prepare("SELECT lane_id, discovered FROM warp_lanes").all();
  const graph = chartedSystemGraph({...world, allSystems}, laneRows.results || []);
  const reachable = new Set([safeSystem]);
  const pending = [safeSystem];
  while (pending.length) {
    for (const [systemId] of graph.get(pending.pop()) || []) {
      if (reachable.has(systemId)) continue;
      reachable.add(systemId);
      pending.push(systemId);
    }
  }
  const systems = Object.values(allSystems)
    .filter(s => s.id !== safeSystem && reachable.has(s.id)
      && (!config.restrictSystems || config.systems.includes(s.id)));
  const bases = await db.prepare(`SELECT system_id, anchor_id, created_unix, active_unix, destroyed_unix
    FROM kragor_bases WHERE destroyed_unix IS NULL OR created_unix > ?1 OR destroyed_unix > ?2`)
    .bind(now - config.spawnInterval, now - LIBERATION_SECONDS).all();
  const owners = await db.prepare("SELECT system_id, owner, changed_unix FROM kragor_control").all();
  const controls = new Map((owners.results || []).map(o => [o.system_id, o]));
  const opStations = Object.values(world.allStations || world.STATIONS).filter(s => !s.under_construction);
  const candidates = [];
  for (const system of systems) {
    const rows = (bases.results || []).filter(b => b.system_id === system.id);
    const live = rows.filter(b => b.destroyed_unix == null);
    if (live.length >= config.threshold || rows.some(b => b.created_unix > now - config.spawnInterval)
        || rebuildBlocked(rows, controls.get(system.id), now)) continue;
    const used = Object.fromEntries(live.map(b => [b.anchor_id, true]));
    if (!candidate(world, system.id, used)) continue;
    candidates.push({
      system_id: system.id,
      owner: controls.get(system.id)?.owner || "federation",
      active_bases: live.filter(b => b.active_unix != null).length,
      constructing: live.filter(b => b.active_unix == null).length,
      operating_ports: opStations.filter(s => s.system_id === system.id).length,
    });
  }
  return candidates;
}

// A higher strategic priority constrains the model to a larger garrison.
const defenseRanges = [[2,2], [2,3], [3,4], [4,5], [5,5]];
function validDefense(entry) {
  const priority = entry?.priority;
  const count = entry?.guard_count;
  const range = Number.isInteger(priority) ? defenseRanges[priority - 1] : null;
  return range && Number.isInteger(count) && count >= range[0] && count <= range[1];
}

export async function kragorDefenseOptions(db) {
  const rows = await db.prepare(`SELECT b.id AS base_id, b.system_id, ${currentHull} AS hp, ${maxHull} AS max_hp,
      CASE WHEN b.active_unix IS NULL THEN 'constructing' ELSE 'active' END AS stage,
      COALESCE(c.owner,'federation') AS owner, f.priority, f.guard_count
    FROM kragor_bases b
    LEFT JOIN kragor_base_damage d ON d.base_id=b.id
    LEFT JOIN kragor_control c USING (system_id)
    LEFT JOIN kragor_base_defense f ON f.base_id=b.id
    WHERE b.destroyed_unix IS NULL AND b.system_id != 'merkez'
    ORDER BY f.priority IS NOT NULL, COALESCE(f.decided_unix,0), b.created_unix, b.id LIMIT 48`).all();
  return rows.results || [];
}

function defenseWrite(db, id, entry, now) {
  return db.prepare(`INSERT INTO kragor_base_defense(base_id, priority, guard_count, decided_unix)
    SELECT id, ?2, ?3, ?4 FROM kragor_bases WHERE id=?1 AND destroyed_unix IS NULL AND system_id!='merkez'
    ON CONFLICT(base_id) DO UPDATE SET priority=excluded.priority, guard_count=excluded.guard_count,
      decided_unix=excluded.decided_unix WHERE excluded.decided_unix >= kragor_base_defense.decided_unix`)
    .bind(id, entry.priority, entry.guard_count, now);
}

export async function applyKragorDefense(db, now, choices, options) {
  if (!Array.isArray(choices)) return 0;
  const allowed = new Set(options.map(b => b.base_id));
  const seen = new Set();
  const writes = [];
  for (const entry of choices.slice(0,48)) {
    const id = entry?.base_id;
    if (!allowed.has(id) || seen.has(id) || !validDefense(entry)) continue;
    seen.add(id);
    writes.push(defenseWrite(db, id, entry, now));
  }
  if (!writes.length) return 0;
  return (await db.batch(writes)).reduce((n,row) => n + (row.meta?.changes || 0), 0);
}

export async function startChosenKragorConstruction(db, now, config, world, modelId, options, defense = null) {
  if (typeof modelId !== "string" || modelId === safeSystem
      || !options.some(entry => entry.system_id === modelId) || !normalizedSystem(world, modelId)) return null;
  const recentlyUsed = await db.prepare(`SELECT anchor_id, x, y, z FROM kragor_bases
    WHERE system_id = ?1 AND destroyed_unix IS NULL`).bind(modelId).all();
  const used = Object.fromEntries((recentlyUsed.results || []).map(b => [b.anchor_id, true]));
  const next = candidate(world, modelId, used);
  if (!next) return null;
  const id = `kb_${crypto.randomUUID()}`;
  const insert = db.prepare(`INSERT INTO kragor_bases (id, system_id, anchor_id, x, y, z, hp, created_unix, ready_unix)
    SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
    WHERE ?2 != 'merkez' AND NOT EXISTS (
      SELECT 1 FROM kragor_bases WHERE system_id = ?2 AND created_unix > ?10
    ) AND (SELECT COUNT(*) FROM kragor_bases WHERE system_id = ?2 AND destroyed_unix IS NULL) < ?11
    AND NOT EXISTS (
      SELECT 1 FROM kragor_bases WHERE system_id = ?2 AND anchor_id = ?3 AND destroyed_unix IS NULL
    )
    AND NOT EXISTS (
      SELECT 1 FROM kragor_bases WHERE created_unix >= ?12
    )
    -- Recheck losses atomically. A fresh base ID, another anchor, or a
    -- stale option from before a strike cannot bypass either cooldown.
    AND NOT EXISTS (
      SELECT 1 FROM kragor_bases WHERE system_id = ?2 AND destroyed_unix > ?13
    )
    AND (EXISTS (
      SELECT 1 FROM kragor_bases WHERE system_id = ?2 AND destroyed_unix IS NULL
    ) OR NOT EXISTS (
      SELECT 1 FROM kragor_bases WHERE system_id = ?2 AND destroyed_unix > ?14
    ))
    AND NOT EXISTS (
      SELECT 1 FROM kragor_control WHERE system_id = ?2 AND owner = 'federation' AND changed_unix > ?14
    )`).bind(id,modelId,next.anchor,...next.point,LEGACY_HULL,now,now+config.constructionSeconds,
      now-config.spawnInterval,config.threshold,now-5*60,now-REBUILD_SECONDS,now-LIBERATION_SECONDS);
  const [result] = await db.batch(validDefense(defense) ? [insert, defenseWrite(db,id,defense,now)] : [insert]);
  return result.meta.changes === 1 ? { id, system_id:modelId } : null;
}

export async function campaignSnapshot(db, now, config, world, pilot = null) {
  await resolveKragorDeadlines(db, now, config);
  const [bases, owners] = await Promise.all([
    db.prepare(`SELECT b.*, ${currentHull} AS current_hp, ${maxHull} AS max_hp, f.priority, f.guard_count,
      CASE WHEN EXISTS (
        SELECT 1 FROM kragor_surveys s WHERE s.base_id = b.id AND s.pilot_name = ?1
      ) THEN 1 ELSE 0 END AS surveyed,
      (SELECT COUNT(DISTINCT h.pilot_name) FROM kragor_strikes h WHERE h.base_id = b.id) AS contributors,
      (SELECT COALESCE(SUM(h.damage),0) FROM kragor_strikes h WHERE h.base_id = b.id AND h.pilot_name = ?1) AS your_damage
      FROM kragor_bases b LEFT JOIN kragor_base_defense f ON f.base_id=b.id
      LEFT JOIN kragor_base_damage d ON d.base_id=b.id
      WHERE b.destroyed_unix IS NULL OR b.destroyed_unix > ?2
      ORDER BY COALESCE(f.priority,1) DESC, b.created_unix DESC, b.id`).bind(pilot?.pilot_name || "", now - 86400).all(),
    db.prepare("SELECT system_id, owner, changed_unix FROM kragor_control").all(),
  ]);
  const control = new Map(owners.results?.map(s => [s.system_id, s]));
  const anchor = new Map(listBodies(world).map(b => [b.id, b]));
  const groups = new Map();
  for (const row of bases.results || []) {
    if (row.system_id === safeSystem) continue;
    const state = row.destroyed_unix != null ? "destroyed" : row.active_unix != null ? "active" : "constructing";
    const system = normalizedSystem(world, row.system_id);
    if (!system) continue;
    const status = control.get(row.system_id);
    if (!groups.has(row.system_id)) groups.set(row.system_id, {
      system_id: row.system_id, name: system.name, name_en: system.name_en || system.name,
      owner: status?.owner || "federation", changed_unix: status?.changed_unix || null,
      active_bases: 0, threshold: config.threshold, bases: [],
    });
    const group = groups.get(row.system_id);
    if (state === "active") group.active_bases += 1;
    const body = anchor.get(row.anchor_id);
    group.bases.push({
      id: row.id, state, hp: row.current_hp, max_hp: row.max_hp, ready_unix: row.ready_unix,
      remaining_seconds: Math.max(0, row.ready_unix - now),
      destroyed_unix: row.destroyed_unix, anchor_id: row.anchor_id,
      anchor_name: body?.name || row.anchor_id, anchor_name_en: body?.name_en || body?.name || row.anchor_id,
      contributors: row.contributors, your_damage: row.your_damage,
      defense_priority: row.priority,
      guard_count: state === "destroyed" ? 0 : integer(row.guard_count, 2, 2, 5),
      // Preserve per-pilot discovery across a rescue, warp, and reconnect.
      // Known distant bases carry only their surveyed flag; exact coordinates
      // are released solely in the pilot's current system. Public Pano gets
      // neither personal discovery state nor coordinates.
      ...(pilot?.pilot_name ? { surveyed: Boolean(row.surveyed && state !== "destroyed") } : {}),
      ...(pilot?.pilot_name && row.surveyed && row.system_id === pilot.system_id && state !== "destroyed"
        ? { pos: [row.x, row.y, row.z] } : {}),
    });
  }
  return { systems: [...groups.values()], scan_range: SCAN_RANGE, strike_range: STRIKE_RANGE };
}

// Geometry is checked against the authenticated pilot's stored pose. The client
// never gets to submit positions or damage, and discovery belongs to each pilot.
const failure = (error, error_en, status = 400) => ({ ok: false, error, error_en, status });
export async function kragorCampaignAction(db, body, pilot, now, config, world, strikeMs = now * 1000) {
  if (pilot.system_id === safeSystem || pilot.docked_station_id || pilot.autopilot_json) {
    return failure("Önce hedef yıldız sistemine uçun ve manuel uçuşa geçin.", "Fly to the target star system and switch to manual flight.");
  }
  const id = String(body.base_id || "");
  if (!/^kb_[0-9a-f-]{36}$/.test(id)) return failure("Kragor üssü bulunamadı.", "Kragor base not found.", 404);
  await resolveKragorDeadlines(db, now, config);
  const base = await db.prepare(`SELECT * FROM kragor_bases WHERE id = ?1
    AND system_id = ?2 AND destroyed_unix IS NULL`).bind(id, pilot.system_id).first();
  if (!base) return failure("Kragor üssü bu sistemde değil veya zaten yok edildi.", "This Kragor base is in another system or already destroyed.", 404);
  const distance = Math.hypot(pilot.pos_x - base.x, pilot.pos_y - base.y, pilot.pos_z - base.z);
  const poseGuard = rangeParam => `EXISTS (
    SELECT 1 FROM pilots p WHERE p.pilot_name = ?2 AND p.system_id = b.system_id AND p.token = ?4
      AND p.docked_station_id IS NULL AND p.autopilot_json IS NULL
      AND (p.pos_x-b.x)*(p.pos_x-b.x)+(p.pos_y-b.y)*(p.pos_y-b.y)+(p.pos_z-b.z)*(p.pos_z-b.z) <= ${rangeParam}
  )`;
  if (body.cmd === "scan_kragor_base") {
    if (!(distance <= SCAN_RANGE)) return failure("Sinyal menzil dışında. İstihbaratta belirtilen gök cismine yaklaşın.", "Signal out of range. Approach the celestial body in the intelligence report.");
    await db.prepare(`INSERT OR IGNORE INTO kragor_surveys (base_id, pilot_name)
      SELECT b.id, ?2 FROM kragor_bases b WHERE b.id = ?1 AND b.destroyed_unix IS NULL
      AND ${poseGuard("?3")}`).bind(id, pilot.pilot_name, SCAN_RANGE ** 2, pilot.token).run();
    const surveyed = await db.prepare("SELECT 1 AS found FROM kragor_surveys WHERE base_id = ?1 AND pilot_name = ?2")
      .bind(id, pilot.pilot_name).first();
    return surveyed ? { ok: true, message: "Kragor üssünün konumu kokpitte işaretlendi.", message_en: "Kragor base marked in the cockpit." }
      : failure("Tarama sırasında hedef veya konum değişti.", "The target or position changed during the scan.", 409);
  }
  if (!(distance <= STRIKE_RANGE)) return failure("Ateş menziline girmek için Kragor üssüne yaklaşın.", "Approach the Kragor base to reach firing range.");
  const strike = crypto.randomUUID();
  const star = normalizedSystem(world, base.system_id);
  const anchor = (world.allBodies || world.BODIES)[base.anchor_id];
  const nameTr = star?.name || base.system_id;
  const nameEn = star?.name_en || nameTr;
  const regionTr = anchor?.name || null;
  const regionEn = anchor?.name_en || regionTr;
  const placeTr = regionTr ? `${nameTr} / ${regionTr}` : nameTr;
  const placeEn = regionEn ? `${nameEn} / ${regionEn}` : nameEn;
  const noticeTr = `🌌 [UNIVERSEA] ${placeTr}: Kragor üssü yok edildi.`;
  const noticeEn = `🌌 [UNIVERSEA] ${placeEn}: A Kragor base has been destroyed.`;
  // Keep campaign/deadline timestamps in whole seconds. Strike timing uses
  // the trusted Worker clock in milliseconds; legacy SQLite INTEGER-affinity
  // ts_unix accepts fractional REAL seconds with no migration or history loss.
  const hit = baseStrikeDamage(pilot.ship_id,pilot.weapon_level);
  const cooldownMs = weaponCooldownMs(pilot.weapon_level);
  const writes = await db.batch([
    db.prepare(`INSERT INTO kragor_strikes (id, base_id, pilot_name, damage, ts_unix)
      SELECT ?5, b.id, ?2, MIN(${currentHull}, ?8), ?6 / 1000.0
      FROM kragor_bases b LEFT JOIN kragor_base_damage d ON d.base_id=b.id
      WHERE b.id = ?1 AND b.destroyed_unix IS NULL AND ${currentHull} > 0
      AND ${poseGuard("?3")}
      AND EXISTS (SELECT 1 FROM pilots WHERE pilot_name=?2 AND ship_id=?9 AND COALESCE(weapon_level,0)=?10)
      AND EXISTS (SELECT 1 FROM kragor_surveys s WHERE s.base_id = b.id AND s.pilot_name = ?2)
      AND NOT EXISTS (SELECT 1 FROM kragor_strikes h WHERE h.pilot_name = ?2 AND h.ts_unix > (?6 - ?7) / 1000.0)
    `).bind(id, pilot.pilot_name, STRIKE_RANGE ** 2, pilot.token, strike, strikeMs, cooldownMs, hit, pilot.ship_id, pilot.weapon_level || 0),
    db.prepare(`INSERT INTO kragor_base_damage(base_id,damage)
      SELECT base_id,damage FROM kragor_strikes WHERE id=?1
      ON CONFLICT(base_id) DO UPDATE SET damage=kragor_base_damage.damage+excluded.damage`).bind(strike),
    db.prepare(`UPDATE kragor_bases AS b SET hp=0,destroyed_unix=?3
      WHERE b.id=?2 AND b.destroyed_unix IS NULL AND EXISTS (SELECT 1 FROM kragor_strikes WHERE id=?1)
      AND (SELECT d.damage FROM kragor_base_damage d WHERE d.base_id=b.id) >= b.hp * ${maxHull} / ${LEGACY_HULL}
      `).bind(strike,id,now),
    // Publish only for the atomic update which actually took the last HP.
    // A retried or concurrent strike cannot re-announce a destroyed base.
    db.prepare(`INSERT INTO global_notices (kind, text, text_en, ts_unix)
      SELECT 'universea_news', ?1, ?2, ?3 WHERE changes() = 1 AND EXISTS (
        SELECT 1 FROM kragor_bases WHERE id = ?4 AND hp = 0 AND destroyed_unix = ?3
      )`).bind(noticeTr, noticeEn, now, id),
    ...updateControl(db, now, config.threshold, pilot.system_id),
  ]);
  if (!writes[0]?.meta?.changes) return failure("Üs atışı geçerli değil; tarama, menzil ve silah hazırlığını kontrol edin.", "Invalid base strike; check scan, range and weapon readiness.", 409);
  const destroyed = writes[3]?.meta?.changes === 1;
  const remaining = await db.prepare(`SELECT ${currentHull} AS hp,${maxHull} AS max_hp FROM kragor_bases b
    LEFT JOIN kragor_base_damage d ON d.base_id=b.id WHERE b.id=?1`).bind(id).first();
  return {
    ok: true,
    message: destroyed ? "Kragor üssü yok edildi." : `Kragor üssü vuruldu · ${remaining.hp}/${remaining.max_hp} gövde`,
    message_en: destroyed ? "Kragor base destroyed." : `Kragor base hit · ${remaining.hp}/${remaining.max_hp} hull`,
  };
}
