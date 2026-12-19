import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import { navigablePath, sampleFlight } from "./autopilot-path.js";
import worker from "./worker.js";

test("a blocking planet adds a real, sphere-clear detour", () => {
  const body = {id:"planet",kind:"body",pos:[0,0,0],radius:1000};
  const path = navigablePath([-3000,0,0],[3000,0,0],[body]);
  assert.ok(path.length>2);
  for(let i=0;i<=120;i++) {
    const p = sampleFlight({points:path,approach_unix:0,arrive_unix:120,start_unix:0},i).pos;
    assert.ok(Math.hypot(...p)>1000,JSON.stringify(p));
  }
});

function fixture() {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  const DB = {
    prepare(query) {
      const stmt = sql.prepare(query);
      let args = [];
      const run = () => ({meta:{changes:Number(stmt.run(...args).changes)}});
      return {
        bind(...values) {
          args = [Object.fromEntries(values.map((value,i)=>["?"+(i+1),value]))];
          return this;
        },
        async first() { return stmt.get(...args); },
        async all() { return {results:stmt.all(...args)}; },
        execute:run, async run() { return run(); },
      };
    },
    async batch(statements) {
      sql.exec("BEGIN");
      try {
        const result = statements.map(stmt=>stmt.execute());
        sql.exec("COMMIT");
        return result;
      } catch(error) {
        sql.exec("ROLLBACK");
        throw error;
      }
    },
  };
  return {sql,DB};
}

test("authenticated Worker streams one track from departure to dock, including destination approach", async () => {
  const {sql,DB} = fixture();
  let now = 1820001000.25;
  const originalClock = Date.now;
  Date.now = () => now*1000;
  const token = "e".repeat(64);
  const post = async (path,extra={}) => {
    const response = await worker.fetch(new Request("https://test.invalid/api/"+path,{
      method:"POST",body:JSON.stringify({token,...extra}),
    }),{DB});
    const result = await response.json();
    assert.equal(response.status,200,JSON.stringify(result));
    return result.sync || result;
  };
  const ap = () => JSON.parse(sql.prepare("SELECT autopilot_json FROM pilots WHERE token=?").get(token).autopilot_json);
  try {
    sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,system_id,pos_x,pos_y,pos_z,fuel) VALUES ('Pilot',?,'','merkez',0,0,450,95)").run(token);
    const trip = await post("action",{cmd:"start_autopilot",system_id:"kusak",station_id:"kusak_rafinerisi"});
    const plan = ap();
    assert.equal(trip.pilot.system_id,"merkez");
    assert.equal(trip.pilot.autopilot.stage_code,"warp_charging");
    assert.deepEqual(trip.pilot.autopilot.track.points,[]);
    for(let offset=2.1; now<plan.track.approach_unix-1.5; offset+=1.5) {
      now = plan.start_unix+offset;
      const mid = await post("sync");
      assert.equal(mid.pilot.system_id,"merkez");
      assert.equal(mid.pilot.autopilot.stage_code,"warp_transit");
      assert.equal(mid.pilot.autopilot.track.id,trip.pilot.autopilot.track.id);
    }
    now = plan.track.approach_unix+0.25;
    const emergence = await post("sync");
    assert.equal(emergence.pilot.system_id,"kusak");
    assert.equal(emergence.pilot.autopilot.stage_code,"warp_arrival");
    assert.equal(emergence.pilot.docked_station_id,null);
    assert.ok(emergence.pilot.autopilot.track.points.length>=2);
    assert.notDeepEqual(emergence.pilot.pos,[0,0,2400]);
    now = plan.arrive_unix-0.35;
    const final = await post("sync");
    assert.equal(final.pilot.autopilot.stage_code,"docking");
    assert.ok(Math.hypot(final.pilot.pos[0],final.pilot.pos[1],final.pilot.pos[2]-2400)<300);
    now = plan.arrive_unix+0.01;
    const landed = await post("sync",{pos:[101010,101010,101010]});
    assert.equal(landed.pilot.docked_station_id,"kusak_rafinerisi");
    assert.deepEqual(landed.pilot.pos,[0,0,2400]);
    assert.equal(landed.pilot.autopilot,null);
    assert.equal(landed.pilot.fuel,95-plan.fuel_cost);

    // Same-system travel stays monotonic during subsecond observations.
    const place = await post("action",{cmd:"start_autopilot",system_id:"kusak",body_id:"demirtasi"});
    const cruise = ap();
    assert.equal(place.pilot.autopilot.stage_code,"cruising");
    now += 1.24;
    const early = await post("sync");
    now += 0.11;
    const later = await post("sync");
    assert.ok(later.pilot.pos[0]>early.pilot.pos[0]);
    assert.equal(later.pilot.autopilot.track.id,cruise.track.id);

    // Turbo re-plans from current path pose; neither starts a warp nor docks.
    const turbo = await post("action",{cmd:"toggle_autopilot_turbo"});
    assert.notEqual(turbo.pilot.autopilot.track.id,cruise.track.id);
    assert.equal(turbo.pilot.autopilot.turbo,true);
    assert.equal(turbo.pilot.system_id,"kusak");
    assert.deepEqual(turbo.pilot.pos,later.pilot.pos);

    await post("action",{cmd:"cancel_autopilot"});
    sql.prepare("UPDATE pilots SET fuel=0.8 WHERE token=?").run(token);
    const low = await post("action",{cmd:"start_autopilot",system_id:"kusak",station_id:"kusak_rafinerisi"});
    const dry = ap();
    assert.ok(low.pilot.autopilot);
    now = dry.arrive_unix+0.1;
    const stopped = await post("sync");
    assert.equal(stopped.pilot.autopilot,null);
    assert.equal(stopped.pilot.docked_station_id,null);
    assert.equal(stopped.pilot.fuel,0);
  } finally {
    Date.now = originalClock;
    sql.close();
  }
});
