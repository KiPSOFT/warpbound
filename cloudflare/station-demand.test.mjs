import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";
import { BASE_WORLD } from "./world-data.js";
import { launchDemandStation, loadDynamicUniverse } from "./universea.js";
import { recordStationServiceSignal, stationServiceCandidates } from "./station-demand.js";

// Executes production statements against SQLite using the Worker binding shape.
function localDb() {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  const db = {
    prepare(query) {
      return {
        params: [],
        bind(...args) {
          this.params = [Object.fromEntries(args.map((v, i) => [`?${i + 1}`, v]))];
          return this;
        },
        async first() { return sql.prepare(query).get(...this.params); },
        async all() { return { results: sql.prepare(query).all(...this.params) }; },
        runSync() { return { meta: { changes: sql.prepare(query).run(...this.params).changes } }; },
        async run() { return this.runSync(); },
      };
    },
    async batch(stmts) {
      sql.exec("BEGIN");
      try {
        const result = stmts.map(s => s.runSync());
        sql.exec("COMMIT");
        return result;
      } catch (e) {
        sql.exec("ROLLBACK");
        throw e;
      }
    },
  };
  return { db, sql };
}

const tiny = {
  allSystems: { port: { id: "port" }, near: { id: "near" }, far: { id: "far" }, sealed: { id: "sealed" } },
  allStations: { port_st: { id: "port_st", system_id: "port", pos: [0, 0, 2200] } },
  dynamicSystems: [
    { id: "near", parent_system_id: "port", lane_id: "port_near", distance_ly: 4 },
    { id: "far", parent_system_id: "port", lane_id: "port_far", distance_ly: 10 },
    { id: "sealed", parent_system_id: "port", lane_id: "port_sealed", distance_ly: 10 },
  ],
};

test("uses charted fuel routes to operating ports; ignores cargo stock, blocked lanes and duplicate sites", () => {
  const lanes = [{ lane_id: "port_sealed", discovered: 0 }];
  const candidates = stationServiceCandidates(tiny, lanes);
  assert.deepEqual(candidates.map(x => x.systemId), ["far"]);
  assert.equal(candidates[0].fuelPct, 72);
  assert.match(candidates[0].reasonEn, /10\.0 LY.*72%/);

  const closePort = { id: "far_st", system_id: "far", pos: [500, 0, 3000], stocks: { yakit_hucresi: 0 } };
  const covered = { ...tiny, allStations: { ...tiny.allStations, far_st: closePort } };
  assert.deepEqual(stationServiceCandidates(covered, lanes), []);
  const unfinished = { ...covered, allStations: { ...covered.allStations, far_st: { ...closePort, under_construction: true } } };
  assert.deepEqual(stationServiceCandidates(unfinished, lanes), []);
  assert.deepEqual(stationServiceCandidates(tiny, lanes, [], new Set(["far"])), []);
});

test("a single pilot or scattered distress does not create an in-system outpost", () => {
  const issue = (pilot_name, pos_x, pos_z = 0) => ({ system_id: "port", pilot_name, pos_x, pos_y: 0, pos_z });
  const signals = [issue("Alpha", 40000), issue("Alpha", 41000), issue("Beta", 40500)];
  assert.ok(!stationServiceCandidates(tiny, [], signals.slice(0, 2)).some(c => c.systemId === "port"));
  assert.ok(!stationServiceCandidates(tiny, [], [signals[0], issue("Beta", 200)]).some(c => c.systemId === "port"));
  assert.ok(!stationServiceCandidates(tiny, [], [signals[0], issue("Beta", -30000)]).some(c => c.systemId === "port"));
  assert.equal(stationServiceCandidates(tiny, [], signals).find(c => c.systemId === "port")?.pilotCount, 2);
});

test("Universea starts a qualifying project once and the real Pano endpoint exposes its reason", async () => {
  const { db, sql } = localDb();
  try {
    const now = Math.floor(Date.now() / 1000);
    const add = sql.prepare(`INSERT INTO dynamic_systems
      (id,name,map_x,map_y,parent_system_id,lane_id,distance_ly)
      VALUES (?,?,?,0,'kusak',?,?)`);
    add.run("test_near", "Nearby", 11, "kusak_test_near", 4);
    add.run("test_far", "Remote", 18, "kusak_test_far", 10);
    const world = await loadDynamicUniverse(db, BASE_WORLD);
    const launched = await launchDemandStation({}, db, BASE_WORLD, world, now);
    assert.equal(launched?.systemId, "test_far");
    assert.equal(launched.id, "station_demand_test_far");

    // Same stale view as a concurrent cron: the database, not the caller, deduplicates.
    assert.equal(await launchDemandStation({}, db, BASE_WORLD, world, now), null);
    assert.equal(await launchDemandStation({}, db, BASE_WORLD, await loadDynamicUniverse(db, BASE_WORLD), now), null);
    assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM station_projects").get().n, 1);
    assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM global_notices WHERE kind='station'").get().n, 1);
    const res = await worker.fetch(new Request("https://test.invalid/api/pano"), { DB: db }, {});
    assert.equal(res.status, 200);
    const pano = await res.json();
    assert.match(pano.station_projects[0].description, /%72/);
    const notice = sql.prepare("SELECT text_en FROM global_notices WHERE kind='station'").get();
    assert.match(notice.text_en, /72% of a shuttle’s tank/);
    assert.equal(pano.station_projects[0].status, "active");
    assert.ok(pano.station_projects[0].total_required > 0);
  } finally {
    sql.close();
  }
});

test("Worker records a meaningful emergency refill; director uses recent unique pilots only", async () => {
  const { db, sql } = localDb();
  try {
    // Repeated activity by one pilot cannot inflate demand.
    const pilot = { pilot_name: "Alpha", system_id: "merkez", pos_x: 28000, pos_y: 0, pos_z: 30000 };
    const now = Math.floor(Date.now() / 1000);
    await recordStationServiceSignal(db, pilot, "fuel_exhausted", now);
    await recordStationServiceSignal(db, pilot, "emergency_refuel", now);
    await recordStationServiceSignal(db, { ...pilot, pilot_name: "Old" }, "emergency_refuel", now - 4 * 86400);

    const token = "f".repeat(64);
    sql.prepare(`INSERT INTO pilots (pilot_name, token, pass_hash, system_id, fuel, pos_x, pos_y, pos_z, docked_station_id)
      VALUES ('Beta', ?, '', 'merkez', 5, 28000, 0, 30000, NULL)`).run(token);
    const res = await worker.fetch(new Request("https://test.invalid/api/action", {
      method: "POST", body: JSON.stringify({ token, cmd: "emergency_refuel" }),
    }), { DB: db }, {});
    assert.equal(res.status, 200);
    assert.match((await res.json()).message, /Acil ikmal/);
    assert.equal(sql.prepare("SELECT kind FROM station_service_signals WHERE pilot_name='Beta'").get().kind, "emergency_refuel");
    const launched = await launchDemandStation({}, db, BASE_WORLD, await loadDynamicUniverse(db, BASE_WORLD), now);
    assert.equal(launched?.systemId, "merkez");
    assert.equal(launched.pilotCount, 2);
    assert.match(launched.reasonEn, /72 hours/);
    assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM station_service_signals WHERE pilot_name='Old'").get().n, 0);
  } finally {
    sql.close();
  }
});
