(() => {
  const $ = (id) => document.getElementById(id);
  const lang = document.documentElement.lang === "tr" ? "tr" : "en";
  let panoData = null;
  let panoError = false;
  let panoRequest = 0;
  let activeAnnFilter = "all";
  let activeLbTab = "by_credits";

  const isEn = () => lang === "en";
  const cockpit = (project) => {
    const params = new URLSearchParams();
    if (project) params.set("project", project);
    if (isEn()) params.set("lang", "en");
    return (isEn() ? "/" : "/tr/") + (params.size ? "?" + params : "");
  };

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
    poyraz: "Gale P-2 (Express Courier)",
    siper: "Bastion S-6 (Frontier Support)",
    atlas: "Atlas A-9 (Heavy Hauler)",
  };
  const COMMODITY_LABELS = {
    cevher: { tr: "Ham Cevher", en: "Raw Ore" },
    metal: { tr: "İşlenmiş Metal", en: "Refined Metal" },
    gida: { tr: "Gıda Erzakı", en: "Food Rations" },
    teknoloji: { tr: "Teknoloji Modülü", en: "Tech Module" },
    yakit_hucresi: { tr: "Yakıt Hücresi", en: "Fuel Cell" },
    tibbi: { tr: "Tıbbi Malzeme", en: "Medical Supplies" },
  };
  const STATION_KIND_LABELS = {
    hub: { tr: "Ticaret Merkezi", en: "Trade Hub" },
    refinery: { tr: "Rafineri", en: "Refinery" },
    research: { tr: "Araştırma", en: "Research" },
    outpost: { tr: "İleri Karakol", en: "Outpost" },
    mining: { tr: "Maden İstasyonu", en: "Mining Station" },
    shipyard: { tr: "Tersane", en: "Shipyard" },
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
    if (kind === "universea_news" || kind === "event" || kind === "economy" || kind === "kragor") return "universea";
    if (kind === "discovery" || kind === "station") return "discovery";
    return "system";
  }

  function noticeBadge(kind) {
    if (isEn()) {
      if (kind === "universea_news") return `<span class="badge universea">🌌 Universea Bulletin</span>`;
      if (kind === "event") return `<span class="badge event">⚡ Galactic Event</span>`;
      if (kind === "economy") return `<span class="badge universea">📊 Economy</span>`;
      if (kind === "kragor") return `<span class="badge event">⚔️ Kragor Intel</span>`;
      if (kind === "discovery") return `<span class="badge">🔭 Discovery</span>`;
      if (kind === "station") return `<span class="badge">🛰️ New Station</span>`;
      if (kind === "penalty") return `<span class="badge system">⚠️ Contract</span>`;
      return `<span class="badge system">⚙️ System Notice</span>`;
    }
    if (kind === "universea_news") return `<span class="badge universea">🌌 Universea Bülteni</span>`;
    if (kind === "event") return `<span class="badge event">⚡ Galaktik Olay</span>`;
    if (kind === "economy") return `<span class="badge universea">📊 Ekonomi</span>`;
    if (kind === "kragor") return `<span class="badge event">⚔️ Kragor İstihbaratı</span>`;
    if (kind === "discovery") return `<span class="badge">🔭 Keşif</span>`;
    if (kind === "station") return `<span class="badge">🛰️ Yeni İstasyon</span>`;
    if (kind === "penalty") return `<span class="badge system">⚠️ Sözleşme</span>`;
    return `<span class="badge system">⚙️ Sistem Duyurusu</span>`;
  }

  function applyDownloadButton() {
    const dl = $("btn-download");
    if (!dl) return;
    const ua = (navigator.userAgent || "").toLowerCase();
    const base = "https://github.com/KiPSOFT/warpbound/releases/latest/download";
    if (ua.includes("iphone") || ua.includes("ipad") || ua.includes("android")) {
      dl.href = "https://github.com/KiPSOFT/warpbound/releases/latest";
      dl.textContent = isEn() ? "⬇ Desktop App" : "⬇ Masaüstü";
    } else if (ua.includes("mac")) {
      dl.href = `${base}/warpbound-macos.dmg`;
      dl.textContent = isEn() ? "⬇ macOS (.dmg)" : "⬇ macOS (.dmg)";
    } else if (ua.includes("win")) {
      dl.href = `${base}/warpbound-windows.msi`;
      dl.textContent = isEn() ? "⬇ Windows (.msi)" : "⬇ Windows (.msi)";
    } else if (ua.includes("linux")) {
      dl.href = `${base}/warpbound-linux.AppImage`;
      dl.textContent = isEn() ? "⬇ Linux (.AppImage)" : "⬇ Linux (.AppImage)";
    } else {
      dl.href = "https://github.com/KiPSOFT/warpbound/releases/latest";
      dl.textContent = isEn() ? "⬇ Download App" : "⬇ Uygulama İndir";
    }
  }

  function applyStaticLang() {
    applyDownloadButton();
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
    if ($("lb-btn-bounties")) {
      $("lb-btn-bounties").textContent = isEn() ? "⚔️ Kragor Hunters" : "⚔️ Kragor Avcıları";
    }
    if ($("station-projects-title")) {
      $("station-projects-title").textContent = isEn()
        ? "🏗️ Station Construction & Founder Shares"
        : "🏗️ İstasyon İnşaatları & Kurucu Ortaklar";
    }
    $("dyn-sys-title").textContent = isEn()
      ? "🪐 Discovered Star Systems (Universea History)"
      : "🪐 Keşfedilen Yeni Yıldız Sistemleri (Universea Tarihi)";

    renderGuide();
    renderNextFlight();
  }

  let guideData = null;
  let guideLoading = false;

  function renderGuide() {
    const el = $("guide-grid");
    if (!el) return;
    if (!guideData) {
      el.innerHTML = `<div class="card muted">${isEn() ? "Loading guide..." : "Rehber yükleniyor..."}</div>`;
      if (!guideLoading) {
        guideLoading = true;
        fetch("/guide.json")
          .then((r) => (r.ok ? r.json() : null))
          .then((d) => {
            guideData = d;
            renderGuide();
          })
          .catch(() => {
            el.innerHTML = `<div class="card muted">${isEn() ? "Could not load guide." : "Rehber yüklenemedi."}</div>`;
          })
          .finally(() => {
            guideLoading = false;
          });
      }
      return;
    }
    const en = isEn();
    const sections = Array.isArray(guideData.sections) ? guideData.sections : [];
    el.innerHTML = sections
      .map((sec) => {
        const title = en ? sec.title_en || sec.title_tr : sec.title_tr || sec.title_en;
        const intro = en ? sec.intro_en || sec.intro_tr : sec.intro_tr || sec.intro_en;
        const itemsHtml = (sec.items || [])
          .map(
            (it) =>
              `<li><kbd>${esc(en ? it.key_en || it.key || "" : it.key || "")}</kbd> ${esc(en ? it.en || it.tr : it.tr || it.en)}</li>`
          )
          .join("");
        return `
          <article class="guide-card">
            <h3>${esc(sec.icon || "")} ${esc(title || "")}</h3>
            ${intro ? `<p style="color:var(--muted);margin-bottom:4px;">${esc(intro)}</p>` : ""}
            <ul>${itemsHtml}</ul>
          </article>
        `;
      })
      .join("");
  }

  function renderAnnouncements() {
    const listEl = $("announcements-list");
    const items = (panoData && panoData.announcements) || [];
    const filtered = items.filter((n) => activeAnnFilter === "all" || classifyNotice(n.kind) === activeAnnFilter);

    const observation = panoData && panoData.sky_observation;
    const observationBox = $("sky-observation-box");
    const skyNow = Number(panoData && panoData.server_unix);
    const skyLabels = {
      comet_passage: ["Kuyruklu yıldız geçişi", "Comet passage"],
      meteor_outburst: ["Meteoroit akışı", "Meteoroid stream"],
      solar_flare_display: ["Güneş korona parlaması", "Solar corona flare"],
    };
    const observed = observation && observation.sky_event;
    const knownSky = observed && skyLabels[observed.kind];
    if (knownSky && Number.isFinite(skyNow) && Number.isFinite(observation.started_unix)
        && Number.isFinite(observation.expires_unix) && observation.expires_unix > skyNow) {
      observationBox.classList.remove("hidden");
      const active = skyNow >= observation.started_unix;
      $("sky-observation-tag").textContent = active
        ? (isEn() ? "SKY OBSERVATION · ACTIVE" : "GÖKYÜZÜ GÖZLEMİ · AKTİF")
        : (isEn() ? "SKY OBSERVATION · NEXT" : "GÖKYÜZÜ GÖZLEMİ · SIRADAKİ");
      $("sky-observation-title").textContent = knownSky[isEn() ? 1 : 0] + " · "
        + trSystemName(observed.system_id, isEn() ? (observed.system_name_en || observed.system_name) : observed.system_name);
      $("sky-observation-summary").textContent = (active ? (isEn() ? "Until " : "Bitiş: ") : (isEn() ? "Starts " : "Başlangıç: "))
        + fmtTime(active ? observation.expires_unix : observation.started_unix)
        + (active ? (isEn() ? ". Follow the violet bearing in the cockpit of that system. Visual only."
          : ". O sistemin kokpitindeki mor gözlem işaretini takip et. Yalnızca görsel.")
          : (isEn() ? ". No active scheduled observation at present." : ". Şu anda zamanlanmış aktif gözlem yok."));
    } else {
      observationBox.classList.add("hidden");
    }

    const ev = panoData && panoData.active_event;
    const evBox = $("active-event-box");
    if (ev && ev.title) {
      evBox.classList.remove("hidden");
      $("active-event-title").textContent = (isEn() && ev.title_en) ? ev.title_en : ev.title;
      const summary = (isEn() && ev.summary_en) ? ev.summary_en : (ev.summary || "");
      const sky = ev.sky_event;
      const skyDetail = sky && sky.system_id
        ? " · " + trSystemName(sky.system_id, isEn() ? (sky.system_name_en || sky.system_name) : sky.system_name)
            + " · " + (isEn() ? "Visual event until " : "Görsel olay bitişi ") + fmtTime(ev.expires_unix)
        : "";
      $("active-event-summary").textContent = summary + skyDetail;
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
    } else if (activeLbTab === "by_bounties") {
      title.textContent = isEn() ? "⚔️ Kragor Hunters (Confirmed Kills)" : "⚔️ Kragor Avcıları (İmha Edilen Akıncılar)";
      head.innerHTML = isEn()
        ? `<tr><th>Rank</th><th>Pilot</th><th>Active Ship</th><th>Kragor Destroyed</th></tr>`
        : `<tr><th>Sıra</th><th>Pilot</th><th>Aktif Gemi</th><th>İmha Edilen Kragor</th></tr>`;
      const rows = lb.by_bounties || [];
      if (rows.length === 0) {
        body.innerHTML = `<tr><td colspan="4" class="muted">${isEn() ? "No Kragor kills recorded yet." : "Henüz Kragor avı kaydı yok."}</td></tr>`;
      } else {
        body.innerHTML = rows.map((r, i) => `
          <tr>
            <td>${rankLabel(i)}</td>
            <td><span class="${r.online ? "online-dot" : "offline-dot"}"></span><strong>${esc(r.pilot_name)}</strong></td>
            <td>${esc(trShipName(r.ship_id, r.ship_name))}</td>
            <td style="color:var(--red); font-weight:700;">💥 ${fmtNum(r.kragor_kills)}</td>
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

    renderStationProjects();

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

  function renderStationProjects() {
    const el = $("station-projects-list");
    if (!el) return;
    const projects = (panoData && panoData.station_projects) || [];
    if (projects.length === 0) {
      el.innerHTML = `<div class="muted">${isEn()
        ? "No station construction projects recorded yet. Discover a new frontier system to start the first cooperative build!"
        : "Henüz istasyon inşaat projesi yok. İlk işbirlikçi istasyon şantiyesini başlatmak için yeni bir sınır sistemi keşfedin!"}</div>`;
      return;
    }

    const active = projects.filter((pr) => pr.status === "active");
    const completed = projects.filter((pr) => pr.status !== "active");
    const ordered = [...active, ...completed];

    el.innerHTML = ordered.map((pr) => {
      const isDone = pr.status === "completed";
      const stName = isEn() ? (pr.name_en || pr.name) : pr.name;
      const sysName = trSystemName(pr.system_id, isEn() ? (pr.system_name_en || pr.system_name) : pr.system_name);
      const kindLbl = (STATION_KIND_LABELS[pr.kind] && (isEn() ? STATION_KIND_LABELS[pr.kind].en : STATION_KIND_LABELS[pr.kind].tr)) || pr.kind;
      const maxPerk = Math.round((Number(pr.max_perk_pct) || 0.25) * 100);
      const pct = isDone ? 100 : (Number(pr.progress_pct) || 0);

      const reqChips = Object.entries(pr.requirements || {}).map(([cid, need]) => {
        const have = Math.min(Number(need) || 0, Number((pr.delivered || {})[cid]) || 0);
        const cLabel = (COMMODITY_LABELS[cid] && (isEn() ? COMMODITY_LABELS[cid].en : COMMODITY_LABELS[cid].tr)) || cid;
        const satisfied = have >= (Number(need) || 0);
        return `<span class="chip ${satisfied ? "done" : ""}">${esc(cLabel)}: ${fmtNum(have)}/${fmtNum(need)}t</span>`;
      }).join("");

      const founders = Array.isArray(pr.founders) ? pr.founders : [];
      const foundersHtml = founders.length > 0
        ? founders.map((f) => `<span class="founder-pill">🏛️ ${esc(f.pilot_name)} · %${Number(f.share_pct).toFixed(1)} (${isEn() ? "perk" : "ayrıcalık"} +%${Number(f.perk_pct).toFixed(1)})</span>`).join("")
        : `<span class="muted" style="font-size:12.5px;">${isEn() ? "No cargo delivered yet — be the first Founder!" : "Henüz malzeme teslim edilmedi — ilk Kurucu Ortak sen ol!"}</span>`;

      const statusBadge = isDone
        ? `<span class="badge" style="color:var(--green);border-color:rgba(72,187,120,0.45);background:rgba(72,187,120,0.12);">✅ ${isEn() ? "Operational" : "Hizmette"}</span>`
        : `<span class="badge event">🏗️ ${isEn() ? "Under Construction" : "İnşaat Halinde"} (${pct}%)</span>`;

      const metaRight = isDone && pr.completed_unix
        ? `${isEn() ? "Completed" : "Tamamlandı"}: ${fmtTime(pr.completed_unix)}`
        : `${isEn() ? "Max Founder Perk" : "Maks Kurucu Payı"}: +%${maxPerk}`;

      return `
        <div class="notice-card ${isDone ? "economy" : "event"}">
          <div class="notice-meta">
            <div>
              ${statusBadge}
              <span class="badge">${esc(sysName)}</span>
              <span class="badge system">${esc(kindLbl)}</span>
            </div>
            <span>${esc(metaRight)}</span>
          </div>
          <div class="notice-text">
            <strong>${esc(stName)}</strong>
            ${pr.description ? `<span class="muted"> — ${esc(pr.description)}</span>` : ""}
          </div>
          ${!isDone ? `
            <div class="progress-track"><div class="progress-fill" style="width:${pct}%"></div></div>
            <div style="font-size:12px;color:var(--muted);">${fmtNum(pr.total_delivered)} / ${fmtNum(pr.total_required)} t (${pct}%)</div>
            <div class="chip-row">${reqChips}</div>
          ` : ""}
          <div class="chip-row" style="margin-top:6px;">${foundersHtml}</div>
        </div>
      `;
    }).join("");
  }


  function nextFlight(projects) {
    let best = null;
    for (const project of Array.isArray(projects) ? projects : []) {
      if (project?.status !== "active" || typeof project.id !== "string"
          || !/^[a-z0-9_]{1,96}$/.test(project.id)) continue;
      const requirements = Object.entries(COMMODITY_LABELS).map(([id, label]) => {
        const needed = Math.max(0, Math.floor(Number(project.requirements?.[id]) || 0));
        const delivered = Math.max(0, Math.floor(Number(project.delivered?.[id]) || 0));
        return { label, needed, left: Math.max(0, needed - delivered) };
      }).filter(({needed}) => Number.isSafeInteger(needed));
      const total = requirements.reduce((sum, row) => sum + row.needed, 0);
      const materials = requirements.filter(({left}) => left > 0);
      const remaining = materials.reduce((sum, row) => sum + row.left, 0);
      if (!remaining) continue;
      const progress = 1 - remaining / total;
      if (!best || progress > best.progress) best = { project, materials, progress };
    }
    return best;
  }

  function renderKragorIntel() {
    const panel = $("kragor-intel");
    if (!panel) return;
    const systems = panoData?.kragor_campaign?.systems;
    panel.hidden = !Array.isArray(systems) || systems.length === 0;
    if (panel.hidden) return;
    const en = isEn();
    $("kragor-intel-title").textContent = en ? "Kragor Intelligence" : "Kragor İstihbaratı";
    $("kragor-intel-body").innerHTML = systems.map(system => {
      const name = en ? system.name_en || system.name : system.name;
      const owner = system.owner === "kragor" ? "Kragor" : en ? "Galactic Federation" : "Galaktik Federasyon";
      const bases = (system.bases || []).map(base => {
        const area = en ? base.anchor_name_en || base.anchor_name : base.anchor_name;
        const state = base.state === "destroyed" ? (en ? "Destroyed" : "Yok edildi")
          : base.state === "active" ? (en ? "Operational" : "Faal")
          : (en ? "Construction ends " : "İnşaat bitişi: ") + new Intl.DateTimeFormat(en ? "en" : "tr",
              {dateStyle:"medium",timeStyle:"short"}).format(new Date(base.ready_unix * 1000));
        const priority = Number.isInteger(base.defense_priority) && base.defense_priority >= 1 && base.defense_priority <= 5
          ? ` · ${en ? "Priority" : "Öncelik"} ${base.defense_priority}/5` : "";
        const guards = Number.isInteger(base.guard_count) && base.guard_count >= 2 && base.guard_count <= 5
          ? ` · ${base.guard_count} ${en ? "guards" : "muhafız"}` : "";
        return `<li>${esc(area)} · ${esc(state)}${base.state === "destroyed" ? "" :
          ` · ${esc(base.hp)}/${esc(base.max_hp)} ${en ? "hull" : "gövde"}${guards}${priority}`}</li>`;
      }).join("");
      return `<h3>${esc(name)} <span>· ${esc(owner)} · ${esc(system.active_bases)}/${esc(system.threshold)}
        ${en ? "active bases" : "faal üs"}</span></h3><ul>${bases}</ul>`;
    }).join("") + `<p>${en ? "Exact locations are hidden. Fly to a search area and scan from the cockpit’s Exploration tab."
      : "Tam konum gizli. Arama bölgesine uçup kokpitte Keşif sekmesinden sinyali tara."}</p>`;
  }

  function renderNextFlight() {
    renderKragorIntel();
    const el = $("next-flight-body");
    $("next-flight-title").textContent = isEn() ? "Next Flight" : "Sıradaki Uçuş";
    if (panoError) {
      el.textContent = isEn() ? "Could not check the construction sites. Try Refresh." : "Şantiyeler kontrol edilemedi. Yenile’ye basıp tekrar dene.";
      return;
    }
    if (!panoData) {
      el.textContent = isEn() ? "Checking for active construction sites…" : "Aktif şantiyeler kontrol ediliyor…";
      return;
    }
    const flight = nextFlight(panoData.station_projects);
    if (!flight) {
      el.innerHTML = `<p>${isEn()
        ? "No construction sites currently need materials. To open a new frontier, scan a warp anomaly and turn in the discovery."
        : "Şu anda malzeme bekleyen şantiye yok. Yeni bir sınır sistemi açmak için warp anomalisini tara ve keşif verisini teslim et."}</p>
        <a class="btn btn-primary" href="${esc(cockpit())}">${isEn() ? "Return to cockpit" : "Kokpite dön"}</a>`;
      return;
    }
    const { project, materials } = flight;
    const station = isEn() ? (project.name_en || project.name) : project.name;
    const system = trSystemName(project.system_id, isEn() ? (project.system_name_en || project.system_name) : project.system_name);
    const cargo = materials.map(({label, left}) =>
      `<li class="chip">${fmtNum(left)} t ${esc(label[lang])}</li>`
    ).join("");
    const href = cockpit(project.id);
    el.innerHTML = `
      <h3>${esc(station)} <span class="muted">· ${esc(system)}</span></h3>
      <p>${isEn() ? "Still needed at the construction site:" : "Şantiyenin beklediği malzemeler:"}</p>
      <ul class="chip-row">${cargo}</ul>
      <p>${isEn()
        ? "Use cargo you already have or check a working station’s market. Sign in before flying so you can deliver from Missions once docked. Contributions earn founder share, not GPL."
        : "Ambarındaki malzemeyi götür veya faal bir istasyonun pazarına bak. Uçmadan önce pilot hesabınla giriş yap; yanaşınca Görevler’den teslim et. Katkın GPL değil, kurucu payı kazandırır."}</p>
      <a class="btn btn-primary" href="${esc(href)}">${isEn() ? "Open route in cockpit" : "Rotayı kokpitte aç"}</a>`;
  }

  async function loadPano() {
    const request = ++panoRequest;
    try {
      const res = await fetch("/api/pano", { cache: "no-store" });
      const data = await res.json();
      if (!res.ok || !data.ok) throw new Error(data.error || "Failed");
      if (request !== panoRequest) return;
      panoData = data;
      panoError = false;
      renderNextFlight();
      if (data.version && $("pano-version")) {
        $("pano-version").textContent = `v${data.version}`;
      }

      $("st-pilots").textContent = fmtNum(data.stats.total_pilots);
      $("st-online").textContent = fmtNum(data.stats.online_pilots);
      $("st-systems").textContent = fmtNum(data.stats.total_systems);
      $("st-missions").textContent = fmtNum(data.stats.completed_missions_total);
      $("st-discoveries").textContent = fmtNum(data.stats.total_discoveries);

      renderAnnouncements();
      renderLeaderboard();
    } catch (err) {
      if (request !== panoRequest) return;
      panoError = true;
      renderNextFlight();
      $("announcements-list").innerHTML = `<div class="card" style="color:var(--red);">${isEn() ? "Failed to load board data" : "Pano verileri yüklenemedi"}: ${esc(err.message)}</div>`;
    }
  }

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
