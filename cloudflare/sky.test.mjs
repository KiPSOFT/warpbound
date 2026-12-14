import test from "node:test";
import assert from "node:assert/strict";
import * as world from "./world-data.js";
import {handleFrontierDiscovery, applyProposal, loadDynamicUniverse} from "./universea.js";

test("frontier sky survives approval and D1 reload", async t => {
  const skies = ["clear", "nebula", "aurora", "comet", "meteor_shower"];
  let selected, row, draft;
  t.mock.method(globalThis, "fetch", async (_, options) => {
    assert.match(options.body, /sky_type/);
    const content = JSON.stringify({name: "Sky Test", sky_type: selected, is_binary: true, planets: [{planet_type:"terran"},{planet_type:"gas_giant_blue"}]});
    return Response.json({choices: [{message: {content}}]});
  });
  const db = {
    prepare(sql) {
      let args;
      return {
        bind(...values) { args = values; return this; },
        async first() { return null; },
        async all() {
          if (sql.includes("SELECT key, value FROM universea_config"))
            return {results: [{key:"system_prompt", value: t.name}]};
          return {results: row && sql.includes("SELECT * FROM dynamic_systems") ? [row] : []};
        },
        async run() {
          if (sql.includes("INSERT INTO universea_proposals"))
            draft = {id: args[0], kind: args[1], payload_json: args[5]};
          if (sql.includes("INSERT OR REPLACE INTO dynamic_systems"))
            row = {id: args[0], bodies_json: args[12], stations_json: args[13]};
          return {meta:{changes:1}};
        },
      };
    },
  };
  for (selected of [...skies, undefined, "invalid"]) {
    row = draft = undefined;
    const result = await handleFrontierDiscovery({OPENROUTER_API_KEY:t.name}, db, world,
      {pilotName:"Test", parentSystemId:"sinir", force:true});
    assert.ok(result.used_ai);
    assert.ok(skies.includes(result.system.sky_type));
    if (skies.includes(selected)) assert.equal(result.system.sky_type, selected);
    await applyProposal({}, db, world, draft, "", {skipMissions:true});
    const reload = async () => (await loadDynamicUniverse(db,world)).dynamicSystems[0].sky_type;
    assert.equal(await reload(), result.system.sky_type);
    row.bodies_json = JSON.stringify([{kind:"star", sky_type:selected}, {kind:"planet", planet_type:"rocky_moon"}]);
    if (selected === "aurora" || selected === "meteor_shower") assert.equal(await reload(), "clear");
    row.bodies_json = '[{"kind":"star"}]';
    assert.equal(await reload(), await reload());
  }
});
