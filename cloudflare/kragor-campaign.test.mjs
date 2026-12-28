import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import {
  campaignConfig, campaignSnapshot, ensureKragorCampaign, kragorCampaignAction,
  kragorConstructionOptions, resolveKragorDeadlines, startChosenKragorConstruction,
} from "./kragor-campaign.js";
import { BASE_WORLD } from "./world-data.js";
import { baseStrikeDamage, weaponCooldownMs, weaponDamage } from "./combat-balance.js";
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

test("loss of a base blocks fresh construction for 12h, even with a stale model decision and a different anchor", async () => {
  const { db, sql } = fixture();
  await ensureKragorCampaign(db);
  const old = START - 2 * 86400;
  await seedBase(db, 1, { created:old, ready:old+86400, active:old+86400 });
  await seedBase(db, 2, { created:old-86400, ready:old, active:old });
  const options = await kragorConstructionOptions(db, START, cfg, BASE_WORLD);
  assert.ok(options.some(o => o.system_id === "sinir"));
  // Model options were calculated before a player destroyed a years-old site.
  // The old creation timestamp and a free anchor are not sufficient.
  sql.prepare("UPDATE kragor_bases SET destroyed_unix=?,hp=0 WHERE id=?").run(START,id(1));
  for (const seconds of [0, 60*60, 12*60*60-1]) {
    assert.deepEqual(await kragorConstructionOptions(db, START+seconds, cfg, BASE_WORLD), []);
    assert.equal(await startChosenKragorConstruction(db, START+seconds, cfg, BASE_WORLD, "sinir", options), null);
  }
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM kragor_bases").get().n,2);
  const eligible = await kragorConstructionOptions(db, START+12*60*60, cfg, BASE_WORLD);
  assert.ok(eligible.some(o=>o.system_id==="sinir"));
  const started = await startChosenKragorConstruction(db, START+12*60*60, cfg, BASE_WORLD, "sinir", eligible);
  assert.ok(started?.id && started.id !== id(1) && started.id !== id(2));
  assert.equal(sql.prepare("SELECT destroyed_unix FROM kragor_bases WHERE id=?").get(id(1)).destroyed_unix, START);
  assert.equal(sql.prepare("SELECT ready_unix FROM kragor_bases WHERE id=?").get(started.id).ready_unix, START+12*60*60+86400);
});

test("a cleared or liberated system gets a full day without new construction; current sites continue", async () => {
  for (const scenario of ["cleared", "liberated_with_site"]) {
    const { db, sql } = fixture();
    await ensureKragorCampaign(db);
    await seedBase(db, 1, { created:START-3*86400, ready:START-2*86400, active:START-2*86400 });
    const stale = await kragorConstructionOptions(db, START, cfg, BASE_WORLD);
    assert.ok(stale.some(o=>o.system_id==="sinir"));
    sql.prepare("UPDATE kragor_bases SET destroyed_unix=?,hp=0 WHERE id=?").run(START,id(1));
    if (scenario === "liberated_with_site") {
      // Simulate a surviving construction site with no active bases. The
      // liberation timestamp is independent of base/anchor IDs and persists.
      await seedBase(db, 2, { created:START-2*86400, ready:START+2*3600 });
      sql.prepare("INSERT INTO kragor_control VALUES ('sinir','federation',?)").run(START);
      await resolveKragorDeadlines(db, START+2*3600, cfg);
      assert.equal(sql.prepare("SELECT active_unix FROM kragor_bases WHERE id=?").get(id(2)).active_unix,START+2*3600);
    }
    for (const seconds of [12*60*60, 86400-1]) {
      assert.deepEqual(await kragorConstructionOptions(db, START+seconds, cfg, BASE_WORLD), []);
      assert.equal(await startChosenKragorConstruction(db, START+seconds, cfg, BASE_WORLD, "sinir", stale), null);
    }
    const eligible = await kragorConstructionOptions(db, START+86400, cfg, BASE_WORLD);
    assert.ok(eligible.some(o=>o.system_id==="sinir"));
    assert.ok(await startChosenKragorConstruction(db, START+86400, cfg, BASE_WORLD, "sinir", eligible));
  }
});

test("shared strikes require per-pilot detection and enforce ownership hysteresis", async () => {
  const { db } = fixture();
  await ensureKragorCampaign(db);
  const a = await seedPilot(db, "Ada", "a".repeat(64));
  const b = await seedPilot(db, "Bora", "b".repeat(64));
  await db.prepare("UPDATE pilots SET weapon_level=2 WHERE pilot_name=?1").bind(b.pilot_name).run();
  b.weapon_level = 2;
  const far = await seedPilot(db, "Cem", "c".repeat(64), 9000);
  for (const n of [1,2]) await seedBase(db, n, { hp: 1, active: START - 1 });
  await seedBase(db, 3, { hp: 1 });
  await seedBase(db, 4, { hp: 2, ready: START + 3600 });
  // Preserve partially damaged legacy bases to exercise control handover.
  for (const [n, damage] of [[1,4],[2,4],[3,2],[4,5]]) {
    await db.prepare("INSERT INTO kragor_base_damage(base_id,damage) VALUES (?1,?2)").bind(id(n), damage).run();
  }
  const get = async (now, pilot) => system(await campaignSnapshot(db, now, cfg, BASE_WORLD, pilot));
  const action = (cmd, n, pilot, now) => kragorCampaignAction(db, { cmd, base_id: id(n) }, pilot, now, cfg, BASE_WORLD);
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
  assert.equal((await get(START)).bases.find(x => x.id === id(3)).hp, 1);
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

test("fully upgraded Ufuk K-7 needs sustained ordinary-cadence fire against bases", async () => {
  const { db } = fixture();
  await ensureKragorCampaign(db);
  const pilots = [];
  for (const [i, name] of ["Solo", "Wing", "Wingmate"].entries()) {
    const pilot = await seedPilot(db, name, String(i + 1).repeat(64));
    await db.prepare("UPDATE pilots SET ship_id='kesif', weapon_level=4 WHERE pilot_name=?1").bind(name).run();
    pilots.push({...pilot,ship_id:"kesif",weapon_level:4});
  }
  await seedBase(db, 1, { active: START - 1 });
  await seedBase(db, 2, { active: START - 1 });
  await seedBase(db, 3, { ready: START + 3600 });
  assert.equal(weaponDamage("kesif",4),20,"ordinary ship damage is unchanged");
  assert.equal(baseStrikeDamage("kesif",4),3);
  assert.equal(baseStrikeDamage("mekik",0),1);
  assert.equal(weaponCooldownMs(4),300);
  assert.equal(weaponCooldownMs(0),520);
  const action = (cmd, n, pilot, ms) => kragorCampaignAction(db,
    {cmd, base_id:id(n)}, pilot, Math.floor(ms/1000), cfg, BASE_WORLD, ms);
  const progress = async (n, ms) => system(await campaignSnapshot(db, Math.floor(ms/1000), cfg, BASE_WORLD))
    .bases.find(base => base.id === id(n));
  for (const [n, attackers, hits] of [
    [1, pilots.slice(0, 1), 200],
    [2, pilots.slice(1), 200],
    [3, pilots.slice(0, 1), 120],
  ]) {
    const start = (n === 3 ? START + 90 : START)*1000;
    for (const pilot of attackers) assert.equal((await action("scan_kragor_base", n, pilot, start)).ok, true);
    for (let i = 0; i < hits; i++) {
      const time = start + 300 * Math.floor(i / attackers.length);
      assert.equal((await action("strike_kragor_base", n, attackers[i % attackers.length], time)).ok, true);
      if (i === 0) assert.equal((await progress(n, time)).hp, (n === 3 ? 360 : 600) - 3);
      if (i === hits - 2) assert.ok((await progress(n, time)).hp > 0);
    }
    const lethalAt = start + 300 * Math.floor((hits-1)/attackers.length);
    const fallen = await progress(n, lethalAt);
    assert.equal(fallen.destroyed_unix, Math.floor(lethalAt/1000));
    assert.equal(fallen.contributors, attackers.length);
  }
});

test("fractional strike cadence preserves existing integer timestamps and rejects stale pilot pose and concurrent spam", async () => {
  const { db, sql } = fixture();
  // Production may have created this table with INTEGER affinity before this
  // update; SQLite must keep whole-second history and accept fractional seconds.
  sql.exec(`CREATE TABLE kragor_strikes (
    id TEXT PRIMARY KEY, base_id TEXT NOT NULL, pilot_name TEXT NOT NULL,
    damage INTEGER NOT NULL, ts_unix INTEGER NOT NULL
  )`);
  await ensureKragorCampaign(db);
  const pilot = await seedPilot(db, "Ada", "a".repeat(64));
  await seedBase(db, 1, { active: START - 1 });
  await seedBase(db, 2, { active: START - 1 });
  const call = (cmd, n, ms) => kragorCampaignAction(db,
    {cmd, base_id:id(n), ts_unix:0, weapon_level:99, damage:999}, pilot,
    Math.floor(ms/1000), cfg, BASE_WORLD, ms);
  const ms = START*1000;
  assert.equal((await call("scan_kragor_base",1,ms)).ok,true);
  assert.equal((await call("scan_kragor_base",2,ms)).ok,true);
  sql.prepare("INSERT INTO kragor_strikes VALUES (?,?,?,?,?)").run("legacy",id(1),pilot.pilot_name,8,START);
  assert.equal((await call("strike_kragor_base",1,ms+519)).ok,false);
  assert.equal((await call("strike_kragor_base",1,ms+520)).ok,true);
  assert.equal(sql.prepare("SELECT ts_unix FROM kragor_strikes WHERE id!='legacy'").get().ts_unix,START+0.52);
  // A second target cannot bypass the same pilot's ordinary fire cadence.
  assert.equal((await call("strike_kragor_base",2,ms+1039)).ok,false);
  const results = await Promise.all([call("strike_kragor_base",1,ms+1040),call("strike_kragor_base",2,ms+1040)]);
  assert.equal(results.filter(r=>r.ok).length,1);
  const before = sql.prepare("SELECT COUNT(*) AS n FROM kragor_strikes").get().n;
  // Authenticated request held a stale in-range pilot snapshot; current D1 pose
  // moved far away before the strike was processed.
  sql.prepare("UPDATE pilots SET pos_x=5000 WHERE pilot_name=?").run(pilot.pilot_name);
  assert.equal((await call("strike_kragor_base",1,ms+2000)).ok,false);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM kragor_strikes").get().n,before);
  assert.equal(sql.prepare("SELECT SUM(damage) AS damage FROM kragor_strikes WHERE id!='legacy'").get().damage,2);
});

test("a killing strike publishes one bilingual Universea bulletin atomically", async () => {
  const { db, sql } = fixture();
  await ensureKragorCampaign(db);
  const a = await seedPilot(db, "Ada", "a".repeat(64));
  const b = await seedPilot(db, "Bora", "b".repeat(64));
  await seedBase(db, 8, { hp:3, active:START-1 });
  await db.prepare("INSERT INTO kragor_base_damage(base_id,damage) VALUES (?1,?2)").bind(id(8),13).run();
  const action = (cmd, pilot, time) => kragorCampaignAction(db, {cmd,base_id:id(8)},pilot,time,cfg,BASE_WORLD);
  const news = () => sql.prepare("SELECT kind,text,text_en FROM global_notices").all();
  for (const pilot of [a,b]) assert.equal((await action("scan_kragor_base",pilot,START)).ok,true);
  assert.equal((await action("strike_kragor_base",a,START)).ok,true);
  assert.equal(news().length,0,"ordinary hit is not news");
  sql.exec(`CREATE TRIGGER fail_bulletin BEFORE INSERT ON global_notices BEGIN SELECT RAISE(ABORT,'notice failed'); END`);
  await assert.rejects(action("strike_kragor_base",b,START+3),/notice failed/);
  assert.equal(sql.prepare("SELECT damage FROM kragor_base_damage WHERE base_id=?").get(id(8)).damage,14);
  assert.equal(news().length,0);
  sql.exec("DROP TRIGGER fail_bulletin");
  const hits = await Promise.all([a,b].map(p=>action("strike_kragor_base",p,START+3)));
  assert.equal(hits.filter(r=>r.ok).length,1);
  assert.equal((await action("strike_kragor_base",b,START+6)).ok,false);
  assert.equal(news().length,1,"concurrent and replayed hits cannot duplicate the bulletin");
  assert.equal(news()[0].kind,"universea_news");
  assert.match(news()[0].text,/UNIVERSEA.*Sınır Sistemi.*Kragor üssü yok edildi/);
  assert.match(news()[0].text_en,/UNIVERSEA.*Kragor base has been destroyed/);
  assert.doesNotMatch(news()[0].text,/Ada|Bora|kb_/);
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
  assert.equal((await pano()).bases[0].hp, 299);
  await db.prepare("UPDATE kragor_bases SET hp=1 WHERE id=?1").bind(id(1)).run();
  await db.prepare("UPDATE kragor_base_damage SET damage=2 WHERE base_id=?1").bind(id(1)).run();
  await db.prepare("UPDATE kragor_strikes SET ts_unix=0 WHERE base_id=?1").bind(id(1)).run();
  const lastHit = await (await action("strike_kragor_base")).json();
  assert.equal(lastHit.ok,true);
  assert.equal(lastHit.sync.global_notices.filter(n=>n.kind==="universea_news").length,1);
  const publicEntry = await (await worker.fetch(new Request("https://fixture.test/api/pano"), env, {})).json();
  assert.equal(publicEntry.announcements.filter(n=>n.kind==="universea_news").length,1);
});

test("real rescue and initial sync preserve personal surveys; remote coordinates stay private and return on arrival", async () => {
  const { db, sql } = fixture();
  await ensureKragorCampaign(db);
  const now = Math.floor(Date.now() / 1000);
  const tokenA = "a".repeat(64), tokenB = "b".repeat(64);
  await seedPilot(db,"Ada",tokenA);
  await seedPilot(db,"Bora",tokenB);
  sql.prepare(`INSERT INTO dynamic_systems(id,name,map_x,map_y,parent_system_id,lane_id,distance_ly,bodies_json,stations_json)
    VALUES ('test_remote','Test Remote',30,0,'sinir','sinir_test_remote',8,?,'[]')`)
    .run(JSON.stringify([{id:"test_remote_body",name:"Test body",kind:"planet",pos:[0,0,-4000],radius:1300}]));
  sql.prepare("UPDATE pilots SET system_id='test_remote',pos_x=1,pos_y=2,pos_z=3,docked_station_id=NULL,hull=100 WHERE pilot_name='Ada'").run();
  sql.prepare("UPDATE pilots SET system_id='test_remote',pos_x=1,pos_y=2,pos_z=3 WHERE pilot_name='Bora'").run();
  for (const n of [1,2]) {
    sql.prepare(`INSERT INTO kragor_bases(id,system_id,anchor_id,x,y,z,hp,created_unix,ready_unix,active_unix)
      VALUES (?,'test_remote','test_remote_body',1,2,3,1,?,?,?)`).run(id(n),now-86401,now-1,now-1);
    sql.prepare("INSERT INTO kragor_base_damage(base_id,damage) VALUES (?,4)").run(id(n));
  }
  const env={DB:db};
  const request = async (path,body) => {
    const r=await worker.fetch(new Request(`https://fixture.test/api/${path}`, {method:"POST",body:JSON.stringify(body)}),env,{});
    assert.equal(r.status,200);
    return r.json();
  };
  const bases = payload => payload.kragor_campaign.systems.find(s=>s.system_id==="test_remote").bases;
  const base=(payload,n)=>bases(payload).find(b=>b.id===id(n));
  const scanned=await request("action",{cmd:"scan_kragor_base",base_id:id(1),token:tokenA});
  assert.ok(base(scanned.sync,1).surveyed);
  assert.deepEqual(base(scanned.sync,1).pos,[1,2,3]);
  assert.equal(base(scanned.sync,2).surveyed,false);
  assert.equal(base(scanned.sync,2).pos,undefined);
  const other=await request("sync",{token:tokenB,initial:true});
  assert.equal(base(other,1).surveyed,false);
  assert.equal(base(other,1).pos,undefined);

  // A station-less system really sends the destroyed ship to Merkez. The
  // surviving base's survey is server data, not erased with ship state.
  const rescued=await request("sync",{token:tokenA,pos:[1,2,3],hull:0});
  assert.equal(rescued.pilot.system_id,"merkez");
  assert.equal(rescued.pilot.docked_station_id,"merkez_limani");
  assert.ok(base(rescued,1).surveyed);
  assert.equal(base(rescued,1).pos,undefined);
  assert.equal(base(rescued,1).hp,1);
  assert.equal(base(rescued,2).surveyed,false);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM kragor_surveys WHERE pilot_name='Ada'").get().n,1);
  const reconnect=await request("sync",{token:tokenA,initial:true});
  assert.ok(base(reconnect,1).surveyed);
  assert.equal(base(reconnect,1).pos,undefined);

  // Authoritative arrival state after an ordinary return route; no new scan.
  sql.prepare("UPDATE pilots SET system_id='test_remote',pos_x=1,pos_y=2,pos_z=3,docked_station_id=NULL,autopilot_json=NULL WHERE pilot_name='Ada'").run();
  const arrived=await request("sync",{token:tokenA,initial:true});
  assert.deepEqual(base(arrived,1).pos,[1,2,3]);
  assert.ok(base(arrived,1).surveyed);
  const attack=await request("action",{cmd:"strike_kragor_base",base_id:id(1),token:tokenA});
  assert.equal(base(attack.sync,1).state,"destroyed");
  assert.equal(base(attack.sync,1).surveyed,false);
  assert.equal(base(attack.sync,1).pos,undefined);
  const pano=await (await worker.fetch(new Request("https://fixture.test/api/pano"),env,{})).json();
  for (const b of bases(pano)) {
    assert.equal(Object.hasOwn(b,"surveyed"),false);
    assert.equal(Object.hasOwn(b,"pos"),false);
  }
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
