import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { runInNewContext } from "node:vm";

const boot = readFileSync(new URL("../web/boot.js", import.meta.url), "utf8")
  .replace(/^import init\b[^\n]+/, "")
  .replaceAll("import.meta.url", '"https://warpbound.online/boot.js"');

class Element extends EventTarget {
  constructor(tag) {
    super();
    this.tag = tag;
    this.children = [];
    this.attrs = new Map();
    this.style = {};
    this.textContent = "";
  }
  append(child) { this.children.push(child); }
  getAttribute(name) { return this.attrs.get(name) ?? null; }
  setAttribute(name, value) { this.attrs.set(name, value); }
  querySelector(selector) {
    const matches = (child) => {
      if (selector === '[role="status"]') return child.getAttribute("role") === "status";
      if (selector === 'a[href*="/releases"]') return child.tag === "a" && child.href?.includes("/releases");
      if (selector === "[data-warpbound-webgl-retry]") return child.getAttribute("data-warpbound-webgl-retry") !== null;
      throw new Error("Unexpected selector: " + selector);
    };
    for (const child of this.children) {
      if (matches(child)) return child;
      const match = child.querySelector(selector);
      if (match) return match;
    }
    return null;
  }
}

async function runBoot({
  url = "https://warpbound.online/",
  lang = "en", gpu, webgl = false, initError, musicError,
} = {}) {
  let gpuRequests = 0;
  let webglRequests = 0;
  let probeReleased = 0;
  let initCalls = 0;
  let focusCalls = 0;
  let musicInstalls = 0;
  const musicUrls = [];
  let loading = new Element("main");
  const root = new Element("html");
  const canvas = new Element("canvas");
  const status = new Element("p");
  const downloads = new Element("a");
  root.lang = lang;
  canvas.focus = () => { focusCalls++; };
  status.setAttribute("role", "status");
  status.textContent = "Loading...";
  downloads.href = "https://github.com/KiPSOFT/warpbound/releases";
  loading.append(status);
  loading.append(downloads);
  const handlers = new Map();
  const logs = [];
  const storage = new Map();
  const location = new URL(url);
  const context = {
    document: {
      documentElement: root,
      body: { append(element) { loading = element; } },
      getElementById(id) {
        return id === "loading" ? loading : id === "game" ? canvas : null;
      },
      createElement(tag) {
        if (tag === "canvas") {
          return {
            getContext(type) {
              assert.equal(type, "webgl2");
              webglRequests++;
              return webgl ? {
                getExtension(type) {
                  assert.equal(type, "WEBGL_lose_context");
                  return { loseContext() { probeReleased++; } };
                },
              } : null;
            },
          };
        }
        return new Element(tag);
      },
    },
    localStorage: {
      getItem(key) { return storage.get(key) ?? null; },
      setItem(key, value) { storage.set(key, value); },
    },
    location,
    window: { addEventListener(name, handler) { handlers.set(name, handler); } },
    navigator: gpu === undefined ? {} : {
      gpu: { requestAdapter() { gpuRequests++; return gpu(); } },
    },
    console: { info(...values) { logs.push(values); }, error(...values) { logs.push(values); } },
    URL, URLSearchParams, Request,
    fetch: async (url, opts) => {
      assert.equal(opts.cache, "no-cache");
      musicUrls.push(String(url));
      return { ok: !musicError, status: musicError ? 404 : 200, arrayBuffer: async () => new ArrayBuffer(16) };
    },
    install_music: (...tracks) => { musicInstalls++; assert.equal(tracks.length, 2); return true; },
    init: async ({ module_or_path }) => {
      initCalls++;
      assert.equal(module_or_path.url, "https://warpbound.online/warpbound_bg.wasm");
      assert.equal(module_or_path.cache, "no-cache");
      if (initError) throw initError;
    },
  };
  await runInNewContext(boot, context);
  // The optional music load is independent of game startup.
  await new Promise(resolve => setImmediate(resolve));
  return {
    root, status, handlers, logs, loading,
    renderer: root.getAttribute("data-warpbound-renderer"),
    stage: root.getAttribute("data-warpbound-stage"),
    gpuRequests, webglRequests, probeReleased, initCalls, focusCalls, musicInstalls, musicUrls,
    retry: () => loading.querySelector("[data-warpbound-webgl-retry]"),
  };
}

test("Chromium/Linux with navigator.gpu but no actual adapter selects WebGL before WASM creates the surface", async () => {
  for (const gpu of [
    () => Promise.resolve(null),
    () => Promise.reject(new Error("WebGPU not supported")),
    () => { throw new Error("Adapter request unavailable"); },
  ]) {
    const result = await runBoot({ gpu, webgl: true });
    assert.equal(result.gpuRequests, 1);
    assert.equal(result.renderer, "webgl");
    assert.equal(result.initCalls, 1);
    assert.equal(result.focusCalls, 1);
    assert.equal(result.webglRequests, 1);
    assert.equal(result.probeReleased, 1);
    assert.equal(result.stage, "wasm-init");
    // Completion of the JS/WASM init is not proof of a rendered frame.
    assert.equal(result.status.textContent, "Loading...");
  }
});

test("a real WebGPU adapter retains automatic backend selection", async () => {
  const result = await runBoot({ gpu: () => Promise.resolve({}), webgl: false });
  assert.equal(result.renderer, "auto");
  assert.equal(result.initCalls, 1);
  assert.equal(result.focusCalls, 1);
  assert.equal(result.gpuRequests, 1);
});

test("explicit WebGL URL skips WebGPU completely and still initializes", async () => {
  const result = await runBoot({
    url: "https://warpbound.online/tr/?mission=one&renderer=webgl#cockpit",
    lang: "tr", gpu: () => Promise.resolve({}), webgl: true,
  });
  assert.equal(result.gpuRequests, 0);
  assert.equal(result.renderer, "webgl");
  assert.equal(result.initCalls, 1);
  assert.equal(result.probeReleased, 1);
});

test("unsupported graphics capabilities show useful localized status without loading the WASM", async () => {
  const automatic = await runBoot({ gpu: () => Promise.resolve(null) });
  assert.equal(automatic.initCalls, 0);
  assert.equal(automatic.stage, "graphics-unavailable");
  assert.match(automatic.status.textContent, /WebGPU and WebGL2 are unavailable/);
  const forced = await runBoot({
    url: "https://warpbound.online/tr/?renderer=webgl",
    lang: "tr", gpu: () => Promise.resolve({}), webgl: false,
  });
  assert.equal(forced.gpuRequests, 0);
  assert.equal(forced.initCalls, 0);
  assert.match(forced.status.textContent, /WebGL2 kullanılamıyor/);
  assert.equal(forced.retry(), null);
});

test("a WebGPU startup error reports the stage and offers a single WebGL2 retry preserving the URL", async () => {
  const result = await runBoot({
    url: "https://warpbound.online/tr/?lang=tr&mission=one#cockpit",
    lang: "tr", gpu: () => Promise.resolve({}), webgl: true,
    initError: new Error("unreachable"),
  });
  assert.equal(result.initCalls, 1);
  assert.equal(result.focusCalls, 0);
  assert.match(result.status.textContent, /Warpbound başlatılamadı \(wasm-init, auto\): unreachable/);
  const retry = result.retry();
  assert.equal(retry.href, "https://warpbound.online/tr/?lang=tr&mission=one&renderer=webgl#cockpit");
  assert.match(retry.textContent, /WebGL2/);
  // A later asynchronous Rust trap can report the selected real backend.
  result.root.setAttribute("data-warpbound-stage", "graphics-device");
  result.root.setAttribute("data-warpbound-backend", "webgpu");
  result.handlers.get("unhandledrejection")({ reason: "RuntimeError: unreachable" });
  assert.match(result.status.textContent, /graphics-device, webgpu/);
  assert.equal(result.retry(), retry);
});

test("WebGL startup failures do not offer a retry of the same backend", async () => {
  for (const requested of [undefined, "webgl"]) {
    const result = await runBoot({
      url: requested ? "https://warpbound.online/?renderer=webgl" : undefined,
      gpu: () => Promise.resolve(null), webgl: true, initError: new Error("unreachable"),
    });
    assert.equal(result.renderer, "webgl");
    assert.equal(result.initCalls, 1);
    assert.match(result.status.textContent, /could not start/);
    assert.equal(result.retry(), null);
  }
});

test("when the wgpu auto detector selects GL itself, reported backend suppresses duplicate fallback", async () => {
  const result = await runBoot({ gpu: () => Promise.resolve({}), webgl: true });
  result.root.setAttribute("data-warpbound-stage", "graphics-pipelines");
  result.root.setAttribute("data-warpbound-backend", "webgl");
  result.handlers.get("error")({ message: "Uncaught RuntimeError: unreachable" });
  assert.match(result.status.textContent, /graphics-pipelines, webgl/);
  assert.equal(result.retry(), null);
});

test("music downloads from the module root without blocking startup; unavailable music is nonfatal", async () => {
  const ok = await runBoot({ url: "https://warpbound.online/tr/", webgl: true });
  assert.equal(ok.initCalls, 1);
  assert.equal(ok.focusCalls, 1);
  assert.equal(ok.musicInstalls, 1);
  assert.deepEqual(ok.musicUrls, ["https://warpbound.online/assets/music/exploration.wbs", "https://warpbound.online/assets/music/combat.wbs"]);
  assert.equal(ok.root.getAttribute("data-warpbound-music"), "ready");
  const unavailable = await runBoot({ webgl: true, musicError: true });
  assert.equal(unavailable.initCalls, 1);
  assert.equal(unavailable.focusCalls, 1);
  assert.equal(unavailable.musicInstalls, 0);
  assert.equal(unavailable.root.getAttribute("data-warpbound-music"), "unavailable");
  assert.equal(unavailable.status.textContent, "Loading...");
});
