import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import { pilotRank } from "./pilot-rank.js";
import worker from "./worker.js";

test("rank progress reports the next tier and counts unique scans", () => {
  assert.deepEqual(pilotRank({ credits: 900, completed_count: 1 }, true).next.goals, [
    { metric: "credits", current: 900, goal: 2000 },
    { metric: "missions", current: 1, goal: 2 },
  ]);
  assert.equal(pilotRank({ completed_count: 5 }).title, "Kervan Kaptanı");
  assert.equal(pilotRank({ exploration_json: JSON.stringify({ scanned_bodies: Array(30).fill("same") }) }).title,
    "Acemi Pilot");
  assert.equal(pilotRank({ peak_credits: 50000, credits: 20 }, true).next, null);
});

test("legacy database sync, ship purchase and dock roster keep recorded rank", async () => {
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
        const result = statements.map((stmt) => stmt.execute());
        sql.exec("COMMIT");
        return result;
      } catch (error) {
        sql.exec("ROLLBACK");
        throw error;
      }
    },
  };
  try {
    // Seed legacy rows before lazy rank schema exists.
    const pilot = sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,docked_station_id,credits) VALUES (?,?,'','merkez_limani',?)");
    const lead = "1".repeat(64);
    const wing = "2".repeat(64);
    pilot.run("Leader", lead, 25000);
    pilot.run("Wingmate", wing, 1200);
    const success = sql.prepare(`INSERT INTO completed_missions
      (mission_id,pilot_name,title,kind,target_station_id,target_station_name,commodity_id,amount,reward,completed_unix)
      VALUES (?,'Wingmate','Courier','kurye','merkez_limani','Port','metal',1,200,100)`);
    for (let i = 0; i < 5; i++) success.run("courier-" + i);
    const post = async (token, path, extra = {}) => {
      const response = await worker.fetch(new Request("https://test.invalid/api/" + path, {
        method: "POST",
        body: JSON.stringify({ token, ...extra }),
      }), { DB });
      assert.equal(response.status, 200, await response.clone().text());
      return response.json();
    };
    // This is the leader's first persisted save after deployment, as a purchase.
    const purchase = await post(lead, "action", { cmd: "buy_ship", ship_id: "atlas" });
    assert.equal(purchase.ok, true, JSON.stringify(purchase));
    assert.equal(purchase.sync.pilot.credits, 4000);
    assert.equal(purchase.sync.pilot.rank.title, "Yıldız Komutanı");
    assert.equal(purchase.sync.pilot.rank.next.goals[0].current, 25000);
    assert.equal(purchase.sync.docked_pilots.find((p) => p.pilot_name === "Wingmate").rank.title,
      "Kervan Kaptanı", "roster uses all completed missions, not current GPL");
    assert.equal(purchase.sync.docked_pilots.find((p) => p.pilot_name === "Leader").rank.next, undefined,
      "private progress is not included in public badges");
    // An independent pilot sees the same rank, and repeated saves do not demote.
    const peer = await post(wing, "sync", { initial: true });
    assert.equal(peer.docked_pilots.find((p) => p.pilot_name === "Leader").rank.title, "Yıldız Komutanı");
    assert.equal(peer.pilot.rank.title, "Kervan Kaptanı");
    const reloaded = await post(lead, "sync", { initial: true });
    assert.equal(reloaded.pilot.rank.title, "Yıldız Komutanı");
    sql.prepare("UPDATE pilots SET credits=50000 WHERE pilot_name='Leader'").run();
    const newShip = await post(lead, "action", { cmd: "buy_ship", ship_id: "kesif" });
    assert.equal(newShip.sync.pilot.credits, 14000);
    const admiral = await post(lead, "sync", { initial: true });
    assert.equal(admiral.pilot.rank.title, "Galaktik Amiral");
  } finally {
    sql.close();
  }
});
