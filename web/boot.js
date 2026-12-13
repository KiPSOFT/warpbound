import init from "./warpbound.js";

function showStatus(message, showLinks = false) {
  let status = document.getElementById("loading");
  if (!status) {
    status = document.createElement("div");
    status.id = "loading";
    document.body.append(status);
  }
  status.textContent = String(message);
  if (showLinks) {
    const links = document.createElement("div");
    links.style.marginTop = "10px";
    const gh = document.createElement("a");
    gh.href = "https://github.com/KiPSOFT/warpbound/releases";
    gh.target = "_blank";
    gh.rel = "noopener";
    gh.textContent = "Masaüstü Sürümleri (macOS / Windows / Linux) ↗";
    links.append(gh);
    status.append(links);
  }
}

window.addEventListener("error", (event) => showStatus(event.message || "Beklenmeyen hata", true));
window.addEventListener("unhandledrejection", (event) => showStatus(event.reason || "Beklenmeyen hata", true));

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
    showStatus("WebGPU veya WebGL2 kullanılamıyor. Güncel bir tarayıcı kullanın veya masaüstü uygulamasını indirin.", true);
    return;
  }
  await init();
  const canvas = document.getElementById("game");
  if (canvas) canvas.focus();
})();
