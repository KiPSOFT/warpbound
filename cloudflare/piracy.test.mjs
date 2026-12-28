import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";
import { RAID_RANGE, HAIL_RANGE, WANTED_SECONDS, piracyConvoys, refusesDemand, orbitClearance } from "./piracy.js";

import { convoyHealth, weaponDamage } from "./combat-balance.js";
import { BASE_WORLD } from "./world-data.js";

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
  const fallbackKey = () => `uni_npc_kusak_patrol:${(Math.floor(seconds / 3600) + 1) * 3600}`;
  while (refusesDemand(fallbackKey())) seconds += 3600;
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
    pose(one, "kusak", [convoy.pos[0] + HAIL_RANGE + 1, ...convoy.pos.slice(1)]);
    assert.match((await raid(one)).error_en, /outside the 3.6 km radio range/);
    pose(one, "kusak", convoy.pos);
    pose(two, "kusak", [convoy.pos[0] + 2500, ...convoy.pos.slice(1)]);
    assert.match((await raid(one, {confirm:false})).error_en, /Confirm/);
    assert.match((await raid(one, {raid_key:"PilotTwo"})).error_en, /outside the 3.6 km radio range/);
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

    // Second dispatch: refusal persists, shooting before a warning is rejected,
    // and two pilots trying the final hit never duplicate the cargo.
    seconds += 3600;
    while (!refusesDemand(fallbackKey()) || seconds % 3600 > 3560) seconds += 3600 - (seconds % 3600);
    const currentConvoy = async () => {
      const data = await post(one, "sync", {initial:true});
      return data.npc_convoys.find(c => c.raid_key);
    };
    const approachBoth = async (offset = 0) => {
      pose(one,"kusak",[0,0,0]);
      const contact = await currentConvoy();
      for (const token of [one,two]) pose(token,"kusak",[contact.pos[0]+offset,...contact.pos.slice(1)]);
      return contact;
    };
    sql.prepare("UPDATE pilots SET ship_id='kesif', weapon_level=4 WHERE token=?").run(one);
    sql.prepare("UPDATE pilots SET ship_id='kesif', weapon_level=3 WHERE token=?").run(two);
    const refused = await approachBoth(2400);
    const fire = token => raid(token,{cmd:"fire_convoy",raid_key:refused.raid_key});
    const warn = token => raid(token,{raid_key:refused.raid_key});
    const testCargo = token => pilot(token).cargo_json;
    const beforeCargo = [testCargo(one),testCargo(two)];
    assert.match((await fire(one)).error_en,/outside the 1.8 km/);
    await approachBoth();
    assert.match((await fire(one)).error_en,/Hail the convoy first/);
    await approachBoth(2400);
    const warning = await warn(one);
    assert.match(warning.message_en,/refused/);
    assert.equal(warning.sync.npc_convoys.find(c=>c.id===refused.id).hp,200);
    assert.equal((await post(two,"sync",{initial:true})).npc_convoys.find(c=>c.id===refused.id).refused,undefined);
    assert.match((await warn(two)).message_en,/refused/);
    assert.deepEqual([testCargo(one),testCargo(two)],beforeCargo);
    await approachBoth();
    const hp = result => result.sync?.npc_convoys.find(c=>c.id===refused.id).hp;
    assert.equal(hp(await fire(one)),180);
    assert.match((await fire(one)).error_en,/recharging/);
    const second = await fire(two);
    assert.match(second.message_en,/-18/);
    assert.equal(hp(second),162,"both pilots damage the same hull");
    assert.match((await warn(one)).message_en,/refused/);
    for (let i=0;i<8;i++) {
      seconds += 2;
      await approachBoth();
      assert.equal(hp(await fire(one)),162-20*(i+1));
    }
    assert.deepEqual([testCargo(one),testCargo(two)],beforeCargo,"zero hull, not a shot count, awards cargo");
    seconds += 2;
    await approachBoth();
    const last = await Promise.all([fire(one),fire(two)]);
    assert.deepEqual(last.map(r=>r.status).sort(),[200,409]);
    const completion = last.find(r=>r.ok);
    assert.match(completion.message_en,/disabled/);
    assert.equal(completion.sync.npc_convoys.find(c=>c.id===refused.id).disabled,true);
    assert.equal(completion.sync.piracy.wanted_seconds,WANTED_SECONDS);
    assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM convoy_raids WHERE raid_key=?").get(refused.raid_key).n,1);
  } finally {
    Date.now = savedClock;
    sql.close();
  }
});

test("a server dispatch follows a stable forward-only level route across its orbit seam", () => {
  const world = { allSystems:BASE_WORLD.SYSTEMS, allStations:BASE_WORLD.STATIONS, allBodies:BASE_WORLD.BODIES };
  const start = 1_828_001_000;
  const samples = Array.from({length:180}, (_,i) => piracyConvoys([],world,start+i)[0]);
  const speed = 215*0.72;
  assert.ok(samples.every(s=>s?.orbit && s.target_station_id===samples[0].target_station_id));
  assert.ok(samples.every(s=>s.pos[1]===samples[0].pos[1]));
  for (let i=1;i<samples.length-1;i++) {
    const a = samples[i].pos.map((v,j)=>v-samples[i-1].pos[j]);
    const b = samples[i+1].pos.map((v,j)=>v-samples[i].pos[j]);
    assert.ok(Math.abs(Math.hypot(...a)-speed)<0.1);
    assert.ok(a.reduce((sum,v,j)=>sum+v*b[j],0)>0,"never turns back");
  }
});

test("continuous convoy circle is clear of every celestial body across static and dynamic systems", () => {
  // A point halfway between the old 36 sampled vertices lies exactly on
  // the true circle, but not on the polygon chord.
  const theta = Math.PI / 36;
  const center = [100, 850, -200];
  const point = [center[0]+5200*Math.cos(theta), center[1], center[2]+5200*Math.sin(theta)];
  assert.ok(orbitClearance(center, 5200, point) < 1e-8);
  const world = { allSystems:{...BASE_WORLD.SYSTEMS,traffic_fixture:{id:"traffic_fixture"}},
    allStations:{...BASE_WORLD.STATIONS,traffic_port:{id:"traffic_port",system_id:"traffic_fixture",pos:[0,0,0],dock_r:620}},
    allBodies:{...BASE_WORLD.BODIES,
      traffic_world:{id:"traffic_world",system_id:"traffic_fixture",pos:point, radius:1500}}
  };
  const now = 1_828_001_000;
  const config = Object.keys(world.allSystems).map(system_id=>({
      id:"uni_npc_"+system_id,system_id,expires_unix:now+3600,ship_id:"yuk_gemisi",commodity:"metal",amount:12
  }));
  const first = piracyConvoys(config,world,now);
  assert.equal(first.length,Object.keys(world.allSystems).length);
  for (const contact of first) {
    const {center,radius} = contact.orbit;
    for (const body of Object.values(world.allBodies).filter(b=>b.system_id===contact.system_id)) {
      assert.ok(orbitClearance(center,radius,body.pos)>=body.radius+550,
        contact.system_id+" "+body.id);
      for (let i=0;i<360;i++) {
        const t=i*Math.PI/180;
        const sample=[center[0]+radius*Math.cos(t),center[1],center[2]+radius*Math.sin(t)];
        assert.ok(Math.hypot(...sample.map((v,j)=>v-body.pos[j]))>=body.radius+550);
      }
    }
  }
  const later=piracyConvoys(config,world,now+11);
  assert.deepEqual(later.map(c=>[c.id,c.raid_key,c.orbit.center,c.orbit.radius]),
    first.map(c=>[c.id,c.raid_key,c.orbit.center,c.orbit.radius]));
});

test("Ufuk K-7 scales from 18 to 20 damage; target hull and shield determine lethal hits", () => {
  assert.equal(weaponDamage("kesif",3),18);
  assert.equal(weaponDamage("kesif",4),20);
  const shots = (ship,level,target) => {
    const spec=convoyHealth(target);
    return Math.ceil((spec.hp+spec.shield)/weaponDamage(ship,level));
  };
  assert.equal(shots("kesif",4,"yuk_gemisi"),10);
  assert.equal(shots("kesif",3,"yuk_gemisi"),12);
  assert.deepEqual(convoyHealth("kesif",20),{hp:150,max_hp:150,shield:10,max_shield:30});
  assert.deepEqual(convoyHealth("kesif",40),{hp:140,max_hp:150,shield:0,max_shield:30});
});
