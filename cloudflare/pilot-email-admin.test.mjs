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

function mountAdmin(js, fetch) {
  const cells = new Map();
  let focused = null;
  const element = id => {
    if (!cells.has(id)) cells.set(id, {
      id, hidden: id.startsWith("panel-") && id !== "panel-overview", disabled: false,
      innerHTML: "", textContent: "", events: {}, attrs: {},
      focus() { focused = id; },
      setAttribute(name, value) { this.attrs[name] = value; },
      getAttribute(name) { return name === "aria-controls" ? id.replace("tab-", "panel-") : this.attrs[name]; },
      addEventListener(name, cb) { this.events[name] = cb; },
      replaceChildren() { this.innerHTML = ""; },
      querySelector() { return null; },
    });
    return cells.get(id);
  };
  const tabNames = ["overview","chat","proposals","systems","email","settings","logs"];
  runInNewContext(js, {
    sessionStorage: { getItem: () => "", setItem() {}, removeItem() {} },
    document: {
      getElementById: element,
      querySelectorAll: selector => selector.includes("role=tab") ? tabNames.map(name => element("tab-" + name)) : [],
    },
    fetch,
  });
  return { element, focused: () => focused };
}

const flush = () => new Promise(resolve => setImmediate(resolve));

test("the admin entry point has accessible tabs and fetches private mail only on the email tab", async () => {
  const html = await (await check("/")).text();
  assert.match(html, /role="tablist" aria-label="Yönetim bölümleri"/);
  assert.match(html, /id="tab-email" aria-controls="panel-email" aria-selected="false" tabindex="-1"/);
  assert.match(html, /id="panel-email" role="tabpanel" aria-labelledby="tab-email" tabindex="0" hidden/);
  assert.match(html, /<div id="main-view" class="container hidden">/);
  assert.equal((html.match(/önizlemesi/gi) || []).length, 1);
  assert.doesNotMatch(html, /btn-kipsoft|btn-email-test|pilot@example\.test/);
  const js = await (await check("/admin.js")).text();
  const result = await (await check("/api/pilot-email", access)).json();
  let seen = 0;
  const { element, focused } = mountAdmin(js, async (path, options) => {
    assert.equal(path, "/api/pilot-email");
    assert.equal(options.method, undefined);
    assert.equal(options.cache, "no-store");
    seen++;
    return Response.json(result);
  });
  assert.equal(seen, 0);
  element("tab-systems").events.keydown({ key:"ArrowRight", preventDefault() {} });
  await flush();
  assert.equal(seen, 1);
  assert.equal(focused(), "tab-email");
  assert.equal(element("tab-email").attrs["aria-selected"], "true");
  assert.equal(element("panel-email").hidden, false);
  assert.equal(element("panel-overview").hidden, true);
  const view = element("pilot-email-results").innerHTML;
  assert.match(view, /Sağlayıcı kabul etti/);
  assert.match(view, /Hesap e-postaları: Bilinmiyor/);
  assert.match(view, /Haftalık bülten: Kapalı/);
  assert.match(view, /&lt;img src=x onerror=alert\(1\)&gt;/);
  assert.doesNotMatch(view, /<img |secret-provider-result|Test doğrulama e-postası gönder/);
  element("tab-proposals").onclick();
  assert.equal(element("panel-email").hidden, true);
  assert.equal(element("panel-proposals").hidden, false);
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
  db.status = "rate_limited";
  const duplicate = await check(queue, access, "POST", db, choice);
  assert.equal(duplicate.status, 429);
  assert.match((await duplicate.json()).error, /aynı türde e-posta.*Son gönderim kayıtları/);
});

test("one KiPSOFT row opens one safe preview and sends only after explicit confirmation", async () => {
  const js = await (await check("/admin.js")).text();
  const db = { previews: [], tests: [], secret, data: {
    ...data, enabled: true, test_configured: true,
    pilots: [{ ...data.pilots[0], subscribed: false },
      { pilot_name: "KiPSOFT", email:"owner@example.test", verified:false, subscribed:false, locale:"en" }],
  } };
  const { element } = mountAdmin(js, (path, opts) =>
    check(path, access, opts.method, db, opts.body ? JSON.parse(opts.body) : undefined));
  element("tab-email").onclick();
  await flush();
  const view = element("pilot-email-results").innerHTML;
  assert.match(view, /data-pilot-action="newsletter" data-pilot-index="0" data-pilot-test="false" disabled/);
  assert.match(view, /Bülten aboneliği yok/);
  assert.match(view, /data-pilot-action="welcome" data-pilot-index="1" data-pilot-test="true">Test doğrulama/);
  assert.match(view, /data-pilot-action="reset" data-pilot-index="1" data-pilot-test="true" disabled/);
  assert.match(view, /data-pilot-action="newsletter" data-pilot-index="1" data-pilot-test="true" disabled/);
  assert.doesNotMatch(view, /data-pilot-index="0" data-pilot-test="true"|<img /);
  const select = () => element("pilot-email-results").events.click({target:{closest:() => ({
    dataset:{pilotAction:"welcome",pilotIndex:"1",pilotTest:"true"},
  })}});
  const send = element("btn-pilot-action-send");
  await send.onclick();
  assert.deepEqual(db.tests, []);
  select();
  await flush();
  const choice = {pilot_name:"KiPSOFT",kind:"welcome",test:true,locale:"en"};
  assert.deepEqual(db.previews, [choice]);
  assert.match(element("pilot-email-action-context").textContent, /KiPSOFT \(owner@example.test\) · Test doğrulama/);
  assert.equal(element("pilot-action-text").textContent, "[link omitted]");
  assert.equal(send.disabled, false);
  element("btn-pilot-action-cancel").onclick();
  await send.onclick();
  assert.deepEqual(db.tests, [], "closing the preview never sends");
  select();
  await flush();
  await send.onclick();
  await send.onclick();
  assert.deepEqual(db.tests, [choice], "one explicit send click queues one email");
  assert.match(element("pilot-email-action-status").textContent, /Kuyruğa alındı/);
});
