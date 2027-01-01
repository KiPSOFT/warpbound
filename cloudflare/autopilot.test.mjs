import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import { navigablePath, sampleFlight, flightTrack, dockingPort } from "./autopilot-path.js";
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
  let prepares=0;
  const DB = {
    prepare(query) {
      prepares++;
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
  return {sql,DB,prepares:()=>prepares};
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

test("authenticated zero-hull loss ends autopilot and retries cannot charge recovery twice", async () => {
  const {sql,DB} = fixture();
  const token = "b".repeat(64);
  const id = "1234567890abcdef".repeat(2);
  const deniedId = "abcdef1234567890".repeat(2);
  const post = async (path,extra={}) => {
    const response = await worker.fetch(new Request("https://test.invalid/api/"+path,{
      method:"POST",body:JSON.stringify({token,...extra}),
    }),{DB});
    const data = await response.json();
    assert.equal(response.status,200,JSON.stringify(data));
    return data.sync || data;
  };
  try {
    sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,system_id,pos_x,pos_y,pos_z,credits,fuel,hull) VALUES ('Pilot',?,'','merkez',0,0,450,1200,95,20)").run(token);
    const trip = await post("action",{cmd:"start_autopilot",system_id:"merkez",station_id:"yorunge_pazari"});
    assert.ok(trip.pilot.autopilot);
    const rescued = await post("sync",{hull:0,rescue_id:id});
    assert.equal(rescued.rescue_id,id);
    assert.equal(rescued.pilot.docked_station_id,"merkez_limani");
    assert.equal(rescued.pilot.credits,950);
    assert.equal(rescued.pilot.hull,35);
    assert.equal(rescued.pilot.autopilot,null);
    const again = await post("sync",{hull:0,rescue_id:id});
    assert.equal(again.rescue_id,id);
    assert.equal(again.pilot.credits,950);
    // Wanted rescue normally leaves the pilot outside Merkez security, so
    // guarding only the docked flag would allow a duplicate fee on retry.
    sql.prepare("INSERT INTO convoy_raids(raid_key,attempt_id,pilot_name,wanted_until) VALUES('fixture','fixture','Pilot',?)").run(Math.floor(Date.now()/1000)+600);
    sql.prepare("UPDATE pilots SET docked_station_id=NULL,hull=1 WHERE token=?").run(token);
    const denied = await post("sync",{hull:0,rescue_id:deniedId});
    assert.equal(denied.rescue_id,deniedId);
    assert.equal(denied.pilot.docked_station_id,null);
    assert.equal(denied.pilot.credits,700);
    assert.equal(denied.pilot.hull,35);
    assert.match(denied.pilot.notice,/yanaşmayı reddetti/);
    const deniedRetry = await post("sync",{hull:0,rescue_id:deniedId});
    assert.equal(deniedRetry.pilot.credits,700);
    assert.deepEqual(deniedRetry.pilot.pos,denied.pilot.pos);
  } finally { sql.close(); }
});


test("station routes approach the same fixed entrance from front, sides and rear before landing", () => {
  for (const kind of ["hub","outpost","research","refinery","mining","shipyard","construction"]) {
    const station = {id:"port",kind,pos:[100,50,300],radius:220,under_construction:kind==="construction"};
    const port = dockingPort(station);
    for(const offset of [[0,0,-500],[500,0,0],[-500,0,0],[0,0,500],[0,500,0]]) {
      const start=station.pos.map((p,i)=>p+offset[i]);
      const track=flightTrack({from:"test",start,destination:station.pos,sameSystem:true,bodies:[],speed:350,station,now:10});
      assert.ok(track,kind+" "+offset);
      assert.deepEqual(track.points.at(-2),port.approach);
      assert.deepEqual(track.points.at(-1),port.berth);
      const dockStart=track.arrive_unix-track.dock_seconds;
      for(let i=0;i<100;i++) {
        const p=sampleFlight(track,10+(dockStart-10)*i/100);
        assert.ok(Math.hypot(...p.pos.map((x,j)=>x-station.pos[j]))>=station.radius*1.18-0.001,kind);
      }
      const before=sampleFlight(track,dockStart-.00001).pos;
      const after=sampleFlight(track,dockStart+.00001).pos;
      assert.ok(Math.hypot(...before.map((x,j)=>x-after[j]))<.02);
      assert.equal(sampleFlight(track,dockStart+.1).stage,"docking");
      assert.deepEqual(sampleFlight(track,track.arrive_unix).pos,port.berth);
    }
  }
});


test("hangar clearance counts active berths and atomically reserves the last space", async () => {
  const {sql,DB}=fixture();
  const oldClock=Date.now;
  const now=1820025000; Date.now=()=>now*1000;
  const st="yorunge_pazari";
  const insert=sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,system_id,pos_x,pos_y,pos_z,fuel,docked_station_id,last_seen_unix) VALUES (?,?,'','merkez',4200,240,6900,95,?,?)");
  const post=async(token,body)=> {
    const res=await worker.fetch(new Request("https://test.invalid/api/action",{method:"POST",body:JSON.stringify({token,...body})}),{DB});
    return {status:res.status,data:await res.json()};
  };
  try {
    // Five active dockmates. An abandoned character from yesterday does not
    // take up the sixth live berth.
    for(let i=0;i<5;i++) insert.run("Dock "+i,String(i).repeat(64),st,now);
    insert.run("Old dock","7".repeat(64),st,now-86400);
    const a="a".repeat(64),b="b".repeat(64);
    insert.run("Arrival A",a,null,now);insert.run("Arrival B",b,null,now);
    const cmd={cmd:"start_autopilot",system_id:"merkez",station_id:st};
    const both=await Promise.all([post(a,cmd),post(b,cmd)]);
    assert.deepEqual(both.map(x=>x.status).sort(),[200,409]);
    const win=both.find(x=>x.status===200);
    assert.equal(win.data.sync.hangars[st].capacity,6);
    assert.equal(win.data.sync.hangars[st].free,0);
    const loss=both.find(x=>x.status===409);
    assert.equal(loss.data.code,"hangar_full");
    const winner=both[0].status===200?a:b, loser=winner===a?b:a;
    assert.equal((await post(winner,{cmd:"cancel_autopilot"})).status,200);
    const cleared=await post(loser,cmd);
    assert.equal(cleared.status,200);
    assert.equal(cleared.data.sync.hangars[st].free,0);
  } finally {Date.now=oldClock;sql.close();}
});


test("a pilot already in front of the entrance is not sent back to the preset waypoint", () => {
  const st={id:"near",kind:"outpost",pos:[4200,240,7400],radius:190};
  const start=[4200,267,7108],port=dockingPort(st);
  const track=flightTrack({from:"test",start,destination:st.pos,sameSystem:true,bodies:[],speed:350,station:st,now:10});
  assert.ok(track);
  assert.ok(track.points.at(-2)[2]>=start[2]-8);
  assert.deepEqual(track.points.at(-1),port.berth);
  for(let i=0;i<=100;i++) {
    const t=10+(track.arrive_unix-10)*i/100;
    assert.ok(sampleFlight(track,t).pos[2]>=start[2]-8);
  }
});


test("regular compact sync preserves authoritative pilot/contacts and uses fewer queries, old client gets complete data",async()=>{
  const {sql,DB,prepares}=fixture();
  const token="c".repeat(64);
  const post=async(body,db=DB)=>{
    const r=await worker.fetch(new Request("https://test.invalid/api/sync",{method:"POST",body:JSON.stringify({token,client_session_id:"compact-test",...body})}),{DB:db});
    const j=await r.json();assert.equal(r.status,200,JSON.stringify(j));return j;
  };
  sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,system_id,pos_x,pos_y,pos_z,fuel) VALUES ('Compact',?,'','merkez',0,20,1120,95)").run(token);
  try {
    const initial=await post({initial:true}); assert.ok(initial.dynamic_systems&&initial.pilot.rank);
    assert.equal(sql.prepare("SELECT version FROM runtime_schema_revision WHERE id=1").get().version,1);
    const before=prepares();
    const light=await post({compact_sync:true,snapshot_system_id:"merkez",snapshot_docked_station_id:null,pos:[100,20,1000],fuel:94,hull:90});
    const lightQueries=prepares()-before;
    assert.equal(light.partial_sync,true);assert.deepEqual(light.pilot.pos,[100,20,1000]);assert.equal(light.pilot.fuel,94);assert.equal(light.pilot.hull,90);
    assert.ok(light.remote_players);assert.ok(light.hangars);assert.equal(light.dynamic_systems,undefined);
    const old=await post({pos:[110,20,1000],fuel:93,hull:89});
    assert.ok(old.dynamic_systems);assert.ok(old.board_missions);assert.equal(old.pilot.hull,89);
    // A new D1 binding models a cold Worker; the persisted schema marker must
    // prevent repeating DDL, and the client must still get a valid compact sync.
    const cold={...DB};
    const start=prepares();
    const coldLight=await post({compact_sync:true,snapshot_system_id:"merkez",pos:[120,20,1000],fuel:92,hull:88},cold);
    const coldQueries=prepares()-start;
    assert.equal(coldLight.partial_sync,true);assert.equal(coldLight.pilot.hull,88);
    const fullBefore=prepares();
    const full=await post({initial:true},cold);
    const fullQueries=prepares()-fullBefore;
    assert.ok(full.dynamic_systems&&full.pilot.rank);
    assert.ok(lightQueries<fullQueries*0.7,{lightQueries,fullQueries});
    assert.ok(coldQueries<fullQueries,{coldQueries,fullQueries});
    console.log("sync D1 prepared statements",JSON.stringify({lightQueries,coldQueries,fullQueries,lightBytes:JSON.stringify(light).length,fullBytes:JSON.stringify(full).length}));
  }finally{sql.close();}
});
