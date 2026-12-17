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

test("frontier discovery creates unnamed planets, deep-space orbits (85k-150k m), and station_projects with no ready stations", async t => {
  t.mock.method(globalThis, "fetch", async () => {
    const content = JSON.stringify({
      name: "Vega Kalıntısı",
      name_en: "Vega Remnant",
      planets: [
        { name: "Kavruk", planet_type: "lava_world", zone: "inner" },
        { name: "Okyanus", planet_type: "ocean_world", zone: "habitable", moon_name: "Luma" },
        { name: "Zümrüt", planet_type: "gas_giant_emerald", zone: "outer" },
        { name: "Buz", planet_type: "ice_world", zone: "deep_space" },
        { name: "Metan", planet_type: "methane_tundra", zone: "deep_space" },
      ],
      station_project: {
        name: "Vega Şantiyesi",
        kind: "outpost",
        max_perk_pct: 0.90,
        unit_pay_mult: 1.35,
        requirements: { metal: 80, teknoloji: 50, yakit_hucresi: 40 },
      },
    });
    return Response.json({ choices: [{ message: { content } }] });
  });
  const db = {
    prepare(sql) {
      return {
        bind() { return this; },
        async first() { return null; },
        async all() {
          if (sql.includes("SELECT key, value FROM universea_config")) {
            return { results: [{ key: "system_prompt", value: t.name }] };
          }
          return { results: [] };
        },
        async run() { return { meta: { changes: 1 } }; },
      };
    },
  };
  const result = await handleFrontierDiscovery({ OPENROUTER_API_KEY: t.name }, db, world, {
    pilotName: "Test",
    parentSystemId: "sinir",
    force: true,
  });
  assert.equal(result.ok, true);
  assert.deepEqual(result.system.stations, []);
  assert.equal(result.system.station_projects.length, 1);
  assert.ok(result.system.station_projects[0].max_perk_pct <= 0.30);

  const planets = result.system.bodies.filter((b) => b.kind === "planet");
  const moons = result.system.bodies.filter((b) => b.kind === "moon");
  assert.equal(planets.length, 5);
  assert.ok(planets.every((p) => p.namable === true && p.named_by === null));
  assert.ok(moons.every((m) => m.namable === true && m.named_by === null));

  const bary = [0, 0, -28000];
  const dists = planets.map((p) => Math.hypot(p.pos[0] - bary[0], p.pos[2] - bary[2]));
  const deepDists = dists.filter((d) => d >= 85000 && d <= 150000);
  assert.ok(deepDists.length >= 1, `expected deep-space planets 85k-150k m, got ${dists}`);
  assert.ok(planets.every((p) => Math.abs(p.pos[1]) <= 4200));
});
