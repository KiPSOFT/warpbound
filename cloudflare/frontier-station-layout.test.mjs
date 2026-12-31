import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import worker from "./worker.js";
import { dockingPort } from "./autopilot-path.js";
import { BASE_WORLD } from "./world-data.js";
import { FRONTIER_STATION_RELOCATIONS, relocateFrontierStations } from "./frontier-station-layout.js";
import { stationPositionIsClear, stationServicePosition } from "./station-demand.js";

function fixture() {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  const DB = {
    prepare(query, values = []) {
      const args = Object.fromEntries(values.map((v,i)=>["?"+(i+1),v]));
      const get = () => sql.prepare(query);
      const execute = () => ({meta:{changes:Number(get().run(args).changes)}});
      return { bind: (...bound) => DB.prepare(query,bound), execute, run:async()=>execute(),
        first:async()=>get().get(args), all:async()=>({results:get().all(args)}) };
    },
    async batch(statements) {
      sql.exec("BEGIN");
      try { const result = statements.map(stmt=>stmt.execute());sql.exec("COMMIT");return result; }
      catch (error) { sql.exec("ROLLBACK");throw error; }
    },
  };
  return {sql,DB};
}

test("legacy Frontier ports, docked pilots and approaching routes are migrated once", async () => {
  const {sql,DB} = fixture();
  const mine = FRONTIER_STATION_RELOCATIONS[0];
  const token = "a".repeat(64), approachingToken = "b".repeat(64);
  const clock = Date.now;
  let seconds = 1800000000;
  Date.now = () => seconds * 1000;
  try {
    for (const port of FRONTIER_STATION_RELOCATIONS) {
      sql.prepare(`INSERT INTO dynamic_stations(id,system_id,name,kind,pos_x,pos_y,pos_z)
        VALUES (?,'sinir',?,'mining',?,?,?)`).run(port.id,port.id,...port.old);
      sql.prepare("INSERT INTO markets(station_id,commodity_id,stock) VALUES (?,'metal',49)").run(port.id);
    }
    const pilot = sql.prepare(`INSERT INTO pilots(pilot_name,token,pass_hash,system_id,docked_station_id,
       pos_x,pos_y,pos_z,credits,fuel,cargo_json,autopilot_json,last_seen_unix)
      VALUES (?,?,'','sinir',?,?,?,?,7500,86,'[{"id":"metal","amount":2}]',?,?)`);
    pilot.run("At Port",token,mine.id,...mine.old,null,seconds);
    pilot.run("In Flight",approachingToken,null,...[0,0,2300],JSON.stringify({
      target_station_id:mine.id,target_system_id:"sinir",start_unix:seconds-10,arrive_unix:seconds+1,
      target_pos:mine.old,stage_code:"cruising",
    }),seconds);
    const env={DB};
    const post = async (path,data) => (await worker.fetch(new Request("https://test.invalid/api/"+path,
      {method:"POST",body:JSON.stringify(data)}),env)).json();
    const docked = await post("sync",{token,initial:true});
    assert.equal(docked.pilot.docked_station_id,mine.id);
    assert.deepEqual(docked.pilot.pos,mine.pos);
    assert.equal(docked.pilot.fuel,86);
    assert.equal(docked.pilot.credits,7500);
    assert.deepEqual(docked.pilot.cargo,[{id:"metal",amount:2}]);
    assert.equal(sql.prepare("SELECT stock FROM markets WHERE station_id=? AND commodity_id='metal'").get(mine.id).stock,49);

    const inFlight = await post("sync",{token:approachingToken,initial:true});
    assert.equal(inFlight.pilot.autopilot,null);
    assert.equal(inFlight.pilot.fuel,86);
    assert.match(inFlight.pilot.notice,/İstasyon taşındı/);
    const newTrack = await post("action",{token:approachingToken,cmd:"start_autopilot",system_id:"sinir",station_id:mine.id});
    assert.equal(newTrack.ok,true, JSON.stringify(newTrack).slice(0,300));
    assert.deepEqual(newTrack.sync.pilot.autopilot.track.points.at(-1),dockingPort({kind:"mining",pos:mine.pos,radius:220}).berth);
    await relocateFrontierStations(DB); // another isolate warming up must not cancel this new track
    assert.ok(sql.prepare("SELECT autopilot_json FROM pilots WHERE token=?").get(approachingToken).autopilot_json);
    seconds += Math.ceil(newTrack.sync.pilot.autopilot.eta_sec) + 2;
    const arrived = await post("sync",{token:approachingToken,initial:true});
    assert.equal(arrived.pilot.docked_station_id,mine.id);
    assert.deepEqual(arrived.pilot.pos,mine.pos);
    assert.ok(arrived.pilot.fuel > 0 && arrived.pilot.fuel < 86);
  } finally {
    Date.now = clock;
    sql.close();
  }
});

test("new station slots and both repaired Frontier ports clear every body and each other", () => {
  const [mine,platform] = FRONTIER_STATION_RELOCATIONS;
  const world={allBodies:BASE_WORLD.BODIES, allStations:{
    ...BASE_WORLD.STATIONS,
    [mine.id]:{system_id:"sinir",pos:mine.pos,dock_r:590},
    [platform.id]:{system_id:"sinir",pos:platform.pos,dock_r:590},
  }};
  assert.ok(Math.hypot(...mine.old.map((x,i)=>x-BASE_WORLD.BODIES.mavi_dev.pos[i])) <
    BASE_WORLD.BODIES.mavi_dev.radius,"the reported legacy port was physically inside the giant");
  for (const port of FRONTIER_STATION_RELOCATIONS) {
    const allStations = {...world.allStations}; delete allStations[port.id];
    assert.ok(stationPositionIsClear({...world,allStations},"sinir",port.pos));
  }
  assert.ok(Math.hypot(...mine.pos.map((x,i)=>x-platform.pos[i])) > 15000);
  assert.ok(!stationPositionIsClear(world,"sinir",BASE_WORLD.BODIES.mavi_dev.pos));
  assert.ok(!stationPositionIsClear(world,"sinir",[500,100,2300]));
  const next = stationServicePosition(world,{systemId:"sinir",anchor:[0,45,450]});
  assert.ok(stationPositionIsClear(world,"sinir",next));
});
