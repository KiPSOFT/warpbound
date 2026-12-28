import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

const script = readFileSync(new URL("../web/pano.js", import.meta.url), "utf8");
const html = readFileSync(new URL("../web/pano.html", import.meta.url), "utf8");

async function board(station_projects, language = "tr", { ok = true, api = {} } = {}) {
  const els = new Map([...html.matchAll(/\bid="([^"]+)"/g)].map(([, id]) => [
    id, { textContent: "", innerHTML: "", addEventListener() {}, classList: { add() {}, remove() {} } }
  ]));
  runInNewContext(script, {
    document: {
      documentElement: { lang: language },
      getElementById: (id) => els.get(id) ?? null,
      querySelectorAll: () => [],
    },
    navigator: { userAgent: "" },
    URLSearchParams,
    fetch: async (url) => url === "/api/pano"
      ? { ok, json: async () => ({ ok, stats: {}, station_projects, ...api }) }
      : { ok: true, json: async () => ({ sections: [] }) },
  });
  // Wait for the mocked fetch and body parsing to finish.
  await new Promise(setImmediate);
  return els;
}

const project = {
  id: "ufuk_st1", system_id: "ufuk", name: "Ufuk & İleri", name_en: "Edge Station",
  system_name: "Ufuk", system_name_en: "The Edge",
  status: "active", requirements: { metal: 12, gida: 3 }, delivered: { metal: 4, gida: 9 },
};

test("the Board renders the real unmet amount and links to the right route", async () => {
  const els = await board([
    { ...project, id: "older", name: "Older site", delivered: {} },
    project,
    { ...project, id: "done", status: "completed" },
  ]);
  assert.equal(els.get("next-flight-title").textContent, "Sıradaki Uçuş");
  const card = els.get("next-flight-body").innerHTML;
  assert.match(card, /8 t İşlenmiş Metal/);
  assert.match(card, /GPL değil, kurucu payı/);
  assert.match(card, /Ufuk &amp; İleri/);
  assert.match(card, /href="\/tr\/\?project=ufuk_st1"/);
  assert.doesNotMatch(card, /Gıda Erzakı|Older site|project=done/);
});

test("the card uses the selected language and falls back when no site needs cargo", async () => {
  const loaded = await board([project], "en");
  assert.equal(loaded.get("next-flight-title").textContent, "Next Flight");
  assert.match(loaded.get("next-flight-body").innerHTML, /8 t Refined Metal/);
  assert.match(loaded.get("next-flight-body").innerHTML, /Edge Station/);
  const empty = await board([{ ...project, delivered: { metal: 12, gida: 3 } }], "en");
  assert.match(empty.get("next-flight-body").innerHTML, /No construction sites currently need/);
  assert.doesNotMatch(empty.get("next-flight-body").innerHTML, /project=/);
});

test("request failure is not presented as an absence of construction", async () => {
  const els = await board([], "tr", { ok: false });
  assert.match(els.get("next-flight-body").textContent, /kontrol edilemedi/);
  assert.equal(els.get("next-flight-body").innerHTML, "");
});


test("the Board distinguishes a local observation window from the upcoming event", async () => {
  const sky_observation = { started_unix: 3600, expires_unix:14400,
    sky_event: { kind:"meteor_outburst", system_id:"merkez", system_name:"Merkez Sistemi" } };
  const live = await board([], "en", {api:{server_unix:4000,sky_observation,
    active_event:{ title:"Strategic event", title_en:"Strategic event" } }});
  assert.equal(live.get("sky-observation-tag").textContent,"SKY OBSERVATION · ACTIVE");
  assert.match(live.get("sky-observation-title").textContent,/Meteoroid stream · Core System/);
  assert.match(live.get("sky-observation-summary").textContent,/Until .*violet bearing/);
  assert.equal(live.get("active-event-title").textContent, "Strategic event");
  const future = await board([], "tr", {api:{server_unix:3000,sky_observation}});
  assert.equal(future.get("sky-observation-tag").textContent,"GÖKYÜZÜ GÖZLEMİ · SIRADAKİ");
  assert.match(future.get("sky-observation-summary").textContent,/Başlangıç.*aktif gözlem yok/);
});
