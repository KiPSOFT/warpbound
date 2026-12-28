import init from "./warpbound.js";

const english = document.documentElement.lang !== "tr";
const forceWebGl = new URLSearchParams(location.search).get("renderer") === "webgl";
let renderer = forceWebGl ? "webgl" : "auto";
let webGlAvailable = false;
const root = document.documentElement;
function startupStage(stage) {
  root.setAttribute?.("data-warpbound-stage", stage);
  console.info(`[Warpbound] startup: ${stage}`);
}
try {
  const languageKey = "warpbound_lang";
  if (!english) localStorage.setItem(languageKey, "tr");
  else if (new URLSearchParams(location.search).get("lang") === "en" || !localStorage.getItem(languageKey))
    localStorage.setItem(languageKey, "en");
} catch {}

function showStatus(message, showLinks = false) {
  let status = document.getElementById("loading");
  if (!status) {
    status = document.createElement("div");
    status.id = "loading";
    const messageNode = document.createElement("p");
    messageNode.setAttribute("role", "status");
    status.append(messageNode);
    document.body.append(status);
  }
  const messageNode = status.querySelector?.('[role="status"]') || status;
  messageNode.textContent = String(message);
  if (showLinks) {
    const missingDesktop = !status.querySelector?.('a[href*="/releases"]');
    const alreadyWebGl = root.getAttribute?.("data-warpbound-backend") === "webgl";
    const canRetryWebGl = webGlAvailable && renderer !== "webgl" && !alreadyWebGl
      && !status.querySelector?.("[data-warpbound-webgl-retry]");
    if (missingDesktop || canRetryWebGl) {
      const links = document.createElement("div");
      links.style.marginTop = "10px";
      if (canRetryWebGl) {
        // A fresh canvas is needed to change context type. Offer an explicit
        // retry instead of a reload loop; preserve language, route and params.
        const retry = document.createElement("a");
        const url = new URL(location.href);
        url.searchParams.set("renderer", "webgl");
        retry.href = url.href;
        retry.setAttribute("data-warpbound-webgl-retry", "");
        retry.textContent = english ? "Try WebGL2 instead" : "Bunun yerine WebGL2 ile dene";
        retry.style.marginInlineEnd = "1em";
        links.append(retry);
      }
      if (missingDesktop) {
        const gh = document.createElement("a");
        gh.href = "https://github.com/KiPSOFT/warpbound/releases";
        gh.target = "_blank";
        gh.rel = "noopener";
        gh.textContent = english ? "Desktop downloads (macOS / Windows / Linux) ↗" : "Masaüstü sürümleri (macOS / Windows / Linux) ↗";
        links.append(gh);
      }
      status.append(links);
    }
  }
}

function reportFailure(error) {
  const stage = root.getAttribute?.("data-warpbound-stage") || "startup";
  const backend = root.getAttribute?.("data-warpbound-backend") || renderer;
  const reason = error?.message || error || (english ? "Unexpected error" : "Beklenmeyen hata");
  console.error(`[Warpbound] error at ${stage} (${backend}):`, error);
  const prefix = stage === "ready"
    ? (english ? "Warpbound stopped" : "Warpbound durdu")
    : (english ? "Warpbound could not start" : "Warpbound başlatılamadı");
  showStatus(`${prefix} (${stage}, ${backend}): ${reason}`, true);
}

window.addEventListener("error", (event) => reportFailure(event.error || event.message));
window.addEventListener("unhandledrejection", (event) => reportFailure(event.reason));

function notifyLeave() {
  try {
    const token =
      localStorage.getItem("warpbound_live_yorunge_token") ||
      localStorage.getItem("yorunge_token") ||
      "";
    const guest_secret =
      sessionStorage.getItem("warpbound_live_warpbound_guest_secret") ||
      sessionStorage.getItem("warpbound_guest_secret") ||
      "";
    const client_session_id = sessionStorage.getItem("warpbound_tab_sid") || "";
    if (!token && !guest_secret) return;
    const payload = new Blob([JSON.stringify({ token, guest_secret, client_session_id })], { type: "application/json" });
    navigator.sendBeacon("/api/leave", payload);
  } catch {}
}
window.addEventListener("pagehide", notifyLeave);
window.addEventListener("beforeunload", notifyLeave);

// Keep the browser's long-press menu from interrupting canvas flight controls.
const canvas = document.getElementById("game");
canvas?.addEventListener("contextmenu", (event) => event.preventDefault());

async function canUseWebGpu() {
  try {
    // The property alone is not sufficient on Chromium/Linux.
    return Boolean(navigator.gpu && (await navigator.gpu.requestAdapter()));
  } catch {
    return false;
  }
}

function canUseWebGl2() {
  try {
    const gl = document.createElement("canvas").getContext("webgl2");
    if (!gl) return false;
    // Do not keep a temporary probe context alive through game startup.
    try { gl.getExtension?.("WEBGL_lose_context")?.loseContext(); } catch {}
    return true;
  } catch {
    return false;
  }
}

(async () => {
  startupStage("graphics-preflight");
  const hasWebGpu = !forceWebGl && await canUseWebGpu();
  webGlAvailable = canUseWebGl2();
  if (!hasWebGpu && !webGlAvailable) {
    const message = forceWebGl
      ? (english ? "WebGL2 is unavailable. Update your browser or download the desktop game."
        : "WebGL2 kullanılamıyor. Güncel bir tarayıcı kullanın veya masaüstü uygulamasını indirin.")
      : (english ? "WebGPU and WebGL2 are unavailable. Update your browser or download the desktop game."
        : "WebGPU ve WebGL2 kullanılamıyor. Güncel bir tarayıcı kullanın veya masaüstü uygulamasını indirin.");
    startupStage("graphics-unavailable");
    showStatus(message, true);
    return;
  }
  renderer = hasWebGpu ? "auto" : "webgl";
  // Rust must select GL before creating the game canvas surface if the
  // adapter request failed, even if navigator.gpu itself is present.
  root.setAttribute?.("data-warpbound-renderer", renderer);
  console.info(`[Warpbound] preflight: WebGPU=${hasWebGpu}, WebGL2=${webGlAvailable}, requested=${renderer}`);
  startupStage("wasm-init");
  try {
    // Revalidate the stable binary URL when a new game session starts.
    const binary = new Request(new URL("./warpbound_bg.wasm", import.meta.url), { cache: "no-cache" });
    await init({ module_or_path: binary });
    if (canvas) canvas.focus({ preventScroll: true });
    // Rust removes #loading only after presenting the first frame.
  } catch (error) {
    reportFailure(error);
  }
})();
