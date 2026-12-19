import {test} from "node:test";
import assert from "node:assert/strict";
import {DatabaseSync} from "node:sqlite";
import {readFileSync} from "node:fs";
import worker from "./worker.js";
import {runPilotEmailTick,readPilotEmailAdmin,previewPilotEmail,queuePilotEmailTest} from "./pilot-email.js";

function fixture() {
  const sql=new DatabaseSync(":memory:");
  sql.exec(readFileSync(new URL("./schema.sql",import.meta.url),"utf8"));
  const DB={
    prepare(query,values=[]){
      const args=Object.fromEntries(values.map((v,i)=>["?"+(i+1),v]));
      const stmt=()=>sql.prepare(query);
      const execute=()=>({meta:{changes:Number(stmt().run(args).changes)}});
      return {bind:(...v)=>DB.prepare(query,v),execute,run:async()=>execute(),
        first:async()=>stmt().get(args),all:async()=>({results:stmt().all(args)})};
    },
    async batch(stmts){
      sql.exec("BEGIN");
      try{const results=stmts.map(s=>s.execute());sql.exec("COMMIT");return results;}
      catch(error){sql.exec("ROLLBACK");throw error;}
    },
  };
  return {sql,DB};
}

test("local Worker registers, verifies after POST, sends weekly opt-in only and exposes admin test and status",async()=>{
  const {sql,DB}=fixture();
  const env={DB,PILOT_EMAIL_ENABLED:"true",PILOT_NEWSLETTER_ENABLED:"true",RESEND_API_KEY:"not-an-api-key",
    PILOT_EMAIL_FROM:"Warpbound <pilot@example.invalid>",PILOT_EMAIL_TEST_ENABLED:"true",PILOT_EMAIL_TEST_TO:"owner@example.invalid"};
  const nowOriginal=Date.now;
  let now=Date.parse("2026-12-21T05:59:00Z")/1000;
  Date.now=()=>now*1000;
  const outbound=[];
  let outage=false;
  const mock=async(url,init)=>{
    assert.equal(url,"https://api.resend.com/emails","provider is a mock only");
    outbound.push({...JSON.parse(init.body),idempotency:init.headers["Idempotency-Key"]});
    return new Response(outage?"temporary outage":"{}",{status:outage?503:200});
  };
  const fetchLocal=(path,opts={})=>worker.fetch(new Request(new URL(path,"https://fixture.invalid"),opts),env,{});
  const post=async(path,data)=>(await fetchLocal(path,{method:"POST",headers:{"Content-Type":"application/json","CF-Connecting-IP":"192.0.2.10"},body:JSON.stringify(data)})).json();
  const messageLink=(mail,kind)=>new URL(mail.text.split("\n").find(line=>line.startsWith("https://")&&line.includes("/api/email/"+kind)));
  try {
    assert.equal((await queuePilotEmailTest(DB,{kind:"welcome",locale:"en"},now)).status,"not_configured");
    const alice=await post("/api/register",{pilot_name:"Alice Test",email:"alice@example.invalid",password:"fixturepass",locale:"en",newsletter_opt_in:true});
    const bob=await post("/api/register",{pilot_name:"Bob Test",email:"bob@example.invalid",password:"fixturepass",locale:"tr"});
    assert.ok(alice.ok&&bob.ok,JSON.stringify({alice:alice.ok,bob:bob.ok}));
    assert.equal(alice.sync.email_preferences.subscribed,true);
    assert.equal(alice.sync.email_preferences.verified,false);
    assert.equal(bob.sync.email_preferences.subscribed,false);
    const again=await post("/api/action",{token:alice.token,cmd:"resend_verification"});
    assert.equal(again.ok,false);
    await runPilotEmailTick(DB,env,now,mock);
    assert.equal(outbound.length,2);
    assert.ok(outbound[0].subject.includes("Welcome"));
    assert.ok(outbound[1].subject.includes("hoş geldin"));
    for(const mail of outbound.slice(0,2)) {
      const verify=messageLink(mail,"verify");
      const initial=await fetchLocal(verify.pathname+verify.search);
      assert.match(await initial.text(),/<form method="post"/);
      assert.equal(initial.headers.get("Referrer-Policy"),"no-referrer");
      assert.equal(sql.prepare("SELECT COUNT(*) c FROM pilot_email_preferences WHERE verified_unix IS NOT NULL").get().c,
        mail.to[0]==="alice@example.invalid"?0:1,"scanner GET must not verify");
      for(let i=0;i<2;i++) {
        const res=await fetchLocal(verify.pathname,{method:"POST",body:new URLSearchParams({token:verify.searchParams.get("token")})});
        assert.equal(res.status,200,await res.text());
      }
    }
    await runPilotEmailTick(DB,env,now,mock);
    assert.equal(outbound.length,4);
    assert.equal(new Set(outbound.map(m=>m.idempotency)).size,4);
    assert.ok(outbound.some(m=>m.subject.includes("is verified")));
    assert.equal((await readPilotEmailAdmin(DB)).stats.subscribed,1);
    assert.equal((await readPilotEmailAdmin(DB)).test_configured,true);
    const preview=await previewPilotEmail(DB,{kind:"newsletter",locale:"en"});
    assert.match(preview.text,/example\.invalid/);
    assert.doesNotMatch(preview.text,/owner@example/);
    assert.equal((await queuePilotEmailTest(DB,{kind:"newsletter",locale:"en",to:"wrong@example.invalid"},now)).status,"queued");
    assert.equal((await queuePilotEmailTest(DB,{kind:"newsletter",locale:"en"},now)).status,"rate_limited");
    await runPilotEmailTick(DB,env,now,mock);
    assert.deepEqual(outbound.at(-1).to,["owner@example.invalid"]);
    assert.match(outbound.at(-1).subject,/^\[TEST\]/);
    assert.ok((await readPilotEmailAdmin(DB)).deliveries.some(d=>d.is_test===1));
    now+=61; outage=true;
    await runPilotEmailTick(DB,env,now,mock);
    assert.equal(outbound.length,6);
    const unsub=new URL(outbound.at(-1).headers["List-Unsubscribe"].slice(1,-1));
    assert.equal(outbound.at(-1).to[0],"alice@example.invalid");
    await fetchLocal(unsub.pathname+unsub.search); // a scanner does not unsubscribe
    const emptyUnsubscribe=await fetchLocal(unsub.pathname+unsub.search,{method:"POST",body:new URLSearchParams()});
    assert.equal(emptyUnsubscribe.status,400,"link inspection without RFC 8058 marker is not one-click consent");
    assert.equal((await readPilotEmailAdmin(DB)).stats.subscribed,1);
    await fetchLocal(unsub.pathname+unsub.search,{method:"POST",body:new URLSearchParams({"List-Unsubscribe":"One-Click"})});
    assert.equal((await readPilotEmailAdmin(DB)).stats.subscribed,0);
    now+=180;outage=false;
    await runPilotEmailTick(DB,env,now,mock);
    assert.equal(outbound.length,6,"revoked consent prevents retry");
    assert.equal(sql.prepare("SELECT COUNT(*) c FROM pilot_email_outbox WHERE link_token IS NOT NULL").get().c,0);
  } finally {Date.now=nowOriginal;sql.close();}
});

test("off by default: registration and preference update never send or queue a backlog",async()=>{
  const {sql,DB}=fixture();
  try {
    const reg=await (await worker.fetch(new Request("https://fixture.invalid/api/register",{method:"POST",
      headers:{"Content-Type":"application/json","CF-Connecting-IP":"192.0.2.10"},
      body:JSON.stringify({pilot_name:"Legacy Pilot",email:"legacy@example.invalid",password:"fixturepass"})}),{DB})).json();
    assert.ok(reg.ok,JSON.stringify(reg));
    await runPilotEmailTick(DB,{DB},undefined,()=>assert.fail("network must not run"));
    const admin=await readPilotEmailAdmin(DB);
    assert.equal(admin.enabled,false);
    assert.equal(admin.stats.queued,0);
    assert.equal(admin.pilots[0].verified,false);
  } finally {sql.close();}
});

test("explicit admin-only test keeps all pilot mail and the newsletter off",async()=>{
  const {sql,DB}=fixture();
  const env={DB,PILOT_EMAIL_TEST_ENABLED:"true",PILOT_EMAIL_TEST_TO:"owner@example.invalid",
    RESEND_API_KEY:"fixture-key",PILOT_EMAIL_FROM:"pilot@example.invalid"};
  try {
    const sent=[];
    const mock=async(_url,init)=>{sent.push(JSON.parse(init.body));return new Response("{}",{status:200});};
    await runPilotEmailTick(DB,env,undefined,mock);
    const first=await readPilotEmailAdmin(DB);
    assert.equal(first.enabled,false);
    assert.equal(first.newsletter_enabled,false);
    assert.equal(first.test_configured,true);
    assert.equal((await queuePilotEmailTest(DB,{kind:"verified",locale:"tr",email:"ignored@example.invalid"})).status,"queued");
    await runPilotEmailTick(DB,env,undefined,mock);
    assert.equal(sent.length,1);
    assert.deepEqual(sent[0].to,["owner@example.invalid"]);
    assert.match(sent[0].subject,/^\[DENEME\]/);
  } finally {sql.close();}
});
