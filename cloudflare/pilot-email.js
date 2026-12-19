// D1 outbox for Warpbound account mail and the voluntary weekly digest.
const DAY=86400, WEEK=7*DAY, BATCH=12, COOLDOWN=600, MAX_ATTEMPTS=4;
const RESET_TTL=1800, OWNER_TEST_PILOT="KiPSOFT";
const tokenPattern=/^[0-9a-f]{64}$/;
const emailPattern=/^[^\s@<>]+@[^\s@<>]+\.[^\s@<>]+$/;
const bindings=new WeakSet();
const lang=value=>value==="en"?"en":"tr";
const seconds=()=>Math.floor(Date.now()/1000);
const changes=result=>Number(result?.meta?.changes||0);
const hex=bytes=>Array.from(bytes,b=>b.toString(16).padStart(2,"0")).join("");
const nonce=()=>hex(crypto.getRandomValues(new Uint8Array(32)));
const digest=async value=>hex(new Uint8Array(await crypto.subtle.digest("SHA-256",new TextEncoder().encode(value))));

const schema=[
  "CREATE TABLE IF NOT EXISTS pilot_email_preferences (pilot_name TEXT PRIMARY KEY,email TEXT NOT NULL,locale TEXT NOT NULL DEFAULT 'tr',subscribed INTEGER NOT NULL DEFAULT 0,verified_unix INTEGER,consent_unix INTEGER)",
  "CREATE TABLE IF NOT EXISTS pilot_email_tokens (digest TEXT PRIMARY KEY,pilot_name TEXT NOT NULL,email TEXT NOT NULL,kind TEXT NOT NULL,expires_unix INTEGER NOT NULL,consumed_unix INTEGER,consumed_by TEXT)",
  "CREATE TABLE IF NOT EXISTS pilot_email_outbox (delivery_key TEXT PRIMARY KEY,pilot_name TEXT NOT NULL,email TEXT NOT NULL,kind TEXT NOT NULL,locale TEXT NOT NULL,link_token TEXT,token_digest TEXT,status TEXT NOT NULL DEFAULT 'queued',attempts INTEGER NOT NULL DEFAULT 0,created_unix INTEGER NOT NULL,ready_unix INTEGER NOT NULL,lease_key TEXT,lease_until INTEGER,sent_unix INTEGER,error TEXT,week_start INTEGER,content_json TEXT,is_test INTEGER NOT NULL DEFAULT 0)",
  "CREATE INDEX IF NOT EXISTS idx_pilot_email_outbox_ready ON pilot_email_outbox(status,ready_unix,created_unix)",
  "CREATE INDEX IF NOT EXISTS idx_pilot_email_outbox_resend ON pilot_email_outbox(email,kind,created_unix)",
  "CREATE INDEX IF NOT EXISTS idx_pilot_email_digest ON pilot_email_preferences(subscribed,verified_unix,pilot_name)",
  "CREATE TABLE IF NOT EXISTS pilot_email_status (id INTEGER PRIMARY KEY CHECK(id=1),enabled INTEGER NOT NULL,newsletter_enabled INTEGER NOT NULL,checked_at INTEGER NOT NULL,test_configured INTEGER NOT NULL DEFAULT 0)",
  "CREATE TABLE IF NOT EXISTS pilot_email_runtime (id INTEGER PRIMARY KEY CHECK(id=1),origin TEXT NOT NULL,legacy_test_configured INTEGER NOT NULL)",
  "CREATE TABLE IF NOT EXISTS pilot_email_limits (source TEXT NOT NULL,window_start INTEGER NOT NULL,count INTEGER NOT NULL,PRIMARY KEY(source,window_start))",
];
export async function ensurePilotEmailSchema(db) {
  if(bindings.has(db)) return;
  await db.batch(schema.filter(sql=>sql.startsWith("CREATE TABLE")).map(sql=>db.prepare(sql)));
  await db.batch(schema.filter(sql=>sql.startsWith("CREATE INDEX")).map(sql=>db.prepare(sql)));
  bindings.add(db);
}
export function pilotEmailConfig(env={}) {
  let origin="";
  try {
    const url=new URL(env.PILOT_EMAIL_ORIGIN || "https://warpbound.online");
    if(url.protocol==="https:"&&!url.username&&!url.password&&url.pathname==="/"&&!url.search&&!url.hash) origin=url.origin;
  } catch { /* Invalid origins never enable sending. */ }
  const from=String(env.PILOT_EMAIL_FROM||"").trim(),apiKey=String(env.RESEND_API_KEY||"").trim();
  const address=from.match(/<([^<>]+)>$/)?.[1]||from;
  const configured=Boolean(apiKey&&origin&&emailPattern.test(address))&&!/[\r\n]/.test(from);
  const enabled=env.PILOT_EMAIL_ENABLED==="true"&&configured;
  const testTo=String(env.PILOT_EMAIL_TEST_TO||"").trim();
  return {enabled,newsletter_enabled:enabled&&env.PILOT_NEWSLETTER_ENABLED==="true",from,origin,apiKey,
    liveTest:configured&&env.PILOT_EMAIL_TEST_ENABLED==="true",
    testTo:configured&&env.PILOT_EMAIL_TEST_ENABLED==="true"&&emailPattern.test(testTo)?testTo:""};
}
async function observeConfig(db,cfg,now) {
  await db.batch([db.prepare("INSERT INTO pilot_email_status VALUES(1,?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET enabled=excluded.enabled,newsletter_enabled=excluded.newsletter_enabled,checked_at=excluded.checked_at,test_configured=excluded.test_configured").bind(Number(cfg.enabled),Number(cfg.newsletter_enabled),now,Number(cfg.liveTest)),
    db.prepare("INSERT INTO pilot_email_runtime VALUES(1,?1,?2) ON CONFLICT(id) DO UPDATE SET origin=excluded.origin,legacy_test_configured=excluded.legacy_test_configured")
      .bind(cfg.origin,Number(Boolean(cfg.testTo)))]);

}
export async function emailPreferences(db,pilotName) {
  const [p,status]=await Promise.all([
    db.prepare("SELECT locale,subscribed,verified_unix FROM pilot_email_preferences WHERE pilot_name=?1").bind(pilotName).first(),
    db.prepare("SELECT enabled,checked_at FROM pilot_email_status WHERE id=1").first(),
  ]);
  return {verified:p?.verified_unix!=null,subscribed:p?.subscribed===1,locale:lang(p?.locale),
    ...(status?.checked_at>=seconds()-1800?{enabled:status.enabled===1}:{})};
}
export async function setEmailPreferences(db,pilot,body,now=seconds()) {
  if(!emailPattern.test(pilot?.email||"")) return false;
  const locale=body.locale==="tr"||body.locale==="en"?body.locale:null;
  const opted=typeof body.newsletter_opt_in==="boolean"?Number(body.newsletter_opt_in):null;
  await db.prepare("INSERT INTO pilot_email_preferences(pilot_name,email,locale,subscribed,consent_unix) "+
    "VALUES(?1,?2,COALESCE(?3,'tr'),COALESCE(?4,0),CASE WHEN ?4=1 THEN ?5 END) "+
    "ON CONFLICT(pilot_name) DO UPDATE SET email=excluded.email,locale=COALESCE(?3,pilot_email_preferences.locale),"+
    "subscribed=COALESCE(?4,CASE WHEN pilot_email_preferences.email=excluded.email THEN pilot_email_preferences.subscribed ELSE 0 END),"+
    "verified_unix=CASE WHEN pilot_email_preferences.email=excluded.email THEN pilot_email_preferences.verified_unix END,"+
    "consent_unix=CASE WHEN ?4=0 THEN NULL WHEN ?4=1 AND (pilot_email_preferences.subscribed=0 OR pilot_email_preferences.email<>excluded.email) THEN ?5 "+
    "WHEN pilot_email_preferences.email=excluded.email THEN pilot_email_preferences.consent_unix END")
    .bind(pilot.pilot_name,pilot.email,locale,opted,now).run();
  return true;
}
// Restrict outbound mail from one Cloudflare-observed source without retaining raw IP.
async function allowSource(db,request,now) {
  const ip=request.headers.get("CF-Connecting-IP");
  if(!ip||ip.length>64) return false;
  const start=Math.floor(now/3600)*3600;
  const key=await digest("pilot-mail:"+start+":"+ip);
  return changes(await db.prepare("INSERT INTO pilot_email_limits VALUES(?1,?2,1) ON CONFLICT(source,window_start) DO UPDATE SET count=count+1 WHERE count<4").bind(key,start).run())===1;
}
async function queueWelcome(db,pilot,key,locale,now) {
  const raw=nonce(),hash=await digest(raw);
  const [insert]=await db.batch([
    db.prepare("INSERT OR IGNORE INTO pilot_email_outbox (delivery_key,pilot_name,email,kind,locale,link_token,token_digest,created_unix,ready_unix) "+
      "SELECT ?1,?2,?3,'welcome',?4,?5,?6,?7,?7 FROM pilot_email_preferences p WHERE p.pilot_name=?2 AND p.email=?3 AND p.verified_unix IS NULL "+
      "AND NOT EXISTS(SELECT 1 FROM pilot_email_outbox WHERE email=?3 AND kind='welcome' AND created_unix>?8)")
      .bind(key,pilot.pilot_name,pilot.email,locale,raw,hash,now,now-COOLDOWN),
    db.prepare("INSERT OR IGNORE INTO pilot_email_tokens(digest,pilot_name,email,kind,expires_unix) SELECT token_digest,pilot_name,email,'verify',created_unix+?3 FROM pilot_email_outbox WHERE delivery_key=?1 AND token_digest=?2")
      .bind(key,hash,3*DAY),
  ]);
  return changes(insert)===1;
}
export async function registerPilotEmail(db,env,request,pilot,body,now=seconds()) {
  if(!await setEmailPreferences(db,pilot,body,now)) return false;
  const cfg=pilotEmailConfig(env);
  if(!cfg.enabled||!await allowSource(db,request,now)) return false;
  return queueWelcome(db,pilot,"welcome:"+pilot.pilot_name,lang(body.locale),now);
}
export async function resendVerification(db,env,request,pilot,body,now=seconds()) {
  const cfg=pilotEmailConfig(env);
  if(!cfg.enabled) return {ok:false,status:503,message:"E-posta gönderimi şu anda kapalı.",message_en:"Email sending is currently disabled."};
  const pref=await emailPreferences(db,pilot.pilot_name);
  if(pref.verified) return {ok:true,message:"E-posta adresi zaten doğrulandı.",message_en:"This email is already verified."};
  if(!await setEmailPreferences(db,pilot,{locale:body.locale},now)) return {ok:false,status:400,message:"Geçerli e-posta adresi gerekli.",message_en:"A valid email address is required."};
  const locale=body.locale==="tr"||body.locale==="en"?body.locale:pref.locale;
  const queued=await allowSource(db,request,now)&&await queueWelcome(db,pilot,"verify:"+pilot.pilot_name+":"+Math.floor(now/COOLDOWN),locale,now);
  return queued?{ok:true,message:"Doğrulama e-postası sıraya alındı.",message_en:"Verification email queued."}:
    {ok:false,status:429,message:"Yeniden denemeden önce en az 10 dakika bekleyin.",message_en:"Wait at least 10 minutes before requesting another email."};
}

function landing(kind,raw,state,locale,status=200) {
  const en=locale==="en",verify=kind==="verify",reset=kind==="reset";
  if(reset){
    const title=en?"Set a new Warpbound password":"Yeni Warpbound şifresi belirle";
    const form=state==="prompt"||state==="password";
    const message=state==="ok" ? (en?"Password updated. Sign in again using your new password.":"Şifren değişti. Yeni şifrenle tekrar giriş yap.") :
      (state==="password" ? (en?"Use matching passwords of 8–256 characters.":"Aynı, 8–256 karakter uzunluğunda bir şifre gir.") : (en?"This link is invalid, used, or expired.":"Bu bağlantı geçersiz, kullanılmış veya süresi dolmuş."));
    const inner=(state!=="prompt"?"<p>"+message+"</p>":"")+(form ?
      '<form method="post" action="/api/email/reset?lang='+locale+'"><input type="hidden" name="token" value="'+raw+'"><p><label>'+(en?"New password":"Yeni şifre")+' <input type="password" name="password" autocomplete="new-password" minlength="8" maxlength="256" required></label></p><p><label>'+(en?"Repeat password":"Şifreyi tekrar yaz")+' <input type="password" name="repeat_password" autocomplete="new-password" minlength="8" maxlength="256" required></label></p><button>'+(en?"Change password":"Şifreyi değiştir")+'</button></form>':"");
    return emailLanding(title,inner,locale,status);
  }
  const title=verify?(en?"Verify your pilot email":"Pilot e-postanı doğrula"):(en?"Unsubscribe from the Galactic Dispatch":"Galaksi Bülteni’nden ayrıl");
  const text=state==="ok"?(verify?(en?"Email address verified.":"E-posta adresin doğrulandı."):(en?"Subscription cancelled.":"Bülten aboneliğin iptal edildi.")):
    (en?"This link is invalid or expired.":"Bu bağlantı geçersiz veya süresi dolmuş.");
  const inner=state==="prompt"?'<form method="post" action="/api/email/'+kind+'?lang='+locale+'"><input type="hidden" name="token" value="'+raw+'"><button>'+title+'</button></form>':"<p>"+text+"</p>";
  return emailLanding(title,inner,locale,status);
}
function emailLanding(title,inner,locale,status) {
  const en=locale==="en";
  return new Response('<!doctype html><html lang="'+locale+'"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>'+title+'</title><main><h1>'+title+"</h1>"+inner+'<p><a href="'+(en?"/":"/tr/")+'">Warpbound</a></p></main></html>',
    {status,headers:{"Content-Type":"text/html; charset=utf-8","Cache-Control":"no-store","Referrer-Policy":"no-referrer","X-Robots-Tag":"noindex","Content-Security-Policy":"default-src 'none'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'"}});
}
export async function handlePilotEmailLink(req,env,now=seconds(),hashPassword) {
  const url=new URL(req.url),kind=url.pathname.split("/").at(-1),locale=lang(url.searchParams.get("lang"));
  if(!["verify","unsubscribe","reset"].includes(kind)) return new Response(null,{status:404});
  let password="",repeat="";
  let raw=url.searchParams.get("token")||"";
  if(req.method==="GET"||req.method==="HEAD") return tokenPattern.test(raw)?landing(kind,raw,"prompt",locale):landing(kind,"","invalid",locale,400);
  if(req.method!=="POST") return new Response(null,{status:405});
  // A browser confirms from a form with the token in its body. A mailbox
  // provider can perform RFC 8058 opt-out by POSTing its explicit marker.
  try {
    if(kind==="reset" && (!req.headers.get("Content-Type")?.startsWith("application/x-www-form-urlencoded") ||
      Number(req.headers.get("Content-Length")||0)>4096)) return landing(kind,"","invalid",locale,400);
    const form=kind==="reset"?new URLSearchParams(await readSmallBody(req)):await req.formData();
    if(raw){
      if(kind!=="unsubscribe"||form.get("List-Unsubscribe")!=="One-Click")
        return landing(kind,"","invalid",locale,400);
    } else {
      raw=String(form.get("token")||"");
      if(kind==="reset"){
        password=String(form.get("password")||"").trim();
        repeat=String(form.get("repeat_password")||"").trim();
      }
    }
  } catch { return landing(kind,"","invalid",locale,400); }
  if(!tokenPattern.test(raw)) return landing(kind,"","invalid",locale,400);
  const db=env.DB;
  await ensurePilotEmailSchema(db);
  const hash=await digest(raw);
  const owner=await db.prepare("SELECT t.pilot_name,t.email,m.locale,t.consumed_unix FROM pilot_email_tokens t "+
    "JOIN pilot_email_preferences m ON m.pilot_name=t.pilot_name AND m.email=t.email "+
    "JOIN pilots p ON p.pilot_name=t.pilot_name AND p.email=t.email "+
    "WHERE t.digest=?1 AND t.kind=?2 AND t.expires_unix>=?3").bind(hash,kind,now).first();
  if(!owner) return landing(kind,"","invalid",locale,400);
  if(kind==="reset"){
    if(owner.consumed_unix!=null || typeof hashPassword!=="function") return landing(kind,"","invalid",locale,400);
    if(password.length<8||password.length>256||password!==repeat) return landing(kind,raw,"password",locale,400);
    const passHash=await hashPassword(password),sessionToken=nonce(),receipt=nonce();
    const [used,reset]=await db.batch([
      db.prepare("UPDATE pilot_email_tokens SET consumed_unix=?2,consumed_by=?3 WHERE digest=?1 AND kind='reset' AND consumed_unix IS NULL AND expires_unix>=?2 "+
        "AND EXISTS(SELECT 1 FROM pilots p JOIN pilot_email_preferences m ON m.pilot_name=p.pilot_name AND m.email=p.email WHERE p.pilot_name=pilot_email_tokens.pilot_name AND p.email=pilot_email_tokens.email AND m.verified_unix IS NOT NULL)")
        .bind(hash,now,receipt),
      db.prepare("UPDATE pilots SET pass_hash=?3,token=?4,exploration_json=CASE WHEN json_valid(exploration_json) THEN json_remove(exploration_json,'$.active_session_id') ELSE exploration_json END "+
        "WHERE pilot_name=?1 AND email=?2 AND EXISTS(SELECT 1 FROM pilot_email_tokens WHERE digest=?5 AND consumed_by=?6)")
        .bind(owner.pilot_name,owner.email,passHash,sessionToken,hash,receipt),
      db.prepare("UPDATE pilot_email_tokens SET consumed_unix=?3 WHERE pilot_name=?1 AND email=?2 AND kind='reset' AND consumed_unix IS NULL "+
        "AND EXISTS(SELECT 1 FROM pilot_email_tokens WHERE digest=?4 AND consumed_by=?5)")
        .bind(owner.pilot_name,owner.email,now,hash,receipt),
    ]);
    return changes(used)===1&&changes(reset)===1?landing(kind,"","ok",lang(owner.locale)):landing(kind,"","invalid",locale,400);
  }
  if(owner.consumed_unix!=null) return landing(kind,"","ok",lang(owner.locale));
  const receipt=nonce();
  // Only the request that consumes the token may update consent. This avoids
  // a repeated opt-out racing a deliberate newer opt-in within the same second.
  const consumed=db.prepare("UPDATE pilot_email_tokens SET consumed_unix=?2,consumed_by=?3 WHERE digest=?1 AND consumed_unix IS NULL").bind(hash,now,receipt);
  if(kind==="verify"){
    await db.batch([
      consumed,
      db.prepare("UPDATE pilot_email_preferences SET verified_unix=?4 WHERE pilot_name=?1 AND email=?2 AND verified_unix IS NULL "+
        "AND EXISTS(SELECT 1 FROM pilot_email_tokens WHERE digest=?3 AND consumed_by=?5)").bind(owner.pilot_name,owner.email,hash,now,receipt),
      db.prepare("INSERT OR IGNORE INTO pilot_email_outbox(delivery_key,pilot_name,email,kind,locale,created_unix,ready_unix,is_test) "+
        "SELECT ?1,pilot_name,email,'verified',locale,?4,?4,COALESCE((SELECT is_test FROM pilot_email_outbox WHERE token_digest=?5),0) FROM pilot_email_preferences WHERE pilot_name=?2 AND email=?3 AND verified_unix=?4 "+
        "AND EXISTS(SELECT 1 FROM pilot_email_tokens WHERE digest=?5 AND consumed_by=?6)")
        .bind("verified:"+owner.pilot_name+":"+await digest(owner.email),owner.pilot_name,owner.email,now,hash,receipt),
    ]);
  } else {
    await db.batch([
      consumed,
      db.prepare("UPDATE pilot_email_preferences SET subscribed=0,consent_unix=NULL WHERE pilot_name=?1 AND email=?2 "+
        "AND EXISTS(SELECT 1 FROM pilot_email_tokens WHERE digest=?3 AND consumed_by=?4)").bind(owner.pilot_name,owner.email,hash,receipt),
    ]);
  }
  return landing(kind,"","ok",lang(owner.locale));
}

async function readSmallBody(req) {
  const reader=req.body?.getReader();
  if(!reader) return "";
  const decoder=new TextDecoder();
  let size=0,text="";
  while(true){
    const {done,value}=await reader.read();
    if(done) return text+decoder.decode();
    size+=value.length;
    if(size>4096){ await reader.cancel(); throw new Error("Form too large"); }
    text+=decoder.decode(value,{stream:true});
  }
}

// Monday 06:00 UTC. Each job is keyed by its current issue and pilot, so a
// late cron can finish the current issue without backfilling earlier weeks.
async function queueDigest(db,now) {
  const monday=4*DAY;
  const week=monday+Math.floor((now-monday)/WEEK)*WEEK;
  if(now<week+6*3600) return;
  const recipients=(await db.prepare("SELECT m.pilot_name,m.email,m.locale FROM pilot_email_preferences m "+
    "JOIN pilots p ON p.pilot_name=m.pilot_name AND p.email=m.email "+
    "WHERE m.subscribed=1 AND m.verified_unix IS NOT NULL AND m.consent_unix IS NOT NULL "+
    "AND NOT EXISTS(SELECT 1 FROM pilot_email_outbox o WHERE o.week_start=?1 AND o.pilot_name=m.pilot_name) "+
    "ORDER BY m.pilot_name LIMIT ?2").bind(week,BATCH).all()).results||[];
  if(!recipients.length) return;
  const content=await digestContent(db,week);
  const writes=[];
  for(const p of recipients){
    const raw=nonce(),hash=await digest(raw),key="digest:"+week+":"+p.pilot_name;
    writes.push(db.prepare("INSERT OR IGNORE INTO pilot_email_outbox(delivery_key,pilot_name,email,kind,locale,link_token,token_digest,created_unix,ready_unix,week_start,content_json) "+
      "SELECT ?1,pilot_name,email,'newsletter',locale,?4,?5,?6,?6,?7,?8 FROM pilot_email_preferences "+
      "WHERE pilot_name=?2 AND email=?3 AND subscribed=1 AND verified_unix IS NOT NULL")
      .bind(key,p.pilot_name,p.email,raw,hash,now,week,content));
    writes.push(db.prepare("INSERT OR IGNORE INTO pilot_email_tokens(digest,pilot_name,email,kind,expires_unix) "+
      "SELECT token_digest,pilot_name,email,'unsubscribe',created_unix+?3 FROM pilot_email_outbox WHERE delivery_key=?1 AND token_digest=?2")
      .bind(key,hash,370*DAY));
  }
  await db.batch(writes);
}

async function digestContent(db,week) {
  const eventRows=(await db.prepare("SELECT text,text_en FROM global_notices WHERE ts_unix>=?1 AND ts_unix<?2 "+
    "AND kind IN ('station','discovery','event','universea','kragor','intel') ORDER BY ts_unix DESC,id DESC LIMIT 5")
    .bind(week-WEEK,week).all()).results||[];
  return JSON.stringify(eventRows.map(r=>({tr:String(r.text||"").replace(/[\r\n]+/g," ").slice(0,280),
    en:String(r.text_en||"").replace(/[\r\n]+/g," ").slice(0,280)})));
}

// Plain-text messages and a stable frozen digest payload keep retries safe.
export function renderPilotMail(job,cfg) {
  const en=job.locale==="en",home=cfg.origin+(en?"/":"/tr/"),pano=cfg.origin+(en?"/pano":"/tr/pano");
  const name=String(job.pilot_name||"").replace(/[\r\n]+/g," ").slice(0,50);
  const greeting=en?"Hi "+name+",":"Merhaba "+name+",";
  const link=which=>job.link_token==null ? (en?"[Personal link added at send time]":"[Kişiye özel bağlantı gönderimde eklenir]") : cfg.origin+"/api/email/"+which+"?lang="+(en?"en":"tr")+"&token="+job.link_token;
  if(job.kind==="reset") return {
    subject:en?"Reset your Warpbound password":"Warpbound şifreni sıfırla",
    text:greeting+"\n\n"+(en?"Use the secure link below to choose a new password. It expires in 30 minutes. If you did not request this, ignore this email.":"Yeni şifreni belirlemek için aşağıdaki güvenli bağlantıyı kullan. Bağlantı 30 dakika geçerli. Bu isteği sen yapmadıysan e-postayı yok sayabilirsin.")+"\n"+link("reset")+"\n"+home,
  };
  if(job.kind==="welcome") return {
    subject:en?"Welcome to Warpbound, pilot":"Warpbound’a hoş geldin, pilot",
    text:greeting+"\n\n"+(en?"Your pilot account is ready. Verify your email address:":"Pilot hesabın hazır. E-posta adresini doğrula:")+"\n"+link("verify")+"\n\n"+(en?"The link is valid for three days. If you did not sign up, ignore this message.":"Bağlantı üç gün geçerli. Bu hesabı sen açmadıysan mesajı yok sayabilirsin.")+"\n"+home,
  };
  if(job.kind==="verified") return {
    subject:en?"Your Warpbound email is verified":"Warpbound e-posta adresin doğrulandı",
    text:greeting+"\n\n"+(en?"Your pilot email address is verified. See you in the cockpit.":"Pilot hesabının e-posta adresi doğrulandı. Kokpitte görüşürüz.")+"\n"+home,
  };
  let events=[];
  try { events=JSON.parse(job.content_json||"[]").map(row=>row[en?"en":"tr"]).filter(Boolean); } catch { /* No headlines. */ }
  const unsubscribe=link("unsubscribe");
  return {
    subject:en?"Warpbound · Weekly Galactic Dispatch":"Warpbound · Haftalık Galaksi Bülteni",
    text:greeting+"\n\n"+(events.length?events.map(line=>"• "+line).join("\n"):
      (en?"Read this week’s latest updates on the Galactic Board.":"Haftanın gelişmelerini Galaktik Pano’dan takip edebilirsin."))+
      "\n\n"+pano+"\n\n"+(en?"Unsubscribe: ":"Abonelikten çık: ")+unsubscribe,
    headers:{"List-Unsubscribe":"<"+unsubscribe+">","List-Unsubscribe-Post":"List-Unsubscribe=One-Click"},
  };
}
async function dispatchDue(db,cfg,now,providerFetch) {
  // Leases may be abandoned by terminated Workers. Allow recovery but never
  // retry past the cap or keep plaintext tokens after terminal results.
  await db.prepare("UPDATE pilot_email_outbox SET status='failed',error='attempt_limit',link_token=NULL,lease_key=NULL,lease_until=NULL "+
    "WHERE status='queued' AND attempts>=?1 AND COALESCE(lease_until,0)<=?2").bind(MAX_ATTEMPTS,now).run();
  const list=(await db.prepare("SELECT delivery_key FROM pilot_email_outbox WHERE status='queued' AND ready_unix<=?1 "+
    "AND COALESCE(lease_until,0)<=?1 AND attempts<?2 AND ((is_test=0 AND ?4=1) OR (is_test=1 AND ?5=1) OR (is_test=2 AND ?6=1)) ORDER BY is_test DESC, CASE kind WHEN 'welcome' THEN 0 WHEN 'verified' THEN 1 ELSE 2 END,created_unix LIMIT ?3")
    .bind(now,MAX_ATTEMPTS,BATCH,Number(cfg.enabled),Number(Boolean(cfg.testTo)),Number(cfg.liveTest)).all()).results||[];
  for(const row of list) {
    const lease=nonce();
    const claim=await db.prepare("UPDATE pilot_email_outbox SET attempts=attempts+1,lease_key=?2,lease_until=?4 "+
      "WHERE delivery_key=?1 AND status='queued' AND ready_unix<=?3 AND COALESCE(lease_until,0)<=?3 AND attempts<?5")
      .bind(row.delivery_key,lease,now,now+150,MAX_ATTEMPTS).run();
    if(changes(claim)!==1) continue;
    const job=await db.prepare("SELECT o.*,m.subscribed,m.verified_unix,p.email AS current_email,t.expires_unix,t.consumed_unix "+
      "FROM pilot_email_outbox o LEFT JOIN pilot_email_preferences m ON m.pilot_name=o.pilot_name AND m.email=o.email "+
      "LEFT JOIN pilots p ON p.pilot_name=o.pilot_name LEFT JOIN pilot_email_tokens t ON t.digest=o.token_digest "+
      "WHERE o.delivery_key=?1 AND o.lease_key=?2").bind(row.delivery_key,lease).first();
    if(!job) continue;
    const finish=(status,error,next)=>db.prepare("UPDATE pilot_email_outbox SET status=?3,error=?4,ready_unix=?5,sent_unix=CASE WHEN ?3='sent' THEN ?6 END,"+
      "link_token=CASE WHEN ?3='queued' THEN link_token ELSE NULL END,lease_key=NULL,lease_until=NULL WHERE delivery_key=?1 AND lease_key=?2")
      .bind(job.delivery_key,lease,status,error,next,now).run();
    if(job.attempts>1 && job.created_unix<now-20*3600) {
      await finish("failed","retry_window_expired",now); continue;
    }
    const liveTest=job.is_test===2,exampleTest=job.is_test===1;
    if((exampleTest&&!cfg.testTo) || (!exampleTest && (job.current_email!==job.email ||
      (liveTest&&(!cfg.liveTest||job.pilot_name!==OWNER_TEST_PILOT)) ||
      (job.kind==="welcome"&&((!liveTest&&job.verified_unix!=null)||!(job.expires_unix>now)||job.consumed_unix!=null)) ||
      (job.kind==="reset"&&(job.verified_unix==null||!(job.expires_unix>now+300)||job.consumed_unix!=null)) ||
      (job.kind==="newsletter"&&(job.verified_unix==null||!(job.expires_unix>now)||(!liveTest&&(!cfg.newsletter_enabled||job.subscribed!==1||
        (job.week_start!=null&&now>=job.week_start+WEEK)))))))) {
      await finish("cancelled","ineligible",now); continue;
    }
    try {
      const mail=job.is_test===1 ? await previewPilotEmail(db,job) : renderPilotMail(job,cfg);
      if(job.is_test) mail.subject=(job.locale==="en"?"[TEST] ":"[DENEME] ")+mail.subject;
      // Stable provider idempotency key prevents an accepted mail being sent
      // twice after a timeout before the Worker can record the result.
      const response=await providerFetch("https://api.resend.com/emails",{
        method:"POST",headers:{"Authorization":"Bearer "+cfg.apiKey,"Content-Type":"application/json",
          "Idempotency-Key":"warpbound/"+await digest(job.delivery_key)},
        body:JSON.stringify({from:cfg.from,to:[job.is_test===1?cfg.testTo:job.email],...mail}),signal:AbortSignal.timeout(8000),
      });
      if(response.ok) await finish("sent",null,now);
      else {
        const transient=response.status===429||response.status>=500;
        await finish(transient&&job.attempts<MAX_ATTEMPTS?"queued":"failed","provider_"+response.status,
          now+60*Math.pow(2,job.attempts));
      }
    } catch {
      await finish(job.attempts<MAX_ATTEMPTS?"queued":"failed","network_error",now+60*Math.pow(2,job.attempts));
    }
  }
}
export async function runPilotEmailTick(db,env,now=seconds(),providerFetch=fetch) {
  await ensurePilotEmailSchema(db);
  const cfg=pilotEmailConfig(env);
  await observeConfig(db,cfg,now);
  if(!cfg.enabled&&!cfg.testTo&&!cfg.liveTest) return;
  await db.prepare("DELETE FROM pilot_email_limits WHERE window_start<?1").bind(now-2*DAY).run();
  if(cfg.newsletter_enabled) await queueDigest(db,now);
  await dispatchDue(db,cfg,now,providerFetch);
}
export async function readPilotEmailAdmin(db,_env={}) {
  await ensurePilotEmailSchema(db);
  const [status,pilotStats,deliveryStats,pilots,deliveries]=await Promise.all([
    db.prepare("SELECT enabled,newsletter_enabled,checked_at,test_configured FROM pilot_email_status WHERE id=1").first(),
    db.prepare("SELECT COALESCE(SUM(CASE WHEN verified_unix IS NOT NULL THEN 1 ELSE 0 END),0) AS verified,"+
      "COALESCE(SUM(CASE WHEN subscribed=1 AND verified_unix IS NOT NULL THEN 1 ELSE 0 END),0) AS subscribed "+
      "FROM pilot_email_preferences m WHERE EXISTS(SELECT 1 FROM pilots p WHERE p.pilot_name=m.pilot_name AND p.email=m.email)").first(),
    db.prepare("SELECT COALESCE(SUM(status='queued'),0) AS queued,COALESCE(SUM(status='sent'),0) AS sent,"+
      "COALESCE(SUM(status='failed'),0) AS failed FROM pilot_email_outbox").first(),
    db.prepare("SELECT p.pilot_name,p.email,m.verified_unix IS NOT NULL AS verified,COALESCE(m.subscribed,0) AS subscribed,COALESCE(m.locale,'tr') AS locale "+
      "FROM pilots p LEFT JOIN pilot_email_preferences m ON m.pilot_name=p.pilot_name AND m.email=p.email "+
      "WHERE p.email<>'' ORDER BY (p.pilot_name=?1) DESC,verified DESC,subscribed DESC,p.pilot_name LIMIT 100").bind(OWNER_TEST_PILOT).all(),
    db.prepare("SELECT kind,pilot_name,status,created_unix,sent_unix,attempts,error,is_test FROM pilot_email_outbox ORDER BY created_unix DESC LIMIT 100").all(),
  ]);
  const fresh=status?.checked_at>=seconds()-1800;
  return {enabled:fresh?status.enabled===1:null,newsletter_enabled:fresh?status.newsletter_enabled===1:null,
    checked_at:status?.checked_at??null,test_configured:fresh?status.test_configured===1:null,stats:{...pilotStats,...deliveryStats},
    pilots:(pilots.results||[]).map(p=>({...p,verified:p.verified===1,subscribed:p.subscribed===1})),deliveries:deliveries.results||[]};
}

const allowedKinds=new Set(["welcome","verified","newsletter"]);
export async function previewPilotEmail(_db,{kind,locale}={}) {
  if(!allowedKinds.has(kind)) throw new Error("Unknown email template");
  const example=renderPilotMail({kind,locale:lang(locale),pilot_name:locale==="en"?"Example Pilot":"Örnek Pilot",
    link_token:"preview-not-a-token",content_json:"[]"}, {origin:"https://example.invalid"});
  return {subject:example.subject,text:example.text};
}
export async function queuePilotEmailTest(db,{kind,locale}={},now=seconds()) {
  await ensurePilotEmailSchema(db);
  if(!allowedKinds.has(kind)) return {status:"not_configured"};
  const queued=await db.prepare("INSERT INTO pilot_email_outbox(delivery_key,pilot_name,email,kind,locale,created_unix,ready_unix,is_test) "+
    "SELECT ?1,'Admin test','',?2,?3,?4,?4,1 WHERE EXISTS(SELECT 1 FROM pilot_email_status WHERE id=1 AND test_configured=1 AND checked_at>=?5) "+
    "AND NOT EXISTS(SELECT 1 FROM pilot_email_outbox WHERE is_test=1 AND created_unix>?6)")
    .bind("admin-test:"+nonce(),kind,lang(locale),now,now-1800,now-60).run();
  if(changes(queued)===1) return {status:"queued"};
  const status=await db.prepare("SELECT 1 AS configured FROM pilot_email_status s JOIN pilot_email_runtime r ON r.id=s.id WHERE s.id=1 AND r.legacy_test_configured=1 AND s.checked_at>=?1").bind(now-1800).first();
  return {status:status?"rate_limited":"not_configured"};
}

const actionKinds=new Set(["welcome","reset","newsletter"]);
async function pilotAction(db,input) {
  const {pilot_name:name,kind,test,locale}=input;
  if(typeof name!=="string"||name.length<2||name.length>24||!actionKinds.has(kind)||
    (test!==true&&test!==false)||(test&&name!==OWNER_TEST_PILOT)||
    (locale!=null&&!["tr","en"].includes(locale))) return {status:"invalid"};
  await ensurePilotEmailSchema(db);
  const pilot=await db.prepare("SELECT p.pilot_name,p.email,m.locale,m.subscribed,m.verified_unix FROM pilots p "+
    "LEFT JOIN pilot_email_preferences m ON m.pilot_name=p.pilot_name AND m.email=p.email WHERE p.pilot_name=?1 AND p.email<>''").bind(name).first();
  if(!pilot || !emailPattern.test(pilot.email)) return {status:"not_found"};
  if(kind==="welcome"&&!test&&pilot.verified_unix!=null) return {status:"already_verified"};
  if(kind!=="welcome"&&pilot.verified_unix==null) return {status:"not_verified"};
  if(kind==="newsletter"&&!test&&pilot.subscribed!==1) return {status:"not_subscribed"};
  return {status:"ok",pilot,locale:locale||lang(pilot.locale)};
}

export async function previewPilotAction(db,input={},now=seconds()){
  const action=await pilotAction(db,input);
  if(action.status!=="ok") return {status:action.status};
  const {pilot,locale}=action;
  const monday=4*DAY,week=monday+Math.floor((now-monday)/WEEK)*WEEK;
  const runtime=await db.prepare("SELECT origin FROM pilot_email_runtime WHERE id=1").first();
  const mail=renderPilotMail({kind:input.kind,locale,pilot_name:pilot.pilot_name,link_token:"preview-not-a-token",
    content_json:input.kind==="newsletter"?await digestContent(db,week):null},{origin:runtime?.origin||"https://warpbound.online"});
  return {status:"ok",subject:(input.test?(locale==="en"?"[TEST] ":"[DENEME] "):"")+mail.subject,text:mail.text};
}

export async function queuePilotAction(db,input={},now=seconds()){
  const action=await pilotAction(db,input);
  if(action.status!=="ok") return {status:action.status};
  const {pilot,locale}=action,{kind,test}=input,isTest=test?2:0;
  const runtime=await db.prepare("SELECT enabled,newsletter_enabled,test_configured,checked_at FROM pilot_email_status WHERE id=1").first();
  if(!runtime||runtime.checked_at<now-1800||
    (test?!runtime.test_configured:(!runtime.enabled||(kind==="newsletter"&&!runtime.newsletter_enabled)))) return {status:"not_configured"};
  // Initialize a legacy account's preference record without modifying its consent.
  if(kind==="welcome") await setEmailPreferences(db,pilot,{},now);
  const monday=4*DAY,week=monday+Math.floor((now-monday)/WEEK)*WEEK;
  const raw=nonce(),hash=await digest(raw),key="admin-action:"+nonce();
  const content=kind==="newsletter"?await digestContent(db,week):null;
  const validTokenKind={welcome:"verify",reset:"reset",newsletter:"unsubscribe"}[kind];
  const ttl={welcome:3*DAY,reset:RESET_TTL,newsletter:370*DAY}[kind];
  const [insert]=await db.batch([
    db.prepare("INSERT INTO pilot_email_outbox(delivery_key,pilot_name,email,kind,locale,link_token,token_digest,created_unix,ready_unix,content_json,is_test) "+
      "SELECT ?1,p.pilot_name,p.email,?4,?5,?6,?7,?8,?8,?9,?10 FROM pilots p "+
      "JOIN pilot_email_preferences m ON m.pilot_name=p.pilot_name AND m.email=p.email WHERE p.pilot_name=?2 AND p.email=?3 "+
      "AND ((?4='welcome' AND (m.verified_unix IS NULL OR ?10=2)) OR (?4<>'welcome' AND m.verified_unix IS NOT NULL "+
      "AND (?4<>'newsletter' OR ?10=2 OR m.subscribed=1))) "+
      "AND NOT EXISTS(SELECT 1 FROM pilot_email_outbox o WHERE o.pilot_name=?2 AND o.email=?3 AND o.kind=?4 AND o.created_unix>?11) "+
      "AND EXISTS(SELECT 1 FROM pilot_email_status WHERE id=1 AND checked_at>=?12 AND "+
      "((?10=2 AND test_configured=1) OR (?10=0 AND enabled=1 AND (?4<>'newsletter' OR newsletter_enabled=1))))")
      .bind(key,pilot.pilot_name,pilot.email,kind,locale,raw,hash,now,content,isTest,now-COOLDOWN,now-1800),
    db.prepare("INSERT INTO pilot_email_tokens(digest,pilot_name,email,kind,expires_unix) "+
      "SELECT token_digest,pilot_name,email,?2,created_unix+?3 FROM pilot_email_outbox WHERE delivery_key=?1")
      .bind(key,validTokenKind,ttl),
  ]);
  if(changes(insert)===1) return {status:"queued"};
  const current=await pilotAction(db,input);
  return {status:current.status==="ok"?"rate_limited":current.status};
}
export const queuePilotEmailAction=queuePilotAction;
