import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

// Run the real admin Worker with an isolated backend fixture. No provider,
// production DB, credentials, or request to a real hostname are needed.
const adminUrl = new URL("./admin-worker.js", import.meta.url);
const providerFixture = "data:text/javascript," + encodeURIComponent(
  'export async function readPilotEmailAdmin(db){if(db.error) throw Error(db.error); return db.data;}' +
  'export async function previewPilotEmail(db,args){db.previews.push(args);return {subject:args.kind,text:"<b>Sample " + args.locale + "</b>", token:db.secret};}' +
  'export async function queuePilotEmailTest(db,args){db.tests.push(args);return {status:db.status || "queued", recipient:db.secret};}' +
  'export async function previewPilotAction(db,args){db.previews.push(args);return {status:db.status || "ok",subject:args.kind,text:"[link omitted]", token:db.secret};}' +
  'export async function queuePilotAction(db,args){db.tests.push(args);return {status:db.status || "queued",recipient:db.secret};}'
);
const source = readFileSync(adminUrl, "utf8").replace(/from "(\.\/[^"]+)"/g,
  (_, path) => 'from "' + (path === "./pilot-email.js" ? providerFixture : new URL(path, adminUrl).href) + '"');
const { default: worker } = await import("data:text/javascript;base64," + Buffer.from(source).toString("base64"));

const secret = "secret-provider-result";
const injected = "<img src=x onerror=alert(1)>";
const data = {
  enabled: null, newsletter_enabled: false, api_key: secret,
  stats: { verified: 3, subscribed: 1, queued: 1, sent: 2, failed: 1 },
  pilots: [{ pilot_name: injected, email: "pilot@example.test", verified: true, subscribed: true, locale: "en",
    verify_token: secret }],
  deliveries: [{ pilot_name: injected, kind: "welcome", status: "sent", created_unix: 1700000000, sent_unix: 1700000002,
    attempts: 1, error: "https://example.test/verify?token=" + secret, message: secret },
  { pilot_name: "Other Pilot", kind: "newsletter", status: "failed", attempts: 2, error: "provider_http_429" }],
};
const check = (path, key, method = "GET", DB = { data }, body, headers = {}) => worker.fetch(
  new Request("https://admin.example.test" + path, { method, body: body === undefined ? undefined : JSON.stringify(body), headers: { "X-Admin-Key": key || "", ...(body === undefined ? {} : {"Content-Type": "application/json"}), ...headers } }),
  { ADMIN_KEY: "admin-fixture-key", DB },
);
const access = "admin-fixture-key";

test("mail data needs admin authorization, is not cached and cannot issue a send", async () => {
  assert.equal((await check("/api/pilot-email")).status, 401);
  assert.equal((await check("/api/pilot-email", "wrong")).status, 401);
  assert.equal((await check("/api/pilot-email", access, "POST")).status, 405);
  const authorized = await check("/api/pilot-email", access);
  assert.equal(authorized.status, 200);
  assert.match(authorized.headers.get("Cache-Control"), /no-store/);
  const raw = await authorized.text();
  assert.doesNotMatch(raw, new RegExp(secret));
  const parsed = JSON.parse(raw);
  assert.equal(parsed.enabled, null);
  assert.equal(parsed.newsletter_enabled, false);
  assert.equal(parsed.pilots[0].email, "pilot@example.test");
  assert.equal(parsed.deliveries[0].error, "withheld");
  assert.equal(parsed.deliveries[1].error, "provider_http_429");
  const failed = await check("/api/pilot-email", access, "GET", { error: secret });
  assert.equal(failed.status, 503);
  assert.doesNotMatch(await failed.text(), new RegExp(secret));
});

test("admin script escapes private cells, shows provider acceptance and hides them on closing", async () => {
  const html = await (await check("/")).text();
  assert.match(html, /<details id="pilot-email-panel">/);
  assert.match(html, /<div id="main-view" class="container hidden">/);
  assert.doesNotMatch(html, /pilot@example\.test/);
  const js = await (await check("/admin.js")).text();
  const cells = new Map();
  const element = id => {
    if (!cells.has(id)) cells.set(id, {
      open: false, disabled: false, innerHTML: "", textContent: "", events: {},
      addEventListener(name, cb) { this.events[name] = cb; },
      replaceChildren() { this.innerHTML = ""; },
    });
    return cells.get(id);
  };
  const result = await (await check("/api/pilot-email", access)).json();
  let seen = 0;
  runInNewContext(js, {
    sessionStorage: { getItem: () => "", setItem() {}, removeItem() {} },
    document: { getElementById: element, querySelectorAll: () => [] },
    fetch: async (path, options) => {
      assert.equal(path, "/api/pilot-email");
      assert.equal(options.method, undefined);
      assert.equal(options.cache, "no-store");
      seen++;
      return Response.json(result);
    },
  });
  assert.equal(seen, 0, "mail is fetched only after opening its own panel");
  element("pilot-email-panel").open = true;
  await element("btn-refresh-email").onclick();
  const view = element("pilot-email-results").innerHTML;
  assert.match(view, /Sağlayıcı kabul etti/);
  assert.match(view, /Hesap e-postaları: Bilinmiyor/);
  assert.match(view, /Haftalık bülten: Kapalı/);
  assert.match(view, /&lt;img src=x onerror=alert\(1\)&gt;/);
  assert.doesNotMatch(view, /<img |secret-provider-result/);
  element("pilot-email-panel").open = false;
  element("pilot-email-panel").events.toggle();
  assert.equal(element("pilot-email-results").innerHTML, "");
});

test("only authorized admins can preview or enqueue a test; the request cannot select a destination", async () => {
  const db = { previews: [], tests: [], secret };
  const path = "/api/pilot-email/test";
  const choice = { kind: "welcome", locale: "tr" };
  const preview = "/api/pilot-email/preview?kind=verified&locale=en";
  assert.equal((await check(preview, "", "GET", db)).status, 401);
  assert.equal((await check(path, "", "POST", db, choice)).status, 401);
  assert.equal((await check(path, access, "GET", db)).status, 405);
  assert.equal((await check(preview, access, "POST", db, choice)).status, 405);
  assert.equal((await check(path, access, "POST", db, {...choice, recipient: secret})).status, 400);
  assert.equal((await check(path, access, "POST", db, {...choice, locale: "invalid"})).status, 400);
  assert.equal((await check(path, access, "POST", db, choice, { Origin: "https://other.example.test" })).status, 403);
  const view = await check(preview, access, "GET", db);
  assert.equal(view.status, 200);
  assert.match(view.headers.get("Cache-Control"), /no-store/);
  assert.deepEqual(await view.json(), {ok:true,subject:"verified",text:"<b>Sample en</b>"});
  assert.deepEqual(db.previews, [{kind:"verified",locale:"en"}]);
  assert.deepEqual(db.tests, []);
  const accepted = await check(path, access, "POST", db, choice);
  assert.equal(accepted.status, 202);
  assert.deepEqual(await accepted.json(), {ok:true,status:"queued"});
  assert.deepEqual(db.tests, [choice]);
  db.status = "rate_limited";
  assert.equal((await check(path, access, "POST", db, choice)).status, 429);
  db.status = "not_configured";
  assert.equal((await check(path, access, "POST", db, choice)).status, 503);
});

test("the admin UI previews as plain text and asks before enqueuing", async () => {
  const js = await (await check("/admin.js")).text();
  const cells = new Map();
  const element = id => {
    if (!cells.has(id)) cells.set(id, { open: true, addEventListener() {},
      replaceChildren() {}, value: id.endsWith("kind") ? "newsletter" : "en",
    });
    return cells.get(id);
  };
  let confirmed = false;
  const calls = [];
  runInNewContext(js, {
    sessionStorage: { getItem: () => "" },
    document: { getElementById: element, querySelectorAll: () => [] },
    URLSearchParams,
    window: { confirm: () => confirmed },
    fetch: async (path, options) => {
      calls.push([path, options.method, options.body]);
      return Response.json(path.includes("/preview") ? {subject: "Subject", text: injected} : data);
    },
  });
  await element("btn-email-test").onclick();
  assert.deepEqual(calls, []);
  await element("btn-email-preview").onclick();
  assert.equal(element("pilot-email-preview-text").textContent, injected);
  assert.equal(element("btn-email-test").disabled, false);
  await element("btn-email-test").onclick();
  assert.deepEqual(calls, [["/api/pilot-email/preview?kind=newsletter&locale=en", undefined, undefined]]);
  confirmed = true;
  await element("btn-email-test").onclick();
  assert.deepEqual(calls[1], ["/api/pilot-email/test", "POST", '{"kind":"newsletter","locale":"en"}']);
  assert.match(element("pilot-email-test-status").textContent, /kuyruğa alındı/);
  element("pilot-email-kind").onchange();
  assert.equal(element("btn-email-test").disabled, true);
  assert.equal(element("pilot-email-preview-text").textContent, "");
});

test("per-pilot actions are owner-only and accept an exact pilot, never an email or link", async () => {
  const db = { previews: [], tests: [], secret };
  const queue = "/api/pilot-email/action", preview = queue + "/preview";
  const choice = { pilot_name: "KiPSOFT", kind: "reset", locale: "en", test: true };
  assert.equal((await check(queue, "", "POST", db, choice)).status, 401);
  assert.equal((await check(preview, "", "POST", db, choice)).status, 401);
  assert.equal((await check(preview, access, "GET", db)).status, 405);
  assert.equal((await check(queue, access, "POST", db, {...choice, pilot_name:"other"})).status, 400);
  assert.equal((await check(queue, access, "POST", db, {...choice, recipient:"other@example.test"})).status, 400);
  assert.equal((await check(queue, access, "POST", db, {...choice, url:"https://example.test/reset"})).status, 400);
  assert.equal((await check(queue, access, "POST", db, choice, {Origin:"https://other.example.test"})).status, 403);
  const view = await check(preview, access, "POST", db, choice);
  assert.deepEqual(await view.json(), {ok:true,subject:"reset",text:"[link omitted]"});
  assert.match(view.headers.get("Cache-Control"), /no-store/);
  assert.deepEqual(db.previews, [choice]);
  assert.deepEqual(db.tests, []);
  const other = {pilot_name:"Normal Pilot",kind:"newsletter",locale:"tr",test:false};
  db.status = "not_subscribed";
  assert.equal((await check(queue, access, "POST", db, other)).status, 409);
  db.status = "queued";
  const accepted = await check(queue, access, "POST", db, choice);
  assert.equal(accepted.status, 202);
  assert.deepEqual(await accepted.json(), {ok:true,status:"queued"});
  assert.deepEqual(db.tests, [other, choice]);
});

test("pilot buttons expose only safe labels, and KiPSOFT confirmation identifies pilot, template and locale", async () => {
  const js = await (await check("/admin.js")).text();
  const cells = new Map();
  const element = id => {
    if (!cells.has(id)) cells.set(id, { open: true, innerHTML:"", focus() {},
      events:{}, addEventListener(k,v) {this.events[k] = v;}, replaceChildren() {},
    });
    return cells.get(id);
  };
  const requests = [];
  const confirmations = [];
  runInNewContext(js, {
    sessionStorage: { getItem: () => "" },
    document: { getElementById: element, querySelectorAll: () => [] },
    window: { confirm: prompt => { confirmations.push(prompt); return true; } },
    fetch: async (path, opts) => {
      requests.push([path,opts.body]);
      return Response.json(path.endsWith("/action/preview") ? {subject:"RESET",text:injected} :
        {...data,enabled:true,pilots:[{...data.pilots[0],subscribed:false}]});
    },
  });
  await element("btn-refresh-email").onclick();
  const render = element("pilot-email-results").innerHTML;
  assert.match(render, /data-pilot-action="newsletter" data-pilot-index="0" disabled/);
  assert.match(render, /Pilot haftalık bültene abone değil/);
  assert.match(render, /data-pilot-action="reset" data-pilot-index="0">/);
  assert.doesNotMatch(render, /<img /);
  element("btn-kipsoft-reset").onclick();
  element("pilot-email-action-locale").value = "en";
  await element("btn-pilot-action-send").onclick();
  assert.equal(requests.length, 1);
  await element("btn-pilot-action-preview").onclick();
  assert.equal(element("pilot-action-text").textContent, injected);
  await element("btn-pilot-action-send").onclick();
  assert.match(confirmations[0], /KiPSOFT.*Şifre sıfırlama.*İngilizce/);
  assert.deepEqual(JSON.parse(requests[2][1]), {pilot_name:"KiPSOFT",kind:"reset",test:true,locale:"en"});
  assert.equal(requests[2][0], "/api/pilot-email/action");
});
