// node --test cloudflare/fleet.test.mjs (Node 24+)
import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";

test("new fleet ships can be purchased, parked and reloaded through the Worker", async () => {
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
        const results = statements.map((stmt) => stmt.execute());
        sql.exec("COMMIT");
        return results;
      } catch (error) {
        sql.exec("ROLLBACK");
        throw error;
      }
    },
  };
  try {
    for (const [i, [id, price, cargoWithUpgrade, fullFuel, hull]] of [
      ["poyraz", 9500, 23, 145, 82],
      ["siper", 16500, 63, 245, 280],
      ["atlas", 21000, 124, 225, 245],
      ["kesif", 36000, 32, 260, 150],
    ].entries()) {
      const token = String(i + 1).repeat(64);
      sql.prepare(
        "INSERT INTO pilots(pilot_name,token,pass_hash,system_id,docked_station_id,credits,ship_id,cargo_level,fuel_level,cargo_json) VALUES (?,?, '', 'merkez', 'merkez_limani', 50000, 'mekik', 1, 1, ?)"
      ).run("Fleet" + i, token, JSON.stringify([{id:"metal",amount:cargoWithUpgrade + 1}]));
      const post = async (path, extra) => (await worker.fetch(new Request("https://test.invalid/api/" + path, {
        method: "POST",
        body: JSON.stringify({token,...extra}),
      }), {DB})).json();
      const buy = () => post("action", {cmd:"buy_ship",ship_id:id});
      assert.equal((await buy()).ok, false, "enforce the new ship's cargo limit");
      sql.prepare("UPDATE pilots SET cargo_json=? WHERE token=?")
        .run(JSON.stringify([{id:"metal",amount:cargoWithUpgrade}]), token);
      const result = await buy();
      assert.equal(result.ok, true, JSON.stringify(result));
      assert.equal(result.sync.pilot.ship_id, id);
      assert.equal(result.sync.pilot.credits, 50000-price);
      assert.equal(result.sync.pilot.fuel, fullFuel);
      assert.equal(result.sync.pilot.hull, hull);
      assert.equal(result.sync.pilot.ship_locations.mekik, "merkez_limani");
      assert.deepEqual(new Set(result.sync.pilot.owned_ships), new Set(["mekik",id]));
      const reloaded = await post("sync", {initial:true});
      assert.equal(reloaded.pilot.ship_id, id);
      assert.equal(reloaded.pilot.credits, 50000-price);
      assert.equal((await buy()).ok, false, "an active ship cannot be bought twice");
    }
  } finally {
    sql.close();
  }
});
