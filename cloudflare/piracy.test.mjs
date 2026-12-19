import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";
import { RAID_RANGE, WANTED_SECONDS } from "./piracy.js";

test("NPC raid is consensual, local, atomic, persistent and restricted to NPC convoys", async () => {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  // A deployed database may predate this feature. Exercise additive initialization.
  sql.exec("DROP TABLE convoy_raids");
  const DB = {
    prepare(query) {
      const stmt = sql.prepare(query);
      let args = [];
      return {
        bind(...values) {
          args = [Object.fromEntries(values.map((value, i) => ["?" + (i + 1), value]))];
          return this;
        },
        async first() { return stmt.get(...args); },
        async all() { return { results: stmt.all(...args) }; },
        execute() { return { meta: { changes: Number(stmt.run(...args).changes) } }; },
        async run() { return this.execute(); },
      };
    },
    async batch(statements) {
      sql.exec("BEGIN");
      try {
        const results = statements.map(stmt => stmt.execute());
        sql.exec("COMMIT");
        return results;
      } catch (error) {
        sql.exec("ROLLBACK");
        throw error;
      }
    },
  };
  const savedClock = Date.now;
  let seconds = 1_828_001_000;
  Date.now = () => seconds * 1000;
  try {
    const [one,two] = ["a".repeat(64), "b".repeat(64)];
    const pilot = token => sql.prepare("SELECT * FROM pilots WHERE token = ?").get(token);
    const insert = sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,system_id,cargo_json,last_seen_unix) VALUES (?,?, '', 'kusak', '[]', ?)");
    insert.run("PilotOne", one, seconds);
    insert.run("PilotTwo", two, seconds);
    const post = async (token, path, extra) => {
      const response = await worker.fetch(new Request("https://test.invalid/api/" + path, {
        method: "POST", body: JSON.stringify({token, ...extra}),
      }), {DB});
      return {...await response.json(), status: response.status};
    };
    const candidates = await post(one, "sync", {initial:true});
    assert.equal(candidates.status, 200, JSON.stringify(candidates));
    const convoy = candidates.npc_convoys.find(c => c.raid_key);
    assert.ok(convoy, "authoritative fallback convoy is visible in Kuşak");
    assert.equal(candidates.piracy.raid_range, RAID_RANGE);
    const raid = (token, extra) => post(token, "action", {cmd:"raid_convoy", raid_key:convoy.raid_key, confirm:true, ...extra});
    const pose = (token, system, pos) => sql.prepare("UPDATE pilots SET system_id=?,pos_x=?,pos_y=?,pos_z=?,docked_station_id=NULL WHERE token=?")
      .run(system, ...pos, token);

    assert.equal((await raid("guest")).status, 401);
    pose(one, "merkez", convoy.pos);
    assert.match((await raid(one)).error_en, /outside the safe system/);
    pose(one, "kusak", [convoy.pos[0] + RAID_RANGE + 1, ...convoy.pos.slice(1)]);
    assert.match((await raid(one)).error_en, /outside the 1.8 km raid range/);
    pose(one, "kusak", convoy.pos);
    pose(two, "kusak", convoy.pos);
    assert.match((await raid(one, {confirm:false})).error_en, /Confirm/);
    assert.match((await raid(one, {raid_key:"PilotTwo"})).error_en, /outside the 1.8 km raid range/);
    sql.prepare("UPDATE pilots SET cargo_json=? WHERE token=?").run('[{"id":"gida","amount":12}]', one);
    assert.match((await raid(one)).error_en, /cargo hold/);
    sql.prepare("UPDATE pilots SET cargo_json='[]' WHERE token=?").run(one);

    const attempts = await Promise.all([raid(one), raid(two)]);
    assert.deepEqual(attempts.map(r => r.status).sort(), [200, 409], JSON.stringify(attempts));
    const winner = attempts[0].ok ? one : two;
    const loser = attempts[0].ok ? two : one;
    assert.deepEqual(JSON.parse(pilot(winner).cargo_json), [{id:"metal",amount:5}]);
    assert.deepEqual(JSON.parse(pilot(loser).cargo_json), []);
    assert.equal(pilot(winner).credits, 1200);
    assert.equal((await post(winner, "sync", {initial:true})).piracy.wanted_seconds, WANTED_SECONDS);
    assert.match((await raid(winner)).error_en, /wanted status/);

    const nearSafePort = [0, 0, 2050];
    pose(winner, "merkez", nearSafePort);
    const dock = token => post(token, "action", {cmd:"dock"});
    const start = token => post(token, "action", {cmd:"start_autopilot", system_id:"merkez", station_id:"merkez_limani"});
    assert.match((await dock(winner)).error_en, /denied docking/);
    assert.match((await start(winner)).error_en, /denied docking/);
    // Simulate a route planned before the wanted flag; arrival must enforce it too.
    sql.prepare("UPDATE pilots SET autopilot_json=? WHERE token=?").run(JSON.stringify({
      start_unix:seconds-10, arrive_unix:seconds-1, target_system_id:"merkez",
      target_station_id:"merkez_limani", stage_code:"cruising",
    }), winner);
    const arrived = await post(winner, "sync", {initial:true});
    assert.equal(arrived.pilot.docked_station_id, null);
    assert.match(arrived.pilot.notice, /reddetti/);
    pose(loser, "merkez", nearSafePort);
    assert.equal((await dock(loser)).ok, true, "non-pirates still dock");
    seconds += WANTED_SECONDS;
    pose(winner, "merkez", nearSafePort);
    assert.equal((await dock(winner)).ok, true, "wanted status expires even with no pilot Online");
    assert.deepEqual(JSON.parse(pilot(winner).cargo_json), [{id:"metal",amount:5}]);
  } finally {
    Date.now = savedClock;
    sql.close();
  }
});

