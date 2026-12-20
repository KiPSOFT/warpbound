import init from "./warpbound.js";

const english = document.documentElement.lang !== "tr";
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
  if (showLinks && !status.querySelector?.('a[href*="/releases"]')) {
    const links = document.createElement("div");
    links.style.marginTop = "10px";
    const gh = document.createElement("a");
    gh.href = "https://github.com/KiPSOFT/warpbound/releases";
    gh.target = "_blank";
    gh.rel = "noopener";
    gh.textContent = english ? "Desktop downloads (macOS / Windows / Linux) ↗" : "Masaüstü sürümleri (macOS / Windows / Linux) ↗";
    links.append(gh);
    status.append(links);
  }
}

window.addEventListener("error", (event) => showStatus(event.message || (english ? "Unexpected error" : "Beklenmeyen hata"), true));
window.addEventListener("unhandledrejection", (event) => showStatus(event.reason || (english ? "Unexpected error" : "Beklenmeyen hata"), true));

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

(async () => {
  const hasWebGpu = Boolean(navigator.gpu && (await navigator.gpu.requestAdapter().catch(() => null)));
  const hasWebGl2 = (() => {
    try {
      const c = document.createElement("canvas");
      return Boolean(c.getContext("webgl2"));
    } catch {
      return false;
    }
  })();
  if (!hasWebGpu && !hasWebGl2) {
    showStatus(english
      ? "WebGPU and WebGL2 are unavailable. Update your browser or download the desktop game."
      : "WebGPU veya WebGL2 kullanılamıyor. Güncel bir tarayıcı kullanın veya masaüstü uygulamasını indirin.", true);
    return;
  }
  // Revalidate the stable binary URL when a new game session starts.
  const binary = new Request(new URL("./warpbound_bg.wasm", import.meta.url), { cache: "no-cache" });
  await init({ module_or_path: binary });
  if (canvas) canvas.focus({ preventScroll: true });
})();
