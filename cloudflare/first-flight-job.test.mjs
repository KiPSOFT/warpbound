import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";

test("the first warp contract is private, station-local, persistent, and pays once", async () => {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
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
      } catch (error) { sql.exec("ROLLBACK"); throw error; }
    },
  };
  try {
    const action = async (path, data, expected = 200) => {
      const res = await worker.fetch(new Request("https://fixture.invalid/api/" + path, {
        method: "POST", body: JSON.stringify(data),
      }), { DB });
      assert.equal(res.status, expected, await res.clone().text());
      return res.json();
    };
    const id = "gorev_ilk_warp";
    const reg = await action("register", { pilot_name:"New Pilot", email:"new@example.invalid", password:"fixture-password" });
    const token = reg.token;
    const pilotAction = (cmd, more = {}, expected) => action("action", { token, cmd, ...more }, expected);
    const look = (ownToken = token) => action("sync", { token: ownToken, initial:true });
    assert.equal(reg.sync.pilot.active_missions[0].id, "gorev_ilk_kurye");
    await pilotAction("accept_mission", {id}, 400);
    const move = sql.prepare("UPDATE pilots SET system_id=?,pos_x=?,pos_y=?,pos_z=?,docked_station_id=NULL WHERE token=?");
    // Use the real station coordinates from the world fixture rather than trusting client claims.
    const { STATIONS } = await import("./world-data.js");
    move.run("merkez", ...STATIONS.yorunge_pazari.pos, token);
    const dock = await pilotAction("dock");
    const contract = dock.sync.board_missions.find(j => j.id === id);
    assert.equal(contract.target_station_id, "kusak_rafinerisi");
    assert.equal(contract.cargo_provided, true);
    assert.equal(dock.sync.pilot.active_missions.length, 0);
    const addBoard = sql.prepare(`INSERT INTO board_missions(id,title,kind,origin_station_id,target_station_id,target_system_id,target_station_name,commodity_id,amount,reward,time_remaining)
      VALUES(?,?,'kurye',?,'maden_karakolu','kusak','Maden Karakolu','gida',1,10,600)`);
    for (let i = 0; i < 25; i++) addBoard.run("remote-" + i, "Remote", "merkez_limani");
    addBoard.run("local-offer", "Local", "yorunge_pazari");
    assert.ok((await look()).board_missions.some(j => j.id === "local-offer"));
    assert.ok((await look()).board_missions.every(j => j.origin_station_id === "yorunge_pazari"));

    const insertPilot = sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,system_id,docked_station_id,credits) VALUES(?,?,'','merkez','yorunge_pazari',1200)");
    const old = "7".repeat(64), unrelated = "8".repeat(64);
    insertPilot.run("Just Landed", old);
    insertPilot.run("Different Pilot", unrelated);
    sql.exec(`INSERT INTO completed_missions (mission_id,pilot_name,title,kind,target_station_id,target_station_name,commodity_id,amount,reward,completed_unix) VALUES ('gorev_ilk_kurye','Just Landed','Starter','kurye','yorunge_pazari','Orbital Market','tibbi',4,560,100)`);
    assert.ok((await look(old)).board_missions.some(j => j.id === id));
    assert.ok(!(await look(unrelated)).board_missions.some(j => j.id === id));
    await action("action", {token:unrelated, cmd:"accept_mission", id}, 400);

    const accept = () => worker.fetch(new Request("https://fixture.invalid/api/action", {
      method: "POST", body: JSON.stringify({ token, cmd:"accept_mission", id }),
    }), { DB });
    const race = await Promise.all([accept(), accept()]);
    const successes = race.filter(res => res.ok);
    assert.equal(successes.length, 1);
    assert.ok(race.some(res => [400, 409].includes(res.status)));
    const accepted = await successes[0].json();
    assert.equal(accepted.sync.pilot.cargo.find(c => c.id === "gida").amount, 2);
    await pilotAction("accept_mission", {id}, 400);
    assert.ok(!(await look()).board_missions.some(j => j.id === id));
    move.run("kusak", ...STATIONS.kusak_rafinerisi.pos, token);
    const delivered = await pilotAction("dock");
    assert.equal(delivered.sync.pilot.credits, accepted.sync.pilot.credits + 360);
    assert.equal(delivered.sync.pilot.active_missions.length, 0);
    assert.equal(sql.prepare("SELECT COUNT(*) as n FROM completed_missions WHERE mission_id=? AND pilot_name='New Pilot'").get(id).n, 1);
    await pilotAction("deliver_mission", {id}, 400);
    const again = await pilotAction("dock");
    assert.equal(again.sync.pilot.credits, delivered.sync.pilot.credits);
  } finally {
    sql.close();
  }
});
