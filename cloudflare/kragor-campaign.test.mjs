import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import {
  campaignConfig, campaignSnapshot, ensureKragorCampaign, kragorCampaignAction,
  kragorConstructionOptions, resolveKragorDeadlines, startChosenKragorConstruction,
} from "./kragor-campaign.js";
import { BASE_WORLD } from "./world-data.js";
import worker from "./worker.js";
import { runUniverseaDirectorCycle } from "./universea.js";

function fixture() {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  function prepare(query, bindings = []) {
    // D1 binds an ordered parameter vector. Node's SQLite wrapper uses named
    // bindings for numbered (?1, ?2) parameters, so adapt them here.
    const named = Object.fromEntries(bindings.map((v, i) => [`?${i + 1}`, v]));
    const plan = () => sql.prepare(query);
    const runSync = () => ({ meta: { changes: Number(plan().run(named).changes) } });
    return {
      bind: (...args) => prepare(query, args), runSync,
      run: async () => runSync(),
      first: async () => plan().get(named) || null,
      all: async () => ({ results: plan().all(named) }),
    };
  }
  const db = { prepare, batch: statements => {
    sql.exec("BEGIN");
    try {
      const result = statements.map(s => s.runSync());
      sql.exec("COMMIT");
      return result;
    } catch (error) {
      sql.exec("ROLLBACK");
      throw error;
    }
  } };
  return { sql, db };
}

const cfg = campaignConfig({ KRAGOR_CAMPAIGN_SYSTEMS: "merkez,sinir" });
const system = campaign => campaign.systems.find(s => s.system_id === "sinir");
const START = 1800000000;
const id = n => `kb_${String(n).padStart(8,"0")}-1234-1234-1234-123456789abc`;

async function seedPilot(db, name, token, x = 0) {
  await db.prepare(`INSERT INTO pilots (pilot_name, token, pass_hash, system_id, pos_x, pos_y, pos_z, weapon_level)
    VALUES (?1, ?2, 'fixture', 'sinir', ?3, 0, 0, 0)`).bind(name, token, x).run();
  return db.prepare("SELECT * FROM pilots WHERE pilot_name = ?1").bind(name).first();
}

async function seedBase(db, n, { hp = 120, created = START - 100, ready = START, active = null } = {}) {
  await db.prepare(`INSERT INTO kragor_bases (id, system_id, anchor_id, x, y, z, hp, created_unix, ready_unix, active_unix)
    VALUES (?1, 'sinir', 'buzul', 0, 0, 0, ?2, ?3, ?4, ?5)`).bind(id(n), hp, created, ready, active).run();
}

test("scheduler matures sites with nobody online, never starts one in Merkez, and enforces cadence", async () => {
  const { db } = fixture();
  await ensureKragorCampaign(db);
  await ensureKragorCampaign(db);
  const options = await kragorConstructionOptions(db, START, cfg, BASE_WORLD);
  assert.deepEqual(await kragorConstructionOptions(db, START, campaignConfig({KRAGOR_CAMPAIGN_SYSTEMS:"merkez"}), BASE_WORLD), []);
  const defaultOptions = await kragorConstructionOptions(db, START, campaignConfig(), BASE_WORLD);
  assert.ok(defaultOptions.some(o=>o.system_id === "kusak"));
  assert.ok(!defaultOptions.some(o=>o.system_id === "karanlik_kusak"), "Uncharted Karanlık Kuşak is not offered to the model");
  await db.prepare("INSERT INTO warp_lanes (lane_id, discovered) VALUES ('sinir_karanlik', 1)").run();
  assert.ok((await kragorConstructionOptions(db, START, campaignConfig(), BASE_WORLD))
    .some(o=>o.system_id === "karanlik_kusak"), "Newly charted systems become eligible");

  assert.deepEqual(options.map(o => o.system_id), ["sinir"]);
  assert.equal(await startChosenKragorConstruction(db, START, cfg, BASE_WORLD, "merkez", options), null);
  await Promise.all([1,2].map(() => startChosenKragorConstruction(db, START, cfg, BASE_WORLD, "sinir", options)));
  let view = await campaignSnapshot(db, START, cfg, BASE_WORLD);
  assert.deepEqual(view.systems.map(s => s.system_id), ["sinir"]);
  assert.equal(system(view).bases.length, 1);
  assert.equal(system(view).bases[0].state, "constructing");
  assert.equal(system(view).bases[0].ready_unix, START + 86400);
  assert.ok(!Object.hasOwn(system(view).bases[0], "pos"));
  await resolveKragorDeadlines(db, START + 86400, cfg);
  view = await campaignSnapshot(db, START + 86400, cfg, BASE_WORLD);
  assert.equal(system(view).active_bases, 1);
  assert.equal(system(view).owner, "federation");
  assert.equal(system(view).bases.filter(b => b.state === "constructing").length, 0);
});

test("shared strikes require per-pilot detection and enforce ownership hysteresis", async () => {
  const { db } = fixture();
  await ensureKragorCampaign(db);
  const a = await seedPilot(db, "Ada", "a".repeat(64));
  const b = await seedPilot(db, "Bora", "b".repeat(64));
  const far = await seedPilot(db, "Cem", "c".repeat(64), 9000);
  for (const n of [1,2]) await seedBase(db, n, { hp: 18, active: START - 1 });
  await seedBase(db, 3, { hp: 36 });
  await seedBase(db, 4, { hp: 18, ready: START + 3600 });
  const get = async (now, pilot) => system(await campaignSnapshot(db, now, cfg, BASE_WORLD, pilot));
  const action = (cmd, n, pilot, now) => kragorCampaignAction(db, { cmd, base_id: id(n) }, pilot, now, cfg);
  const scan = (n,p,now) => action("scan_kragor_base", n, p, now);
  const hit = (n,p,now) => action("strike_kragor_base", n, p, now);

  assert.equal((await get(START - 2)).owner, "federation");
  assert.equal((await scan(4, far, START - 2)).ok, false);
  assert.equal((await hit(4, a, START - 2)).ok, false);
  assert.equal((await scan(4, a, START - 2)).ok, true);
  assert.equal((await get(START - 2, b)).bases.find(x => x.id === id(4)).pos, undefined);
  assert.deepEqual((await get(START - 2, a)).bases.find(x => x.id === id(4)).pos, [0,0,0]);
  assert.equal((await hit(4, a, START - 2)).ok, true);
  assert.equal((await get(START - 1)).bases.find(x => x.id === id(4)).state, "destroyed");
  assert.equal((await get(START - 1)).owner, "federation");
  assert.equal((await scan(3, a, START - 1)).ok, true);
  assert.equal((await scan(3, b, START - 1)).ok, true);

  // At the exact deadline the third site activates before the hit.
  assert.equal((await hit(3, b, START)).ok, true);
  assert.equal((await get(START)).active_bases, 3);
  assert.equal((await get(START)).owner, "kragor");
  assert.equal((await hit(3, b, START)).ok, false);
  assert.equal((await get(START)).bases.find(x => x.id === id(3)).hp, 18);
  assert.equal((await hit(3, a, START + 1)).ok, true);
  const fallen = (await get(START + 1)).bases.find(x => x.id === id(3));
  assert.equal(fallen.contributors, 2);
  assert.equal(fallen.hp, 0);
  assert.equal((await get(START + 1)).active_bases, 2);
  assert.equal((await get(START + 1)).owner, "kragor");
  assert.equal((await scan(2, b, START + 2)).ok, true);
  assert.equal((await hit(2, b, START + 3)).ok, true);
  assert.equal((await get(START + 3)).active_bases, 1);
  assert.equal((await get(START + 3)).owner, "kragor");
  assert.equal((await scan(1, a, START + 3)).ok, true);
  assert.equal((await hit(1, a, START + 4)).ok, true);
  assert.equal((await get(START + 4)).active_bases, 0);
  assert.equal((await get(START + 4)).owner, "federation");
  assert.equal((await get(START + 4)).changed_unix, START + 4);
});

test("public Pano and the authenticated action entry point agree without leaking coordinates", async () => {
  const { db } = fixture();
  await ensureKragorCampaign(db);
  const a = await seedPilot(db, "Ada", "a".repeat(64));
  const now = Math.floor(Date.now() / 1000);
  await seedBase(db, 1, { hp: 100, created: now - 20, ready: now + 120 });
  const env = { DB: db, KRAGOR_BASE_THRESHOLD: "2" };
  const pano = async () => {
    const res = await worker.fetch(new Request("https://fixture.test/api/pano"), env, {});
    assert.equal(res.status, 200);
    return system((await res.json()).kragor_campaign);
  };
  const action = async (cmd, token = a.token) => worker.fetch(new Request("https://fixture.test/api/action", {
    method: "POST", body: JSON.stringify({ cmd, base_id: id(1), token, pos: [1,2,3] }),
  }), env, {});
  assert.equal((await pano()).bases[0].pos, undefined);
  assert.equal((await action("scan_kragor_base", "x")).status, 401);
  assert.equal((await action("strike_kragor_base")).status, 409);
  const scanned = await action("scan_kragor_base");
  assert.equal(scanned.status, 200);
  assert.deepEqual(system((await scanned.json()).sync.kragor_campaign).bases[0].pos, [0,0,0]);
  assert.equal((await pano()).bases[0].pos, undefined);
  assert.equal((await pano()).threshold, 2);
  assert.equal((await action("strike_kragor_base")).status, 200);
  assert.equal((await pano()).bases[0].hp, 82);
});

test("the real strategic director starts only the selected eligible system; invalid output or no model never falls back", async () => {
  const { db, sql } = fixture();
  const now = Math.floor(Date.now() / 1000);
  const env = { DB:db, OPENROUTER_API_KEY:"fixture-key-not-real", KRAGOR_CAMPAIGN_SYSTEMS:"merkez,sinir,kusak" };
  await db.prepare("INSERT OR REPLACE INTO universea_config (key,value) VALUES ('system_prompt','Fixture only')").run();
  await worker.fetch(new Request("https://fixture.test/api/pano"), env, {});
  await seedBase(db, 21, { created:now - 110000, ready:now - 20000, active:now - 20000 });
  let chosen = "merkez";
  let recordedPrompt = "";
  const originalFetch = globalThis.fetch;
  globalThis.fetch = async (url, init) => {
    assert.equal(url,"https://openrouter.ai/api/v1/chat/completions");
    const args = JSON.parse(init.body);
    assert.equal(args.messages[0].content,"Fixture only", "system prompt loaded from D1");
    const user = args.messages[1].content;
    if (user.startsWith("WARPBOUND Evren Durumu Özeti:")) recordedPrompt = user;
    return Response.json({choices:[{message:{content:JSON.stringify({
      proposals:[],kragor_construction_system_id:chosen,
      kragor_new_defense: {priority:3, guard_count:4},
      kragor_base_defense: [
        {base_id:id(21),priority:5,guard_count:6},
        {base_id:id(21),priority:4,guard_count:5},
        {base_id:id(999),priority:5,guard_count:5},
      ],
    })}}]});
  };
  try {
    assert.equal((await runUniverseaDirectorCycle(env,db,BASE_WORLD,"fixture_invalid")).kragor_construction,null);
    assert.match(recordedPrompt, /"system_id":"kusak"/);
    assert.match(recordedPrompt, /"system_id":"sinir"/);
    assert.doesNotMatch(recordedPrompt, /"system_id":"merkez"/);
    chosen = null;
    assert.equal((await runUniverseaDirectorCycle(env,db,BASE_WORLD,"fixture_no_choice")).kragor_construction,null);
    chosen = "kusak";
    const good = await runUniverseaDirectorCycle(env,db,BASE_WORLD,"fixture_explicit_choice");
    assert.equal(good.kragor_construction?.system_id,"kusak");
    assert.equal(good.kragor_defense_changes,1);
    const defense = sql.prepare("SELECT base_id,priority,guard_count FROM kragor_base_defense ORDER BY priority DESC").all();
    assert.deepEqual(defense.map(x=>[x.base_id,x.priority,x.guard_count]), [
      [id(21),4,5], [good.kragor_construction.id,3,4],
    ]);
    assert.equal((await runUniverseaDirectorCycle(env,db,BASE_WORLD,"fixture_repeat")).kragor_construction,null);
    const badProvider = await runUniverseaDirectorCycle({DB:db},db,BASE_WORLD,"fixture_no_provider");
    assert.equal(badProvider.kragor_construction,null);
    const rows = sql.prepare("SELECT system_id, active_unix, ready_unix FROM kragor_bases ORDER BY created_unix").all();
    assert.deepEqual(rows.map(x=>x.system_id),["sinir","kusak"]);
    assert.equal(rows[0].active_unix,now-20000,"pre-existing active base survives transition");
    assert.equal(rows[1].active_unix,null);
    assert.ok(rows[1].ready_unix >= now + 86400);
    const pano = await (await worker.fetch(new Request("https://fixture.test/api/pano"),env,{})).json();
    const publicBase = pano.kragor_campaign.systems.find(s=>s.system_id==="kusak").bases[0];
    assert.equal(publicBase.state,"constructing");
    assert.equal(publicBase.defense_priority,3);
    assert.equal(publicBase.guard_count,4);
    assert.equal(publicBase.pos,undefined,"public Pano gets no exact coordinates");
  } finally {
    globalThis.fetch = originalFetch;
    sql.close();
  }
});
