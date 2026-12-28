import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

const origin = "https://warpbound.online";
const resource = (path) => readFileSync(new URL("../web/" + path, import.meta.url), "utf8");
const pages = [
  ["/", "/tr/", [
    ["/", "en", "index.html", "Multiplayer 3D Space Flight Simulator", "Fly from the cockpit"],
    ["/tr/", "tr", "tr/index.html", "Çok Oyunculu 3D Uzay Simülasyonu", "Galaktik Pano ve Liderlik Tablosu"],
  ]],
  ["/pano", "/tr/pano", [
    ["/pano", "en", "pano.html", "Galactic Board", "Track Universea announcements"],
    ["/tr/pano", "tr", "tr/pano.html", "Galaktik Pano", "Galaktik Pano’da Universea duyurularını"],
  ]],
];

test("all language URLs return statically localized content with reciprocal search metadata", () => {
  const sitemap = resource("sitemap.xml");
  const indexed = new Map([...sitemap.matchAll(/<url>\s*<loc>([^<]+)<\/loc>([\s\S]*?)<\/url>/g)].map(match => match.slice(1)));
  assert.equal(indexed.size, 4);
  assert.match(resource("robots.txt"), /^Sitemap: https:\/\/warpbound\.online\/sitemap\.xml$/m);
  for (const [english, turkish, variants] of pages) {
    for (const [path, lang, file, title, visible] of variants) {
      const html = resource(file);
      const [, head, body] = html.match(/<head>([\s\S]*?)<\/head>\s*<body>([\s\S]*?)<\/body>/);
      assert.ok(html.includes(`<html lang="${lang}">`));
      assert.ok(head.includes(`<link rel="canonical" href="${origin}${path}" />`));
      assert.ok(head.includes(`<meta property="og:url" content="${origin}${path}" />`));
      assert.ok(head.includes(title));
      assert.ok(body.includes(visible));
      assert.match(body, /<h1(?:>| )/);
      assert.doesNotMatch(head, /noindex/);
      assert.match(head, /<meta name="description" content="[^"]+"/);
      for (const [code, translated] of [["en", english], ["tr", turkish], ["x-default", english]]) {
        const alternate = `rel="alternate" hreflang="${code}" href="${origin}${translated}"`;
        assert.ok(head.includes(alternate), alternate);
        assert.ok(indexed.get(origin + path)?.includes(alternate), alternate);
      }
      for (const m of html.matchAll(/<(?:script[^>]*? src|link rel="stylesheet" href)="([^"]+)"/g)) {
        assert.ok(m[1].startsWith("/"), "assets must work from /tr/ as well as /");
        assert.ok(resource(m[1].slice(1)), m[1]);
      }
    }
  }
});



test("cockpit initialization uses the page language without resetting a saved root preference", async () => {
  // Exercise the production boot module before the WASM adapter selection.
  const boot = resource("boot.js").replace(/^import init\b[^\n]+/, "").replaceAll("import.meta.url", '"https://warpbound.online/boot.js"');
  for (const [lang, search, stored, expected] of [
    ["en", "", null, "en"],
    ["en", "?project=one", "tr", "tr"],
    ["tr", "?project=one", "en", "tr"],
    ["en", "?project=one&lang=en", "tr", "en"],
  ]) {
    let value = stored;
    let captured;
    let focusPreventedScroll = false;
    const canvas = new EventTarget();
    canvas.focus = (options) => { focusPreventedScroll = options.preventScroll === true; };
    const promise = runInNewContext(boot, {
      document: {
        documentElement: { lang },
        createElement: () => ({ getContext: () => true }),
        getElementById: (id) => id === "game" ? canvas : null,
      },
      localStorage: {
        getItem: (key) => (assert.equal(key, "warpbound_lang"), value),
        setItem: (key, next) => (assert.equal(key, "warpbound_lang"), value = next),
      },
      location: { search },
      window: { addEventListener() {} },
      navigator: {},
      URL, URLSearchParams, Request,
      init: async () => { captured = value; },
    });
    await promise;
    assert.equal(captured, expected);
    assert.equal(focusPreventedScroll, true);
    const contextMenu = new Event("contextmenu", { cancelable: true });
    assert.equal(canvas.dispatchEvent(contextMenu), false, "the game canvas suppresses the long-press menu");
    assert.equal(contextMenu.defaultPrevented, true);
  }
});

test("mobile game entry uses the browser's safe viewport and announces loading above the feature list", () => {
  for (const page of ["index.html", "tr/index.html"]) {
    const html = resource(page);
    const viewport = html.match(/<meta name="viewport" content="([^"]+)"/)[1];
    assert.match(viewport, /width=device-width/);
    assert.doesNotMatch(viewport, /viewport-fit=cover|user-scalable=no|maximum-scale=1(?:[,. ]|$)/);
    assert.match(html, /<input id="warpbound-mobile-input" tabindex="-1"/);
    assert.match(html, /<h1>[^<]+<\/h1>\s*<p role="status">[^<]+<\/p>/);
  }
});

test("both opening screens show the same localized activity list as the in-game guide", () => {
  const guide = JSON.parse(resource("guide.json"));
  const overview = guide.sections.find(section => section.id === "what-you-can-do");
  assert.ok(overview);
  assert.ok(overview.items.length >= 9);
  const escape = s => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
  for (const [lang, file] of [["en", "index.html"], ["tr", "tr/index.html"]]) {
    const main = resource(file).match(/<main id="loading">([\s\S]*?)<\/main>/)[1];
    const section = main.match(/<section class="pilot-overview"[^>]*>([\s\S]*?)<\/section>/)[1];
    assert.ok(section.includes(escape(overview["title_" + lang])));
    assert.ok(section.includes(escape(overview["intro_" + lang])));
    assert.equal([...section.matchAll(/<li>/g)].length, overview.items.length);
    for (const item of overview.items) {
      assert.ok(section.includes(escape(lang === "en" ? item.key_en : item.key)));
      assert.ok(section.includes(escape(item[lang])));
    }
  }
});

test("the shared guide opens with five actionable bilingual first-flight steps", () => {
  const { sections } = JSON.parse(resource("guide.json"));
  const guide = sections[0];
  assert.equal(guide.id, "first-flight");
  assert.equal(sections.filter(s => s.id === guide.id).length, 1);
  assert.equal(guide.items.length, 5);
  for (const [index, item] of guide.items.entries()) {
    assert.ok(item.key.startsWith(`${index + 1}. `));
    assert.ok(item.key_en.startsWith(`${index + 1}. `));
    assert.ok(item.tr && item.en);
  }
  assert.match(guide.items[0].tr, /Yörünge Pazarı.*4 ton tıbbi malzeme otomatik teslim/);
  assert.match(guide.items[2].en, /refuel before departure if needed/);
  assert.match(guide.items[3].tr, /\[F\].*yanaş/);
  assert.match(guide.items[4].tr, /İkmal → Depoyu Doldur/);
});
