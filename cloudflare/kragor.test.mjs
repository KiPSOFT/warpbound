// node --test cloudflare/kragor.test.mjs (Node 24+)
import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";
import { fleetLoadout } from "./universea.js";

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
  // Adapt D1's numbered parameters and result envelopes to in-memory SQLite.
  const DB = { prepare(query) {
    const stmt = sql.prepare(query);
    let args = [];
    return {
      bind(...values) {
        args = [Object.fromEntries(values.map((v,i)=>["?"+(i+1), v]))];
        return this;
      },
      async first() {return stmt.get(...args);},
      async all() {return {results:stmt.all(...args)};},
      async run() {return stmt.run(...args);},
    };
  }};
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
