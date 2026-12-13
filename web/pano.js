(() => {
  const $ = (id) => document.getElementById(id);
  const LANG_KEY = "warpbound_lang";
  let lang = localStorage.getItem(LANG_KEY) === "en" ? "en" : "tr";
  let panoData = null;
  let activeAnnFilter = "all";
  let activeLbTab = "by_credits";

  const isEn = () => lang === "en";

  const BASE_SYSTEMS_EN = {
    merkez: "Core System",
    kusak: "Belt System",
    sinir: "Frontier System",
    karanlik_kusak: "Dark Belt",
  };
  const BASE_SHIPS_EN = {
    mekik: "Swift M-1 (Shuttle)",
    yuk_gemisi: "Caravan Y-4 (Freighter)",
    madenci: "Driller D-3 (Mining Rig)",
    kesif: "Horizon K-7 (Explorer)",
  };

  function esc(s) {
    return String(s ?? "").replace(/[&<>"']/g, (c) => ({
      "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
    }[c]));
  }
  function fmtNum(n) {
    return Math.round(Number(n) || 0).toLocaleString(isEn() ? "en-US" : "tr-TR");
  }
  function fmtTime(unix) {
    if (!unix) return "—";
    return new Date(unix * 1000).toLocaleString(isEn() ? "en-US" : "tr-TR");
  }

  // Split bilingual "TR ... | EN: ..." announcements so ONLY the selected language is shown!
  function localizeNoticeText(raw) {
    const str = String(raw || "");
    const parts = str.split(/\s*\|\s*EN:\s*/i);
    if (parts.length >= 2) {
      if (isEn()) {
        return `🌌 [UNIVERSEA] ${parts[1].trim()}`;
      }
      return parts[0].trim();
    }
    return str;
  }

  function classifyNotice(kind) {
    if (kind === "universea_news" || kind === "event" || kind === "economy") return "universea";
    if (kind === "discovery" || kind === "station") return "discovery";
    return "system";
  }

  function noticeBadge(kind) {
    if (isEn()) {
      if (kind === "universea_news") return `<span class="badge universea">🌌 Universea Bulletin</span>`;
      if (kind === "event") return `<span class="badge event">⚡ Galactic Event</span>`;
      if (kind === "economy") return `<span class="badge universea">📊 Economy</span>`;
      if (kind === "discovery") return `<span class="badge">🔭 Discovery</span>`;
      if (kind === "station") return `<span class="badge">🛰️ New Station</span>`;
      if (kind === "penalty") return `<span class="badge system">⚠️ Contract</span>`;
      return `<span class="badge system">⚙️ System Notice</span>`;
    }
    if (kind === "universea_news") return `<span class="badge universea">🌌 Universea Bülteni</span>`;
    if (kind === "event") return `<span class="badge event">⚡ Galaktik Olay</span>`;
    if (kind === "economy") return `<span class="badge universea">📊 Ekonomi</span>`;
    if (kind === "discovery") return `<span class="badge">🔭 Keşif</span>`;
    if (kind === "station") return `<span class="badge">🛰️ Yeni İstasyon</span>`;
    if (kind === "penalty") return `<span class="badge system">⚠️ Sözleşme</span>`;
    return `<span class="badge system">⚙️ Sistem Duyurusu</span>`;
  }

  function applyStaticLang() {
    document.documentElement.lang = lang;
    $("btn-lang").textContent = isEn() ? "🌐 TR" : "🌐 EN";
    $("pano-title").textContent = isEn() ? "🚀 WARPBOUND BOARD" : "🚀 WARPBOUND PANO";
    $("pano-sub").textContent = isEn()
      ? "Galactic Announcements · Leaderboard · Pilot Guide"
      : "Galaktik Duyurular · Liderlik Tablosu · Pilot Kılavuzu";
    $("btn-refresh").textContent = isEn() ? "↻ Refresh" : "↻ Yenile";
    $("btn-back").textContent = isEn() ? "🎮 Back to Game" : "🎮 Oyuna Dön";

    $("lbl-pilots").textContent = isEn() ? "Registered Pilots" : "Kayıtlı Pilot";
    $("lbl-online").textContent = isEn() ? "Online Now" : "Şu An Çevrimiçi";
    $("lbl-systems").textContent = isEn() ? "Open Systems" : "Açık Sistemler";
    $("lbl-missions").textContent = isEn() ? "Missions Completed" : "Tamamlanan Görev";
    $("lbl-discoveries").textContent = isEn() ? "Galactic Discoveries" : "Galaktik Keşif";

    $("tab-btn-announcements").textContent = isEn() ? "📢 Announcements & Universea News" : "📢 Duyurular & Universea Bülteni";
    $("tab-btn-leaderboard").textContent = isEn() ? "🏆 Leaderboard" : "🏆 Liderlik Tablosu";
    $("tab-btn-guide").textContent = isEn() ? "📖 How to Play" : "📖 Nasıl Oynanır?";

    $("lbl-active-event").textContent = isEn() ? "⚡ ACTIVE GALACTIC EVENT" : "⚡ AKTİF GALAKTİK OLAY";
    $("flt-all").textContent = isEn() ? "All" : "Tümü";
    $("flt-universea").textContent = isEn() ? "🌌 Universea News & Events" : "🌌 Universea Bülteni & Olaylar";
    $("flt-discovery").textContent = isEn() ? "🔭 Discoveries & New Systems" : "🔭 Keşifler & Yeni Sistemler";
    $("flt-system").textContent = isEn() ? "⚙️ System Notices" : "⚙️ Sistem Duyuruları";

    $("lb-btn-credits").textContent = isEn() ? "💰 Richest Pilots (GPL)" : "💰 En Zengin Pilotlar (GPL)";
    $("lb-btn-missions").textContent = isEn() ? "📦 Mission Champions" : "📦 Görev Şampiyonları";
    $("lb-btn-discoveries").textContent = isEn() ? "🔭 First Explorers" : "🔭 İlk Kaşifler";
    $("dyn-sys-title").textContent = isEn()
      ? "🪐 Discovered Star Systems (Universea History)"
      : "🪐 Keşfedilen Yeni Yıldız Sistemleri (Universea Tarihi)";

    renderGuide();
  }

  function renderGuide() {
    const el = $("guide-grid");
    if (isEn()) {
      el.innerHTML = `
        <article class="guide-card">
          <h3>🎮 1. Flight &amp; Cockpit Controls</h3>
          <ul>
            <li><kbd>W</kbd> / <kbd>S</kbd>: Forward / reverse thrust — hold <kbd>Shift</kbd> for Impulse Boost</li>
            <li><kbd>A</kbd> / <kbd>D</kbd>: Lateral strafe — <kbd>Q</kbd> / <kbd>E</kbd>: Roll</li>
            <li><strong>Mouse movement</strong> (or arrow keys): Steers your ship</li>
            <li><kbd>V</kbd>: Toggle Cockpit / 3rd-Person External Camera (drag mouse to orbit 360°)</li>
            <li><kbd>M</kbd>: Navigation, Galaxy Map, Trade, Shipyard &amp; Missions</li>
            <li><kbd>F</kbd>: Dock in station range — <kbd>T</kbd>: Scan celestial body — <kbd>Space</kbd>: Mining laser</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>🧭 2. Autopilot &amp; Warp Travel</h3>
          <ul>
            <li>Open <kbd>M</kbd> to plot a route to any station, planet, or star system and engage <strong>Autopilot</strong>.</li>
            <li>If fuel is low, you'll receive a <strong>Low Fuel Warning</strong> before departure; autopilot stops automatically if fuel hits zero.</li>
            <li>If stranded, click the red <strong>Emergency Refuel Service</strong> button (debt allowed for fuel) to get flying again.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>💰 3. Trade &amp; Mission Board</h3>
          <ul>
            <li>Dock at stations to buy low-stock commodities and sell where demand is high in the <strong>Trade</strong> tab.</li>
            <li><strong>Missions</strong> always deliver to another station; docking at the target station automatically completes the contract and pays <strong>GPL (Latinum)</strong>.</li>
            <li>When the board runs low, AI director <strong>Universea</strong> autonomously creates fresh contracts.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>🚀 4. Shipyard &amp; Parked Ship Hangar</h3>
          <ul>
            <li>4 ship classes: <strong>Shuttle</strong> (fast courier), <strong>Freighter</strong> (72t cargo), <strong>Mining Rig</strong> (heavy laser), and <strong>Explorer</strong> (20 LY warp &amp; fast scanner).</li>
            <li>New ships can only be bought at <strong>shipyard stations</strong>; your previous ship stays parked at that station's hangar.</li>
            <li>Dock at the station where an owned ship is parked to switch back for free (<kbd>0 GPL</kbd>) using <strong>Use Ship</strong>.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>⛏️ 5. Asteroid Mining</h3>
          <ul>
            <li>Approach asteroids in Belt Asteroid Field or Crystal Mining Field (<kbd>&lt; 450 m</kbd>) and hold <kbd>Space</kbd> to fire your mining laser.</li>
            <li>Extracted <strong>Raw Ore</strong> fills your hold; sell it at Belt Refinery or nearby stations for profit.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>🌌 6. Exploration &amp; Universea AI</h3>
          <ul>
            <li>Approach stars, planets, and anomalies, press <kbd>T</kbd> to scan, and deliver data to a <strong>Research Station</strong> for a +50% First Explorer bonus.</li>
            <li>Scanning and delivering an <strong>Unknown Frontier Warp Signature</strong> in frontier systems (such as <em>Dark Belt</em>) triggers <strong>Universea AI</strong> to design a brand-new star system.</li>
            <li>Once approved by the Galactic Council, the new system opens to all pilots with <strong>your name</strong> recorded as First Discoverer!</li>
          </ul>
        </article>
      `;
    } else {
      el.innerHTML = `
        <article class="guide-card">
          <h3>🎮 1. Uçuş &amp; Kokpit Kontrolleri</h3>
          <ul>
            <li><kbd>W</kbd> / <kbd>S</kbd>: İleri / geri itki — <kbd>Shift</kbd> ile Turbo hızlanma</li>
            <li><kbd>A</kbd> / <kbd>D</kbd>: Yanal kayma (strafe) — <kbd>Q</kbd> / <kbd>E</kbd>: Yuvarlanma (roll)</li>
            <li><strong>Fare hareketi</strong> (veya yön tuşları): Gemiyi yönlendirir</li>
            <li><kbd>V</kbd>: Kokpit / 3. Şahıs Dış Kamera geçişi (dış kamerada fareyle 360° incele)</li>
            <li><kbd>M</kbd>: Seyrüsefer, Galaksi Haritası, Ticaret, Tersane &amp; Görev ekranı</li>
            <li><kbd>F</kbd>: İstasyon menzilindeyken yanaşma — <kbd>T</kbd>: Gök cismi tarama — <kbd>Boşluk</kbd>: Maden lazeri</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>🧭 2. Otopilot &amp; Warp Yolculuğu</h3>
          <ul>
            <li><kbd>M</kbd> ekranından sistem içi bir istasyona, gezegene veya başka bir yıldız sistemine rota seçip <strong>Otopilot</strong> başlatabilirsin.</li>
            <li>Yeterli yakıt yoksa sistem sana rota öncesinde <strong>Düşük Yakıt Uyarısı</strong> verir; yakıt uçuşta biterse otopilot otomatik durur.</li>
            <li>Yakıtın tamamen biterse kırmızı <strong>Acil İkmal Servisi</strong> butonuyla (borçlanarak da olsa) deponu doldurup yoluna devam edebilirsin.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>💰 3. Ticaret &amp; Görev Panosu</h3>
          <ul>
            <li>İstasyonlara yanaşıp <strong>Ticaret</strong> sekmesinden düşük fiyatlı emtia alıp talep gören istasyonlarda kârla satabilirsin.</li>
            <li><strong>Görevler</strong> sekmesindeki kurye ve nakliye sözleşmeleri daima başka bir istasyona teslimat gerektirir; hedef limana yanaştığında görevin otomatik teslim edilir ve <strong>GPL (Latinum)</strong> hesabına yatar.</li>
            <li>Görev panosu azaldığında yapay zeka yönetici <strong>Universea</strong> galaksinin durumuna göre yeni görevler üretir.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>🚀 4. Tersane &amp; Gemi Hangarı (Park Kuralı)</h3>
          <ul>
            <li>4 farklı gemi sınıfı vardır: <strong>Mekik</strong> (hızlı kurye), <strong>Yük Gemisi</strong> (72t dev ambar), <strong>Madenci</strong> (güçlü lazer) ve <strong>Keşif Gemisi</strong> (20 LY warp menzili &amp; hızlı tarama).</li>
            <li>Yeni bir gemiyi yalnızca <strong>tersaneli istasyonlardan</strong> satın alabilirsin; eski gemin o istasyonun hangarına park edilir.</li>
            <li>Sahip olduğun bir gemiyi <strong>park ettiğin istasyona yanaşarak</strong> ücretsiz (<kbd>0 GPL</kbd>) <strong>Gemiyi Kullan</strong> butonuyla tekrar teslim alabilirsin.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>⛏️ 5. Asteroit Madenciliği</h3>
          <ul>
            <li>Kuşak Kemeri veya Kristal Maden Sahası'ndaki asteroitlere yaklaş (<kbd>&lt; 450 m</kbd>) ve <kbd>Boşluk</kbd> tuşuyla maden lazerini çalıştır.</li>
            <li>Çıkardığın <strong>Ham Cevher</strong> ambarına eklenir; Kuşak Rafinerisi veya diğer limanlarda yüksek kârla satabilirsin.</li>
          </ul>
        </article>
        <article class="guide-card">
          <h3>🌌 6. Keşif &amp; Universea AI Evreni</h3>
          <ul>
            <li>Yıldızlara, gezegenlere ve anomalilere yaklaşıp <kbd>T</kbd> ile tara; verileri <strong>Sınır Araştırma İstasyonu</strong> gibi araştırma merkezlerine teslim ederek ilk kaşif bonusu (+%50 GPL) kazan!</li>
            <li>Uç sistemlerdeki (ör. <em>Karanlık Kuşak</em>) <strong>Bilinmeyen Sınır Warp İzi</strong> anomalisini tarayıp teslim ettiğinde <strong>Universea AI</strong> yepyeni bir yıldız sistemi tasarlar.</li>
            <li>Galaktik Konsey onayladığında yeni sistem tüm oyunculara açılır, haritaya eklenir ve <strong>ilk keşfeden pilotun adı</strong> tarihe yazılır!</li>
          </ul>
        </article>
      `;
    }
  }

  function renderAnnouncements() {
    const listEl = $("announcements-list");
    const items = (panoData && panoData.announcements) || [];
    const filtered = items.filter((n) => activeAnnFilter === "all" || classifyNotice(n.kind) === activeAnnFilter);

    const ev = panoData && panoData.active_event;
    const evBox = $("active-event-box");
    if (ev && ev.title) {
      evBox.classList.remove("hidden");
      $("active-event-title").textContent = (isEn() && ev.title_en) ? ev.title_en : ev.title;
      $("active-event-summary").textContent = (isEn() && ev.summary_en) ? ev.summary_en : (ev.summary || "");
    } else {
      evBox.classList.add("hidden");
    }

    if (filtered.length === 0) {
      listEl.innerHTML = `<div class="card muted">${isEn() ? "No announcements in this category yet." : "Bu kategoride henüz duyuru bulunmuyor."}</div>`;
      return;
    }

    listEl.innerHTML = filtered.map((n) => `
      <article class="notice-card ${esc(n.kind || "system")}">
        <div class="notice-meta">
          ${noticeBadge(n.kind)}
          <span>${fmtTime(n.ts_unix)}</span>
        </div>
        <div class="notice-text">${esc(isEn() && n.text_en ? n.text_en : localizeNoticeText(n.text))}</div>
      </article>
    `).join("");
  }

  function rankLabel(idx) {
    if (idx === 0) return `<span class="rank-1">🥇 #1</span>`;
    if (idx === 1) return `<span class="rank-2">🥈 #2</span>`;
    if (idx === 2) return `<span class="rank-3">🥉 #3</span>`;
    return `#${idx + 1}`;
  }

  function trSystemName(id, fallback) {
    if (!isEn()) return fallback || id;
    if (BASE_SYSTEMS_EN[id]) return BASE_SYSTEMS_EN[id];
    const dyn = (panoData && panoData.dynamic_systems || []).find((s) => s.id === id);
    return (dyn && dyn.name_en) || fallback || id;
  }

  function trShipName(id, fallback) {
    if (!isEn()) return fallback || id;
    return BASE_SHIPS_EN[id] || fallback || id;
  }

  function renderLeaderboard() {
    const lb = (panoData && panoData.leaderboard) || {};
    const head = $("lb-head");
    const body = $("lb-body");
    const title = $("lb-title");

    if (activeLbTab === "by_credits") {
      title.textContent = isEn() ? "💰 Richest Pilots (Latinum — GPL)" : "💰 En Zengin Pilotlar (Latinum — GPL)";
      head.innerHTML = isEn()
        ? `<tr><th>Rank</th><th>Pilot</th><th>Active Ship</th><th>System</th><th>Fleet</th><th>Balance (GPL)</th></tr>`
        : `<tr><th>Sıra</th><th>Pilot</th><th>Aktif Gemi</th><th>Sistem</th><th>Filo</th><th>Bakiye (GPL)</th></tr>`;
      const rows = lb.by_credits || [];
      if (rows.length === 0) {
        body.innerHTML = `<tr><td colspan="6" class="muted">${isEn() ? "No registered pilots yet." : "Henüz kayıtlı pilot yok."}</td></tr>`;
      } else {
        body.innerHTML = rows.map((r, i) => `
          <tr>
            <td>${rankLabel(i)}</td>
            <td><span class="${r.online ? "online-dot" : "offline-dot"}" title="${r.online ? (isEn() ? "Online" : "Çevrimiçi") : (isEn() ? "Offline" : "Çevrimdışı")}"></span><strong>${esc(r.pilot_name)}</strong></td>
            <td>${esc(trShipName(r.ship_id, r.ship_name))}</td>
            <td>${esc(trSystemName(r.system_id, r.system_name))}</td>
            <td>${r.owned_ships_count} ${isEn() ? (r.owned_ships_count === 1 ? "ship" : "ships") : "gemi"}</td>
            <td style="color:var(--amber); font-weight:700;">${fmtNum(r.credits)} GPL</td>
          </tr>
        `).join("");
      }
    } else if (activeLbTab === "by_missions") {
      title.textContent = isEn() ? "📦 Mission Champions (Completed Contracts)" : "📦 Görev Şampiyonları (Tamamlanan Sözleşmeler)";
      head.innerHTML = isEn()
        ? `<tr><th>Rank</th><th>Pilot</th><th>Completed</th><th>Total Earned (GPL)</th></tr>`
        : `<tr><th>Sıra</th><th>Pilot</th><th>Tamamlanan Görev</th><th>Toplam Ödül (GPL)</th></tr>`;
      const rows = lb.by_missions || [];
      if (rows.length === 0) {
        body.innerHTML = `<tr><td colspan="4" class="muted">${isEn() ? "No completed missions yet." : "Henüz tamamlanan görev kaydı yok."}</td></tr>`;
      } else {
        body.innerHTML = rows.map((r, i) => `
          <tr>
            <td>${rankLabel(i)}</td>
            <td><strong>${esc(r.pilot_name)}</strong></td>
            <td style="color:var(--cyan); font-weight:700;">${fmtNum(r.completed_count)}</td>
            <td style="color:var(--amber); font-weight:700;">+${fmtNum(r.total_reward)} GPL</td>
          </tr>
        `).join("");
      }
    } else {
      title.textContent = isEn() ? "🔭 First Explorers (Galactic Records)" : "🔭 İlk Kaşifler (Galaktik Keşif Kayıtları)";
      head.innerHTML = isEn()
        ? `<tr><th>Rank</th><th>Pilot</th><th>First Discoveries</th></tr>`
        : `<tr><th>Sıra</th><th>Pilot</th><th>İlk Keşif Sayısı</th></tr>`;
      const rows = lb.by_discoveries || [];
      if (rows.length === 0) {
        body.innerHTML = `<tr><td colspan="3" class="muted">${isEn() ? "No shared discoveries yet." : "Henüz paylaşılan keşif kaydı yok."}</td></tr>`;
      } else {
        body.innerHTML = rows.map((r, i) => `
          <tr>
            <td>${rankLabel(i)}</td>
            <td><strong>${esc(r.pilot_name)}</strong></td>
            <td style="color:var(--purple); font-weight:700;">${fmtNum(r.discovery_count)} ${isEn() ? "discoveries" : "keşif"}</td>
          </tr>
        `).join("");
      }
    }

    const dynList = $("dyn-systems-list");
    const dynSys = (panoData && panoData.dynamic_systems) || [];
    if (dynSys.length === 0) {
      dynList.innerHTML = `<div class="muted">${isEn() ? "No new star systems opened yet. Scan the frontier warp anomaly in Dark Belt to discover the first one!" : "Henüz yeni yıldız sistemi açılmadı. Karanlık Kuşak sınırındaki warp anomalisini tarayıp teslim ederek ilk sistemi sen keşfedebilirsin!"}</div>`;
    } else {
      dynList.innerHTML = dynSys.map((s) => {
        const sName = isEn() ? (s.name_en || s.name) : s.name;
        const sSub = isEn() ? (s.subtitle_en || s.subtitle) : s.subtitle;
        const sLore = isEn() ? (s.lore_en || s.lore) : s.lore;
        return `
          <div class="notice-card discovery">
            <div class="notice-meta">
              <span class="badge">🪐 ${esc(sName)} (${s.distance_ly} LY)</span>
              <span>${isEn() ? "First Discoverer" : "İlk Keşfeden"}: <strong style="color:var(--amber);">${esc(s.discovered_by)}</strong> · ${fmtTime(s.discovered_unix)}</span>
            </div>
            <div class="notice-text"><strong>${esc(sSub)}</strong> — ${esc(sLore)}</div>
          </div>
        `;
      }).join("");
    }
  }

  async function loadPano() {
    try {
      const res = await fetch("/api/pano");
      const data = await res.json();
      if (!data.ok) throw new Error(data.error || "Failed");
      panoData = data;

      $("st-pilots").textContent = fmtNum(data.stats.total_pilots);
      $("st-online").textContent = fmtNum(data.stats.online_pilots);
      $("st-systems").textContent = fmtNum(data.stats.total_systems);
      $("st-missions").textContent = fmtNum(data.stats.completed_missions_total);
      $("st-discoveries").textContent = fmtNum(data.stats.total_discoveries);

      renderAnnouncements();
      renderLeaderboard();
    } catch (err) {
      $("announcements-list").innerHTML = `<div class="card" style="color:var(--red);">${isEn() ? "Failed to load board data" : "Pano verileri yüklenemedi"}: ${esc(err.message)}</div>`;
    }
  }

  $("btn-lang").addEventListener("click", () => {
    lang = isEn() ? "tr" : "en";
    try { localStorage.setItem(LANG_KEY, lang); } catch {}
    applyStaticLang();
    if (panoData) {
      renderAnnouncements();
      renderLeaderboard();
    }
  });

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".tab-btn").forEach((b) => b.classList.remove("active"));
      document.querySelectorAll(".tab-panel").forEach((p) => p.classList.remove("active"));
      btn.classList.add("active");
      const target = $("tab-" + btn.dataset.tab);
      if (target) target.classList.add("active");
    });
  });

  document.querySelectorAll("[data-filter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll("[data-filter]").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      activeAnnFilter = btn.dataset.filter;
      renderAnnouncements();
    });
  });

  document.querySelectorAll("[data-lb]").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll("[data-lb]").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      activeLbTab = btn.dataset.lb;
      renderLeaderboard();
    });
  });

  $("btn-refresh").addEventListener("click", loadPano);
  applyStaticLang();
  loadPano();
})();
