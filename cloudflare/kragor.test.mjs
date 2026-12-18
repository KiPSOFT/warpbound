// node --test cloudflare/kragor.test.mjs (Node 24+)
import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";
import { fleetLoadout, computeFoundersList } from "./universea.js";

// D1-shaped binding backed by real SQLite; no mocked mutation results.
function d1(sql, hooks = {}) {
  return {
    prepare(query) {
      const stmt = sql.prepare(query);
      let args = [];
      return {
        query,
        bind(...values) {
          args = [Object.fromEntries(values.map((value, index) => ["?" + (index + 1), value]))];
          return this;
        },
        async first() { return stmt.get(...args); },
        async all() { return { results: stmt.all(...args) }; },
        runSync() { return { meta: { changes: Number(stmt.run(...args).changes) } }; },
        async run() {
          await hooks.beforeRun?.(query);
          return this.runSync();
        },
      };
    },
    async batch(stmts) {
      await hooks.beforeBatch?.(stmts.map((stmt) => stmt.query));
      sql.exec("BEGIN");
      try {
        const results = stmts.map((stmt) => stmt.runSync());
        sql.exec("COMMIT");
        return results;
      } catch (error) {
        sql.exec("ROLLBACK");
        throw error;
      }
    },
  };
}

test("Universea limits unknown classes, goods and quantities", () => {
  assert.deepEqual(fleetLoadout({class:"bad", loot:"unknown", tons:100}),
    {class:"raider", loot:"cevher", tons:3});
});

test("pickup uses the fleet at destruction, checks range and cannot be repeated", async () => {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  const token = "a".repeat(64);
  sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,system_id) VALUES ('Test',?,'','kusak')").run(token);
  sql.prepare("INSERT OR REPLACE INTO universea_config VALUES ('kragor_zones_json',?)")
    .run(JSON.stringify([{system_id:"kusak",count:1,class:"heavy",loot:"metal",tons:2}]));
  const DB = d1(sql);
  const action = async (cmd,pos) => (await worker.fetch(new Request("https://test.invalid/api/action", {
    method:"POST", body:JSON.stringify({token,cmd,pos,raider_id:"kragor_kusak_1",
      drop_id:"kragor_kusak_1:123",loot:"teknoloji",tons:99})
  }), {DB})).json();
  const pos = [0,20,1600];
  const kill = await action("claim_bounty",pos);
  assert.equal(kill.sync.kragor_drops[0].loot,"metal");
  sql.exec("DELETE FROM universea_config WHERE key='kragor_zones_json'");
  assert.equal((await action("collect_loot",[0,20,1120])).ok,false);
  sql.exec(`UPDATE pilots SET cargo_json='[{"id":"gida","amount":11}]'`);
  assert.equal((await action("collect_loot",pos)).ok,false);
  sql.exec("UPDATE pilots SET cargo_json='[]'");
  assert.equal((await action("collect_loot",pos)).ok,true);
  assert.equal((await action("collect_loot",pos)).ok,false);
  assert.deepEqual(JSON.parse(sql.prepare("SELECT cargo_json FROM pilots").get().cargo_json),[{id:"metal",amount:2}]);
  sql.close();
});

test("computeFoundersList enforces strict 0.30 cap and proportional scaling", () => {
  const soloOverCap = computeFoundersList({ SoloPilot: 120 }, 120, 0.75);
  assert.equal(soloOverCap.length, 1);
  assert.equal(soloOverCap[0].share_pct, 100.0);
  assert.equal(soloOverCap[0].perk_ratio, 0.30);
  assert.equal(soloOverCap[0].perk_pct, 30.0);

  const multi = computeFoundersList({ Alpha: 60, Beta: 40 }, 100, 0.30);
  assert.equal(multi.length, 2);
  assert.equal(multi[0].pilot_name, "Alpha");
  assert.equal(multi[0].share_pct, 60.0);
  assert.equal(multi[0].perk_pct, 18.0);
  assert.ok(multi[0].perk_ratio <= 0.30);
  assert.equal(multi[1].pilot_name, "Beta");
  assert.equal(multi[1].share_pct, 40.0);
  assert.equal(multi[1].perk_pct, 12.0);
  assert.ok(multi[1].perk_ratio <= 0.30);

  const partial = computeFoundersList({ Alpha: 25 }, 100, 0.25);
  assert.equal(partial[0].share_pct, 25.0);
  assert.equal(partial[0].perk_pct, 6.3);
});

test("station construction, founder perks (<=30%), and planet naming end-to-end", async () => {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  const tokenA = "b".repeat(64);
  const tokenB = "c".repeat(64);

  sql.prepare(
    `INSERT INTO dynamic_systems
     (id, name, subtitle, lore, map_x, map_y, sun_color, parent_system_id, lane_id, distance_ly, discovered_by, discovered_unix, bodies_json, stations_json)
     VALUES ('test_sys','Test Sistemi','Sub','Lore',30,2,'#ffdca8','karanlik_kusak','karanlik_kusak_test_sys',9.0,'PilotA',1000,?,'[]')`
  ).run(JSON.stringify([
    { id: "test_sys_yildizi", name: "Test Yıldızı", kind: "star", planet_type: "star", pos: [0, 0, -28000], radius: 4200, namable: false },
    { id: "test_sys_p1", name: "TS-1 (İsimsiz Gezegen)", name_en: "TS-1 (Uncharted Planet)", suggested_name: "Aurelia", kind: "planet", planet_type: "terran", pos: [45000, 1200, 75000], radius: 2800, namable: true, named_by: null },
  ]));

  sql.prepare(
    `INSERT INTO station_projects
     (id, system_id, name, name_en, kind, pos_x, pos_y, pos_z, radius, dock_r, fuel_price, has_shipyard, has_research, description, requirements_json, delivered_json, contributions_json, max_perk_pct, unit_pay_mult, status, founders_json, created_unix)
     VALUES ('test_sys_st1','test_sys','Test Karakolu','Test Outpost','outpost',3000,100,3000,225,620,2.0,1,1,'Desc',?, '{}', '{}', 0.30, 1.25, 'active', '[]', 1000)`
  ).run(JSON.stringify({ metal: 10, teknoloji: 10 }));

  sql.prepare(
    `INSERT INTO pilots (pilot_name, token, pass_hash, system_id, pos_x, pos_y, pos_z, credits, fuel, hull, ship_id, docked_station_id, cargo_json, active_missions_json, exploration_json)
     VALUES ('PilotA', ?, '', 'test_sys', 3000, 100, 3000, 5000, 50, 50, 'yuk_gemisi', 'test_sys_st1', ?, ?, ?)`
  ).run(
    tokenA,
    JSON.stringify([{ id: "metal", amount: 10 }, { id: "teknoloji", amount: 10 }, { id: "gida", amount: 5 }]),
    JSON.stringify([{ id: "m_perk", title: "Perk Contract", kind: "nakliye", origin_station_id: "test_sys_st1", target_station_id: "test_sys_st1", target_station_name: "Test Karakolu", commodity: "gida", amount: 5, reward: 1000, time_remaining: 900, cargo_provided: false }]),
    JSON.stringify({ visited_systems: ["merkez", "test_sys"], scanned_bodies: ["test_sys_p1"], charted_routes: [], pending_data: [] })
  );

  sql.prepare(
    `INSERT INTO pilots (pilot_name, token, pass_hash, system_id, pos_x, pos_y, pos_z, credits, fuel, hull, ship_id, docked_station_id)
     VALUES ('PilotB', ?, '', 'test_sys', 3000, 100, 3000, 5000, 50, 50, 'yuk_gemisi', 'test_sys_st1')`
  ).run(tokenB);

  const hooks = {};
  const DB = d1(sql, hooks);

  const send = (tok, body) => worker.fetch(new Request("https://test.invalid/api/action", {
    method: "POST",
    body: JSON.stringify({ token: tok, ...body }),
  }), { DB });
  const post = async (tok, body) => (await send(tok, body)).json();

  // Services locked while under construction
  const lockedRefuel = await post(tokenA, { cmd: "refuel" });
  assert.equal(lockedRefuel.ok, false);

  // A competing project update lands after the worker reads PilotA's delivery requirements.
  hooks.beforeBatch = (queries) => {
    if (!queries[0].startsWith("INSERT INTO station_delivery_receipts")) return;
    hooks.beforeBatch = undefined;
    sql.prepare("UPDATE station_projects SET delivered_json = ?, contributions_json = ? WHERE id = 'test_sys_st1'")
      .run('{"metal":2}', '{"PilotB":2}');
  };
  const staleDelivery = await send(tokenA, { cmd: "contribute_station", project_id: "test_sys_st1" });
  assert.equal(staleDelivery.status, 409);
  assert.equal(sql.prepare("SELECT credits FROM pilots WHERE pilot_name = 'PilotA'").get().credits, 5000);
  assert.equal(JSON.parse(sql.prepare("SELECT cargo_json FROM pilots WHERE pilot_name = 'PilotA'").get().cargo_json)[0].amount, 10);
  assert.equal(sql.prepare("SELECT status FROM station_projects").get().status, "active");
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM dynamic_stations").get().n, 0);

  // PilotA tops up the outstanding 8t of metal.
  const first = { cmd: "contribute_station", project_id: "test_sys_st1", commodity_id: "metal", delivery_id: "a".repeat(32) };
  const part = await post(tokenA, first);
  assert.equal(part.ok, true);
  assert.equal(part.sync.station_projects[0].status, "active");
  assert.equal(part.sync.station_projects[0].progress_pct, 50);
  assert.equal(part.sync.pilot.credits, 5000);
  assert.equal(part.sync.station_projects[0].founders.find(f => f.pilot_name === "PilotA").tons, 8);
  assert.match(part.message, /kurucu kaydına/);
  assert.equal(part.sync.pilot.cargo.find((item) => item.id === "metal").amount, 2);

  // PilotA delivers remaining 10t teknoloji -> completes station!
  const replay = await post(tokenA, first);
  assert.equal(replay.replayed, true);
  assert.equal(replay.message, part.message);
  assert.equal(replay.sync.pilot.credits, part.sync.pilot.credits);
  assert.equal((await send(tokenA, { ...first, amount: 1 })).status, 409);

  const final = { cmd: "contribute_station", project_id: "test_sys_st1", delivery_id: "b".repeat(32) };
  // Abort the very last required write, after cargo, the outpost, and its
  // market have all been written inside the batch. Everything must roll back.
  sql.exec(`CREATE TRIGGER fail_opening_notice BEFORE INSERT ON global_notices
            WHEN NEW.kind = 'station' BEGIN SELECT RAISE(ABORT, 'injected write fault'); END;`);
  const failed = await send(tokenA, final);
  assert.equal(failed.status, 503);
  assert.equal((await failed.json()).retryable, true);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM station_delivery_receipts").get().n, 1);
  assert.equal(sql.prepare("SELECT status FROM station_projects").get().status, "active");
  assert.equal(sql.prepare("SELECT credits FROM pilots WHERE pilot_name='PilotA'").get().credits, part.sync.pilot.credits);
  assert.equal(JSON.parse(sql.prepare("SELECT cargo_json FROM pilots WHERE pilot_name='PilotA'").get().cargo_json).find(c => c.id === "teknoloji").amount, 10);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM dynamic_stations").get().n, 0);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM markets WHERE station_id='test_sys_st1'").get().n, 0);
  sql.exec("DROP TRIGGER fail_opening_notice");

  // A request already computing old pilot state may not resurrect delivered cargo.
  let done, concurrentReplay;
  hooks.beforeRun = async (query) => {
    if (!query.startsWith("INSERT OR REPLACE INTO pilots")) return;
    hooks.beforeRun = undefined;
    const results = await Promise.all([post(tokenA, final), post(tokenA, final)]);
    done = results.find(x => x.ok && !x.replayed);
    concurrentReplay = results.find(x => x.replayed);
  };
  const staleUndock = await send(tokenA, { cmd: "undock" });
  assert.equal(staleUndock.status, 409);
  assert.equal(concurrentReplay?.message, done?.message);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM station_delivery_receipts").get().n, 2);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM global_notices WHERE kind='station'").get().n, 1);
  assert.ok(sql.prepare("SELECT COUNT(*) n FROM markets WHERE station_id='test_sys_st1'").get().n > 0);
  assert.equal(done.ok, true);
  assert.equal(done.sync.station_projects[0].status, "completed");
  assert.equal(done.sync.pilot.credits, 5000);
  assert.equal(done.sync.station_projects[0].founders[0].pilot_name, "PilotA");
  assert.equal(done.sync.station_projects[0].founders[0].perk_pct, 27.0);
  assert.equal(done.sync.station_projects[0].founders[1].pilot_name, "PilotB");
  assert.equal(done.sync.station_projects[0].founders[1].tons, 2);

  // Founder mission bonus for PilotA (+27%).
  const crBeforeMission = done.sync.pilot.credits;
  const delivM = await post(tokenA, { cmd: "deliver_mission", id: "m_perk" });
  assert.equal(delivM.ok, true);
  assert.equal(delivM.sync.pilot.credits - crBeforeMission, 1270);

  // Both founders receive a proportional fuel and repair discount.
  const crA0 = delivM.sync.pilot.credits;
  const refA = await post(tokenA, { cmd: "refuel" });
  const costA = crA0 - refA.sync.pilot.credits;
  const refB = await post(tokenB, { cmd: "refuel" });
  const costB = 5000 - refB.sync.pilot.credits;
  assert.equal(costA, Math.round(Math.ceil((refA.sync.pilot.fuel - 50) * 2) * 0.73));
  assert.equal(costB, Math.round(Math.ceil((refB.sync.pilot.fuel - 50) * 2) * 0.97));

  const repA = await post(tokenA, { cmd: "repair_hull" });
  const repCostA = refA.sync.pilot.credits - repA.sync.pilot.credits;
  const repB = await post(tokenB, { cmd: "repair_hull" });
  const repCostB = refB.sync.pilot.credits - repB.sync.pilot.credits;
  assert.equal(repCostA, Math.round(Math.ceil((repA.sync.pilot.hull - 50) * 4) * 0.73));
  assert.equal(repCostB, Math.round(Math.ceil((repB.sync.pilot.hull - 50) * 4) * 0.97));

  // Planet naming: namable_bodies visible before naming, gone after naming, duplicate rejected
  assert.equal(refA.sync.exploration.namable_bodies.length, 1);
  assert.equal(refA.sync.exploration.namable_bodies[0].body_id, "test_sys_p1");
  hooks.beforeRun = (query) => {
    if (!query.startsWith("UPDATE dynamic_systems SET bodies_json")) return;
    hooks.beforeRun = undefined;
    const original = sql.prepare("SELECT bodies_json FROM dynamic_systems WHERE id = 'test_sys'").get();
    const bodies = JSON.parse(original.bodies_json);
    bodies[0].description = "Another update";
    sql.prepare("UPDATE dynamic_systems SET bodies_json = ? WHERE id = 'test_sys'").run(JSON.stringify(bodies));
  };
  const naming = { cmd: "name_planet", body_id: "test_sys_p1", custom_name: "Yeni İstanbul" };
  assert.equal((await send(tokenA, naming)).status, 409);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM shared_discoveries WHERE discovery_id = 'body:test_sys_p1'").get().n, 0);
  const namedRes = await post(tokenA, naming);
  assert.equal(namedRes.ok, true);
  assert.equal(namedRes.sync.exploration.namable_bodies.length, 0);
  assert.equal(namedRes.sync.dynamic_systems[0].bodies[0].description, "Another update");
  const dupNamed = await post(tokenA, { cmd: "name_planet", body_id: "test_sys_p1", custom_name: "Başka İsim" });
  assert.equal(dupNamed.ok, false);

  sql.close();
});

test("two pilots racing to finish an outpost cannot both deliver the final cargo", async () => {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  sql.prepare(`INSERT INTO station_projects (id, system_id, name, pos_x, pos_y, pos_z, requirements_json)
    VALUES ('race_site', 'merkez', 'Race Site', 500, 0, 500, ?)`).run('{"metal":8}');
  const pilot = sql.prepare(`INSERT INTO pilots (pilot_name, token, pass_hash, docked_station_id, cargo_json)
    VALUES (?, ?, '', 'race_site', ?)`);
  const full = '[{"id":"metal","amount":8}]';
  pilot.run("RaceA", "a".repeat(64), full);
  pilot.run("RaceB", "b".repeat(64), full);
  let release;
  const bothClaiming = new Promise(resolve => { release = resolve; });
  let claims = 0;
  const DB = d1(sql, {
    async beforeBatch(queries) {
      if (!queries[0].startsWith("INSERT INTO station_delivery_receipts")) return;
      if (++claims === 2) release();
      await bothClaiming;
    },
  });
  const deliver = (who) => worker.fetch(new Request("https://test.invalid/api/action", {
    method: "POST", body: JSON.stringify({ token: who.repeat(64), delivery_id: who.repeat(32),
      cmd: "contribute_station", project_id: "race_site" }),
  }), { DB });
  const responses = await Promise.all([deliver("a"), deliver("b")]);
  assert.deepEqual(responses.map(r => r.status).sort(), [200, 409]);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM station_delivery_receipts").get().n, 1);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM global_notices WHERE kind='station'").get().n, 1);
  const states = sql.prepare("SELECT cargo_json, credits FROM pilots ORDER BY length(cargo_json) DESC").all();
  assert.equal(states[0].cargo_json, full);
  assert.equal(states[0].credits, 1200);
  assert.equal(states[1].cargo_json, "[]");
  assert.equal(states[1].credits, 1200);
  assert.equal(sql.prepare("SELECT delivered_json FROM station_projects").get().delivered_json, '{"metal":8}');
  sql.close();
});
