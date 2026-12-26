import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFileSync } from "node:fs";
import { BASE_WORLD } from "./world-data.js";
import { applyProposal, runUniverseaDirectorCycle } from "./universea.js";
import { AUTO_APPROVAL_NOTE, strategicReviewReason } from "./strategic-approval.js";

function fixture() {
  const sql = new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql", import.meta.url), "utf8"));
  const db = {
    prepare(query) {
      return {
        params: [],
        bind(...args) {
          this.params = [Object.fromEntries(args.map((v, i) => [`?${i + 1}`, v]))];
          return this;
        },
        async first() { return sql.prepare(query).get(...this.params); },
        async all() { return { results: sql.prepare(query).all(...this.params) }; },
        runSync() { return { meta: { changes: sql.prepare(query).run(...this.params).changes } }; },
        async run() { return this.runSync(); },
      };
    },
    async batch(stmts) {
      sql.exec("BEGIN");
      try {
        const result = stmts.map(s => s.runSync());
        sql.exec("COMMIT");
        return result;
      } catch (e) {
        sql.exec("ROLLBACK");
        throw e;
      }
    },
  };
  return { db, sql };
}

const event = {
  kind: "galactic_event", title: "Kuşak stokları", summary: "Kuşakta sevkiyat hacmi arttı.",
  payload: { duration_hours: 12, commodity_shock: { commodity_id: "metal", stock_delta: 10 } },
};
const economy = {
  kind: "economy_balance", title: "Ödül ayarı", summary: "Teslimatlar daha kârlı.",
  payload: { reward_multiplier: 1.10, price_multiplier: 1.05, commodity_multipliers: { metal: 1.05 } },
};
const unsafe = {
  kind: "galactic_event", title: "Korunan alana müdahale", summary: "Gözden geçirilmeli.",
  payload: { duration_hours: 4, hazard: { system_id: "merkez", type: "ion_storm", dps: 1 } },
};

test("automatic allowlist rejects unknown keys, protected Merkez, drastic economy and global fleet clearing", () => {
  const world = { allSystems: BASE_WORLD.SYSTEMS };
  const review = (kind, payload) => strategicReviewReason(kind, payload, world, BASE_WORLD);
  assert.equal(review(event.kind, event.payload), null);
  assert.equal(review(economy.kind, economy.payload), null);
  assert.match(review(unsafe.kind, unsafe.payload), /Merkez/);
  assert.match(review(event.kind, { ...event.payload, action: "destroy_everything" }), /tanınmayan/);
  assert.match(review(event.kind, { ...event.payload, commodity_shock:{ commodity_id:"metal", stock_delta:80 } }), /Stok/);
  assert.match(review(economy.kind, { reward_multiplier:2 }), /çarpanı/);
  assert.match(review(event.kind, { duration_hours:2, kragor_raid:{
    system_id:"kusak", count:1, hp:90, bounty:400, class:"scout", loot:"metal", tons:1, clear_others:true
  } }), /Kragor/);
  assert.match(review(economy.kind, JSON.parse('{"commodity_multipliers":{"__proto__":1.05}}')), /emtia/);
});

test("sky observations are limited to a known system, approved without gameplay effects", async t => {
  const {db,sql}=fixture();
  t.after(()=>sql.close());
  t.mock.method(Date,"now",()=>1_800_000_000_000);
  const world={allSystems:BASE_WORLD.SYSTEMS};
  for (const kind of ["comet_passage","meteor_outburst","solar_flare_display"]) {
    assert.equal(strategicReviewReason("galactic_event",{duration_hours:3,sky_event:{system_id:"merkez",kind}},world,BASE_WORLD),null);
  }
  for (const bad of [
    {duration_hours:13,sky_event:{system_id:"merkez",kind:"comet_passage"}},
    {duration_hours:2,sky_event:{system_id:"unknown",kind:"comet_passage"}},
    {duration_hours:2,sky_event:{system_id:"merkez",kind:"fake"}},
    {duration_hours:2,sky_event:{system_id:"merkez",kind:"comet_passage",damage:99}},
    {duration_hours:2,sky_event:{system_id:"merkez",kind:"comet_passage"},commodity_shock:{commodity_id:"metal",stock_delta:4}},
  ]) assert.ok(strategicReviewReason("galactic_event",bad,world,BASE_WORLD));
  const payload={duration_hours:3,sky_event:{system_id:"merkez",kind:"comet_passage"}};
  const proposal={id:"sky1",kind:"galactic_event",title:"Kuyruklu yıldız geçişi",summary:"Merkez'de yalnızca görsel geçiş.",payload_json:JSON.stringify(payload),status:"pending"};
  sql.prepare("INSERT INTO universea_proposals (id,kind,title,summary,payload_json,created_unix) VALUES (?,?,?,?,?,?)").run(proposal.id,proposal.kind,proposal.title,proposal.summary,proposal.payload_json,1800000000);
  assert.equal((await applyProposal({},db,BASE_WORLD,proposal,AUTO_APPROVAL_NOTE,{automaticStrategy:true})).ok,true);
  const active=JSON.parse(sql.prepare("SELECT value FROM universea_config WHERE key='active_event_json'").get().value);
  assert.equal(active.sky_event.kind,"comet_passage");assert.equal(active.sky_event.system_id,"merkez");
  assert.equal(active.expires_unix-active.started_unix,10800);
  assert.equal(sql.prepare("SELECT COUNT(*) n FROM universea_config WHERE key IN ('active_hazards_json','kragor_zones_json','reward_multiplier')").get().n,0);
});

test("real Director approves only valid fresh proposals, caps repetition, and leaves old backlog untouched", async t => {
  const { db, sql } = fixture();
  t.after(() => sql.close());
  t.mock.method(Date, "now", () => 1_800_000_000_000);
  sql.exec(`INSERT INTO universea_config (key,value) VALUES ('system_prompt','test only');
    INSERT INTO markets VALUES ('kusak_rafinerisi','metal',50);
    INSERT INTO universea_proposals (id,kind,title,summary,payload_json,created_unix) VALUES
      ('legacy','economy_balance','Legacy','Unreviewed','{"price_multiplier":1.1}',100)`);
  let fixtureProposals = [event, economy, unsafe, { ...economy, title:"Fourth proposal ignored" }];
  t.mock.method(globalThis, "fetch", async (_url, req) => {
    const prompt = JSON.parse(req.body).messages[1].content;
    const data = prompt.startsWith("WARPBOUND Evren Durumu Özeti:") ? { proposals: fixtureProposals } : {};
    return Response.json({ choices:[{ message:{ content: JSON.stringify(data) } }] });
  });
  const env = { OPENROUTER_API_KEY:"fake-key-no-live-use" };
  const first = await runUniverseaDirectorCycle(env, db, BASE_WORLD, "fixture");
  assert.deepEqual(first.created_proposals.map(p => p.auto_approved), [true, true, false]);
  const select = sql.prepare("SELECT status, admin_note FROM universea_proposals WHERE id=?");
  assert.equal(select.get("legacy").status, "pending");
  assert.equal(select.get(first.created_proposals[0].id).admin_note, AUTO_APPROVAL_NOTE);
  assert.match(select.get(first.created_proposals[2].id).admin_note, /Merkez/);
  assert.equal(sql.prepare("SELECT stock FROM markets WHERE commodity_id='metal'").get().stock, 60);
  assert.equal(sql.prepare("SELECT value FROM universea_config WHERE key='reward_multiplier'").get().value, "1.10");
  await runUniverseaDirectorCycle(env, db, BASE_WORLD, "retry");
  assert.equal(sql.prepare("SELECT COUNT(*) as n FROM universea_proposals").get().n, 4);
  assert.equal(sql.prepare("SELECT COUNT(*) as n FROM global_notices WHERE kind IN ('event','economy')").get().n, 2);
  assert.equal(sql.prepare("SELECT stock FROM markets WHERE commodity_id='metal'").get().stock, 60);

  // Just across the aligned bucket edge, a rolling 6h cap still holds.
  t.mock.method(Date, "now", () => 1_800_014_400_000);
  fixtureProposals = [event, economy];
  const next = await runUniverseaDirectorCycle(env, db, BASE_WORLD, "fixture");
  assert.deepEqual(next.created_proposals.map(p => p.auto_approved), [false, false]);
  assert.match(select.get(next.created_proposals[1].id).admin_note, /6 saat/);
  assert.match(select.get(next.created_proposals[0].id).admin_note, /Aktif olay/);
  assert.equal(sql.prepare("SELECT stock FROM markets WHERE commodity_id='metal'").get().stock, 60);
});

test("proposal mutation, decision and notice roll back together, then retry precisely once", async t => {
  const { db, sql } = fixture();
  t.after(() => sql.close());
  const now = Math.floor(Date.now() / 1000);
  const draft = { ...event, id:"fixture_atomic", payload_json: JSON.stringify(event.payload) };
  sql.prepare(`INSERT INTO universea_proposals (id,kind,title,summary,payload_json,created_unix)
    VALUES (?,?,?,?,?,?)`).run(draft.id,draft.kind,draft.title,draft.summary,draft.payload_json,now);
  sql.prepare("INSERT INTO markets VALUES ('kusak_rafinerisi','metal',50)").run();
  sql.exec(`CREATE TRIGGER fail_notice BEFORE INSERT ON global_notices
    WHEN NEW.kind='event' BEGIN SELECT RAISE(ABORT, 'fixture'); END`);
  const apply = () => applyProposal({}, db, BASE_WORLD, draft, AUTO_APPROVAL_NOTE, { automaticStrategy:true });
  await assert.rejects(apply, /fixture/);
  assert.equal(sql.prepare("SELECT status FROM universea_proposals").get().status, "pending");
  assert.equal(sql.prepare("SELECT stock FROM markets").get().stock, 50);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM universea_config").get().n, 0);
  sql.exec("DROP TRIGGER fail_notice");
  const results = await Promise.all([apply(), apply()]);
  assert.equal(results.filter(r => r.ok).length, 1);
  assert.equal(sql.prepare("SELECT status FROM universea_proposals").get().status, "approved");
  assert.equal(sql.prepare("SELECT stock FROM markets").get().stock, 60);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM global_notices").get().n, 1);
});

test("strategic request has a longer timeout and retries one timed-out request without applying fallback", async t => {
  const { db, sql } = fixture();
  t.after(() => sql.close());
  sql.exec("INSERT INTO universea_config (key,value) VALUES ('system_prompt','test only')");
  const timeouts = [];
  t.mock.method(AbortSignal, "timeout", ms => {
    timeouts.push(ms);
    return new AbortController().signal;
  });
  let strategyCalls = 0;
  t.mock.method(globalThis,"fetch",async (_url,req) => {
    const prompt = JSON.parse(req.body).messages[1].content;
    let data = {};
    if (prompt.startsWith("WARPBOUND Evren Durumu Özeti:")) {
      assert.equal(timeouts.at(-1),60000);
      if (++strategyCalls === 1) throw new Error("The operation was aborted due to timeout");
      assert.match(prompt,/Önceki deneme/);
      data = { proposals:[event,economy] };
    } else assert.equal(timeouts.at(-1),22000);
    return Response.json({choices:[{message:{content:JSON.stringify(data)}}]});
  });
  const result=await runUniverseaDirectorCycle({OPENROUTER_API_KEY:"fake-key"},db,BASE_WORLD,"cron");
  assert.equal(strategyCalls,2);
  assert.deepEqual(result.created_proposals.map(p=>p.auto_approved),[true,true]);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM universea_proposals WHERE id LIKE '%fallback%'").get().n,0);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM universea_logs WHERE trigger_name='cron:strategy_retry' AND ok=1").get().n,1);
});

test("long announcements and wrong raid fields remain rejected; exactly one model repair can yield safe proposals", async t => {
  const { db, sql }=fixture();
  t.after(()=>sql.close());
  sql.exec("INSERT INTO universea_config (key,value) VALUES ('system_prompt','test only')");
  const badEvent={...event,payload:{duration_hours:6,kragor_raid:{system_id:"kusak",count:2,hp:110,bounty_gpl:480,cargo_tons:2,commodity_id:"cevher"},announcement:"x".repeat(450)}};
  const badEconomy={...economy,payload:{...economy.payload,announcement_en:"x".repeat(340)}};
  let strategyCalls=0;
  t.mock.method(globalThis,"fetch",async (_url,req)=>{
    const prompt=JSON.parse(req.body).messages[1].content;
    let data={};
    if(prompt.startsWith("WARPBOUND Evren Durumu Özeti:")){
      assert.match(prompt,/en fazla 240 karakter/);
      assert.match(prompt,/"bounty": 480/);
      if(++strategyCalls===1) data={proposals:[badEvent,badEconomy]};
      else {
        assert.match(prompt,/Doğrulama hataları: Duyuru metni/);
        data={proposals:[event,economy]};
      }
    }
    return Response.json({choices:[{message:{content:JSON.stringify(data)}}]});
  });
  const result=await runUniverseaDirectorCycle({OPENROUTER_API_KEY:"fake-key"},db,BASE_WORLD,"cron");
  assert.equal(strategyCalls,2);
  assert.deepEqual(result.created_proposals.map(p=>p.auto_approved),[true,true]);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM global_notices WHERE kind IN ('event','economy')").get().n,2);
});

test("two timed out requests still leave fallback for manual review and never apply game effects", async t=>{
  const {db,sql}=fixture();
  t.after(()=>sql.close());
  sql.exec("INSERT INTO universea_config (key,value) VALUES ('system_prompt','test only')");
  let calls=0;
  t.mock.method(globalThis,"fetch",async (_url,req)=>{
    if(JSON.parse(req.body).messages[1].content.startsWith("WARPBOUND Evren Durumu Özeti:")){
      calls++;
      throw new Error("The operation was aborted due to timeout");
    }
    return Response.json({choices:[{message:{content:"{}"}}]});
  });
  const result=await runUniverseaDirectorCycle({OPENROUTER_API_KEY:"fake-key"},db,BASE_WORLD,"cron");
  assert.equal(calls,2);
  assert.deepEqual(result.created_proposals.map(p=>p.auto_approved),[false,false]);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM universea_proposals WHERE status='pending' AND id LIKE '%fallback%'").get().n,2);
  assert.equal(sql.prepare("SELECT COUNT(*) AS n FROM global_notices WHERE kind IN ('event','economy')").get().n,0);
});
