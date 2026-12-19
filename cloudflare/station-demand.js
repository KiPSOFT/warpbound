// Server-owned service-demand rules. Fuel cells are cargo, not station tank fuel.
export const STATION_DEMAND_WINDOW_SEC = 72 * 3600;
export const CREATE_STATION_DEMAND_TABLE = `
CREATE TABLE IF NOT EXISTS station_service_signals (
  system_id TEXT NOT NULL,
  pilot_name TEXT NOT NULL,
  kind TEXT NOT NULL,
  observed_unix INTEGER NOT NULL,
  pos_x REAL NOT NULL,
  pos_y REAL NOT NULL,
  pos_z REAL NOT NULL,
  PRIMARY KEY (system_id, pilot_name, kind)
)`;

// Matches the public lanes and unupgraded ship specs in yorunge-core.
const BASE_LANES = [
  ["merkez_kusak", "merkez", "kusak", 7.9, true],
  ["kusak_sinir", "kusak", "sinir", 8.8, true],
  ["merkez_sinir", "merkez", "sinir", 14.4, true],
  ["sinir_karanlik", "sinir", "karanlik_kusak", 9.0, false],
];
const STARTER = { tank: 100, range: 10.5, burn: 3.4 };
const SUPPORT = { tank: 205, range: 15.5, burn: 3.5 };
const ARRIVAL = [0, 45, 450];
const LOCAL_FUEL_GAP = 16;
const ROUND_TRIP_GAP_PCT = 60;
const MIN_DISTINCT_PILOTS = 2;
const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const validPos = p => Array.isArray(p) && p.length === 3 && p.every(Number.isFinite);
const cruiseFuel = meters => Math.max(1, Math.ceil(meters / 1000 * 0.85));

export async function recordStationServiceSignal(db, pilot, kind, now) {
  const pos = [pilot.pos_x, pilot.pos_y, pilot.pos_z];
  if (!validPos(pos) || !pilot.system_id || !pilot.pilot_name || !["emergency_refuel", "fuel_exhausted"].includes(kind)) return;
  await db.prepare(`
    INSERT INTO station_service_signals(system_id,pilot_name,kind,observed_unix,pos_x,pos_y,pos_z)
    VALUES (?1,?2,?3,?4,?5,?6,?7)
    ON CONFLICT(system_id,pilot_name,kind) DO UPDATE SET
      observed_unix=excluded.observed_unix,pos_x=excluded.pos_x,pos_y=excluded.pos_y,pos_z=excluded.pos_z
    WHERE excluded.observed_unix >= station_service_signals.observed_unix
  `).bind(pilot.system_id, pilot.pilot_name, kind, now, ...pos).run();
}

export async function loadStationServiceSignals(db, now) {
  const cutoff = now - STATION_DEMAND_WINDOW_SEC;
  await db.prepare("DELETE FROM station_service_signals WHERE observed_unix < ?1").bind(cutoff).run();
  return (await db.prepare(`SELECT * FROM station_service_signals
    WHERE observed_unix >= ?1 ORDER BY observed_unix DESC`).bind(cutoff).all()).results || [];
}

export function chartedSystemGraph(world, laneRows) {
  const flags = new Map(laneRows.map(row => [row.lane_id, Boolean(row.discovered)]));
  const lanes = [
    ...BASE_LANES,
    ...(world.dynamicSystems || []).map(s => [s.lane_id, s.parent_system_id, s.id, Number(s.distance_ly), true]),
  ];
  const graph = new Map();
  for (const [id, a, b, length, initiallyOpen] of lanes) {
    if (!(flags.get(id) ?? initiallyOpen) || !world.allSystems[a] || !world.allSystems[b] || !Number.isFinite(length) || length <= 0) continue;
    if (!graph.has(a)) graph.set(a, []);
    if (!graph.has(b)) graph.set(b, []);
    graph.get(a).push([b, length]);
    graph.get(b).push([a, length]);
  }
  return graph;
}

// Matches route preview: charted hops within warp range, then estimated fuel at that distance.
// Same-system service is estimated from actual 3D port and incident locations.
function nearestService(systemId, position, openPorts, graph, ship) {
  let best = null;
  const bySystem = new Map();
  for (const port of openPorts) {
    if (!bySystem.has(port.system_id)) bySystem.set(port.system_id, []);
    bySystem.get(port.system_id).push(port);
  }
  const distance = new Map([[systemId, 0]]);
  const seen = new Set();
  for (;;) {
    const next = [...distance].filter(([node]) => !seen.has(node)).sort((a, b) => a[1] - b[1])[0];
    if (!next) break;
    const [node, ly] = next;
    seen.add(node);
    for (const port of bySystem.get(node) || []) {
      const fuel = node === systemId ? cruiseFuel(dist(position, port.pos)) : Math.ceil(ly * ship.burn + 1.71);
      if (!best || fuel < best.fuel) best = { port, fuel, ly };
    }
    for (const [neighbor, length] of graph.get(node) || []) {
      if (length <= ship.range && ly + length < (distance.get(neighbor) ?? Infinity)) distance.set(neighbor, ly + length);
    }
  }
  return best;
}

export function stationServiceCandidates(world, laneRows = [], signals = [], excluded = new Set()) {
  const stations = Object.values(world.allStations);
  const openPorts = stations.filter(s => !s.under_construction && !excluded.has(s.system_id) && validPos(s.pos));
  const blocked = new Set([
    ...excluded,
    ...stations.filter(s => s.under_construction).map(s => s.system_id),
    ...(world.stationProjects || []).filter(p => p.status === "active").map(p => p.system_id),
  ]);
  const graph = chartedSystemGraph(world, laneRows);
  const candidates = [];
  for (const system of Object.values(world.allSystems)) {
    const systemId = system.id;
    if (blocked.has(systemId)) continue;
    const starter = nearestService(systemId, ARRIVAL, openPorts, graph, STARTER);
    const support = nearestService(systemId, ARRIVAL, openPorts, graph, SUPPORT);
    const hasLocal = openPorts.some(s => s.system_id === systemId);
    // A new site must itself be reachable for practical material delivery.
    if (!hasLocal && (!support || 2 * support.fuel > SUPPORT.tank)) continue;

    const demandPositions = new Map();
    for (const s of signals) {
      if (s.system_id !== systemId || demandPositions.has(s.pilot_name)) continue;
      const pos = [s.pos_x, s.pos_y, s.pos_z];
      if (!validPos(pos)) continue;
      const nearest = nearestService(systemId, pos, openPorts, graph, STARTER);
      if (!nearest || nearest.fuel >= LOCAL_FUEL_GAP) demandPositions.set(s.pilot_name, pos);
    }
    const pilotCount = demandPositions.size;
    const fuelPct = starter ? Math.round(200 * starter.fuel / STARTER.tank) : null;
    const structural = !hasLocal && (fuelPct === null || fuelPct >= ROUND_TRIP_GAP_PCT);
    if (!structural && pilotCount < MIN_DISTINCT_PILOTS) continue;

    // Serve a real cluster, not the middle of two unrelated far-apart emergencies.
    const positions = [...demandPositions.values()];
    const anchor = positions.find(p => positions.filter(q => dist(p, q) <= 16000).length >= MIN_DISTINCT_PILOTS);
    if (!structural && !anchor) continue;
    const reasonTr = structural
      ? (fuelPct === null ? "İşletmedeki en yakın ikmal limanı mekik menzili dışında."
        : `İşletmedeki en yakın liman ${starter.ly.toFixed(1)} IY uzakta; gidiş-dönüş mekiğin deposunun %${fuelPct}’ini gerektiriyor.`)
      : `Son 72 saatte en az ${MIN_DISTINCT_PILOTS} pilot, açık bir ikmal noktasından uzakta yakıt sıkıntısı yaşadı.`;
    const reasonEn = structural
      ? (fuelPct === null ? "The nearest operating fuel port is outside shuttle range."
        : `The nearest operating port is ${starter.ly.toFixed(1)} LY away; a round trip needs ${fuelPct}% of a shuttle’s tank.`)
      : `At least ${MIN_DISTINCT_PILOTS} pilots ran short of fuel far from an operating port in the last 72 hours.`;
    candidates.push({ systemId, anchor: anchor || ARRIVAL, pilotCount, fuelPct, reasonTr, reasonEn });
  }
  return candidates.sort((a, b) => b.pilotCount - a.pilotCount
    || (b.fuelPct ?? 1000) - (a.fuelPct ?? 1000) || a.systemId.localeCompare(b.systemId));
}

// Keep both the station and enough room for the arrival/docking corridor.
export function stationPositionIsClear(world, systemId, p) {
  if (!validPos(p)) return false;
  const bodies = Object.values(world.allBodies || {}).filter(v => v.system_id === systemId && validPos(v.pos));
  const stations = Object.values(world.allStations).filter(v => v.system_id === systemId && validPos(v.pos));
  return bodies.every(obj => dist(obj.pos,p) >= (Number(obj.radius) || 0) + 2400)
    && stations.every(st => dist(st.pos,p) >= Math.max(8000,(Number(st.dock_r) || 620) + 2300));
}

export function stationServicePosition(world, { systemId, anchor }) {
  for (let i = 0; i < 18; i++) {
    const angle = i * 2.399963;
    const offset = 3000 + i * 1300;
    const p = [anchor[0] + Math.cos(angle) * offset, anchor[1] + 240, anchor[2] + Math.sin(angle) * offset].map(Math.round);
    if (stationPositionIsClear(world, systemId, p)) return p;
  }
  return null;
}
