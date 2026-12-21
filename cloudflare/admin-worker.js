// Isolated UNIVERSEA Admin Console Worker
// Runs on its own dedicated domain (universea-council.<account>.workers.dev),
// completely separated from the public game domain, sharing warpbound-db (D1).
// Serves HTML + external /admin.js (zero inline scripts — strict CSP safe!).

import { readPilotPresence, PRESENCE_PERIODS } from "./pilot-presence.js";
import { BASE_WORLD } from "./world-data.js";
import { previewPilotAction, previewPilotEmail, queuePilotAction, queuePilotEmailTest, readPilotEmailAdmin } from "./pilot-email.js";
import {
  getUniverseaConfig,
  setUniverseaConfig,
  loadDynamicUniverse,
  generateAutonomousMissions,
  generateUniverseaAnnouncement,
  handleFrontierDiscovery,
  runUniverseaDirectorCycle,
  applyProposal,
  getUniverseaChatHistory,
  clearUniverseaChatHistory,
  chatWithUniversea,
} from "./universea.js";

const nowUnix = () => Math.floor(Date.now() / 1000);

const SEC_HEADERS = {
  "X-Frame-Options": "DENY",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "no-referrer",
  "Content-Security-Policy": "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self';",
};

function jsonResp(obj, status = 200) {
  return new Response(JSON.stringify(obj), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", ...SEC_HEADERS },
  });
}

// Treat the mail service response as private and explicitly project its fields.
const mailCount = value => Math.max(0, Math.floor(Number(value) || 0));
const mailText = (value, n) => typeof value === "string" ? value.slice(0, n) : "";
const knownMailErrors = new Set([
  "provider_timeout", "provider_error", "provider_unavailable", "provider_rejected",
  "rate_limited", "configuration_missing", "invalid_recipient", "recipient_unverified",
  "expired", "superseded", "not_subscribed", "disabled",
]);
function mailError(value) {
  if (!value) return "";
  const key = String(value);
  if (knownMailErrors.has(key) || /^(?:http_|provider_http_)[45][0-9]{2}$/.test(key)) return key;
  return "withheld";
}
function publicMailStatus(result) {
  const stats = result?.stats || {};
  const light = value => value === true ? true : value === false ? false : null;
  return {
    enabled: light(result?.enabled),
    newsletter_enabled: light(result?.newsletter_enabled),
    test_configured: light(result?.test_configured),
    stats: Object.fromEntries(["verified", "subscribed", "queued", "sent", "failed"].map(k => [k, mailCount(stats[k])])),
    pilots: (Array.isArray(result?.pilots) ? result.pilots : []).slice(0, 50).map(p => ({
      pilot_name: mailText(p?.pilot_name, 80),
      email: mailText(p?.email, 254),
      verified: Boolean(p?.verified),
      subscribed: Boolean(p?.subscribed),
      locale: p?.locale === "en" ? "en" : "tr",
    })),
    deliveries: (Array.isArray(result?.deliveries) ? result.deliveries : []).slice(0, 50).map(d => ({
      kind: ["welcome","verified","newsletter","verification","reset"].includes(d?.kind) ? d.kind : "unknown",
      is_test: Boolean(d?.is_test),
      pilot_name: d?.is_test ? (d?.pilot_name === "KiPSOFT" ? "KiPSOFT" : "") : mailText(d?.pilot_name, 80),
      status: ["queued","pending","processing","sending","retry","sent","failed","skipped","cancelled"].includes(d?.status) ? d.status : "unknown",
      created_unix: mailCount(d?.created_unix),
      sent_unix: mailCount(d?.sent_unix),
      attempts: mailCount(d?.attempts),
      error: mailError(d?.error),
    })),
  };
}

function privateResponse(body, status = 200) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": "private, no-store", ...SEC_HEADERS },
  });
}

const ADMIN_HTML = `<!DOCTYPE html>
<html lang="tr">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>UNIVERSEA — Galaktik Konsey Konsolu</title>
  <style>
    :root {
      --bg: #070b14; --panel: #0e1626; --panel-2: #131e33; --border: #243656;
      --cyan: #4fd1c5; --amber: #f2a649; --purple: #b794f4; --green: #48bb78;
      --red: #f56565; --text: #e2ecf8; --muted: #8ea3c2;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: radial-gradient(circle at top right, #111f38 0%, var(--bg) 55%);
      color: var(--text); min-height: 100vh;
    }
    header {
      display: flex; align-items: center; justify-content: space-between;
      padding: 16px 24px; background: rgba(14, 22, 38, 0.92);
      border-bottom: 1px solid var(--border); position: sticky; top: 0; z-index: 10;
      backdrop-filter: blur(8px);
    }
    .brand { display: flex; align-items: center; gap: 12px; }
    .brand h1 { margin: 0; font-size: 19px; letter-spacing: 1.5px; color: var(--cyan); }
    .brand span { font-size: 12px; color: var(--muted); }
    .pill {
      display: inline-flex; align-items: center; gap: 6px; padding: 4px 10px;
      border-radius: 999px; font-size: 12px; font-weight: 600;
      background: #16233b; border: 1px solid var(--border); color: var(--muted);
    }
    .pill.ok { color: var(--green); border-color: rgba(72,187,120,0.4); }
    .pill.warn { color: var(--amber); border-color: rgba(242,166,73,0.4); }
    .container { max-width: 1220px; margin: 24px auto; padding: 0 20px 60px; }
    .login-box {
      max-width: 440px; margin: 90px auto; padding: 28px;
      background: var(--panel); border: 1px solid var(--border); border-radius: 14px;
      box-shadow: 0 18px 50px rgba(0,0,0,0.5);
    }
    .login-box h2 { margin: 0 0 8px; color: var(--cyan); }
    .login-box p { margin: 0 0 18px; color: var(--muted); font-size: 13px; line-height: 1.5; }
    input, textarea, select {
      width: 100%; background: #09101d; color: var(--text);
      border: 1px solid var(--border); border-radius: 8px;
      padding: 10px 12px; font-size: 14px; font-family: inherit;
    }
    textarea { min-height: 170px; resize: vertical; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12.5px; line-height: 1.45; }
    button {
      cursor: pointer; border: 1px solid var(--border); border-radius: 8px;
      padding: 9px 14px; font-weight: 600; font-size: 13px; color: var(--text);
      background: #182640; transition: all 0.15s;
    }
    button:hover:not(:disabled) { filter: brightness(1.15); }
    button:disabled { opacity: 0.45; cursor: not-allowed; }
    .btn-primary { background: linear-gradient(135deg, #2b7a78, #319795); border-color: var(--cyan); color: #fff; }
    .btn-amber { background: linear-gradient(135deg, #b7791f, #d69e2e); border-color: var(--amber); color: #09101d; }
    .btn-purple { background: linear-gradient(135deg, #553c9a, #6b46c1); border-color: var(--purple); color: #fff; }
    .btn-approve { background: #22543d; border-color: var(--green); color: #c6f6d5; }
    .btn-reject { background: #742a2a; border-color: var(--red); color: #fed7d7; }
    .grid-stats { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: 12px; margin-bottom: 20px; }
    .stat-card { background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 14px 16px; }
    .stat-card .lbl { font-size: 11px; text-transform: uppercase; letter-spacing: 0.8px; color: var(--muted); }
    .stat-card .val { font-size: 24px; font-weight: 700; margin-top: 4px; color: var(--cyan); }
    .presence-controls { display:flex; flex-wrap:wrap; align-items:center; gap:10px; margin-bottom:12px; }
    .presence-controls select { width:auto; }
    .presence-chart[hidden] { display:none; }
    .presence-chart { display:block; width:100%; height:auto; min-height:160px; margin:10px 0; }
    .presence-readings { display:grid; gap:4px; margin:6px 0; }
    .presence-table { max-height:260px; overflow:auto; }
    .presence-table table { width:100%; border-collapse:collapse; }
    .presence-table td, .presence-table th { padding:6px 8px; text-align:left; border-bottom:1px solid var(--border); }
    .toolbar { display: flex; flex-wrap: wrap; gap: 10px; margin-bottom: 22px; }
    .section { background: var(--panel); border: 1px solid var(--border); border-radius: 14px; padding: 18px 20px; margin-bottom: 20px; }
    .section h2 { margin: 0 0 14px; font-size: 16px; color: var(--amber); display: flex; align-items: center; justify-content: space-between; }
    .prop-card { background: var(--panel-2); border: 1px solid var(--border); border-radius: 12px; padding: 16px; margin-bottom: 12px; }
    .prop-card.pending { border-left: 4px solid var(--amber); }
    .prop-card.approved { border-left: 4px solid var(--green); opacity: 0.78; }
    .prop-card.rejected { border-left: 4px solid var(--red); opacity: 0.65; }
    .prop-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin-bottom: 8px; }
    .badge { display: inline-block; padding: 3px 8px; border-radius: 6px; font-size: 11px; font-weight: 700; text-transform: uppercase; }
    .badge.new_system { background: rgba(183,148,244,0.2); color: var(--purple); border: 1px solid rgba(183,148,244,0.4); }
    .badge.galactic_event { background: rgba(242,166,73,0.2); color: var(--amber); border: 1px solid rgba(242,166,73,0.4); }
    .badge.economy_balance { background: rgba(79,209,197,0.2); color: var(--cyan); border: 1px solid rgba(79,209,197,0.4); }
    .badge.new_station { background: rgba(72,187,120,0.2); color: var(--green); border: 1px solid rgba(72,187,120,0.4); }
    .prop-title { font-size: 16px; font-weight: 700; }
    .prop-summary { font-size: 13.5px; color: var(--text); margin: 6px 0; line-height: 1.45; }
    .prop-reason { font-size: 12.5px; color: var(--muted); margin: 4px 0 10px; }
    details summary { cursor: pointer; font-size: 12px; color: var(--cyan); margin-bottom: 8px; }
    pre { background: #070c16; border: 1px solid #1e2d48; border-radius: 8px; padding: 10px; font-size: 11.5px; overflow-x: auto; color: #a7c5eb; margin: 6px 0 10px; }
    .prop-actions { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-top: 10px; }
    .form-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; }
    @media (max-width: 760px) { .form-grid { grid-template-columns: 1fr; } }
    label { display: block; font-size: 12px; color: var(--muted); margin-bottom: 5px; font-weight: 600; }
    .toast { position: fixed; bottom: 22px; right: 22px; background: #13253e; border: 1px solid var(--cyan); color: #fff; padding: 12px 18px; border-radius: 10px; font-size: 13.5px; box-shadow: 0 10px 30px rgba(0,0,0,0.5); display: none; z-index: 99; max-width: 420px; }
    .toast.err { border-color: var(--red); background: #2f1419; }
    .hidden { display: none !important; }
    .log-row { font-size: 12px; padding: 7px 0; border-bottom: 1px solid #1b2a44; display: flex; justify-content: space-between; gap: 12px; }
    .log-row:last-child { border-bottom: none; }
    .muted { color: var(--muted); }
    .mail-table-wrap { overflow-x: auto; margin: 8px 0 16px; }
    .mail-table { width: 100%; border-collapse: collapse; font-size: 12px; }
    .mail-table th, .mail-table td { padding: 8px 10px; border-bottom: 1px solid var(--border); text-align: left; white-space: nowrap; }
    .mail-table th { color: var(--muted); font-weight: 650; }
    [hidden] { display: none !important; }
    .admin-tabs { display: flex; flex-wrap: wrap; gap: 8px; margin: 0 0 16px; }
    .admin-tabs [aria-selected="true"] { border-color: var(--cyan); color: var(--cyan); }
    .admin-tabs button:focus-visible, [role="tabpanel"]:focus-visible { outline: 2px solid var(--cyan); outline-offset: 2px; }
    .pilot-actions { display: grid; gap: 6px; min-width: 180px; }
    .pilot-actions small { display:block; }
    .mail-flags { display: flex; flex-wrap: wrap; gap: 8px; margin: 10px 0; }
    .chat-box { display: flex; flex-direction: column; gap: 12px; }
    .chat-chips { display: flex; flex-wrap: wrap; gap: 8px; }
    .chat-chip { font-size: 12px; padding: 5px 10px; border-radius: 999px; background: #13223a; border: 1px solid var(--border); color: var(--cyan); cursor: pointer; }
    .chat-chip:hover { background: #1b2f50; }
    .chat-messages {
      background: #080f1d; border: 1px solid #1d2d4a; border-radius: 10px;
      padding: 14px; min-height: 220px; max-height: 440px; overflow-y: auto;
      display: flex; flex-direction: column; gap: 10px;
    }
    .chat-msg { max-width: 84%; padding: 10px 14px; border-radius: 12px; font-size: 13.5px; line-height: 1.5; white-space: pre-wrap; word-break: break-word; }
    .chat-msg.user { align-self: flex-end; background: #153447; border: 1px solid rgba(79,209,197,0.4); color: #e6fffa; }
    .chat-msg.assistant { align-self: flex-start; background: #151e34; border: 1px solid rgba(183,148,244,0.35); color: var(--text); }
    .chat-msg.thinking { opacity: 0.75; font-style: italic; color: var(--purple); }
    .chat-meta { font-size: 11px; color: var(--muted); margin-bottom: 4px; display: flex; gap: 8px; justify-content: space-between; }
    .chat-input-row { display: flex; gap: 10px; align-items: flex-end; }
    .chat-input-row textarea { min-height: 52px; max-height: 140px; font-family: inherit; font-size: 13.5px; flex: 1; }
  </style>
</head>
<body>
  <header>
    <div class="brand">
      <h1>🌌 UNIVERSEA</h1>
      <span>WARPBOUND İzole Galaktik Konsey Konsolu</span>
    </div>
    <div style="display:flex; gap:10px; align-items:center;">
      <span id="openrouter-pill" class="pill">OpenRouter: —</span>
      <a href="https://warpbound.newkipsoftware.workers.dev" target="_blank" rel="noopener" style="color:var(--cyan); text-decoration:none; font-size:13px; font-weight:600;">Oyunu Aç ↗</a>
      <button id="btn-logout" class="hidden" style="padding:6px 10px; font-size:12px;">Çıkış</button>
    </div>
  </header>

  <div id="login-view" class="login-box">
    <h2>Galaktik Konsey Girişi</h2>
    <p>Bu konsol oyundan tamamen ayrı bir Worker üzerinde çalışır. Erişim için <code>ADMIN_KEY</code> anahtarını girin.</p>
    <label for="admin-key-input">Admin Anahtarı</label>
    <input id="admin-key-input" type="password" placeholder="ADMIN_KEY..." autocomplete="off" />
    <div style="margin-top:14px;">
      <button id="btn-login" class="btn-primary" style="width:100%;">Giriş Yap</button>
    </div>
    <p id="login-err" style="color:var(--red); margin-top:12px; margin-bottom:0;"></p>
  </div>

  <div id="main-view" class="container hidden">
    <div class="admin-tabs" role="tablist" aria-label="Yönetim bölümleri">
      <button type="button" role="tab" id="tab-overview" aria-controls="panel-overview" aria-selected="true" tabindex="0">Genel Bakış</button>
      <button type="button" role="tab" id="tab-chat" aria-controls="panel-chat" aria-selected="false" tabindex="-1">Sohbet</button>
      <button type="button" role="tab" id="tab-proposals" aria-controls="panel-proposals" aria-selected="false" tabindex="-1">Öneriler</button>
      <button type="button" role="tab" id="tab-systems" aria-controls="panel-systems" aria-selected="false" tabindex="-1">Yıldız Sistemleri</button>
      <button type="button" role="tab" id="tab-email" aria-controls="panel-email" aria-selected="false" tabindex="-1">E-postalar</button>
      <button type="button" role="tab" id="tab-settings" aria-controls="panel-settings" aria-selected="false" tabindex="-1">Ayarlar</button>
      <button type="button" role="tab" id="tab-logs" aria-controls="panel-logs" aria-selected="false" tabindex="-1">Çağrı Geçmişi</button>
    </div>
    <div id="panel-overview" role="tabpanel" aria-labelledby="tab-overview" tabindex="0">
    <div class="grid-stats">
      <div class="stat-card"><div class="lbl">Kayıtlı Pilot</div><div class="val" id="st-pilots">0</div></div>
      <div class="stat-card"><div class="lbl">Ort. Bakiye (GPL)</div><div class="val" id="st-credits">0</div></div>
      <div class="stat-card"><div class="lbl">Toplam Sistem</div><div class="val" id="st-systems">4</div></div>
      <div class="stat-card"><div class="lbl">Universea Sistemleri</div><div class="val" id="st-dyn-sys">0</div></div>
      <div class="stat-card"><div class="lbl">Pano Görevleri</div><div class="val" id="st-missions">0</div></div>
      <div class="stat-card"><div class="lbl">Bekleyen Onay</div><div class="val" id="st-pending" style="color:var(--amber);">0</div></div>
    </div>

    <section class="section" aria-labelledby="presence-title">
      <h2 id="presence-title">Çevrimiçi pilotlar</h2>
      <div class="presence-controls">
        <label for="presence-period">Zaman aralığı</label>
        <select id="presence-period">
          <option value="24h">Son 24 saat</option>
          <option value="7d">Son 7 gün</option>
          <option value="30d">Son 30 gün</option>
        </select>
        <button type="button" id="btn-presence-refresh">↻ Yenile</button>
      </div>
      <div class="presence-readings">
        <strong id="presence-current">Anlık sayı: —</strong>
        <span id="presence-peak" class="muted"></span>
        <span id="presence-status" class="muted" role="status"></span>
      </div>
      <svg id="presence-chart" hidden class="presence-chart" viewBox="0 0 640 230" role="img"
        aria-label="Zaman içinde çevrimiçi kayıtlı pilot ve misafir sayıları"></svg>
      <p class="muted">Ölçüm 5 dakikada bir alınır. Daha geniş aralıklarda her dilimin ölçülen en yüksek sayısı gösterilir. Boşluk veri olmadığını, sıfır ise o anda kimsenin çevrimiçi olmadığını gösterir.</p>
      <details id="presence-data" hidden><summary>Ölçüm tablosu (Türkiye saati)</summary>
        <div class="presence-table"><table><thead><tr><th>Zaman</th><th>Kayıtlı</th><th>Misafir</th><th>Ölçüm</th></tr></thead>
        <tbody id="presence-table"></tbody></table></div>
      </details>
    </section>

    <div class="toolbar">
      <button class="btn-primary" id="btn-run-director">🌌 Evreni Analiz Et &amp; Öneri Üret</button>
      <button class="btn-amber" id="btn-run-missions">📦 Otonom Görev Üret (3 Görev)</button>
      <button class="btn-purple" id="btn-run-discovery">🔭 Sınır Keşfi Simüle Et (Taslak Sistem)</button>
      <button class="btn-primary" id="btn-run-news">📰 Universea Duyurusu Üret</button>
      <button id="btn-refresh">↻ Yenile</button>
    </div>

    <div class="section">
      <h2>📢 Hızlı Sistem Duyurusu Yayınla (Galaktik Pano)</h2>
      <div style="display:flex; gap:10px; flex-wrap:wrap;">
        <input id="sys-notice-input" type="text" placeholder="Örn: Bakım tamamlandı, yeni filo dengeleme yaması yayında!" style="flex:1; min-width:260px;" />
        <button class="btn-amber" id="btn-post-sys-notice">Yayınla</button>
      </div>
    </div>

    </div>

    <div id="panel-chat" role="tabpanel" aria-labelledby="tab-chat" tabindex="0" hidden>
    <div class="section">
      <h2>
        <span>💬 Universea ile Sohbet (Canlı Galaksi Hafızalı)</span>
        <button id="btn-chat-clear" style="padding:5px 10px; font-size:12px;">🗑️ Sohbeti Temizle</button>
      </h2>
      <div class="chat-box">
        <div class="chat-chips">
          <button type="button" class="chat-chip" data-chat-prompt="Galaksinin şu anki durumu nedir? Pilotlar, ekonomi ve sistemler hakkında kısa özet ver.">Galaksi özeti</button>
          <button type="button" class="chat-chip" data-chat-prompt="Pilotların motivasyonunu yüksek tutmak için sıradaki galaktik olay veya tehlike ne olmalı?">Sıradaki olay fikri</button>
          <button type="button" class="chat-chip" data-chat-prompt="Mevcut ticaret fiyatları, görev ödülleri ve yakıt/tamir dengesi nasıl görünüyor?">Ekonomi dengesi</button>
        </div>
        <div id="chat-messages" class="chat-messages">
          <div class="muted">Universea ile sohbet başlatmak için aşağıya bir mesaj yazın.</div>
        </div>
        <div class="chat-input-row">
          <textarea id="chat-input" placeholder="Universea'ya yazın... (Gönder: Enter · Yeni satır: Shift+Enter)"></textarea>
          <button class="btn-purple" id="btn-chat-send" style="height:52px; min-width:110px;">Gönder ↗</button>
        </div>
      </div>
    </div>

    </div>

    <div id="panel-proposals" role="tabpanel" aria-labelledby="tab-proposals" tabindex="0" hidden>
    <div class="section">
      <h2>
        <span>📋 Admin Onay Kuyruğu (Universea Önerileri)</span>
        <span id="active-event-badge" class="pill">Aktif Olay: Yok</span>
      </h2>
      <div id="proposals-list"></div>
    </div>

    </div>

    <div id="panel-systems" role="tabpanel" aria-labelledby="tab-systems" tabindex="0" hidden>
    <div class="section">
      <h2>🪐 Universea Tarafından Açılan Yıldız Sistemleri</h2>
      <div id="dyn-systems-list"></div>
    </div>

    </div>

    <div id="panel-email" role="tabpanel" aria-labelledby="tab-email" tabindex="0" hidden>
    <section class="section" aria-labelledby="pilot-email-title">
      <h2 id="pilot-email-title">✉️ Pilot E-postaları</h2>
        <button type="button" id="btn-refresh-email">↻ E-posta durumunu yenile</button>
        <div id="pilot-email-status" class="muted" role="status"></div>
        <section id="pilot-email-action" class="section" hidden aria-labelledby="pilot-email-action-title">
          <h3 id="pilot-email-action-title" tabindex="-1">E-posta önizlemesi</h3>
          <p id="pilot-email-action-context"></p>
          <label for="pilot-email-action-locale">E-posta dili</label>
          <select id="pilot-email-action-locale">
            <option value="tr">Türkçe</option><option value="en">İngilizce</option>
          </select>
          <p id="pilot-email-action-status" class="muted" role="status"></p>
          <div id="pilot-action-preview" hidden>
            <p><strong>Konu:</strong> <span id="pilot-action-subject"></span></p>
            <pre id="pilot-action-text" style="white-space:pre-wrap;overflow-wrap:anywhere"></pre>
          </div>
          <button type="button" id="btn-pilot-action-send" class="btn-primary" disabled>E-postayı gönder</button>
          <button type="button" id="btn-pilot-action-cancel">Kapat</button>
        </section>
        <div id="pilot-email-results"></div>
    </section>
    </div>

    <div id="panel-settings" role="tabpanel" aria-labelledby="tab-settings" tabindex="0" hidden>
    <div class="section">
      <h2>⚙️ Universea OpenRouter Model &amp; Prompt Ayarları</h2>
      <div class="form-grid" style="margin-bottom:14px;">
        <div>
          <label for="cfg-model">OpenRouter Model ID</label>
          <input id="cfg-model" type="text" placeholder="google/gemini-2.5-flash" />
          <div class="muted" style="font-size:11.5px; margin-top:4px;">
            Örnekler: <code>google/gemini-2.5-flash</code>, <code>anthropic/claude-3.5-sonnet</code>, <code>openai/gpt-4o-mini</code>, <code>deepseek/deepseek-chat-v3-0324</code>
          </div>
        </div>
        <div class="form-grid">
          <div>
            <label for="cfg-limit">Günlük Yeni Sistem Limiti</label>
            <input id="cfg-limit" type="number" min="1" max="20" value="2" />
          </div>
          <div>
            <label for="cfg-auto">Yeni Sistem Onay Modu</label>
            <select id="cfg-auto">
              <option value="0">Admin Onayı Gerekli (Önerilen)</option>
              <option value="1">Keşfedilince Otomatik Aç</option>
            </select>
          </div>
        </div>
      </div>
      <div style="margin-bottom:12px;">
        <label for="cfg-prompt">Universea System Prompt</label>
        <textarea id="cfg-prompt"></textarea>
      </div>
      <button class="btn-primary" id="btn-save-cfg">💾 Ayarları Kaydet</button>
    </div>

    </div>

    <div id="panel-logs" role="tabpanel" aria-labelledby="tab-logs" tabindex="0" hidden>
    <div class="section">
      <h2>🧾 Universea Çağrı Geçmişi (OpenRouter Logları)</h2>
      <div id="logs-list"></div>
    </div>
    </div>
  </div>

  <div id="toast" class="toast"></div>
  <script src="/admin.js"></script>
</body>
</html>`;

const ADMIN_JS = `(() => {
  const KEY_STORAGE = "universea_council_key";
  let adminKey = sessionStorage.getItem(KEY_STORAGE) || "";

  const $ = (id) => document.getElementById(id);
  function toast(msg, err = false) {
    const el = $("toast");
    el.textContent = msg;
    el.className = "toast" + (err ? " err" : "");
    el.style.display = "block";
    clearTimeout(toast._t);
    toast._t = setTimeout(() => { el.style.display = "none"; }, 4200);
  }

  async function api(path, opts = {}) {
    const res = await fetch(path, {
      ...opts,
      headers: {
        "Content-Type": "application/json",
        "X-Admin-Key": adminKey,
        ...(opts.headers || {}),
      },
    });
    const data = await res.json().catch(() => ({ ok: false, error: "HTTP " + res.status }));
    if (!res.ok) throw new Error(data.error || ("HTTP " + res.status));
    return data;
  }

  function esc(s) {
    return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }
  function fmtTime(unix) {
    if (!unix) return "—";
    return new Date(unix * 1000).toLocaleString("tr-TR");
  }

  const KIND_LABELS = {
    new_system: "Yeni Yıldız Sistemi",
    galactic_event: "Galaktik Olay",
    economy_balance: "Ekonomi & Denge",
    new_station: "Yeni İstasyon",
  };

  const EMAIL_KINDS = {
    welcome: "Hoş geldin ve doğrulama bağlantısı", verification: "Doğrulama bağlantısı",
    verified: "Adres doğrulandı", reset: "Şifre sıfırlama", newsletter: "Haftalık bülten",
  };
  const EMAIL_STATES = {
    queued: "Kuyrukta", pending: "Bekliyor", sending: "İşleniyor", processing: "İşleniyor",
    retry: "Yeniden denenecek", sent: "Sağlayıcı kabul etti", failed: "Başarısız",
    skipped: "Atlandı", cancelled: "İptal edildi",
  };
  const EMAIL_ERRORS = {
    provider_timeout:"Sağlayıcı zaman aşımı", provider_error:"Sağlayıcı hatası",
    provider_unavailable:"Sağlayıcıya ulaşılamadı", provider_rejected:"Sağlayıcı reddetti",
    rate_limited:"Gönderim sınırına ulaşıldı", configuration_missing:"Yapılandırma eksik",
    invalid_recipient:"Alıcı adresi geçersiz", recipient_unverified:"Adres doğrulanmamış",
    expired:"Süresi doldu", superseded:"Yerine yeni kayıt oluşturuldu",
    not_subscribed:"Bülten aboneliği yok", disabled:"Gönderim kapalı",
    withheld:"Güvenlik nedeniyle hata ayrıntısı gösterilmiyor",
  };
  function mailTable(labels, cells, empty, actions = null) {
    if (cells.length === 0) return '<p class="muted">' + esc(empty) + '</p>';
    return '<div class="mail-table-wrap"><table class="mail-table"><thead><tr>' +
      labels.map(label => '<th scope="col">' + esc(label) + '</th>').join("") +
      '</tr></thead><tbody>' +
      cells.map((row, i) => '<tr>' + row.map(cell => '<td>' + esc(cell) + '</td>').join("") +
        (actions ? '<td>' + actions(i) + '</td>' : '') + '</tr>').join("") +
      '</tbody></table></div>';
  }

  const PILOT_ACTION_LABELS = {
    welcome: "Doğrulamayı tekrar gönder", reset: "Şifre sıfırlama bağlantısı gönder",
    newsletter: "Haftalık bülteni tekrar gönder",
  };
  const TEST_ACTION_LABELS = {
    welcome: "Test doğrulama e-postası gönder", reset: "Test şifre sıfırlama e-postası gönder",
    newsletter: "Test bülteni gönder",
  };

  function pilotActionButtons(pilot, index, data) {
    function buttons(labels, test) {
      return Object.entries(labels).map(([kind, label]) => {
        const reason = !pilot.email ? "Kayıtlı e-posta adresi yok." :
          !test && kind === "welcome" && pilot.verified ? "Adres zaten doğrulanmış." :
          kind !== "welcome" && !pilot.verified ? "Önce adres doğrulanmalı." :
          test && data.test_configured !== true ? "Test gönderimi açık değil." :
          !test && kind === "newsletter" && !pilot.subscribed ? "Bülten aboneliği yok." :
          !test && kind === "newsletter" && data.newsletter_enabled !== true ? "Bülten gönderimi açık değil." :
          !test && kind !== "newsletter" && data.enabled !== true ? "Hesap e-postaları açık değil." : "";
        return '<div><button type="button" data-pilot-action="' + kind + '" data-pilot-index="' + index +
          '" data-pilot-test="' + (test ? 'true' : 'false') + '"' +
          (reason ? ' disabled' : '') + '>' + esc(label) + '</button>' +
          (reason ? '<small class="muted">' + esc(reason) + '</small>' : '') + '</div>';
      }).join("");
    }
    const tests = pilot.pilot_name === "KiPSOFT" ?
      '<strong>KiPSOFT testleri</strong>' + buttons(TEST_ACTION_LABELS, true) : '';
    return '<div class="pilot-actions">' + buttons(PILOT_ACTION_LABELS, false) + tests + '</div>';
  }

  let visiblePilots = [];
  function renderPilotEmail(data) {
    visiblePilots = data.pilots || [];
    const stats = data.stats || {};
    const summary = [
      ["Adresi doğrulanmış", stats.verified], ["Bültene abone", stats.subscribed],
      ["Kuyrukta", stats.queued], ["Sağlayıcı kabul etti", stats.sent], ["Başarısız", stats.failed],
    ];
    const badge = (name, value) => '<span class="pill ' + (value === true ? 'ok' : 'warn') + '">' +
      esc(name) + ': ' + (value === true ? 'Açık' : value === false ? 'Kapalı' : 'Bilinmiyor') + '</span>';
    $("pilot-email-results").innerHTML = '<div class="mail-flags">' +
      badge("Hesap e-postaları", data.enabled) + badge("Haftalık bülten", data.newsletter_enabled) +
      badge("Test gönderimi", data.test_configured) + '</div>' +
      '<div class="grid-stats">' + summary.map(([label,n]) => '<div class="stat-card"><div class="lbl">' +
        esc(label) + '</div><div class="val">' + esc(n ?? "—") + '</div></div>').join("") + '</div>' +
      '<p class="muted">Sağlayıcının kabulü, iletinin gelen kutusuna ulaştığı anlamına gelmez.</p>' +
      '<h3>Son pilot kayıtları</h3>' +
      mailTable(["Pilot","E-posta","Adres doğrulama","Bülten","Dil","İşlemler"], (data.pilots || []).map(p => [
        p.pilot_name, p.email, p.verified ? "Doğrulandı" : "Doğrulanmadı",
        p.subscribed ? "Abone" : "Abone değil", p.locale === "en" ? "İngilizce" : "Türkçe",
      ]), "Henüz pilot kaydı yok.", i => pilotActionButtons(visiblePilots[i], i, data)) +
      '<h3>Son gönderim kayıtları</h3>' +
      mailTable(["Tür","Pilot","Durum","Oluşturulma","Kabul zamanı","Deneme","Hata"], (data.deliveries || []).map(d => [
        (d.is_test ? "Test · " : "") + (EMAIL_KINDS[d.kind] || "Bilinmiyor"),
        d.is_test ? (d.pilot_name || "Yapılandırılmış test adresi") : d.pilot_name, EMAIL_STATES[d.status] || "Bilinmiyor",
        fmtTime(d.created_unix), fmtTime(d.sent_unix), d.attempts,
        EMAIL_ERRORS[d.error] || (d.error ? d.error.replace(/^(?:provider_)?http_/, "Sağlayıcı HTTP ") : "—"),
      ]), "Henüz gönderim kaydı yok.");
  }

  async function loadPilotEmail() {
    const status = $("pilot-email-status");
    const button = $("btn-refresh-email");
    if (button.disabled) return;
    button.disabled = true;
    status.textContent = "E-posta kayıtları yükleniyor…";
    try {
      const data = await api("/api/pilot-email", { cache: "no-store" });
      if (!$("panel-email").hidden) renderPilotEmail(data);
      status.textContent = "";
    } catch {
      $("pilot-email-results").replaceChildren();
      status.textContent = "E-posta kayıtları alınamadı. Yeniden deneyin.";
    } finally {
      button.disabled = false;
    }
  }

  let actionVersion = 0;
  let selectedAction = null;
  let reviewedAction = null;

  function clearPilotActionPreview() {
    actionVersion++;
    reviewedAction = null;
    $("btn-pilot-action-send").disabled = true;
    $("pilot-action-preview").hidden = true;
    $("pilot-action-subject").textContent = "";
    $("pilot-action-text").textContent = "";
    $("pilot-email-action-status").textContent = "";
  }

  function selectPilotAction(pilot, kind, test = false) {
    clearPilotActionPreview();
    selectedAction = { pilot_name: pilot.pilot_name, kind, test };
    $("pilot-email-action").hidden = false;
    $("pilot-email-action-locale").value = pilot.locale === "en" ? "en" : "tr";
    $("pilot-email-action-context").textContent =
      pilot.pilot_name + " (" + pilot.email + ") · " +
      (test ? TEST_ACTION_LABELS[kind] : PILOT_ACTION_LABELS[kind]);
    $("pilot-email-action-title").focus();
    void previewSelectedPilotAction();
  }

  async function previewSelectedPilotAction() {
    if (!selectedAction) return;
    clearPilotActionPreview();
    const version = actionVersion;
    const choice = { ...selectedAction, locale: $("pilot-email-action-locale").value };
    const status = $("pilot-email-action-status");
    status.textContent = "Önizleme hazırlanıyor…";
    try {
      const result = await api("/api/pilot-email/action/preview", {
        method: "POST", body: JSON.stringify(choice), cache: "no-store",
      });
      if (version !== actionVersion) return;
      $("pilot-action-subject").textContent = result.subject;
      $("pilot-action-text").textContent = result.text;
      $("pilot-action-preview").hidden = false;
      reviewedAction = choice;
      $("btn-pilot-action-send").disabled = false;
      status.textContent = "Henüz gönderilmedi. Gerçek bağlantı yalnızca alıcıya gönderilir.";
    } catch (err) {
      if (version === actionVersion) status.textContent = err.message || "Önizleme hazırlanamadı.";
    }
  }

  async function queueSelectedPilotAction() {
    if (!reviewedAction || $("btn-pilot-action-send").disabled) return;
    const choice = reviewedAction;
    const version = actionVersion;
    const status = $("pilot-email-action-status");
    reviewedAction = null;
    $("btn-pilot-action-send").disabled = true;
    status.textContent = "Gönderim isteği işleniyor…";
    try {
      await api("/api/pilot-email/action", { method: "POST", body: JSON.stringify(choice) });
      if (version === actionVersion) status.textContent = "Kuyruğa alındı. Son gönderim kayıtlarından takip edebilirsin.";
      if (!$("panel-email").hidden) void loadPilotEmail();
    } catch (err) {
      if (version === actionVersion) status.textContent = err.message || "Gönderim kuyruğa alınamadı.";
    }
  }

  let presenceRequest = 0;
  const presenceDate = new Intl.DateTimeFormat("tr-TR", {
    timeZone:"Europe/Istanbul", day:"2-digit", month:"2-digit", hour:"2-digit", minute:"2-digit",
  });
  function renderPresence(data) {
    const chart = $("presence-chart");
    const rows = $("presence-table");
    chart.replaceChildren();
    rows.replaceChildren();
    const points = data.points;
    const measured = points.filter(p => p.samples > 0);
    const maxPilot = measured.length ? Math.max(...measured.map(p => p.pilots)) : 0;
    const maxGuest = measured.length ? Math.max(...measured.map(p => p.guests)) : 0;
    $("presence-current").textContent = "Şimdi: " + data.current.pilots + " kayıtlı · " + data.current.guests + " misafir";
    $("presence-peak").textContent = measured.length ? "Ölçülen zirve: " + maxPilot + " kayıtlı · " + maxGuest + " misafir" : "";
    $("presence-status").textContent = measured.length
      ? "Son ölçüm: " + presenceDate.format(data.latest_sample_unix * 1000) + " (TSİ)"
      : "Henüz geçmiş ölçüm yok. Grafik ilk 5 dakikalık ölçümden sonra dolmaya başlar.";
    if (measured.length) chart.removeAttribute("hidden");
    else chart.setAttribute("hidden", "");
    $("presence-data").hidden = !measured.length;
    if (!measured.length) return;

    const left=44, right=596, top=18, bottom=169;
    const step = Math.max(1, Math.ceil(Math.max(maxPilot,maxGuest) / 4));
    const limit = 4*step;
    const x = i => left+(right-left)*i/(points.length-1);
    const y = n => bottom-(bottom-top)*n/limit;
    function svg(name,attrs,label) {
      const el = document.createElementNS("http://www.w3.org/2000/svg",name);
      for (const [key,value] of Object.entries(attrs)) el.setAttribute(key,String(value));
      if (label !== undefined) el.textContent = label;
      chart.append(el);
      return el;
    }
    for (let n=0;n<=limit;n+=step) {
      svg("line",{x1:left,x2:right,y1:y(n),y2:y(n),stroke:"#243656"});
      svg("text",{x:left-7,y:y(n)+4,"text-anchor":"end",fill:"#8ea3c2","font-size":12},n);
    }
    for (const i of [0,Math.floor(points.length/2),points.length-1]) {
      svg("text",{x:x(i),y:192,"text-anchor":i===0?"start":i===points.length-1?"end":"middle",
        fill:"#8ea3c2","font-size":12},presenceDate.format(points[i].t * 1000));
    }
    for (const [field,color,label,dash,offset] of [
      ["pilots","#4fd1c5","Kayıtlı pilotlar","",left],
      ["guests","#b794f4","Misafirler","5 4",left+170],
    ]) {
      let path = "";
      let drawing = false;
      points.forEach((p,i) => {
        if (p[field] === null) { drawing=false; return; }
        path += (drawing ? " L " : " M ") + x(i) + " " + y(p[field]);
        if (!drawing) svg("circle",{cx:x(i),cy:y(p[field]),r:2.6,fill:color});
        drawing = true;
      });
      svg("path",{d:path,fill:"none",stroke:color,"stroke-width":2,"stroke-dasharray":dash});
      svg("line",{x1:offset,x2:offset+20,y1:217,y2:217,stroke:color,"stroke-width":2,"stroke-dasharray":dash});
      svg("text",{x:offset+26,y:221,fill:color,"font-size":13},label);
    }
    for (const p of measured.slice().reverse()) {
      const tr = document.createElement("tr");
      for (const value of [presenceDate.format(p.t*1000),p.pilots,p.guests,p.samples]) {
        const td = document.createElement("td");
        td.textContent = value;
        tr.append(td);
      }
      rows.append(tr);
    }
  }
  async function loadPresence() {
    const request = ++presenceRequest;
    const period = $("presence-period").value || "24h";
    $("presence-status").textContent = "Çevrimiçi veriler yükleniyor…";
    $("presence-current").textContent = "Anlık sayı: —";
    $("presence-peak").textContent = "";
    $("presence-chart").setAttribute("hidden", "");
    $("presence-data").hidden = true;
    try {
      const data = await api("/api/pilot-presence?period=" + period, {cache:"no-store"});
      if (request === presenceRequest) renderPresence(data);
    } catch {
      if (request === presenceRequest) $("presence-status").textContent = "Çevrimiçi veriler alınamadı. Yeniden deneyebilirsin.";
    }
  }

  async function loadOverview() {
    const d = await api("/api/overview");
    $("login-view").classList.add("hidden");
    $("main-view").classList.remove("hidden");
    $("btn-logout").classList.remove("hidden");

    const pill = $("openrouter-pill");
    if (d.has_openrouter_key) {
      pill.textContent = "OpenRouter: Aktif (" + d.config.model + ")";
      pill.className = "pill ok";
    } else {
      pill.textContent = "OpenRouter: API Key Eksik (Yedek Mod)";
      pill.className = "pill warn";
    }

    if (!$("panel-overview").hidden) void loadPresence();
    $("st-pilots").textContent = d.stats.pilots;
    $("st-credits").textContent = d.stats.avg_credits.toLocaleString("tr-TR");
    $("st-systems").textContent = d.stats.total_systems;
    $("st-dyn-sys").textContent = d.stats.dynamic_systems_count;
    $("st-missions").textContent = d.stats.board_missions;
    $("st-pending").textContent = (d.proposals || []).filter((p) => p.status === "pending").length;

    $("active-event-badge").textContent = d.config.active_event
      ? "Aktif Olay: " + d.config.active_event.title
      : "Aktif Olay: Yok";

    $("cfg-model").value = d.config.model || "";
    $("cfg-limit").value = d.config.daily_system_limit || 2;
    $("cfg-auto").value = d.config.auto_approve_systems ? "1" : "0";
    $("cfg-prompt").value = d.config.system_prompt || "";

    const pList = $("proposals-list");
    if (!d.proposals || d.proposals.length === 0) {
      pList.innerHTML = '<div class="muted">Henüz Universea önerisi yok. Yukarıdan "Evreni Analiz Et" veya "Sınır Keşfi Simüle Et" butonuna basabilirsin.</div>';
    } else {
      pList.innerHTML = d.proposals.map((p) => {
        let prettyPayload = p.payload_json;
        try { prettyPayload = JSON.stringify(JSON.parse(p.payload_json), null, 2); } catch {}
        const statusLabel = p.status === "pending" ? "⏳ Bekliyor" : p.status === "approved"
          ? (String(p.admin_note || "").startsWith("Universea otomatik:") ? "✅ Otomatik Onaylandı" : "✅ Onaylandı") : "❌ Reddedildi";
        const actionsHtml = p.status === "pending"
          ? (p.admin_note ? '<div class="muted" style="font-size:12px;">' + esc(p.admin_note) + '</div>' : '') +
            '<div class="prop-actions">' +
              '<button class="btn-approve" data-decide="' + esc(p.id) + '" data-action="approve">✅ Onayla ve Uygula</button>' +
              '<button class="btn-reject" data-decide="' + esc(p.id) + '" data-action="reject">❌ Reddet</button>' +
            '</div>'
          : '<div class="muted" style="font-size:12px;">Karar: ' + statusLabel + ' · ' + fmtTime(p.decided_unix) + (p.admin_note ? ' · Not: ' + esc(p.admin_note) : '') + '</div>';
        return '<div class="prop-card ' + esc(p.status) + '">' +
          '<div class="prop-head">' +
            '<div><span class="badge ' + esc(p.kind) + '">' + esc(KIND_LABELS[p.kind] || p.kind) + '</span>' +
            '<span class="prop-title" style="margin-left:8px;">' + esc(p.title) + '</span></div>' +
            '<span class="muted" style="font-size:12px;">' + statusLabel + ' · ' + fmtTime(p.created_unix) + ' · Tetik: ' + esc(p.triggered_by) + '</span>' +
          '</div>' +
          '<div class="prop-summary">' + esc(p.summary) + '</div>' +
          (p.reasoning ? '<div class="prop-reason">💡 <strong>Universea Gerekçesi:</strong> ' + esc(p.reasoning) + '</div>' : '') +
          '<details><summary>Teknik JSON Detayını Göster</summary><pre>' + esc(prettyPayload) + '</pre></details>' +
          actionsHtml +
        '</div>';
      }).join("");
    }

    const sList = $("dyn-systems-list");
    if (!d.dynamic_systems || d.dynamic_systems.length === 0) {
      sList.innerHTML = '<div class="muted">Henüz onaylanmış dinamik yıldız sistemi yok.</div>';
    } else {
      sList.innerHTML = d.dynamic_systems.map((s) =>
        '<div class="prop-card approved">' +
          '<div class="prop-head">' +
            '<div class="prop-title">🪐 ' + esc(s.name) + ' <span class="muted" style="font-size:12px;">(' + esc(s.id) + ')</span></div>' +
            '<span class="muted" style="font-size:12px;">İlk Keşfeden: <strong style="color:var(--amber);">' + esc(s.discovered_by) + '</strong> · ' + s.distance_ly + ' LY (' + esc(s.parent_system_id) + ' →)</span>' +
          '</div>' +
          '<div class="prop-summary">' + esc(s.subtitle) + ' — ' + esc(s.lore) + '</div>' +
          '<div class="muted" style="font-size:12px;">Koordinat: (' + s.map_x + ', ' + s.map_y + ') · İstasyonlar: ' + ((s.stations || []).map((st) => esc(st.name)).join(", ") || "—") + '</div>' +
        '</div>'
      ).join("");
    }

    const lList = $("logs-list");
    if (!d.logs || d.logs.length === 0) {
      lList.innerHTML = '<div class="muted">Henüz çağrı kaydı yok.</div>';
    } else {
      lList.innerHTML = d.logs.map((l) =>
        '<div class="log-row"><div><strong>' + (l.ok ? "✅" : "⚠️") + ' ' + esc(l.trigger_name) + '</strong> ' +
        '<span class="muted">(' + esc(l.model) + ')</span>' +
        (l.error_text ? '<div style="color:var(--amber);">' + esc(l.error_text) + '</div>' : '') +
        '</div><div class="muted" style="white-space:nowrap;">' + fmtTime(l.ts_unix) + '</div></div>'
      ).join("");
    }

    lastChatHistory = d.chat_history || [];
    renderChatMessages(lastChatHistory);
  }

  let chatSending = false;
  function renderChatMessages(msgs, pendingUserText = "") {
    const box = $("chat-messages");
    if (!box) return;
    if ((!msgs || msgs.length === 0) && !pendingUserText) {
      box.innerHTML = '<div class="muted">Universea ile sohbet başlatmak için aşağıya bir mesaj yazın. (Canlı pilot, görev, sistem, tehlike ve fiyat verilerini otomatik bilir.)</div>';
      return;
    }
    let html = (msgs || []).map((m) => {
      const isAsst = m.role === "assistant";
      const who = isAsst ? ("🌌 UNIVERSEA" + (m.model ? " (" + esc(m.model) + ")" : "")) : "👤 Konsey Admin";
      return '<div class="chat-msg ' + (isAsst ? "assistant" : "user") + '">' +
        '<div class="chat-meta"><strong>' + who + '</strong><span>' + fmtTime(m.ts_unix) + '</span></div>' +
        '<div>' + esc(m.content) + '</div>' +
      '</div>';
    }).join("");
    if (pendingUserText) {
      html += '<div class="chat-msg user"><div class="chat-meta"><strong>👤 Konsey Admin</strong><span>Şimdi</span></div><div>' + esc(pendingUserText) + '</div></div>';
      html += '<div class="chat-msg assistant thinking">🌌 UNIVERSEA galaksi hafızasını okuyup yanıt hazırlıyor...</div>';
    }
    box.innerHTML = html;
    box.scrollTop = box.scrollHeight;
  }

  let lastChatHistory = [];
  async function sendChatMessage(overrideText) {
    if (chatSending) return;
    const inp = $("chat-input");
    const text = (typeof overrideText === "string" ? overrideText : inp.value).trim();
    if (!text) return;
    chatSending = true;
    const btn = $("btn-chat-send");
    btn.disabled = true;
    inp.value = "";
    renderChatMessages(lastChatHistory, text);
    try {
      const res = await api("/api/chat", {
        method: "POST",
        body: JSON.stringify({ message: text }),
      });
      lastChatHistory = res.messages || [];
      renderChatMessages(lastChatHistory);
    } catch (e) {
      renderChatMessages(lastChatHistory);
      inp.value = text;
      toast(e.message, true);
    } finally {
      chatSending = false;
      btn.disabled = false;
      inp.focus();
    }
  }

  $("btn-login").onclick = async () => {
    const k = $("admin-key-input").value.trim();
    if (!k) return;
    adminKey = k;
    $("login-err").textContent = "";
    try {
      await loadOverview();
      sessionStorage.setItem(KEY_STORAGE, adminKey);
    } catch (e) {
      $("login-err").textContent = e.message;
      adminKey = "";
    }
  };
  $("admin-key-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter") $("btn-login").click();
  });
  $("btn-logout").onclick = () => {
    sessionStorage.removeItem(KEY_STORAGE);
    adminKey = "";
    location.reload();
  };
  function closePilotAction(restoreFocus = false) {
    const previous = selectedAction;
    clearPilotActionPreview();
    selectedAction = null;
    $("pilot-email-action").hidden = true;
    if (restoreFocus && previous) {
      const index = visiblePilots.findIndex(p => p.pilot_name === previous.pilot_name);
      const button = $("pilot-email-results").querySelector(
        'button[data-pilot-index="' + index + '"][data-pilot-action="' + previous.kind +
        '"][data-pilot-test="' + previous.test + '"]');
      (button && !button.disabled ? button : $("btn-refresh-email")).focus();
    }
  }

  const adminTabs = Array.from(document.querySelectorAll(".admin-tabs [role=tab]"));
  function setAdminTab(tab, focus) {
    for (const other of adminTabs) {
      const active = other === tab;
      other.setAttribute("aria-selected", String(active));
      other.tabIndex = active ? 0 : -1;
      $(other.getAttribute("aria-controls")).hidden = !active;
    }
    if (focus) tab.focus();
    if (tab.id === "tab-overview") void loadPresence();
    if (tab.id === "tab-email") void loadPilotEmail();
    else {
      closePilotAction();
      visiblePilots = [];
      $("pilot-email-results").replaceChildren();
    }
  }
  adminTabs.forEach((tab, index) => {
    tab.onclick = () => setAdminTab(tab, false);
    tab.addEventListener("keydown", event => {
      let next;
      if (event.key === "ArrowRight") next = (index + 1) % adminTabs.length;
      else if (event.key === "ArrowLeft") next = (index + adminTabs.length - 1) % adminTabs.length;
      else if (event.key === "Home") next = 0;
      else if (event.key === "End") next = adminTabs.length - 1;
      else return;
      event.preventDefault();
      setAdminTab(adminTabs[next], true);
    });
  });
  $("pilot-email-results").addEventListener("click", (event) => {
    const button = event.target.closest("button[data-pilot-action]");
    if (!button || button.disabled) return;
    const pilot = visiblePilots[Number(button.dataset.pilotIndex)];
    if (pilot) selectPilotAction(pilot, button.dataset.pilotAction, button.dataset.pilotTest === "true");
  });
  $("pilot-email-action-locale").onchange = previewSelectedPilotAction;
  $("btn-pilot-action-send").onclick = queueSelectedPilotAction;
  $("btn-pilot-action-cancel").onclick = () => closePilotAction(true);
  $("presence-period").onchange = loadPresence;
  $("btn-presence-refresh").onclick = loadPresence;
  if (typeof setInterval === "function") setInterval(() => {
    if (adminKey && !document.hidden && !$("panel-overview").hidden &&
        !$("main-view").classList.contains("hidden")) void loadPresence();
  }, 60000);
  $("btn-refresh-email").onclick = () => loadPilotEmail();
  $("btn-refresh").onclick = () => loadOverview().then(() => toast("Güncellendi."));

  $("btn-save-cfg").onclick = async () => {
    try {
      await api("/api/config", {
        method: "POST",
        body: JSON.stringify({
          model: $("cfg-model").value.trim(),
          daily_system_limit: parseInt($("cfg-limit").value, 10) || 2,
          auto_approve_systems: $("cfg-auto").value === "1",
          system_prompt: $("cfg-prompt").value.trim(),
        }),
      });
      toast("Universea ayarları kaydedildi!");
      await loadOverview();
    } catch (e) { toast(e.message, true); }
  };

  async function runAction(action, btn) {
    btn.disabled = true;
    try {
      const res = await api("/api/run", {
        method: "POST",
        body: JSON.stringify({ action }),
      });
      toast("Universea tamamlandı (" + action + ")" + (res.result && res.result.used_ai ? " [OpenRouter AI]" : " [Yerel Yedek]") + "!");
      await loadOverview();
    } catch (e) {
      toast(e.message, true);
    } finally {
      btn.disabled = false;
    }
  }
  $("btn-run-director").onclick = (e) => runAction("director", e.currentTarget);
  $("btn-run-missions").onclick = (e) => runAction("missions", e.currentTarget);
  $("btn-run-discovery").onclick = (e) => runAction("test_discovery", e.currentTarget);
  $("btn-run-news").onclick = (e) => runAction("announcement", e.currentTarget);
  $("btn-post-sys-notice").onclick = async () => {
    const inp = $("sys-notice-input");
    const txt = inp.value.trim();
    if (!txt) return;
    try {
      await api("/api/run", { method: "POST", body: JSON.stringify({ action: "system_notice", text: txt }) });
      inp.value = "";
      toast("Sistem duyurusu Galaktik Panoda yayınlandı!");
    } catch (e) { toast(e.message, true); }
  };

  $("btn-chat-send").onclick = () => sendChatMessage();
  $("chat-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      sendChatMessage();
    }
  });
  document.querySelectorAll(".chat-chip[data-chat-prompt]").forEach((chip) => {
    chip.addEventListener("click", () => sendChatMessage(chip.dataset.chatPrompt));
  });
  $("btn-chat-clear").onclick = async () => {
    try {
      await api("/api/chat/clear", { method: "POST", body: "{}" });
      lastChatHistory = [];
      renderChatMessages([]);
      toast("Universea sohbet geçmişi temizlendi.");
    } catch (e) { toast(e.message, true); }
  };

  $("proposals-list").addEventListener("click", async (e) => {
    const btn = e.target.closest("button[data-decide]");
    if (!btn) return;
    const id = btn.dataset.decide;
    const decision = btn.dataset.action;
    btn.disabled = true;
    try {
      const res = await api("/api/decide", {
        method: "POST",
        body: JSON.stringify({ id, decision }),
      });
      toast(decision === "approve" ? ("Onaylandı: " + (res.effect || "Uygulandı!")) : "Öneri reddedildi.");
      await loadOverview();
    } catch (err) {
      toast(err.message, true);
      btn.disabled = false;
    }
  });

  if (adminKey) {
    loadOverview().catch(() => {
      sessionStorage.removeItem(KEY_STORAGE);
      adminKey = "";
    });
  }
})();`;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const path = url.pathname;

    if (request.method === "GET" && (path === "/" || path === "/index.html")) {
      return new Response(ADMIN_HTML, {
        headers: { "Content-Type": "text/html; charset=utf-8", ...SEC_HEADERS },
      });
    }
    if (request.method === "GET" && path === "/admin.js") {
      return new Response(ADMIN_JS, {
        headers: { "Content-Type": "application/javascript; charset=utf-8", ...SEC_HEADERS },
      });
    }

    if (!path.startsWith("/api/")) {
      return new Response("Not Found", { status: 404, headers: SEC_HEADERS });
    }

    const configuredKey = env && env.ADMIN_KEY ? String(env.ADMIN_KEY).trim() : "";
    if (!configuredKey) {
      return jsonResp({
        ok: false,
        error: "ADMIN_KEY secret henüz tanımlanmamış. Terminalde `npx wrangler secret put ADMIN_KEY -c wrangler.admin.toml` ile belirleyin.",
      }, 503);
    }
    const providedKey = request.headers.get("X-Admin-Key") || "";
    if (providedKey !== configuredKey) {
      return jsonResp({ ok: false, error: "Yetkisiz erişim: Admin anahtarı geçersiz." }, 401);
    }

    const db = env.DB;

    if (path === "/api/pilot-presence") {
      if (request.method !== "GET") return privateResponse({ok:false,error:"Yalnızca görüntüleme."},405);
      const period = url.searchParams.get("period") || "24h";
      if (!Object.hasOwn(PRESENCE_PERIODS,period)) return privateResponse({ok:false,error:"Geçersiz zaman aralığı."},400);
      try {
        return privateResponse({ok:true,...await readPilotPresence(db,nowUnix(),period)});
      } catch {
        return privateResponse({ok:false,error:"Çevrimiçi veriler alınamadı."},503);
      }
    }

    if (path === "/api/pilot-email") {
      if (request.method !== "GET") return privateResponse({ ok: false, error: "Yalnızca görüntüleme." }, 405);
      try {
        const result = await readPilotEmailAdmin(db, env);
        return privateResponse({ ok: true, ...publicMailStatus(result) });
      } catch {
        return privateResponse({ ok: false, error: "E-posta kayıtları alınamadı." }, 503);
      }
    }

    if (path === "/api/pilot-email/action" || path === "/api/pilot-email/action/preview") {
      const preview = path.endsWith("/preview");
      if (request.method !== "POST") {
        return privateResponse({ ok: false, error: "Bu HTTP yöntemi desteklenmiyor." }, 405);
      }
      const origin = request.headers.get("Origin");
      if (origin && origin !== url.origin) return privateResponse({ ok: false, error: "Geçersiz istek kaynağı." }, 403);
      if (request.headers.get("Content-Type")?.split(";")[0].trim().toLowerCase() !== "application/json") {
        return privateResponse({ ok: false, error: "JSON içerik bekleniyor." }, 415);
      }
      let args;
      try {
        args = await request.json();
      } catch {
        return privateResponse({ ok: false, error: "Geçersiz e-posta isteği." }, 400);
      }
      if (!args || typeof args !== "object" || Array.isArray(args) ||
          Object.keys(args).some(key => !["pilot_name", "kind", "locale", "test"].includes(key)) ||
          typeof args.pilot_name !== "string" || args.pilot_name.length > 80 ||
          !args.pilot_name.trim() || /[\x00-\x1f\x7f]/.test(args.pilot_name) ||
          !["welcome", "reset", "newsletter"].includes(args.kind) ||
          !["tr", "en"].includes(args.locale) || typeof args.test !== "boolean" ||
          (args.test && args.pilot_name !== "KiPSOFT")) {
        return privateResponse({ ok: false, error: "Geçerli bir pilot, şablon ve dil seçin. Hesap testi yalnızca KiPSOFT için yapılabilir." }, 400);
      }
      try {
        const result = await (preview ? previewPilotAction(db, args) : queuePilotAction(db, args));
        if (preview && result.status === "ok") {
          return privateResponse({ ok: true, subject: result.subject, text: result.text });
        }
        if (!preview && result.status === "queued") return privateResponse({ ok: true, status: "queued" }, 202);
        const known = {
          not_configured: [503, "Bu e-posta gönderimi sunucuda açık değil."],
          not_found: [404, "Pilot veya kayıtlı e-posta adresi bulunamadı."],
          not_verified: [409, "Pilotun e-posta adresi henüz doğrulanmamış."],
          already_verified: [409, "Pilotun e-posta adresi zaten doğrulanmış."],
          not_subscribed: [409, "Pilot haftalık bültene abone değil."],
          rate_limited: [429, "Bu pilot için aynı türde e-posta kısa süre önce zaten kuyruğa alındı. Durumunu Son gönderim kayıtları bölümünden kontrol edebilirsin."],
          invalid: [400, "Bu pilot ve e-posta işlemi geçerli değil."],
        };
        const error = Object.hasOwn(known, result.status) ? known[result.status] : null;
        if (error) return privateResponse({ ok: false, error: error[1] }, error[0]);
      } catch {
        // Keep provider errors, links, and internal configuration private.
      }
      return privateResponse({ ok: false, error: "E-posta işlemi tamamlanamadı." }, 503);
    }

    if (path === "/api/pilot-email/preview" || path === "/api/pilot-email/test") {
      const preview = path.endsWith("/preview");
      if (request.method !== (preview ? "GET" : "POST")) {
        return privateResponse({ ok: false, error: "Bu HTTP yöntemi desteklenmiyor." }, 405);
      }
      let choice;
      if (preview) {
        choice = Object.fromEntries(url.searchParams);
      } else {
        const origin = request.headers.get("Origin");
        if (origin && origin !== url.origin) return privateResponse({ ok: false, error: "Geçersiz istek kaynağı." }, 403);
        if (request.headers.get("Content-Type")?.split(";")[0].trim().toLowerCase() !== "application/json") {
          return privateResponse({ ok: false, error: "JSON içerik bekleniyor." }, 415);
        }
        try {
          choice = await request.json();
        } catch {
          return privateResponse({ ok: false, error: "Geçersiz test isteği." }, 400);
        }
      }
      if (!choice || typeof choice !== "object" || Array.isArray(choice) ||
          Object.keys(choice).some(key => key !== "kind" && key !== "locale") ||
          !["welcome", "verified", "newsletter"].includes(choice.kind) ||
          !["tr", "en"].includes(choice.locale)) {
        return privateResponse({ ok: false, error: "Geçerli bir şablon ve dil seçin." }, 400);
      }
      const args = { kind: choice.kind, locale: choice.locale };
      try {
        if (preview) {
          const sample = await previewPilotEmail(db, args);
          return privateResponse({ ok: true, subject: sample.subject, text: sample.text });
        }
        const result = await queuePilotEmailTest(db, args);
        if (result.status === "queued") return privateResponse({ ok: true, status: "queued" }, 202);
        if (result.status === "rate_limited") {
          return privateResponse({ ok: false, error: "Test sınırına ulaşıldı. Biraz sonra tekrar deneyin." }, 429);
        }
        if (result.status === "not_configured") {
          return privateResponse({ ok: false, error: "Sunucuda test adresi tanımlı değil veya test gönderimi kapalı." }, 503);
        }
      } catch {
        // Keep provider errors and internal configuration private.
      }
      return privateResponse({ ok: false, error: "E-posta işlemi tamamlanamadı." }, 503);
    }

    if (request.method === "GET" && path === "/api/overview") {
      const [cfg, dynWorld, propRes, logRes, pilotStats, mCnt, chatHistory] = await Promise.all([
        getUniverseaConfig(db),
        loadDynamicUniverse(db, BASE_WORLD),
        db.prepare("SELECT * FROM universea_proposals ORDER BY CASE status WHEN 'pending' THEN 0 ELSE 1 END, created_unix DESC LIMIT 50").all().catch(() => ({ results: [] })),
        db.prepare("SELECT * FROM universea_logs ORDER BY id DESC LIMIT 30").all().catch(() => ({ results: [] })),
        db.prepare("SELECT COUNT(*) as cnt, AVG(credits) as avg_cr FROM pilots").first().catch(() => ({ cnt: 0, avg_cr: 0 })),
        db.prepare("SELECT COUNT(*) as cnt FROM board_missions").first().catch(() => ({ cnt: 0 })),
        getUniverseaChatHistory(db, 40),
      ]);
      return jsonResp({
        ok: true,
        has_openrouter_key: Boolean(env && env.OPENROUTER_API_KEY && String(env.OPENROUTER_API_KEY).trim()),
        config: cfg,
        stats: {
          pilots: pilotStats?.cnt || 0,
          avg_credits: Math.round(pilotStats?.avg_cr || 0),
          board_missions: mCnt?.cnt || 0,
          total_systems: Object.keys(dynWorld.allSystems).length,
          dynamic_systems_count: dynWorld.dynamicSystems.length,
          dynamic_stations_count: dynWorld.dynamicStations.length,
        },
        proposals: propRes.results || [],
        dynamic_systems: dynWorld.dynamicSystems,
        dynamic_stations: dynWorld.dynamicStations,
        logs: logRes.results || [],
        chat_history: chatHistory,
      });
    }

    if (request.method === "GET" && path === "/api/chat") {
      const chatHistory = await getUniverseaChatHistory(db, 40);
      return jsonResp({ ok: true, messages: chatHistory });
    }

    if (request.method === "POST") {
      let body = {};
      try { body = await request.json(); } catch { return jsonResp({ ok: false, error: "Geçersiz JSON" }, 400); }

      if (path === "/api/config") {
        const updates = {};
        if (typeof body.model === "string" && body.model.trim()) updates.model = body.model.trim();
        if (typeof body.system_prompt === "string" && body.system_prompt.trim()) updates.system_prompt = body.system_prompt.trim();
        if (body.daily_system_limit !== undefined) {
          updates.daily_system_limit = String(Math.max(1, Math.min(20, parseInt(body.daily_system_limit, 10) || 2)));
        }
        if (body.auto_approve_systems !== undefined) {
          updates.auto_approve_systems = body.auto_approve_systems ? "1" : "0";
        }
        await setUniverseaConfig(db, updates);
        return jsonResp({ ok: true, config: await getUniverseaConfig(db) });
      }

      if (path === "/api/run") {
        const act = String(body.action || "director");
        if (act === "missions") {
          const res = await generateAutonomousMissions(env, db, BASE_WORLD, "admin_manual");
          return jsonResp({ ok: true, action: act, result: res });
        }
        if (act === "announcement") {
          const res = await generateUniverseaAnnouncement(env, db, BASE_WORLD, "admin_manual");
          return jsonResp({ ok: true, action: act, result: res });
        }
        if (act === "system_notice") {
          const txt = String(body.text || "").trim().slice(0, 320);
          if (!txt) return jsonResp({ ok: false, error: "Duyuru metni boş olamaz." }, 400);
          await db.prepare("INSERT INTO global_notices (kind, text, ts_unix) VALUES (?1,?2,?3)")
            .bind("system", `⚙️ [SİSTEM DUYURUSU] ${txt}`, nowUnix()).run();
          return jsonResp({ ok: true, action: act, result: { text: txt } });
        }
        if (act === "test_discovery") {
          const world = await loadDynamicUniverse(db, BASE_WORLD);
          const dynList = world.dynamicSystems;
          const frontierId = dynList.length > 0 ? dynList[dynList.length - 1].id : "karanlik_kusak";
          const res = await handleFrontierDiscovery(env, db, BASE_WORLD, {
            pilotName: String(body.pilot_name || "AdminKeşif"),
            parentSystemId: String(body.parent_system_id || frontierId),
            anomalyId: `${frontierId}_anomali`,
            force: true,
          });
          return jsonResp({ ok: true, action: act, result: res });
        }
        const res = await runUniverseaDirectorCycle(env, db, BASE_WORLD, "admin_manual");
        return jsonResp({ ok: true, action: "director", result: res });
      }

      if (path === "/api/chat") {
        const res = await chatWithUniversea(env, db, BASE_WORLD, body.message);
        if (!res.ok) return jsonResp({ ok: false, error: res.error || "Sohbet hatası" }, 400);
        return jsonResp(res);
      }

      if (path === "/api/chat/clear") {
        await clearUniverseaChatHistory(db);
        return jsonResp({ ok: true });
      }

      if (path === "/api/decide") {
        const pid = String(body.id || "");
        const decision = String(body.decision || "");
        const note = String(body.admin_note || "").slice(0, 200);
        const prop = await db.prepare("SELECT * FROM universea_proposals WHERE id = ?1").bind(pid).first();
        if (!prop) return jsonResp({ ok: false, error: "Öneri bulunamadı." }, 404);
        if (prop.status !== "pending") return jsonResp({ ok: false, error: "Bu öneri zaten karara bağlanmış." }, 400);
        if (decision === "approve") {
          const applied = await applyProposal(env, db, BASE_WORLD, prop, note);
          if (!applied.ok) return jsonResp({ ok: false, error: applied.error || "Öneri uygulanamadı." }, 409);
          return jsonResp({ ok: true, decision: "approved", effect: applied.effect });
        }
        if (decision === "reject") {
          const result = await db.prepare("UPDATE universea_proposals SET status = 'rejected', decided_unix = ?1, admin_note = ?2 WHERE id = ?3 AND status='pending'")
            .bind(nowUnix(), note, pid).run();
          if (result.meta.changes !== 1) return jsonResp({ ok: false, error: "Öneri artık beklemede değil." }, 409);
          return jsonResp({ ok: true, decision: "rejected" });
        }
        return jsonResp({ ok: false, error: "Geçersiz karar (approve/reject)." }, 400);
      }
    }

    return jsonResp({ ok: false, error: "Not Found" }, 404);
  },
};
