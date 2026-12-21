import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { Script, runInNewContext } from "node:vm";
import admin from "./admin-worker.js";
import { recordPilotPresence, readPilotPresence } from "./pilot-presence.js";

function fixture() {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  sql.exec("DROP TABLE pilot_presence_samples");
  const prepare = (text, bindings=[]) => {
    const stmt = sql.prepare(text);
    const params = Object.fromEntries(bindings.map((v,i)=>["?"+(i+1),v]));
    return {
      bind:(...bindings)=>prepare(text,bindings),
      runSync:()=>stmt.run(params), run:async()=>stmt.run(params),
      first:async()=>stmt.get(params), all:async()=>({results:stmt.all(params)}),
    };
  };
  return {sql, db:{prepare,batch:async statements=>{
    sql.exec("BEGIN");
    try { const result=statements.map(s=>s.runSync());sql.exec("COMMIT");return result; }
    catch (error) {sql.exec("ROLLBACK");throw error;}
  }}};
}

test("presence separates pilots and guests, and preserves missing vs observed zero", async () => {
  const {sql,db}=fixture();
  const now = 1_800_000_000;
  const pilot=sql.prepare("INSERT INTO pilots(pilot_name,token,pass_hash,last_seen_unix) VALUES(?,?,'fixture',?)");
  pilot.run("recent","pilot_recent",now-90);
  pilot.run("too old","pilot_old",now-91);
  pilot.run("future","pilot_future",now+1);
  const guest=sql.prepare("INSERT INTO guests(guest_id,system_id,pos_x,pos_y,pos_z,ship_name,last_seen_unix) VALUES(?,'merkez',0,0,0,'Mekik',?)");
  guest.run("guest_recent",now-180);
  guest.run("guest_old",now-181);

  const blank=await readPilotPresence(db,now,"24h");
  assert.equal(blank.points.length,288);
  assert.deepEqual(blank.current,{pilots:1,guests:1,t:now});
  assert.ok(blank.points.every(p=>p.pilots===null&&p.guests===null&&p.samples===0));
  assert.equal(blank.latest_sample_unix,null);

  await recordPilotPresence(db,now);
  await recordPilotPresence(db,now+1);
  await recordPilotPresence(db,now+600);
  const day=await readPilotPresence(db,now+600,"24h");
  assert.deepEqual(day.points.slice(-3),[
    {t:now,pilots:1,guests:1,samples:1},
    {t:now+300,pilots:null,guests:null,samples:0},
    {t:now+600,pilots:0,guests:0,samples:1},
  ]);
  assert.equal(day.latest_sample_unix,now+600);
  const week=await readPilotPresence(db,now+600,"7d");
  assert.equal(week.points.length,168);
  assert.deepEqual(week.points.at(-1),{t:now,pilots:1,guests:1,samples:2});
  const month=await readPilotPresence(db,now+600,"30d");
  assert.equal(month.points.length,180);
  assert.equal(month.points.at(-1).samples,2);
  await recordPilotPresence(db,now+32*86400);
  assert.equal(sql.prepare("SELECT COUNT(*) AS c FROM pilot_presence_samples").get().c,1);
  sql.close();
});

test("the real admin route requires the admin key and never returns pilot identifiers", async () => {
  const {sql,db}=fixture();
  const call=async (path,method="GET",key="")=>await admin.fetch(new Request("https://admin.test"+path,
    {method,headers:{"X-Admin-Key":key}}),{DB:db,ADMIN_KEY:"fixture-key"});
  assert.equal((await call("/api/pilot-presence")).status,401);
  assert.equal((await call("/api/pilot-presence","POST","fixture-key")).status,405);
  assert.equal((await call("/api/pilot-presence?period=constructor","GET","fixture-key")).status,400);
  const result=await call("/api/pilot-presence?period=7d","GET","fixture-key");
  assert.equal(result.status,200);
  assert.match(result.headers.get("Cache-Control"),/private, no-store/);
  const data=await result.json();
  assert.equal(data.step_seconds,3600);
  assert.deepEqual(Object.keys(data.current).sort(),["guests","pilots","t"]);
  assert.deepEqual(Object.keys(data.points[0]).sort(),["guests","pilots","samples","t"]);

  const html=await (await call("/")).text();
  const js=await (await call("/admin.js")).text();
  assert.match(html,/id="panel-overview"[\s\S]+id="presence-chart"/);
  assert.match(html,/Son 24 saat[\s\S]+Son 7 gün[\s\S]+Son 30 gün/);
  assert.match(js,/api\/pilot-presence\?period=/);
  new Script(js);
  sql.close();
});

test("admin chart renders zero values and separates missing intervals", async () => {
  const js=await (await admin.fetch(new Request("https://admin.test/admin.js"),{})).text();
  const start=js.indexOf("  const presenceDate");
  const end=js.indexOf("  async function loadPresence",start);
  const cells=new Map();
  class Element {
    constructor(tag) { this.tag=tag; this.children=[]; this.attrs={}; }
    append(el) { this.children.push(el); }
    replaceChildren() { this.children=[]; }
    setAttribute(k,v) { this.attrs[k]=v; }
    removeAttribute(k) { delete this.attrs[k]; }
  }
  const $=id=>{
    if (!cells.has(id)) cells.set(id,new Element(id));
    return cells.get(id);
  };
  const render=runInNewContext(js.slice(start,end)+"\nrenderPresence", {
    $, document:{createElementNS:(_,tag)=>new Element(tag),createElement:tag=>new Element(tag)},
  });
  const t=1_800_000_000;
  const current={pilots:0,guests:1,t};
  const gap=(i)=>({t:t+i*300,pilots:null,guests:null,samples:0});
  render({current,points:[gap(0),gap(1)],latest_sample_unix:null});
  assert.match($("presence-status").textContent,/Henüz geçmiş ölçüm yok/);
  assert.ok(Object.hasOwn($("presence-chart").attrs,"hidden"));
  render({current,latest_sample_unix:t+600,points:[
    {...gap(0),pilots:0,guests:0,samples:1},gap(1),
    {...gap(2),pilots:2,guests:3,samples:1},
  ]});
  assert.match($("presence-current").textContent,/0 kayıtlı · 1 misafir/);
  assert.match($("presence-peak").textContent,/2 kayıtlı · 3 misafir/);
  assert.ok(!Object.hasOwn($("presence-chart").attrs,"hidden"));
  const series=$("presence-chart").children.filter(el=>el.tag==="path");
  assert.equal(series.length,2);
  assert.ok(series.every(el=>(el.attrs.d.match(/ M /g)||[]).length===2 && !el.attrs.d.includes(" L ")));
  assert.equal($("presence-table").children.length,2);
});
