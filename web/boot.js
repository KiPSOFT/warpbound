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
  if (!navigator.gpu || !(await navigator.gpu.requestAdapter())) {
    showStatus("WebGPU kullanılamıyor. Donanım hızlandırması açık Chrome/Edge/Safari kullanın veya masaüstü uygulamasını indirin.", true);
    return;
  }
  await init();
  const loading = document.getElementById("loading");
  if (loading) loading.remove();
  const canvas = document.getElementById("game");
  if (canvas) canvas.focus();
})();
