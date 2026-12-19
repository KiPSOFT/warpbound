import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

// Run the real admin Worker with an isolated backend fixture. No provider,
// production DB, credentials, or request to a real hostname are needed.
const adminUrl = new URL("./admin-worker.js", import.meta.url);
const providerFixture = "data:text/javascript," + encodeURIComponent(
  'export async function readPilotEmailAdmin(db){if(db.error) throw Error(db.error); return db.data;}'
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
const check = (path, key, method = "GET", DB = { data }) => worker.fetch(
  new Request("https://admin.example.test" + path, { method, headers: { "X-Admin-Key": key || "" } }),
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
