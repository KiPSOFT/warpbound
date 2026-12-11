(() => {
  const decoder = new TextDecoder("utf-8");
  const encoder = new TextEncoder();

  let wasm = null;
  let memory = null;
  let state = null;
  let navOpen = false;
  let pendingRoute = null;

  let lastCollisionNotice = "";
  let cockpitSwayX = 0;
  let cockpitSwayY = 0;
  const miningSparks = [];

  // Animated Station Hangar Docking / Undocking Transition
  const hangarAnim = {
    mode: "space", // "space" | "entering" | "docked" | "exiting"
    progress: 0,
    stationName: "",
    lastDockedId: null,
  };

  // Preloaded Vector SVG Assets
  const VECTOR_ASSET_URLS = {
    cockpit: "assets/cockpit-frame.svg",
    planet_anayurt: "assets/planet-anayurt.svg",
    planet_demirtasi: "assets/planet-demirtasi.svg",
    planet_mavi_dev: "assets/planet-mavi-dev.svg",
    planet_buzul: "assets/planet-buzul.svg",
    planet_kaya: "assets/moon-kaya.svg",
    station_hub: "assets/station-hub.png",
    station_refinery: "assets/station-refinery.png",
    station_research: "assets/station-research.png",
    station_outpost: "assets/station-outpost.png",
    station_mining: "assets/station-outpost.png",
    asteroid_0: "assets/asteroid-1.png",
    asteroid_1: "assets/asteroid-2.png",
    asteroid_2: "assets/asteroid-3.png",
    ship_mekik: "assets/ship-mekik.png",
    ship_yuk_gemisi: "assets/ship-yuk_gemisi.png",
    ship_madenci: "assets/ship-madenci.png",
    ship_kesif: "assets/ship-kesif.png",
    station_hangar: "assets/station-hangar.jpg",
  };
  const svgAssets = {};
  for (const [key, url] of Object.entries(VECTOR_ASSET_URLS)) {
    const img = new Image();
    img.src = url;
    svgAssets[key] = img;
  }
  function getSvg(key) {
    const img = svgAssets[key];
    return img && img.complete && img.naturalWidth > 0 ? img : null;
  }

  // Multiplayer server state & anonymous localStorage persistence
  const ANON_SAVE_KEY = "yorunge_anon_save";
  let authOpen = false;
  let lastGuestSaveMs = 0;
  function getOrCreateGuestId() {
    try {
      let gid = sessionStorage.getItem("warpbound_guest_id");
      if (!gid) {
        gid = `Misafir-${Math.floor(1000 + Math.random() * 9000)}`;
        sessionStorage.setItem("warpbound_guest_id", gid);
      }
      return gid;
    } catch {
      return `Misafir-${Math.floor(1000 + Math.random() * 9000)}`;
    }
  }
  function getGuestSecret() {
    const key = "warpbound_guest_secret";
    const fresh = () => Array.from(crypto.getRandomValues(new Uint8Array(24)), b => b.toString(16).padStart(2, "0")).join("");
    try {
      const value = sessionStorage.getItem(key) || fresh();
      sessionStorage.setItem(key, value);
      return value;
    } catch {
      return fresh();
    }
  }
  const mp = {
    serverAvailable: false,
    token: localStorage.getItem("yorunge_token") || null,
    pilotName: localStorage.getItem("yorunge_pilot") || null,
    email: localStorage.getItem("yorunge_email") || null,
    guestId: getOrCreateGuestId(),
    guestSecret: getGuestSecret(),
    lastSync: null,
    syncing: false,
    hydrated: false,
    lastCargoOre: 0,
    lastGlobalNoticeId: 0,
  };

  const SERVER_AUTH_CMDS = new Set([
    "dock",
    "undock",
    "refuel",
    "repair_hull",
    "emergency_refuel",
    "start_autopilot",
    "cancel_autopilot",
    "toggle_autopilot_turbo",
    "accept_mission",
    "deliver_mission",
    "buy_commodity",
    "sell_commodity",
    "buy_upgrade",
    "buy_ship",
    "complete_scan",
    "deliver_discoveries",
    "mine_ore",
    "claim_bounty",
  ]);

  // Input state
  const keys = {
    ArrowUp: false,
    ArrowDown: false,
    ArrowLeft: false,
    ArrowRight: false,
    KeyW: false,
    KeyS: false,
    KeyA: false,
    KeyD: false,
    KeyQ: false,
    KeyE: false,
    ShiftLeft: false,
    ShiftRight: false,
    KeyX: false,
  };
  const touchThrust = { fwd: 0, strafe: 0 };
  let mouseSteerX = 0;
  let mouseSteerY = 0;
  let dragActive = false;
  let lastPointerX = 0;
  let lastPointerY = 0;
  let dragDeltaX = 0;
  let dragDeltaY = 0;

  // DOM refs
  const bgCanvas = document.getElementById("space-bg-canvas");
  const bgCtx = bgCanvas.getContext("2d");
  const space3dCanvas = document.getElementById("space3d-canvas");
  const space3d = window.YorungeSpace3D ? new window.YorungeSpace3D(space3dCanvas) : null;
  const canvas = document.getElementById("cockpit-canvas");
  const ctx = canvas.getContext("2d");
  const radarCanvas = document.getElementById("radar-canvas");
  const radarCtx = radarCanvas.getContext("2d");
  const gaugeFlightCanvas = document.getElementById("gauge-flight-canvas");
  const gaugeFlightCtx = gaugeFlightCanvas ? gaugeFlightCanvas.getContext("2d") : null;
  const gaugeShipCanvas = document.getElementById("gauge-ship-canvas");
  const gaugeShipCtx = gaugeShipCanvas ? gaugeShipCanvas.getContext("2d") : null;
  const sysMapCanvas = document.getElementById("system-map-canvas");
  const sysMapCtx = sysMapCanvas.getContext("2d");
  const starMapCanvas = document.getElementById("star-map-canvas");
  const starMapCtx = starMapCanvas.getContext("2d");

  const elSystem = document.getElementById("hud-system");
  const elHeading = document.getElementById("hud-heading");
  const elPitch = document.getElementById("hud-pitch");
  const elStatus = document.getElementById("hud-status");
  const elNotice = document.getElementById("notice-bar");
  const elSpeed = document.getElementById("hud-speed");
  const elBarSpeed = document.getElementById("bar-speed");
  const elTarget = document.getElementById("hud-target");
  const elApBox = document.getElementById("hud-ap-box");
  const elApStage = document.getElementById("hud-ap-stage");
  const elApEta = document.getElementById("hud-ap-eta");
  const elFuel = document.getElementById("hud-fuel");
  const elBarFuel = document.getElementById("bar-fuel");
  const elShip = document.getElementById("hud-ship");
  const elCargo = document.getElementById("hud-cargo");
  const elWarp = document.getElementById("hud-warp");
  const elCredits = document.getElementById("hud-credits");

  const btnNav = document.getElementById("btn-nav");
  const btnNavClose = document.getElementById("btn-nav-close");
  const navModal = document.getElementById("nav-modal");
  const navSubtitle = document.getElementById("nav-subtitle");
  const navToast = document.getElementById("nav-toast");

  let navToastTimer = null;
  function showNavToast(msg, isError = false) {
    if (!msg) return;
    elNotice.textContent = msg;
    if (window.YorungeAudio) {
      if (isError) window.YorungeAudio.playError();
      else window.YorungeAudio.playSuccess();
    }
    if (navToast) {
      navToast.textContent = msg;
      navToast.classList.toggle("error", Boolean(isError));
      navToast.classList.remove("hidden");
      clearTimeout(navToastTimer);
      navToastTimer = setTimeout(() => navToast.classList.add("hidden"), 4500);
    }
  }

  let uiPointerDown = false;
  window.addEventListener("pointerdown", () => {
    uiPointerDown = true;
    if (window.YorungeAudio) window.YorungeAudio.ensureStarted();
  }, true);
  window.addEventListener("pointerup", () => { uiPointerDown = false; }, true);
  window.addEventListener("pointercancel", () => { uiPointerDown = false; }, true);

  // Localization shorthand (TR / EN)
  const I = window.I18N;
  const t = (k, p) => I.t(k, p);
  const isEn = () => I.getLang() === "en";

  const btnAudio = document.getElementById("btn-audio");
  function syncAudioButton() {
    if (!btnAudio || !window.YorungeAudio) return;
    btnAudio.textContent = window.YorungeAudio.muted ? t("btn_audio_off") : t("btn_audio_on");
  }
  if (btnAudio) {
    syncAudioButton();
    btnAudio.onclick = () => {
      if (window.YorungeAudio) {
        window.YorungeAudio.toggleMute();
        window.YorungeAudio.playLcarsClick();
        syncAudioButton();
      }
    };
  }

  const btnLang = document.getElementById("btn-lang");
  if (btnLang) {
    btnLang.onclick = () => {
      if (window.YorungeAudio) window.YorungeAudio.playLcarsClick();
      I.toggleLang();
    };
  }

  // External 3rd-Person Chase / 360° Orbit Camera state
  const camState = {
    external: false,
    orbitYaw: 0.48,
    orbitPitch: 0.24,
    zoom: 36,
    bankAngle: 0,
  };
  const btnCam = document.getElementById("btn-cam");
  function syncCamButton() {
    if (!btnCam) return;
    btnCam.innerHTML = camState.external ? t("btn_cam_external_html") : t("btn_cam_cockpit_html");
    btnCam.classList.toggle("accent", camState.external);
    const deckEl = document.getElementById("cockpit-console");
    if (deckEl) deckEl.classList.toggle("external-cam", camState.external);
    const deckCamBtn = document.getElementById("deck-btn-cam");
    if (deckCamBtn) deckCamBtn.classList.toggle("active", camState.external);
  }
  function setCameraMode(external, opts) {
    camState.external = Boolean(external);
    if (opts) {
      if (typeof opts.orbitYaw === "number") camState.orbitYaw = opts.orbitYaw;
      if (typeof opts.orbitPitch === "number") camState.orbitPitch = opts.orbitPitch;
      if (typeof opts.zoom === "number") camState.zoom = opts.zoom;
    } else if (camState.external) {
      camState.orbitYaw = 0.48;
      camState.orbitPitch = 0.24;
      camState.zoom = 36;
    }
    syncCamButton();
  }
  function toggleCameraMode() {
    if (window.YorungeAudio) window.YorungeAudio.playLcarsClick();
    setCameraMode(!camState.external);
  }
  if (btnCam) {
    btnCam.onclick = toggleCameraMode;
  }

  // Far-Right Physical Cockpit Switch Bank interactive shortcuts
  const deckBtnNav = document.getElementById("deck-btn-nav");
  if (deckBtnNav) deckBtnNav.onclick = () => (navOpen ? closeNav() : openNav());
  const deckBtnCam = document.getElementById("deck-btn-cam");
  if (deckBtnCam) deckBtnCam.onclick = toggleCameraMode;
  const deckBtnSfx = document.getElementById("deck-btn-sfx");
  if (deckBtnSfx) deckBtnSfx.onclick = () => btnAudio && btnAudio.click();
  const deckBtnAcc = document.getElementById("deck-btn-acc");
  if (deckBtnAcc) deckBtnAcc.onclick = () => openAuthModal("register");

  I.onChange(() => {
    lastMissionHudSig = "";
    syncAudioButton();
    syncCamButton();
    if (state) {
      if (state.docked_station_id) {
        const curSysObj = state.systems.find((s) => s.id === state.system_id);
        const stObj = curSysObj?.stations.find((s) => s.id === state.docked_station_id);
        hangarAnim.stationName = I.trStation(state.docked_station_id, stObj ? stObj.name : state.docked_station_id);
      }
      updateHudFromState();
      if (navOpen) renderNavContent();
      else renderCommsTab();
    } else {
      renderCommsTab();
    }
    if (authOpen) {
      const activeTab = document.querySelector(".auth-tab-btn.active")?.dataset.authTab || "register";
      setAuthTab(activeTab);
    }
  });
  I.applyDom();
  syncAudioButton();
  syncCamButton();

  const btnDock = document.getElementById("btn-dock");
  const btnUndock = document.getElementById("btn-undock");
  const btnMine = document.getElementById("btn-mine");
  const btnScan = document.getElementById("btn-scan");
  const btnFireLaser = document.getElementById("btn-fire-laser");
  const btnAutoLock = document.getElementById("btn-auto-lock");
  const btnApTurbo = document.getElementById("btn-ap-turbo");
  const btnCancelAp = document.getElementById("btn-cancel-ap");

  const rpBar = document.getElementById("route-preview-bar");
  const rpTitle = document.getElementById("rp-title");
  const rpMeta = document.getElementById("rp-meta");
  const rpError = document.getElementById("rp-error");
  const btnRpConfirm = document.getElementById("btn-rp-confirm");
  const btnRpCancel = document.getElementById("btn-rp-cancel");

  function readWasmString(ptr) {
    const len = wasm.out_len();
    const bytes = new Uint8Array(memory.buffer, ptr, len);
    return decoder.decode(bytes);
  }

  function sendCommandLocal(obj) {
    const payload = encoder.encode(JSON.stringify(obj));
    const ptr = wasm.alloc(payload.length);
    new Uint8Array(memory.buffer, ptr, payload.length).set(payload);
    const outPtr = wasm.handle_command(ptr, payload.length);
    const respStr = readWasmString(outPtr);
    wasm.dealloc(ptr, payload.length);
    try {
      return JSON.parse(respStr);
    } catch {
      return { ok: false, error: "Yanıt çözümlenemedi." };
    }
  }

  let globalBannerTimer = null;
  function showGlobalBanner(text, isPenalty = false) {
    const el = document.getElementById("global-banner");
    if (!el || !text) return;
    el.textContent = text;
    el.className = isPenalty ? "global-banner penalty" : "global-banner";
    clearTimeout(globalBannerTimer);
    globalBannerTimer = setTimeout(() => el.classList.add("hidden"), 6500);
  }

  const pendingScanSyncs = new Set();
  let actionsInFlight = 0;
  let deliveringDiscoveries = false;
  let deliverSafetyTimer = null;

  function triggerDeliverDiscoveries() {
    if (deliveringDiscoveries) return;
    deliveringDiscoveries = true;
    clearTimeout(deliverSafetyTimer);
    deliverSafetyTimer = setTimeout(() => {
      if (deliveringDiscoveries) {
        deliveringDiscoveries = false;
        syncWithServer();
        refreshState(true);
      }
    }, 35000);
    const btnDel = document.getElementById("btn-deliver-exp");
    if (btnDel) {
      btnDel.disabled = true;
      btnDel.textContent = isEn() ? "⏳ Decoding..." : "⏳ Çözümleniyor...";
    }
    document.querySelectorAll("[data-exp-deliver], [data-mh-deliver-exp]").forEach((el) => {
      el.disabled = true;
      el.textContent = isEn() ? "⏳ Decoding..." : "⏳ Çözümleniyor...";
    });
    sendCommand({ cmd: "deliver_discoveries" });
    if (!mp.serverAvailable || !mp.token) {
      deliveringDiscoveries = false;
      refreshState(true);
      saveGuestStateToLocalStorage(true);
    }
  }

  let lastDynWorldSig = "";
  let pendingVisibilityResync = false;
  function applyServerSyncPayload(sync, forceNavRedraw = true, fromBackgroundSync = false) {
    if (!sync || !sync.ok) return;
    if (fromBackgroundSync && actionsInFlight > 0) return;
    const prevChatCount = ((mp.lastSync && mp.lastSync.station_chat) || []).length + ((mp.lastSync && mp.lastSync.direct_messages) || []).length;
    mp.lastSync = sync;
    // Only push dynamic_systems / dynamic_stations into WASM & i18n when they actually change
    // (avoids re-parsing 50+ KB of system JSON & rebuilding asteroids on the main thread every sync!).
    const dynSys = sync.dynamic_systems || [];
    const dynSt = sync.dynamic_stations || [];
    const dynSig = `${dynSys.map((s) => `${s.id}:${s.map_x}:${s.map_y}:${(s.stations || []).length}:${(s.bodies || []).length}`).join(",")}|${dynSt.map((s) => s.id).join(",")}`;
    const dynChanged = dynSig !== lastDynWorldSig;
    if (dynChanged) {
      lastDynWorldSig = dynSig;
      if ((dynSys.length > 0 || dynSt.length > 0) && typeof I.registerDynamicTranslations === "function") {
        I.registerDynamicTranslations(dynSys, dynSt);
      }
    }
    const payload = { ...sync };
    if (pendingVisibilityResync) {
      payload.force_pose = true;
      pendingVisibilityResync = false;
    }
    if (!dynChanged) {
      delete payload.dynamic_systems;
      delete payload.dynamic_stations;
    }
    if (fromBackgroundSync && pendingScanSyncs.size > 0 && sync.exploration) {
      payload.exploration = { ...sync.exploration, pending_data: undefined };
    }
    sendCommandLocal({ ...payload, cmd: "sync_from_server" });
    refreshState(forceNavRedraw);
    const nextChatCount = ((sync.station_chat || []).length) + ((sync.direct_messages || []).length);
    if (!forceNavRedraw && navOpen && activeTab === "comms" && nextChatCount !== prevChatCount) {
      renderCommsTab();
    }
    mp.lastCargoOre = cargoOwnedQty("cevher");
    // Show any new global universe announcements (mission timeout penalties, etc.)
    const gns = sync.global_notices || [];
    if (gns.length > 0) {
      if (mp.lastGlobalNoticeId === 0) {
        // Initialize watermark on first sync so old notices don't replay on login
        mp.lastGlobalNoticeId = gns[gns.length - 1].id;
      } else {
        for (const gn of gns) {
          if (gn.id > mp.lastGlobalNoticeId) {
            mp.lastGlobalNoticeId = gn.id;
            showGlobalBanner(I.trMsg(gn.text), gn.kind === "penalty");
          }
        }
      }
    }
  }

  function sendCommand(obj) {
    // If logged into authoritative multiplayer server, forward authoritative commands!
    if (mp.serverAvailable && mp.token && SERVER_AUTH_CMDS.has(obj.cmd)) {
      actionsInFlight++;
      if (obj.cmd === "complete_scan" && obj.body_id) {
        pendingScanSyncs.add(obj.body_id);
      }
      const actionPayload = obj.cmd === "dock" && state && Array.isArray(state.pos)
        ? { ...obj, pos: state.pos, token: mp.token }
        : { ...obj, token: mp.token };
      fetch("/api/action", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(actionPayload),
      })
        .then((r) => r.json())
        .then((res) => {
          actionsInFlight = Math.max(0, actionsInFlight - 1);
          if (obj.cmd === "complete_scan" && obj.body_id) {
            pendingScanSyncs.delete(obj.body_id);
          }
          if (obj.cmd === "deliver_discoveries") {
            deliveringDiscoveries = false;
          }
          if (res.ok && res.sync) {
            if (res.message) showNavToast(I.trMsg(res.message), false);
            applyServerSyncPayload(res.sync);
          } else if (res.error) {
            showNavToast(I.trMsg(res.error), true);
            if (obj.cmd === "deliver_discoveries") refreshState(true);
          }
        })
        .catch(() => {
          actionsInFlight = Math.max(0, actionsInFlight - 1);
          if (obj.cmd === "complete_scan" && obj.body_id) {
            pendingScanSyncs.delete(obj.body_id);
          }
          if (obj.cmd === "deliver_discoveries") {
            deliveringDiscoveries = false;
            refreshState(true);
          }
          showNavToast(t("server_comm_err"), true);
        });
      if (obj.cmd === "start_autopilot" || obj.cmd === "cancel_autopilot" || obj.cmd === "toggle_autopilot_turbo") {
        return sendCommandLocal(obj);
      }
      return { ok: true, message: t("processing") };
    }
    const res = sendCommandLocal(obj);
    if (!res.ok && res.error) {
      showNavToast(I.trMsg(res.error), true);
    } else if (res.ok && res.message && obj.cmd !== "preview_route") {
      showNavToast(I.trMsg(res.message), false);
    }
    if (res.ok && !mp.token && obj.cmd !== "preview_route") {
      refreshState();
      saveGuestStateToLocalStorage(true);
    }
    return res;
  }

  function refreshState(forceNavRedraw = false) {
    const ptr = wasm.get_state_json();
    state = JSON.parse(readWasmString(ptr));
    // Always catch completed local scans immediately regardless of which refreshState() observed it!
    if (
      activeScanBodyId &&
      state?.exploration &&
      !state.exploration.scan_active &&
      Array.isArray(state.exploration.scanned_bodies) &&
      state.exploration.scanned_bodies.includes(activeScanBodyId)
    ) {
      const finishedId = activeScanBodyId;
      activeScanBodyId = null;
      if (mp.serverAvailable && mp.token) {
        sendCommand({ cmd: "complete_scan", body_id: finishedId });
      } else {
        saveGuestStateToLocalStorage(true);
      }
    }
    updateHudFromState();
    // Never wipe & rebuild Seyrüsefer DOM while user is clicking or on rapid ticks!
    if (navOpen && forceNavRedraw && !uiPointerDown) {
      renderNavContent();
    }
  }

  function fmtNum(n) {
    return Math.round(n).toLocaleString(isEn() ? "en-US" : "tr-TR");
  }

  function fmtDist(m) {
    if (m >= 1000) return `${(m / 1000).toFixed(2)} km`;
    return `${Math.round(m)} m`;
  }

  function openNav() {
    navOpen = true;
    navModal.classList.remove("hidden");
    mouseSteerX = 0;
    mouseSteerY = 0;
    refreshState(true);
  }

  function closeNav() {
    navOpen = false;
    navModal.classList.add("hidden");
    pendingRoute = null;
    rpBar.classList.add("hidden");
  }

  function showRoutePreview(systemId, stationId, bodyId) {
    const resp = sendCommand({
      cmd: "preview_route",
      system_id: systemId,
      station_id: stationId || null,
      body_id: bodyId || null,
    });
    if (!resp.ok || !resp.preview) return;
    const p = resp.preview;
    pendingRoute = p;
    rpBar.classList.remove("hidden");
    const routeTargetName = I.trEntity(p.station_id || p.body_id || p.system_id, p.name);
    rpTitle.textContent = p.is_warp
      ? `${isEn() ? "Warp Route" : "Warp Rotası"}: ${routeTargetName}`
      : `${isEn() ? "Autopilot Route" : "Otopilot Rotası"}: ${routeTargetName}`;
    const distTxt = p.is_warp
      ? `${p.distance_ly.toFixed(1)} ${t("unit_ly")}${p.hops > 1 ? (isEn() ? ` (${p.hops} hops)` : ` (${p.hops} aktarmalı sıçrama)`) : ""}`
      : fmtDist(p.distance_m);
    rpMeta.textContent = isEn()
      ? `Distance: ${distTxt} · ETA: ${Math.ceil(p.estimated_sec)}s · Fuel Cost: ${Math.round(p.fuel_cost)}`
      : `Mesafe: ${distTxt} · Tahmini Süre: ${Math.ceil(p.estimated_sec)} sn · Yakıt Maliyeti: ${Math.round(p.fuel_cost)}`;
    if (p.error) {
      rpError.textContent = I.trMsg(p.error);
      rpError.classList.remove("hidden");
      btnRpConfirm.disabled = true;
    } else if (p.low_fuel_warning) {
      rpError.textContent = isEn()
        ? `⚠️ Warning: Insufficient fuel for this route (${Math.round(p.fuel_cost)} required, ${Math.round(state?.fuel || 0)} available). Autopilot will stop automatically if fuel runs out.`
        : `⚠️ ${p.low_fuel_warning}`;
      rpError.classList.remove("hidden");
      btnRpConfirm.disabled = false;
      btnRpConfirm.textContent = isEn()
        ? "Engage Anyway (Low Fuel)"
        : "Yine de Başlat (Yakıt Yetersiz)";
    } else {
      rpError.classList.add("hidden");
      btnRpConfirm.disabled = false;
      btnRpConfirm.textContent = p.is_warp
        ? (isEn() ? "Engage Warp Autopilot" : "Warp Otopilotunu Başlat")
        : t("btn_confirm_ap");
    }
  }

  function updateHudFromState() {
    if (!state) return;
    elSystem.textContent = I.trSystem(state.system_id, state.system_name);
    elStatus.textContent = I.trStatus(state.status, state.status_label);
    elNotice.textContent = I.trMsg(state.notice || "");
    elSpeed.textContent = `${Math.round(state.speed)} m/s`;
    elBarSpeed.style.width = `${Math.min(100, (state.speed / Math.max(1, state.max_speed)) * 100)}%`;

    elFuel.textContent = `${Math.round(state.fuel)} / ${Math.round(state.max_fuel)}`;
    elBarFuel.style.width = `${Math.min(100, (state.fuel / Math.max(1, state.max_fuel)) * 100)}%`;

    elShip.textContent = I.trShip(state.ship_id, state.ship_name);
    elCargo.textContent = `${state.cargo_used}/${state.cargo_cap}t`;
    elWarp.textContent = `${state.warp_range.toFixed(1)} ${t("unit_ly")}`;
    elCredits.textContent = `${fmtNum(state.credits)} ${t("unit_cr")}`;

    const elHull = document.getElementById("hud-hull");
    if (elHull && typeof state.hull === "number") {
      const maxH = Math.max(1, state.max_hull || 100);
      const pct = Math.max(0, Math.min(100, Math.round((state.hull / maxH) * 100)));
      elHull.textContent = `🛡️ %${pct}`;
      elHull.style.color = pct <= 30 ? "#ff6b6b" : pct <= 60 ? "var(--amber)" : "var(--cyan)";
    }
    const dmgVig = document.getElementById("damage-vignette");
    if (dmgVig) {
      const flash = Math.max(0, Math.min(1, Number(state.damage_flash) || 0));
      dmgVig.style.opacity = flash > 0.02 ? flash.toFixed(2) : "0";
    }
    const hazBanner = document.getElementById("hazard-banner");
    if (hazBanner) {
      const maxH = Math.max(1, state.max_hull || 100);
      const lowHull = typeof state.hull === "number" && (state.hull / maxH) <= 0.30;
      const haz = state.hazard_warning;
      if (haz || lowHull) {
        hazBanner.classList.remove("hidden");
        hazBanner.textContent = haz
          ? `⚠️ ${haz}${lowHull ? " · GÖVDE KRİTİK!" : ""}`
          : (isEn() ? "⚠️ HULL CRITICAL — DOCK FOR REPAIR!" : "⚠️ GÖVDE KRİTİK — TAMİR İÇİN İSTASYONA YANAŞIN!");
      } else {
        hazBanner.classList.add("hidden");
      }
    }

    if (state.can_mine) {
      btnMine.classList.remove("hidden");
      btnMine.innerHTML = state.mining_active ? t("ctx_mine_stop_html") : t("ctx_mine_html");
    } else {
      btnMine.classList.add("hidden");
    }

    const exp = state.exploration;
    if (exp && exp.scan_active) {
      btnScan.classList.remove("hidden");
      btnScan.textContent = isEn()
        ? `Scanning... ${Math.round(exp.scan_progress * 100)}%`
        : `Taranıyor... %${Math.round(exp.scan_progress * 100)}`;
    } else if (exp && exp.can_scan_id) {
      btnScan.classList.remove("hidden");
      btnScan.textContent = t("scan_prompt", { name: I.trEntity(exp.can_scan_id, exp.can_scan_name) });
    } else {
      btnScan.classList.add("hidden");
    }

    if (state.combat && Array.isArray(state.combat.pending_bounties) && state.combat.pending_bounties.length > 0) {
      const bounties = state.combat.pending_bounties.slice();
      sendCommandLocal({ cmd: "ack_bounties" });
      for (const b of bounties) {
        if (mp.serverAvailable && mp.token) {
          sendCommand({ cmd: "claim_bounty", raider_id: b.id, raider_name: b.name, bounty: b.bounty });
        }
        showNavToast(`💥 ${b.name} yok edildi! (+${b.bounty} GPL)`, false);
      }
    }

    if (btnFireLaser && btnAutoLock) {
      const c = state.combat;
      const showCombat = Boolean(!state.docked_station_id && c && c.nearby_raiders > 0);
      if (showCombat) {
        btnFireLaser.classList.remove("hidden");
        btnAutoLock.classList.remove("hidden");
        if (c.locked) {
          const hpPct = Math.max(0, Math.round((c.locked.hp / Math.max(1, c.locked.max_hp)) * 100));
          btnFireLaser.innerHTML = c.locked.in_range
            ? `⚡ Ateş Et: ${c.locked.name.split(" ")[0]} (%${hpPct}) <kbd>X</kbd>`
            : `⚡ Menzil Dışı (${(c.locked.dist / 1000).toFixed(1)} km) <kbd>X</kbd>`;
          btnFireLaser.disabled = !c.locked.in_range;
        } else {
          btnFireLaser.innerHTML = `⚡ Lazer Ateşle <kbd>X</kbd>`;
          btnFireLaser.disabled = true;
        }
        btnAutoLock.innerHTML = c.auto_lock
          ? `🎯 Oto-Kilit: AÇIK <kbd>R</kbd>`
          : `🎯 Oto-Kilit: KAPALI <kbd>R</kbd>`;
        btnAutoLock.classList.toggle("primary", Boolean(c.auto_lock));
        btnAutoLock.classList.toggle("accent", !c.auto_lock);
      } else {
        btnFireLaser.classList.add("hidden");
        btnAutoLock.classList.add("hidden");
      }
    }

    if (state.autopilot) {
      elApBox.classList.remove("hidden");
      const turboOn = Boolean(state.autopilot.turbo);
      const canTurbo = state.autopilot.stage === "Seyir" || state.autopilot.stage === "Hizalanıyor";
      elApStage.textContent = `${I.trApStage(state.autopilot.stage, state.autopilot.stage)}${turboOn ? " ⚡" : ""}: ${I.trEntity(state.autopilot.target_system_id, state.autopilot.target_name)}`;
      elApEta.textContent = `${Math.ceil(state.autopilot.eta_sec)}s`;
      btnCancelAp.classList.remove("hidden");
      if (btnFireLaser) {
    btnFireLaser.onclick = () => {
      const r = sendCommandLocal({ cmd: "fire_weapon" });
      if (!r.ok && r.error) showNavToast(r.error, true);
      refreshState();
    };
  }
  if (btnAutoLock) {
    btnAutoLock.onclick = () => {
      const r = sendCommandLocal({ cmd: "toggle_auto_lock" });
      if (r.message) showNavToast(r.message, false);
      refreshState();
    };
  }
  if (btnApTurbo) {
        if (canTurbo) {
          btnApTurbo.classList.remove("hidden");
          btnApTurbo.classList.toggle("primary", turboOn);
          btnApTurbo.classList.toggle("accent", !turboOn);
          btnApTurbo.innerHTML = turboOn
            ? (isEn() ? `⚡ Turbo: ON <kbd>Shift</kbd>` : `⚡ Turbo: AÇIK <kbd>Shift</kbd>`)
            : `⚡ Turbo <kbd>Shift</kbd>`;
        } else {
          btnApTurbo.classList.add("hidden");
        }
      }
    } else {
      elApBox.classList.add("hidden");
      btnCancelAp.classList.add("hidden");
      if (btnApTurbo) btnApTurbo.classList.add("hidden");
    }

    if (state.docked_station_id) {
      btnUndock.classList.remove("hidden");
      btnDock.classList.add("hidden");
    } else {
      btnUndock.classList.add("hidden");
      if (state.can_dock_station && !state.autopilot) {
        const dockStName = I.trEntity("", state.can_dock_station);
        btnDock.textContent = isEn() ? `${dockStName} — Dock [F]` : `${dockStName} — Yanaş [F]`;
        btnDock.classList.remove("hidden");
      } else {
        btnDock.classList.add("hidden");
      }
    }

    // Red Out-of-Fuel Emergency Alert & User Confirmation Banner
    const fuelAlertEl = document.getElementById("fuel-alert-banner");
    if (fuelAlertEl) {
      if (state.fuel <= 0.5 && !state.docked_station_id) {
        const estCost = Math.ceil(Math.max(0, state.max_fuel - state.fuel) * 2.2);
        const descEl = document.getElementById("fuel-alert-desc");
        const btnEl = document.getElementById("btn-emergency-refuel");
        if (descEl) descEl.textContent = t("fuel_alert_desc", { cost: fmtNum(estCost) });
        if (btnEl) btnEl.textContent = t("fuel_alert_btn", { cost: fmtNum(estCost) });
        fuelAlertEl.classList.remove("hidden");
      } else {
        fuelAlertEl.classList.add("hidden");
      }
    }

    // Trigger animated station entry / launch transitions + sound effects!
    const curDocked = state.docked_station_id || null;
    if (curDocked && curDocked !== hangarAnim.lastDockedId) {
      const curSysObj = state.systems.find((s) => s.id === state.system_id);
      const stObj = curSysObj?.stations.find((s) => s.id === curDocked);
      hangarAnim.stationName = I.trStation(curDocked, stObj ? stObj.name : curDocked);
      hangarAnim.mode = "entering";
      hangarAnim.progress = 0;
      if (window.YorungeAudio) window.YorungeAudio.playDock();
    } else if (!curDocked && hangarAnim.lastDockedId) {
      hangarAnim.mode = "exiting";
      hangarAnim.progress = 0;
      if (window.YorungeAudio) window.YorungeAudio.playUndock();
    }
    hangarAnim.lastDockedId = curDocked;

    // Trigger shield bounce sound when asteroid collision notice fires
    if (state.notice && state.notice !== lastCollisionNotice && state.notice.includes("Deflektör kalkanı")) {
      lastCollisionNotice = state.notice;
      if (window.YorungeAudio) window.YorungeAudio.playCollision();
    }

    // Target display
    let targetName = t("lbl_no_target");
    const curSys = state.systems.find((s) => s.id === state.system_id);
    if (curSys && state.target_id) {
      const st = curSys.stations.find((s) => s.id === state.target_id);
      const bd = curSys.bodies.find((b) => b.id === state.target_id);
      if (st) targetName = `${I.trStation(st.id, st.name)} (${fmtDist(st.dist_m)})`;
      else if (bd) targetName = `${I.trBody(bd.id, bd.name)} (${fmtDist(bd.dist_m)})`;
    }
    elTarget.textContent = targetName;
    updateMissionHud();
  }

  function cargoOwnedQty(commodityId) {
    if (!state?.cargo) return 0;
    const found = state.cargo.find((c) => c.id === commodityId);
    return found ? found.amount : 0;
  }

  let lastMissionHudSig = "";
  let lastActiveMissionCount = -1;
  let lastGuestExpireNotice = "";
  function isWarpAnomalyBody(b) {
    return Boolean(b && (b.kind === "anomaly" || b.kind === "route" || String(b.id || "").endsWith("_anomali")));
  }

  function getAnomalyUnlockInfo(body, sys) {
    if (!isWarpAnomalyBody(body) || !state) return { unlocked: true, have: 0, need: 0 };
    const exp = state.exploration || {};
    const scanned = Array.isArray(exp.scanned_bodies) ? exp.scanned_bodies : [];
    const alreadyScanned = scanned.includes(body.id);
    if (body.id === "sinir_anomali") {
      const nonAnomScanned = scanned.filter((id) => !String(id).endsWith("_anomali")).length;
      const need = 2;
      return { unlocked: alreadyScanned || nonAnomScanned >= need, have: Math.min(nonAnomScanned, need), need, scope: "any" };
    }
    const sysNonAnom = (sys && Array.isArray(sys.bodies) ? sys.bodies : []).filter((x) => !isWarpAnomalyBody(x));
    const need = Math.max(1, Math.min(sysNonAnom.length, Math.max(3, Math.ceil(sysNonAnom.length * 0.75))));
    const have = sysNonAnom.filter((x) => scanned.includes(x.id)).length;
    return { unlocked: alreadyScanned || have >= need, have: Math.min(have, need), need, scope: "system" };
  }

  function getStarterExplorationQuest() {
    if (!state) return null;
    const exp = state.exploration || {};
    const scanned = Array.isArray(exp.scanned_bodies) ? exp.scanned_bodies : [];
    const pending = Array.isArray(exp.pending_data) ? exp.pending_data : [];
    const charted = Array.isArray(exp.charted_routes) ? exp.charted_routes : [];
    const hasPendingAnom = pending.some((pd) => pd.body_id === "sinir_anomali" || pd.lane_id === "sinir_karanlik");
    const sinirScanned = scanned.includes("sinir_anomali");
    // Completed once sinir_anomali has been scanned AND delivered (or route already charted)
    if ((sinirScanned && !hasPendingAnom) || charted.includes("sinir_karanlik")) {
      return null;
    }
    const nonAnomScanned = scanned.filter((id) => !String(id).endsWith("_anomali")).length;
    const curSys = (state.systems || []).find((s) => s.id === state.system_id);

    if (nonAnomScanned < 2) {
      // Step 1: Scan 2 celestial bodies to decode the frontier warp signal coordinates
      const unscanned = (curSys && curSys.bodies ? curSys.bodies : [])
        .filter((b) => !isWarpAnomalyBody(b) && !scanned.includes(b.id))
        .sort((a, b) => (a.dist_m || 0) - (b.dist_m || 0));
      const nextBody = unscanned[0] || null;
      return {
        step: 1,
        title: isEn() ? "First Discovery: Decode Frontier Signal (1/3)" : "İlk Keşif: Sınır Sinyalini Çöz (1/3)",
        detail: isEn()
          ? `Approach & scan 2 celestial bodies with [T] to unlock Warp Signature coordinates (${nonAnomScanned}/2)`
          : `Warp İzi rotasını açmak için 2 gök cismini [T] ile tara (${nonAnomScanned}/2)`,
        rewardText: isEn() ? "Unlocks Warp Signature Route" : "Ödül: Warp İzi Rotası Açılır",
        apSys: nextBody ? state.system_id : "merkez",
        apSt: null,
        apBody: nextBody ? nextBody.id : null,
        canDeliverExp: false,
      };
    }

    if (!sinirScanned) {
      // Step 2: Fly to Frontier System and scan the unlocked Warp Signature
      const inSinir = state.system_id === "sinir";
      return {
        step: 2,
        title: isEn() ? "First Discovery: Scan Warp Signature (2/3)" : "İlk Keşif: Warp İzini Tara (2/3)",
        detail: isEn()
          ? (inSinir
              ? "Signal decoded! Fly to Dark Belt Warp Signature and press [T] to scan."
              : "Signal decoded! Jump to Frontier System (via Belt if needed) and scan Dark Belt Warp Signature.")
          : (inSinir
              ? "Sinyal çözüldü! Karanlık Kuşak Warp İzi'ne uçup [T] ile tara."
              : "Sinyal çözüldü! Sınır Sistemi'ne git (Kuşak aktarmalı) ve Karanlık Kuşak Warp İzi'ni [T] ile tara."),
        rewardText: isEn() ? "Reward: 1,100+ GPL & New System Route" : "Ödül: 1.100+ GPL & Yeni Sistem Rotası",
        apSys: "sinir",
        apSt: inSinir ? null : "sinir_arastirma",
        apBody: inSinir ? "sinir_anomali" : null,
        canDeliverExp: false,
      };
    }

    // Step 3: Deliver scanned warp signature data to Frontier Research Station
    const atResearch = state.docked_station_id === "sinir_arastirma";
    return {
      step: 3,
      title: isEn() ? "First Discovery: Deliver Research Data (3/3)" : "İlk Keşif: Keşif Verisini Teslim Et (3/3)",
      detail: isEn()
        ? (atResearch
            ? "Docked at Frontier Research Station! Deliver your warp signature data now."
            : "Return to Frontier Research Station and deliver your warp signature data.")
        : (atResearch
            ? "Sınır Araştırma İstasyonu'ndasın! Warp İzi verisini hemen teslim et."
            : "Sınır Araştırma İstasyonu'na dön ve Warp İzi verisini teslim et."),
      rewardText: isEn() ? "Reward: +50% First Discovery Bonus" : "Ödül: +%50 İlk Keşif Bonusu",
      apSys: "sinir",
      apSt: "sinir_arastirma",
      apBody: null,
      canDeliverExp: atResearch,
    };
  }

  function updateMissionHud() {
    if (!state) return;
    const hudEl = document.getElementById("mission-hud");
    const bodyEl = document.getElementById("mh-body");
    const extraEl = document.getElementById("mh-extra");
    const list = (state.active_missions || []).filter((m) => m.time_remaining > 0);
    if (lastActiveMissionCount !== -1 && list.length !== lastActiveMissionCount) {
      if (navOpen && !uiPointerDown) renderNavContent();
    }
    lastActiveMissionCount = list.length;

    // In guest (offline) mode, also pop up the global penalty banner when a mission expires
    if (!mp.token && state.notice && state.notice !== lastGuestExpireNotice && state.notice.includes("Sözleşme süresi doldu")) {
      lastGuestExpireNotice = state.notice;
      showGlobalBanner(I.trMsg(state.notice), true);
    }

    if (list.length === 0) {
      const quest = getStarterExplorationQuest();
      if (!quest) {
        if (hudEl) hudEl.classList.add("hidden");
        const emptySig = `empty:${I.getLang()}`;
        if (lastMissionHudSig !== emptySig) {
          lastMissionHudSig = emptySig;
          extraEl.textContent = "";
          bodyEl.innerHTML = "";
        }
        return;
      }
      if (hudEl) hudEl.classList.remove("hidden");
      extraEl.textContent = isEn() ? "Exploration" : "Keşif Görevi";
      const qSig = `starter:${I.getLang()}:${quest.step}:${quest.detail}:${state.docked_station_id || ""}:${state.autopilot ? 1 : 0}`;
      if (qSig === lastMissionHudSig) return;
      lastMissionHudSig = qSig;
      bodyEl.innerHTML = `
        <div class="mh-name"><span class="badge kurye">${isEn() ? "QUEST" : "KEŞİF"}</span>${escapeHtml(quest.title)}</div>
        <div class="mh-meta">${escapeHtml(quest.detail)}</div>
        <div class="mh-row">
          <span class="mh-meta amber-txt">${escapeHtml(quest.rewardText)}</span>
          ${
            quest.canDeliverExp
              ? `<button class="hud-btn accent btn-sm" data-mh-deliver-exp="1">${isEn() ? "Deliver Data" : "Veriyi Teslim Et"}</button>`
              : !state.autopilot && (quest.apSt || quest.apBody)
              ? `<button class="hud-btn primary btn-sm" data-mh-ap-sys="${quest.apSys}" data-mh-ap-st="${quest.apSt || ""}" data-mh-ap-body="${quest.apBody || ""}">${isEn() ? "Autopilot" : "Otopilot"}</button>`
              : `<span class="mh-meta" style="color:var(--cyan);">${isEn() ? "Route Active" : "Rota Aktif"}</span>`
          }
        </div>
      `;
      return;
    }
    if (hudEl) hudEl.classList.remove("hidden");
    const m = list[0];
    const have = cargoOwnedQty(m.commodity);
    const atTarget = state.docked_station_id === m.target_station_id;
    // Update timer text in-place without destroying buttons!
    extraEl.textContent = list.length > 1
      ? `${isEn() ? `+${list.length - 1} more` : `+${list.length - 1} görev`} · ${Math.ceil(m.time_remaining)}s`
      : `${Math.ceil(m.time_remaining)}s`;

    const sig = `${I.getLang()}:${m.id}:${have}:${list.length}:${state.docked_station_id || ""}:${state.autopilot ? 1 : 0}`;
    if (sig === lastMissionHudSig) return;
    lastMissionHudSig = sig;
    const mKind = isEn() ? (m.kind === "kurye" ? "courier" : "freight") : m.kind;
    const mTitle = I.trMissionTitle(m.title);
    const mTarget = I.trStation(m.target_station_id, m.target_station_name);
    const mComm = I.trCommodity(m.commodity, m.commodity_name);
    bodyEl.innerHTML = `
      <div class="mh-name"><span class="badge ${m.kind}">${escapeHtml(mKind)}</span>${escapeHtml(mTitle)}</div>
      <div class="mh-meta">${t("mh_target")}: ${escapeHtml(mTarget)} · ${isEn() ? "Cargo" : "Yük"}: ${have}/${m.amount}t ${escapeHtml(mComm)}</div>
      <div class="mh-row">
        <span class="mh-meta amber-txt">${t("mh_reward")}: ${fmtNum(m.reward)} ${t("unit_cr")}</span>
        ${
          atTarget
            ? `<button class="hud-btn accent btn-sm" data-mh-deliver="${m.id}">${have >= m.amount ? t("mh_deliver") : `${isEn() ? "Short" : "Eksik Yük"} (${have}/${m.amount})`}</button>`
            : !state.autopilot
            ? `<button class="hud-btn primary btn-sm" data-mh-ap-sys="${m.target_system_id}" data-mh-ap-st="${m.target_station_id}">${isEn() ? "Autopilot" : "Otopilot"}</button>`
            : `<span class="mh-meta" style="color:var(--cyan);">${isEn() ? "Route Active" : "Rota Aktif"}</span>`
        }
      </div>
    `;
  }

  // Stable delegated click handler for Active Mission HUD (never lost on refresh!)
  document.getElementById("mission-hud").addEventListener("click", (e) => {
    const expBtn = e.target.closest("[data-mh-deliver-exp]");
    if (expBtn) {
      triggerDeliverDiscoveries();
      return;
    }
    const delBtn = e.target.closest("[data-mh-deliver]");
    if (delBtn) {
      sendCommand({ cmd: "deliver_mission", id: delBtn.dataset.mhDeliver });
      refreshState(true);
      return;
    }
    const apBtn = e.target.closest("[data-mh-ap-sys]");
    if (apBtn) {
      openNav();
      showRoutePreview(apBtn.dataset.mhApSys, apBtn.dataset.mhApSt || null, apBtn.dataset.mhApBody || null);
    }
  });

  function renderNavContent() {
    if (!state) return;
    const sysDisp = I.trSystem(state.system_id, state.system_name);
    const statusDisp = I.trStatus(state.status, state.status_label);
    navSubtitle.textContent = isEn()
      ? `${sysDisp} · ${statusDisp} · Fuel: ${Math.round(state.fuel)}/${Math.round(state.max_fuel)} · Warp Range: ${state.warp_range.toFixed(1)} LY`
      : `${sysDisp} · ${statusDisp} · Yakıt: ${Math.round(state.fuel)}/${Math.round(state.max_fuel)} · Warp Menzili: ${state.warp_range.toFixed(1)} IY`;

    const curSys = state.systems.find((s) => s.id === state.system_id);

    // 1. System targets list
    const listEl = document.getElementById("system-targets-list");
    listEl.innerHTML = "";
    if (curSys) {
      for (const st of curSys.stations) {
        const row = document.createElement("div");
        row.className = "list-item";
        row.innerHTML = `
          <div class="info">
            <span class="name">◆ ${escapeHtml(I.trStation(st.id, st.name))}</span>
            <span class="meta">${t("tag_station")} · ${fmtDist(st.dist_m)}${isEn() ? "" : ` · ${escapeHtml(st.desc)}`}</span>
          </div>
          <div class="actions">
            <button class="hud-btn btn-sm" data-lock="${st.id}">${t("btn_lock")}</button>
            <button class="hud-btn primary btn-sm" data-ap-sys="${curSys.id}" data-ap-st="${st.id}">${isEn() ? "Autopilot" : "Otopilot"}</button>
          </div>
        `;
        listEl.appendChild(row);
      }
      for (const b of curSys.bodies) {
        const lockInfo = getAnomalyUnlockInfo(b, curSys);
        const row = document.createElement("div");
        row.className = "list-item";
        if (!lockInfo.unlocked) {
          const lockHint = lockInfo.scope === "any"
            ? (isEn()
                ? `Encrypted Signal — Scan ${lockInfo.need} celestial bodies to unlock route (${lockInfo.have}/${lockInfo.need})`
                : `Şifreli Sinyal — Rotayı açmak için ${lockInfo.need} gök cismi tara (${lockInfo.have}/${lockInfo.need})`)
            : (isEn()
                ? `Encrypted Frontier Signal — Scan ${lockInfo.need} bodies in this system to decode (${lockInfo.have}/${lockInfo.need})`
                : `Şifreli Sınır Sinyali — Rotayı açmak için bu sistemde ${lockInfo.need} gök cismi tara (${lockInfo.have}/${lockInfo.need})`);
          row.innerHTML = `
            <div class="info">
              <span class="name" style="color:var(--muted);">🔒 ${escapeHtml(I.trBody(b.id, b.name))}</span>
              <span class="meta">${escapeHtml(lockHint)}</span>
            </div>
            <div class="actions">
              <button class="hud-btn btn-sm" disabled style="opacity:0.45;cursor:not-allowed;">${isEn() ? "Locked" : "Kilitli"}</button>
            </div>
          `;
        } else {
          const isAnom = isWarpAnomalyBody(b);
          row.innerHTML = `
            <div class="info">
              <span class="name">${isAnom ? "✦" : "●"} ${escapeHtml(I.trBody(b.id, b.name))}</span>
              <span class="meta">${fmtDist(b.dist_m)}${isAnom ? (isEn() ? " · Signal Decoded" : " · Sinyal Çözüldü") : ""}${isEn() ? "" : ` · ${escapeHtml(b.desc)}`}</span>
            </div>
            <div class="actions">
              <button class="hud-btn btn-sm" data-lock="${b.id}">${t("btn_lock")}</button>
              <button class="hud-btn primary btn-sm" data-ap-sys="${curSys.id}" data-ap-body="${b.id}">${isEn() ? "Autopilot" : "Otopilot"}</button>
            </div>
          `;
        }
        listEl.appendChild(row);
      }
      drawSystemMap(curSys);
    }

    // 2. Star map systems list
    const starList = document.getElementById("starmap-systems-list");
    starList.innerHTML = "";
    for (const sys of state.systems) {
      if (!sys.unlocked) continue;
      const isCurrent = sys.id === state.system_id;
      const inRange = isCurrent || sys.distance_ly <= state.warp_range + 0.01;
      const row = document.createElement("div");
      row.className = "list-item";
      const primaryStation = sys.stations[0];
      row.innerHTML = `
        <div class="info">
          <span class="name" style="color:${sys.sun_color}">★ ${escapeHtml(I.trSystem(sys.id, sys.name))} ${isCurrent ? (isEn() ? "(YOU ARE HERE)" : "(BURADASINIZ)") : ""}</span>
          <span class="meta">${isCurrent ? t("tag_current_sys") : `${sys.distance_ly.toFixed(1)} ${t("unit_ly")}`} ${!inRange ? (isEn() ? "· Out of Range" : "· Menzil Dışı") : ""}</span>
        </div>
        <div class="actions">
          ${
            !isCurrent && primaryStation
              ? `<button class="hud-btn primary btn-sm" data-ap-sys="${sys.id}" data-ap-st="${primaryStation.id}">${t("btn_warp")}</button>`
              : ""
          }
        </div>
      `;
      starList.appendChild(row);
    }
    drawStarMap();

    // 3. Missions Tab
    const activeMList = document.getElementById("active-missions-list");
    activeMList.innerHTML = "";
    if (!state.active_missions || state.active_missions.length === 0) {
      activeMList.innerHTML = `<div class="empty-msg">${t("missions_active_empty")}</div>`;
    } else {
      for (const m of state.active_missions) {
        const atTarget = state.docked_station_id === m.target_station_id;
        const have = cargoOwnedQty(m.commodity);
        const mKind = isEn() ? (m.kind === "kurye" ? "courier" : "freight") : m.kind;
        const row = document.createElement("div");
        row.className = "list-item";
        row.innerHTML = `
          <div class="info">
            <span class="name"><span class="badge ${m.kind}">${escapeHtml(mKind)}</span>${escapeHtml(I.trMissionTitle(m.title))}</span>
            <span class="meta">${t("mh_target")}: ${escapeHtml(I.trStation(m.target_station_id, m.target_station_name))} · ${isEn() ? "Cargo" : "Yük"}: ${have}/${m.amount}t ${escapeHtml(I.trCommodity(m.commodity, m.commodity_name))} · ${isEn() ? "Time" : "Süre"}: ${m.time_remaining}s · ${t("mh_reward")}: ${fmtNum(m.reward)} ${t("unit_cr")}</span>
          </div>
          <div class="actions">
            ${
              atTarget
                ? `<button class="hud-btn accent btn-sm" data-deliver="${m.id}">${have >= m.amount ? t("mh_deliver") : `${isEn() ? "Short" : "Eksik Yük"} (${have}/${m.amount})`}</button>`
                : `<button class="hud-btn primary btn-sm" data-ap-sys="${m.target_system_id}" data-ap-st="${m.target_station_id}">${isEn() ? "Autopilot" : "Otopilot"}</button>`
            }
          </div>
        `;
        activeMList.appendChild(row);
      }
    }

    const boardMList = document.getElementById("board-missions-list");
    boardMList.innerHTML = "";
    const filteredBoardMissions = (state.board_missions || []).filter(
      (m) => !state.docked_station_id || m.target_station_id !== state.docked_station_id
    );
    if (filteredBoardMissions.length === 0) {
      boardMList.innerHTML = `<div class="empty-msg">${t("missions_board_empty")}</div>`;
    } else {
      for (const m of filteredBoardMissions) {
        const mKind = isEn() ? (m.kind === "kurye" ? "courier" : "freight") : m.kind;
        const row = document.createElement("div");
        row.className = "list-item";
        row.innerHTML = `
          <div class="info">
            <span class="name"><span class="badge ${m.kind}">${escapeHtml(mKind)}</span>${escapeHtml(I.trMissionTitle(m.title))}</span>
            <span class="meta">${t("mh_target")}: ${escapeHtml(I.trStation(m.target_station_id, m.target_station_name))} · ${isEn() ? "Cargo" : "Yük"}: ${m.amount}t ${escapeHtml(I.trCommodity(m.commodity, m.commodity_name))} ${m.cargo_provided ? (isEn() ? "(Cargo provided)" : "(Yük verilir)") : (isEn() ? "(Source/Mine)" : "(Tedarik/Maden)")} · ${isEn() ? "Time" : "Süre"}: ${m.time_remaining}s · ${t("mh_reward")}: ${fmtNum(m.reward)} ${t("unit_cr")}</span>
          </div>
          <div class="actions">
            <button class="hud-btn primary btn-sm" data-accept="${m.id}">${t("btn_accept")}</button>
          </div>
        `;
        boardMList.appendChild(row);
      }
    }

    const compMList = document.getElementById("completed-missions-list");
    if (compMList) {
      compMList.innerHTML = "";
      const doneList = (mp.lastSync && mp.lastSync.completed_missions) || [];
      if (doneList.length === 0) {
        compMList.innerHTML = `<div class="empty-msg">${t("completed_missions_empty")}</div>`;
      } else {
        for (const cm of doneList) {
          const mKind = isEn() ? (cm.kind === "kurye" ? "courier" : "freight") : cm.kind;
          const row = document.createElement("div");
          row.className = "list-item";
          row.innerHTML = `
            <div class="info">
              <span class="name"><span class="badge ${cm.kind}">${escapeHtml(mKind)}</span>${escapeHtml(I.trMissionTitle(cm.title))}</span>
              <span class="meta">${isEn() ? "Pilot" : "Pilot"}: <strong class="amber-txt">${escapeHtml(cm.pilot_name)}</strong> · ${escapeHtml(I.trStation(cm.target_station_id, cm.target_station_name))} · ${cm.amount}t ${escapeHtml(I.trCommodity(cm.commodity, cm.commodity_name))} · +${fmtNum(cm.reward)} ${t("unit_cr")}</span>
            </div>
          `;
          compMList.appendChild(row);
        }
      }
    }

    // 4. Trade Tab
    document.getElementById("trade-cargo-summary").textContent = `${state.cargo_used} / ${state.cargo_cap} t`;
    const chipsEl = document.getElementById("cargo-chips");
    chipsEl.innerHTML = "";
    if (!state.cargo || state.cargo.length === 0) {
      chipsEl.innerHTML = `<span class="empty-msg">${t("cargo_empty")}</span>`;
    } else {
      for (const c of state.cargo) {
        const chip = document.createElement("span");
        chip.className = "cargo-chip";
        chip.textContent = `${I.trCommodity(c.id, c.name)}: ${c.amount}t`;
        chipsEl.appendChild(chip);
      }
    }
    const marketList = document.getElementById("market-list");
    const tradeLabel = document.getElementById("trade-station-label");
    marketList.innerHTML = "";
    if (!state.market) {
      tradeLabel.textContent = t("lbl_dock_required");
      marketList.innerHTML = `<div class="empty-msg">${t("market_dock_prompt")}</div>`;
    } else {
      const dockedSt = curSys?.stations.find((s) => s.id === state.docked_station_id);
      const stLabel = dockedSt ? I.trStation(dockedSt.id, dockedSt.name) : t("tag_station");
      tradeLabel.textContent = isEn() ? `${stLabel} Market` : `${stLabel} Pazarı`;
      const ecoMult = (mp.lastSync && mp.lastSync.economy_multipliers) || {};
      const globalP = typeof ecoMult.price === "number" ? ecoMult.price : 1.0;
      const commMap = ecoMult.commodities || {};
      for (const item of state.market) {
        const cMult = typeof commMap[item.id] === "number" ? commMap[item.id] : 1.0;
        const dispBuy = Math.max(10, Math.round(item.buy_price * globalP * cMult));
        const dispSell = Math.max(8, Math.round(dispBuy * 0.88));
        const row = document.createElement("div");
        row.className = "list-item";
        row.innerHTML = `
          <div class="info">
            <span class="name">${escapeHtml(I.trCommodity(item.id, item.name))} <span class="meta">(${isEn() ? "Stock" : "Stok"}: ${item.stock}t · ${isEn() ? "Owned" : "Sizde"}: ${item.owned}t)</span></span>
            <span class="meta">${isEn() ? "Buy" : "Alış"}: ${fmtNum(dispBuy)} ${t("unit_cr")} · ${isEn() ? "Sell" : "Satış"}: ${fmtNum(dispSell)} ${t("unit_cr")}</span>
          </div>
          <div class="actions">
            <button class="hud-btn btn-sm" data-buy="${item.id}" data-amt="1">+1 ${t("btn_buy")}</button>
            <button class="hud-btn btn-sm" data-buy="${item.id}" data-amt="5">+5 ${t("btn_buy")}</button>
            <button class="hud-btn accent btn-sm" data-sell="${item.id}" data-amt="1" ${item.owned < 1 ? "disabled" : ""}>-1 ${t("btn_sell")}</button>
            <button class="hud-btn primary btn-sm" data-sell="${item.id}" data-amt="${item.owned}" ${item.owned < 1 ? "disabled" : ""}>${isEn() ? "Sell All" : "Hepsini Sat"}</button>
          </div>
        `;
        marketList.appendChild(row);
      }
    }

    // 5. Shipyard Tab
    const upgList = document.getElementById("upgrades-list");
    upgList.innerHTML = "";
    const u = state.upgrades;
    const dockedStForYard = curSys?.stations.find((s) => s.id === state.docked_station_id);
    const hasYard = Boolean(dockedStForYard && dockedStForYard.has_shipyard);
    const curLbl = isEn() ? "Current" : "Mevcut";
    const upgRows = [
      { key: "cargo", title: t("upg_cargo"), level: u.cargo_level, cost: u.cargo_cost, detail: `${curLbl}: ${state.cargo_cap}t` },
      { key: "fuel", title: t("upg_fuel"), level: u.fuel_level, cost: u.fuel_cost, detail: `${curLbl}: ${Math.round(state.max_fuel)}` },
      { key: "warp", title: t("upg_warp"), level: u.warp_level, cost: u.warp_cost, detail: `${curLbl}: ${state.warp_range.toFixed(1)} ${t("unit_ly")}` },
      {
        key: "weapon",
        title: isEn() ? "Phaser / Combat Laser" : "Fazer / Lazer Silahı",
        level: u.weapon_level || 0,
        cost: u.weapon_cost !== undefined ? u.weapon_cost : null,
        detail: isEn()
          ? `Damage: ${u.weapon_damage || 18} · Range: ${((u.weapon_range || 2100) / 1000).toFixed(1)} km`
          : `Hasar: ${u.weapon_damage || 18} · Menzil: ${((u.weapon_range || 2100) / 1000).toFixed(1)} km`,
      },
    ];
    for (const ur of upgRows) {
      const row = document.createElement("div");
      row.className = "list-item";
      row.innerHTML = `
        <div class="info">
          <span class="name">${ur.title} (${isEn() ? "Lv." : "Sv."} ${ur.level}/${u.max_level})</span>
          <span class="meta">${ur.detail} ${ur.cost !== null ? `· ${isEn() ? "Cost" : "Maliyet"}: ${fmtNum(ur.cost)} ${t("unit_cr")}` : `· ${t("btn_maxed").toUpperCase()}`}</span>
        </div>
        <div class="actions">
          <button class="hud-btn primary btn-sm" data-upgrade="${ur.key}" ${!hasYard || ur.cost === null ? "disabled" : ""}>
            ${ur.cost === null ? t("btn_maxed") : t("btn_upgrade")}
          </button>
        </div>
      `;
      upgList.appendChild(row);
    }

    const shipsList = document.getElementById("ships-list");
    shipsList.innerHTML = "";
    for (const sc of state.ships_catalog) {
      const shipName = I.trShip(sc.id, sc.name);
      const shipRole = I.trShipRole(sc.id, sc.role);
      const shipDesc = I.trShipDesc(sc.id, sc.desc);
      const isActive = Boolean(sc.active ?? (sc.id === state.ship_id));
      const isOwned = Boolean(sc.owned || isActive);
      const parkedId = isOwned && !isActive ? (sc.parked_station_id || "merkez_limani") : null;
      const parkedName = parkedId ? I.trStation(parkedId, sc.parked_station_name || parkedId) : null;
      const isHere = Boolean(parkedId && state.docked_station_id && state.docked_station_id === parkedId);
      const badgeTxt = isActive
        ? (isEn() ? "(ACTIVE)" : "(AKTİF)")
        : isOwned
        ? (isEn() ? "(OWNED)" : "(SAHİP)")
        : "";
      const btnClass = isActive
        ? "hud-btn btn-sm"
        : isOwned && isHere
        ? "hud-btn accent btn-sm"
        : isOwned
        ? "hud-btn btn-sm"
        : "hud-btn primary btn-sm";
      let btnLabel = "";
      let btnDisabled = false;
      if (isActive) {
        btnLabel = isEn() ? "Active Ship" : "Aktif Gemi";
        btnDisabled = true;
      } else if (isOwned) {
        if (isHere) {
          btnLabel = isEn() ? "Use Ship" : "Gemiyi Kullan";
          btnDisabled = false;
        } else {
          btnLabel = isEn() ? `At ${parkedName}` : `${parkedName}`;
          btnDisabled = true;
        }
      } else {
        btnLabel = hasYard
          ? `${isEn() ? "Buy" : "Satın Al"} (${fmtNum(sc.price)} ${t("unit_cr")})`
          : `${isEn() ? "Shipyard Req." : "Tersane Gerekli"} (${fmtNum(sc.price)} ${t("unit_cr")})`;
        btnDisabled = !hasYard;
      }
      const parkedMeta = parkedName
        ? `<span class="meta">${isEn() ? "Parked at" : "Park Yeri"}: <strong class="amber-txt">${escapeHtml(parkedName)}</strong>${isHere ? (isEn() ? " (Here)" : " (Burada)") : ""}</span>`
        : "";
      const row = document.createElement("div");
      row.className = "list-item";
      row.innerHTML = `
        <img class="ship-thumb" src="assets/ship-${sc.id}.png" alt="${escapeHtml(shipName)}" />
        <div class="info" style="flex:1;">
          <span class="name">${escapeHtml(shipName)} ${badgeTxt}</span>
          <span class="meta">${escapeHtml(shipRole)} · ${t("ship_stats", { cargo: sc.cargo, fuel: sc.fuel, warp: sc.warp, mining: sc.mining, scan: sc.scan })}</span>
          ${parkedMeta}
          <span class="meta">${escapeHtml(shipDesc)}</span>
        </div>
        <div class="actions">
          <button class="${btnClass}" data-buy-ship="${sc.id}" ${btnDisabled ? "disabled" : ""}>
            ${btnLabel}
          </button>
        </div>
      `;
      shipsList.appendChild(row);
    }

    // 6. Refuel tab
    const refuelTxt = document.getElementById("refuel-status-text");
    const refuelCur = document.getElementById("refuel-current");
    const refuelCred = document.getElementById("refuel-credits");
    const btnRefuel = document.getElementById("btn-refuel");
    refuelCur.textContent = `${Math.round(state.fuel)} / ${Math.round(state.max_fuel)}`;
    refuelCred.textContent = `${fmtNum(state.credits)} ${t("unit_cr")}`;

    if (state.docked_station_id && curSys) {
      const st = curSys.stations.find((s) => s.id === state.docked_station_id);
      const stName = st ? I.trStation(st.id, st.name) : t("tag_station");
      const missing = Math.max(0, state.max_fuel - state.fuel);
      const cost = st ? Math.ceil(missing * st.fuel_price) : 0;
      if (missing < 0.5) {
        refuelTxt.textContent = isEn()
          ? `${stName} fuel line connected. Your tank is completely full.`
          : `${stName} ikmal hattı bağlı. Yakıt deponuz tamamen dolu.`;
        btnRefuel.disabled = true;
      } else {
        refuelTxt.textContent = isEn()
          ? `${stName} fuel price: ${st ? st.fuel_price.toFixed(1) : "1.5"} Cr/unit. Full refill cost: ${fmtNum(cost)} Cr.`
          : `${stName} yakıt fiyatı: ${st ? st.fuel_price.toFixed(1) : "1.5"} Kr/birim. Tam dolum maliyeti: ${fmtNum(cost)} Kr.`;
        btnRefuel.disabled = false;
      }
    } else {
      refuelTxt.textContent = t("refuel_dock_needed");
      btnRefuel.disabled = true;
    }

    // 6.2 Hull Repair card
    const repTxt = document.getElementById("repair-status-text");
    const repCur = document.getElementById("repair-current");
    const repCostEl = document.getElementById("repair-cost");
    const btnRepair = document.getElementById("btn-repair-hull");
    if (repCur && btnRepair) {
      const maxH = Math.max(1, state.max_hull || 100);
      const curH = typeof state.hull === "number" ? state.hull : maxH;
      const missingH = Math.max(0, maxH - curH);
      const repMult = (mp.lastSync && mp.lastSync.economy_multipliers && mp.lastSync.economy_multipliers.repair) || 1.0;
      const repCost = Math.ceil(missingH * 4.0 * repMult);
      repCur.textContent = `${Math.round(curH)} / ${Math.round(maxH)}`;
      if (repCostEl) repCostEl.textContent = `${fmtNum(repCost)} ${t("unit_cr")}`;
      if (state.docked_station_id) {
        if (missingH < 0.5) {
          repTxt.textContent = isEn() ? "Hull integrity is at 100%." : "Gövde bütünlüğü %100 — tamire gerek yok.";
          btnRepair.disabled = true;
        } else {
          repTxt.textContent = isEn()
            ? `Station repair bay ready. Full hull restoration: ${fmtNum(repCost)} GPL.`
            : `İstasyon tamir hangarı hazır. Tam onarım maliyeti: ${fmtNum(repCost)} GPL.`;
          btnRepair.disabled = state.credits < repCost;
        }
      } else {
        repTxt.textContent = isEn() ? "Dock at any station to repair hull damage." : "Gövde tamiri için herhangi bir istasyona yanaşın.";
        btnRepair.disabled = true;
      }
    }

    // 6.5 Exploration Tab
    renderExplorationTab(curSys);

    // 7. Comms & Multiplayer Tab
    renderCommsTab();

    // (All Seyrüsefer list buttons use single event delegation on #nav-modal so clicks NEVER drop!)
  }

  // Single delegated click handler for all buttons inside Seyrüsefer
  navModal.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (!btn || btn.disabled) return;
    if (btn.dataset.lock) {
      sendCommand({ cmd: "select_target", id: btn.dataset.lock });
      refreshState(true);
    } else if (btn.dataset.apSys) {
      showRoutePreview(btn.dataset.apSys, btn.dataset.apSt || null, btn.dataset.apBody || null);
    } else if (btn.dataset.accept) {
      sendCommand({ cmd: "accept_mission", id: btn.dataset.accept });
      refreshState(true);
    } else if (btn.dataset.expDeliver) {
      triggerDeliverDiscoveries();
    } else if (btn.dataset.deliver) {
      sendCommand({ cmd: "deliver_mission", id: btn.dataset.deliver });
      refreshState(true);
    } else if (btn.dataset.buy) {
      sendCommand({ cmd: "buy_commodity", commodity: btn.dataset.buy, amount: Number(btn.dataset.amt) });
      refreshState(true);
    } else if (btn.dataset.sell) {
      sendCommand({ cmd: "sell_commodity", commodity: btn.dataset.sell, amount: Number(btn.dataset.amt) });
      refreshState(true);
    } else if (btn.dataset.upgrade) {
      sendCommand({ cmd: "buy_upgrade", kind: btn.dataset.upgrade });
      refreshState(true);
    } else if (btn.dataset.buyShip) {
      sendCommand({ cmd: "buy_ship", ship_id: btn.dataset.buyShip });
      refreshState(true);
    }
  });

  function drawSystemMap(sys) {
    const w = sysMapCanvas.width;
    const h = sysMapCanvas.height;
    sysMapCtx.clearRect(0, 0, w, h);

    // Subtle grid
    sysMapCtx.strokeStyle = "rgba(79, 209, 197, 0.08)";
    sysMapCtx.lineWidth = 1;
    for (let x = 0; x < w; x += 40) {
      sysMapCtx.beginPath();
      sysMapCtx.moveTo(x, 0);
      sysMapCtx.lineTo(x, h);
      sysMapCtx.stroke();
    }
    for (let y = 0; y < h; y += 40) {
      sysMapCtx.beginPath();
      sysMapCtx.moveTo(0, y);
      sysMapCtx.lineTo(w, y);
      sysMapCtx.stroke();
    }

    // Auto-fit bounding box so the Star, all concentric planet orbits, stations & ship fit cleanly
    let minX = state.pos[0], maxX = state.pos[0], minZ = state.pos[2], maxZ = state.pos[2];
    for (const b of sys.bodies) {
      if (!getAnomalyUnlockInfo(b, sys).unlocked) continue;
      if (b.x < minX) minX = b.x;
      if (b.x > maxX) maxX = b.x;
      if (b.z < minZ) minZ = b.z;
      if (b.z > maxZ) maxZ = b.z;
    }
    for (const st of sys.stations) {
      if (st.x < minX) minX = st.x;
      if (st.x > maxX) maxX = st.x;
      if (st.z < minZ) minZ = st.z;
      if (st.z > maxZ) maxZ = st.z;
    }
    const spanX = Math.max(18000, maxX - minX);
    const spanZ = Math.max(18000, maxZ - minZ);
    const padX = 68;
    const padY = 44;
    const scale = Math.min((w - padX * 2) / spanX, (h - padY * 2) / spanZ);
    const midX = (minX + maxX) * 0.5;
    const midZ = (minZ + maxZ) * 0.5;
    const mapPt = (x, z) => [w * 0.5 + (x - midX) * scale, h * 0.5 - (z - midZ) * scale];

    // Draw concentric orbital rings centered on the Star (or Binary Star Barycenter)!
    const stars = sys.bodies.filter((b) => b.kind === "star");
    if (stars.length > 0) {
      const baryX = stars.reduce((s, st) => s + st.x, 0) / stars.length;
      const baryZ = stars.reduce((s, st) => s + st.z, 0) / stars.length;
      const [sx, sy] = mapPt(baryX, baryZ);
      for (const b of sys.bodies) {
        if (b.kind !== "planet" && b.kind !== "belt") continue;
        const orbR = Math.hypot(b.x - baryX, b.z - baryZ) * scale;
        if (orbR < 6) continue;
        sysMapCtx.strokeStyle = b.kind === "belt" ? "rgba(242, 166, 73, 0.30)" : "rgba(79, 209, 197, 0.16)";
        sysMapCtx.lineWidth = b.kind === "belt" ? 2.5 : 1;
        sysMapCtx.setLineDash(b.kind === "belt" ? [5, 5] : []);
        sysMapCtx.beginPath();
        sysMapCtx.arc(sx, sy, orbR, 0, Math.PI * 2);
        sysMapCtx.stroke();
      }
      sysMapCtx.setLineDash([]);
    }

    // Bodies (skip locked warp anomalies so their coordinates stay hidden until decoded!)
    for (const b of sys.bodies) {
      if (!getAnomalyUnlockInfo(b, sys).unlocked) continue;
      const [px, py] = mapPt(b.x, b.z);
      if (px < -30 || px > w + 30 || py < -30 || py > h + 30) continue;
      if (b.kind === "star") {
        const g = sysMapCtx.createRadialGradient(px, py, 2, px, py, 20);
        g.addColorStop(0, b.color || "#ffe6a3");
        g.addColorStop(1, "rgba(255, 220, 140, 0)");
        sysMapCtx.fillStyle = g;
        sysMapCtx.beginPath();
        sysMapCtx.arc(px, py, 20, 0, Math.PI * 2);
        sysMapCtx.fill();
      }
      const r = b.kind === "star" ? 10 : b.kind === "planet" ? 7 : b.kind === "moon" ? 4.5 : 5.5;
      sysMapCtx.fillStyle = b.color;
      sysMapCtx.beginPath();
      sysMapCtx.arc(px, py, r, 0, Math.PI * 2);
      sysMapCtx.fill();
      sysMapCtx.fillStyle = b.kind === "star" ? "#ffe6a3" : "#9db3cc";
      sysMapCtx.font = b.kind === "star" ? "bold 11px sans-serif" : "11px sans-serif";
      sysMapCtx.fillText(I.trBody(b.id, b.name), px + r + 5, py + 4);
    }

    // Stations
    for (const st of sys.stations) {
      const [px, py] = mapPt(st.x, st.z);
      sysMapCtx.strokeStyle = "#f2a649";
      sysMapCtx.fillStyle = "rgba(242,166,73,0.28)";
      sysMapCtx.lineWidth = 2;
      sysMapCtx.beginPath();
      sysMapCtx.moveTo(px, py - 7);
      sysMapCtx.lineTo(px + 7, py);
      sysMapCtx.lineTo(px, py + 7);
      sysMapCtx.lineTo(px - 7, py);
      sysMapCtx.closePath();
      sysMapCtx.fill();
      sysMapCtx.stroke();
      sysMapCtx.fillStyle = "#ffd79e";
      sysMapCtx.font = "11px sans-serif";
      sysMapCtx.fillText(I.trStation(st.id, st.name), px + 10, py + 4);
    }

    // Player ship marker
    const [sx, sy] = mapPt(state.pos[0], state.pos[2]);
    sysMapCtx.fillStyle = "#4fd1c5";
    sysMapCtx.beginPath();
    sysMapCtx.arc(sx, sy, 5, 0, Math.PI * 2);
    sysMapCtx.fill();
    sysMapCtx.fillText("GEMİNİZ", sx + 8, sy - 6);
  }

  function drawStarMap() {
    const w = starMapCanvas.width;
    const h = starMapCanvas.height;
    starMapCtx.clearRect(0, 0, w, h);

    const unlockedSys = state.systems.filter((s) => s.unlocked);
    let minX = 0, maxX = 22, minY = -6, maxY = 6;
    for (const s of unlockedSys) {
      if (s.map_x < minX) minX = s.map_x;
      if (s.map_x > maxX) maxX = s.map_x;
      if (s.map_y < minY) minY = s.map_y;
      if (s.map_y > maxY) maxY = s.map_y;
    }
    const spanX = Math.max(14, maxX - minX);
    const spanY = Math.max(10, maxY - minY);
    const padX = 74;
    const padY = 48;
    const scale = Math.min(16.5, (w - padX * 2) / spanX, (h - padY * 2) / spanY);
    const cx = (minX + maxX) * 0.5;
    const cy = (minY + maxY) * 0.5;
    const mapPt = (mx, my) => [w * 0.5 + (mx - cx) * scale, h * 0.5 - (my - cy) * scale];

    // Warp lanes
    for (const lane of state.warp_lanes) {
      if (!lane.discovered) continue;
      const a = state.systems.find((s) => s.id === lane.from);
      const b = state.systems.find((s) => s.id === lane.to);
      if (!a || !b) continue;
      const [ax, ay] = mapPt(a.map_x, a.map_y);
      const [bx, by] = mapPt(b.map_x, b.map_y);
      const reachable = lane.distance_ly <= state.warp_range + 0.01;
      starMapCtx.strokeStyle = reachable ? "rgba(79, 209, 197, 0.55)" : "rgba(242, 166, 73, 0.25)";
      starMapCtx.lineWidth = reachable ? 2 : 1;
      starMapCtx.setLineDash(reachable ? [] : [5, 5]);
      starMapCtx.beginPath();
      starMapCtx.moveTo(ax, ay);
      starMapCtx.lineTo(bx, by);
      starMapCtx.stroke();
      starMapCtx.setLineDash([]);

      starMapCtx.fillStyle = "#8ea3bc";
      starMapCtx.font = "10px monospace";
      const laneLabel = lane.discovered_by
        ? `${lane.distance_ly.toFixed(1)} IY · İlk: ${lane.discovered_by}`
        : `${lane.distance_ly.toFixed(1)} IY`;
      starMapCtx.fillText(laneLabel, (ax + bx) * 0.5 - 24, (ay + by) * 0.5 - 6);
    }

    // Star nodes
    for (const sys of state.systems) {
      if (!sys.unlocked) continue;
      const [px, py] = mapPt(sys.map_x, sys.map_y);
      const isCur = sys.id === state.system_id;

      // Warp range ring around current system
      if (isCur) {
        starMapCtx.strokeStyle = "rgba(79, 209, 197, 0.22)";
        starMapCtx.lineWidth = 1.5;
        starMapCtx.beginPath();
        starMapCtx.arc(px, py, state.warp_range * scale, 0, Math.PI * 2);
        starMapCtx.stroke();
      }

      starMapCtx.fillStyle = sys.sun_color;
      starMapCtx.beginPath();
      starMapCtx.arc(px, py, isCur ? 10 : 7, 0, Math.PI * 2);
      starMapCtx.fill();

      starMapCtx.fillStyle = isCur ? "#ffffff" : "#d0dfee";
      starMapCtx.font = isCur ? "bold 12px sans-serif" : "11px sans-serif";
      starMapCtx.fillText(I.trSystem(sys.id, sys.name), px - 28, py + 24);
    }
  }

  // --- 3D Cockpit Canvas Renderer (Layered: Space BG + True WebGL 3D Planets/Stations + Cockpit/FX) ---
  function renderCockpit(frame) {
    const dpr = Math.min(window.devicePixelRatio || 1, 1.25);
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
      canvas.width = Math.floor(w * dpr);
      canvas.height = Math.floor(h * dpr);
      bgCanvas.width = Math.floor(w * dpr);
      bgCanvas.height = Math.floor(h * dpr);
    }
    bgCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const cx = w * 0.5;
    const cy = h * 0.5;
    const scale = h * 0.83; // Matches WebGL f = 1.66 (~62° vertical FOV)
    const warp = frame.warp || 0;
    const use3D = Boolean(space3d && space3d.ready);

    // Keep cockpit camera rock-steady during autopilot & warp (no jarring screen shake)
    const shakeX = 0;
    const shakeY = 0;

    // 1. Pitch-Black Deep Space Backdrop (#000000) with crisp stars
    bgCtx.fillStyle = "#000000";
    bgCtx.fillRect(0, 0, w, h);

    bgCtx.save();
    bgCtx.translate(shakeX, shakeY);
    for (const s of frame.stars) {
      const sx = cx + s[0] * scale;
      const sy = cy + s[1] * scale;
      const sz = s[2];
      const br = s[3];
      bgCtx.fillStyle = s[4];
      bgCtx.globalAlpha = br;
      if (warp > 0.08) {
        const dx = sx - cx;
        const dy = sy - cy;
        const streak = 1 + warp * (frame.warp_stage === "transit" ? 0.55 : 0.18);
        bgCtx.strokeStyle = frame.warp_stage === "transit" ? "#9be7ff" : s[4];
        bgCtx.lineWidth = Math.max(1, sz * (0.8 + warp));
        bgCtx.beginPath();
        bgCtx.moveTo(sx, sy);
        bgCtx.lineTo(cx + dx * streak, cy + dy * streak);
        bgCtx.stroke();
      } else {
        bgCtx.fillRect(sx, sy, sz, sz);
      }
    }
    bgCtx.globalAlpha = 1;

    // Draw soft background Star corona halo behind true 3D WebGL star spheres (bounded so close stars never wash out the screen)
    if (frame.warp_stage !== "transit") {
      const maxHalo = Math.min(w, h) * 0.42;
      for (const obj of frame.objects) {
        if (obj.type !== "star") continue;
        const x = cx + obj.sx * scale;
        const y = cy + obj.sy * scale;
        const r = Math.max(2, obj.sr * scale);
        if (use3D) {
          const haloR = Math.min(Math.max(18, r * 1.55), maxHalo);
          const g = bgCtx.createRadialGradient(x, y, haloR * 0.12, x, y, haloR);
          g.addColorStop(0, obj.color + "66");
          g.addColorStop(0.45, obj.color2 + "28");
          g.addColorStop(1, "rgba(0,0,0,0)");
          bgCtx.fillStyle = g;
          bgCtx.beginPath();
          bgCtx.arc(x, y, haloR, 0, Math.PI * 2);
          bgCtx.fill();
        } else {
          const g = bgCtx.createRadialGradient(x, y, r * 0.15, x, y, r * 2.6);
          g.addColorStop(0, "#ffffff");
          g.addColorStop(0.28, obj.color);
          g.addColorStop(0.6, obj.color2 + "55");
          g.addColorStop(1, "rgba(0,0,0,0)");
          bgCtx.fillStyle = g;
          bgCtx.beginPath();
          bgCtx.arc(x, y, r * 2.6, 0, Math.PI * 2);
          bgCtx.fill();
        }
      }
    }
    bgCtx.restore();

    // 2. Render TRUE 3D WebGL Planets, Moons, Tilted 3D Rings, Multi-Part 3D Stations & 3D Ships!
    if (use3D) {
      const hide3d = frame.warp_stage === "transit" || hangarAnim.mode === "docked";
      // Smoothly bank the 3D ship when turning in external camera
      const targetBank = camState.external ? -(mouseSteerX * 0.42 + (keys.ArrowRight || keys.KeyD ? 0.22 : 0) - (keys.ArrowLeft || keys.KeyA ? 0.22 : 0)) : 0;
      camState.bankAngle += (targetBank - camState.bankAngle) * 0.12;
      const remoteShips = (mp.lastSync && mp.lastSync.remote_players || []).filter(
        (rp) => rp.system_id === (state && state.system_id) && !rp.docked_station_id && rp.pos
      );
      space3d.render(frame, hide3d, {
        external: camState.external,
        shipId: (state && state.ship_id) || "mekik",
        orbitYaw: camState.orbitYaw,
        orbitPitch: camState.orbitPitch,
        zoom: camState.zoom,
        bankAngle: camState.bankAngle,
        remoteShips,
      });
    }

    ctx.save();
    ctx.translate(shakeX, shakeY);

    // Cinematic Star Trek Subspace Warp Tunnel & Impulse Boost Effect
    const boostingNow = ((keys.ShiftLeft || keys.ShiftRight) && (keys.ArrowUp || keys.KeyW) && !navOpen) || Boolean(state?.autopilot?.turbo);
    if (warp > 0.04 || boostingNow) {
      renderWarpSequence(w, h, cx, cy, warp, frame.warp_stage, boostingNow, frame.time);
    }

    // 3. Space dust streaks (feel forward/strafe velocity!)
    if (frame.warp_stage !== "transit") {
      ctx.strokeStyle = "rgba(180, 210, 240, 0.5)";
      ctx.lineWidth = 1.2;
      for (const d of frame.dust) {
        const x1 = cx + d[0] * scale;
        const y1 = cy + d[1] * scale;
        const x2 = cx + d[2] * scale;
        const y2 = cy + d[3] * scale;
        ctx.globalAlpha = d[4];
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    }

    // 4. Foreground Objects (asteroids, remote ships, anomalies, station labels, and 2D fallback if WebGL unavailable)
    const sunL = frame.sun_local || [-0.5, 0.3, 0.5];
    if (frame.warp_stage !== "transit") {
      for (const obj of frame.objects) {
        const x = cx + obj.sx * scale;
        const y = cy + obj.sy * scale;
        const r = Math.max(1.5, obj.sr * scale);

        if (obj.type === "planet" || obj.type === "moon") {
          if (!use3D) drawShadedPlanet(x, y, r, obj.id, obj.color, obj.color2, obj.rings, sunL);
        } else if (obj.type === "anomaly") {
          const pulse = 1 + Math.sin(frame.time * 3.5) * 0.14;
          const g = ctx.createRadialGradient(x, y, 2, x, y, r * 1.8 * pulse);
          g.addColorStop(0, "#ffffff");
          g.addColorStop(0.35, obj.color);
          g.addColorStop(0.7, obj.color2 + "66");
          g.addColorStop(1, "rgba(0,0,0,0)");
          ctx.fillStyle = g;
          ctx.beginPath();
          ctx.arc(x, y, r * 1.8 * pulse, 0, Math.PI * 2);
          ctx.fill();
        } else if (obj.type === "station") {
          if (!use3D) {
            drawStation3D(obj, cx, cy, scale, frame.time);
          } else if (r > 6 && !obj.target) {
            // Crisp station label aligned with the 3D WebGL station mesh!
            ctx.fillStyle = "#ffd79e";
            ctx.font = "11px monospace";
            ctx.fillText(`${I.trEntity(obj.id, obj.name)} (${fmtDist(obj.dist)})`, x + r * 1.05 + 10, y - 4);
          }
        } else if (obj.type === "asteroid") {
          if (!use3D) drawAsteroid(x, y, r, obj.phase, obj.id, obj.ore, sunL);
        } else if (obj.type === "ship") {
          drawRemoteShip(x, y, r, obj, frame.time, use3D);
        }
      }
    }

    // 5. Target Lock Reticle / Offscreen Chevron
    if (frame.target_indicator && frame.warp_stage !== "transit") {
      const t = frame.target_indicator;
      const tx = cx + t.sx * scale;
      const ty = cy + t.sy * scale;
      const margin = 46;
      const onScreen = t.in_front && tx > margin && tx < w - margin && ty > margin && ty < h - margin;

      ctx.strokeStyle = "#4fd1c5";
      ctx.fillStyle = "#4fd1c5";
      ctx.lineWidth = 1.6;
      if (onScreen) {
        const s = 18;
        ctx.beginPath();
        // Corner brackets
        ctx.moveTo(tx - s, ty - s + 6); ctx.lineTo(tx - s, ty - s); ctx.lineTo(tx - s + 6, ty - s);
        ctx.moveTo(tx + s - 6, ty - s); ctx.lineTo(tx + s, ty - s); ctx.lineTo(tx + s, ty - s + 6);
        ctx.moveTo(tx - s, ty + s - 6); ctx.lineTo(tx - s, ty + s); ctx.lineTo(tx - s + 6, ty + s);
        ctx.moveTo(tx + s - 6, ty + s); ctx.lineTo(tx + s, ty + s); ctx.lineTo(tx + s, ty + s - 6);
        ctx.stroke();

        ctx.font = "11px monospace";
        ctx.fillText(`${I.trEntity(t.id, t.name)} · ${fmtDist(t.dist)}`, tx - s, ty - s - 8);
      } else {
        // Clamp chevron to canopy edge
        const ang = Math.atan2(ty - cy, tx - cx);
        const ex = Math.max(margin, Math.min(w - margin, cx + Math.cos(ang) * (w * 0.42)));
        const ey = Math.max(76, Math.min(h - 175, cy + Math.sin(ang) * (h * 0.36)));
        ctx.save();
        ctx.translate(ex, ey);
        ctx.rotate(ang);
        ctx.beginPath();
        ctx.moveTo(10, 0);
        ctx.lineTo(-6, -6);
        ctx.lineTo(-6, 6);
        ctx.closePath();
        ctx.fill();
        ctx.restore();
      }
    }

    // 5.5 Cinematic Multi-Layer Plasma Mining Laser Beam & Molten Impact Sparks
    if (frame.mining_beam) {
      const mx = cx + frame.mining_beam[0] * scale;
      const my = cy + frame.mining_beam[1] * scale;
      renderMiningLaser(w, h, cx, mx, my, frame.time);
    }

    // 5.6 Kragor Raider Reticles, HP Bars, Player Phaser Beam, Enemy Disruptors & Explosions
    if (frame.combat_fx && frame.warp_stage !== "transit") {
      const cfx = frame.combat_fx;
      for (const r of cfx.raiders || []) {
        if (r.occluded) continue;
        const rx = cx + r.sx * scale;
        const ry = cy + r.sy * scale;
        const margin = 46;
        const onScr = r.in_front && rx > margin && rx < w - margin && ry > margin && ry < h - margin;
        if (onScr) {
          const s = r.locked ? 22 : 14;
          ctx.strokeStyle = r.locked ? "#ff4757" : "rgba(255, 107, 107, 0.72)";
          ctx.lineWidth = r.locked ? 2.2 : 1.3;
          ctx.beginPath();
          ctx.moveTo(rx - s, ry - s + 7); ctx.lineTo(rx - s, ry - s); ctx.lineTo(rx - s + 7, ry - s);
          ctx.moveTo(rx + s - 7, ry - s); ctx.lineTo(rx + s, ry - s); ctx.lineTo(rx + s, ry - s + 7);
          ctx.moveTo(rx - s, ry + s - 7); ctx.lineTo(rx - s, ry + s); ctx.lineTo(rx - s + 7, ry + s);
          ctx.moveTo(rx + s - 7, ry + s); ctx.lineTo(rx + s, ry + s); ctx.lineTo(rx + s, ry + s - 7);
          ctx.stroke();

          const bw = r.locked ? 64 : 44;
          const bh = 4;
          const hpRatio = Math.max(0, Math.min(1, r.hp / Math.max(1, r.max_hp)));
          ctx.fillStyle = "rgba(0,0,0,0.65)";
          ctx.fillRect(rx - bw / 2, ry - s - 12, bw, bh);
          ctx.fillStyle = r.hit > 0.05 ? "#ffffff" : (hpRatio < 0.35 ? "#ff4757" : "#2ed573");
          ctx.fillRect(rx - bw / 2, ry - s - 12, bw * hpRatio, bh);

          ctx.font = r.locked ? "bold 11px monospace" : "10px monospace";
          ctx.fillStyle = r.locked ? "#ff6b81" : "#ff9f43";
          ctx.fillText(`${r.locked ? "🎯 " : "⚔️ "}${r.name} · ${fmtDist(r.dist)}`, rx - bw / 2, ry - s - 16);
        } else if (r.locked) {
          const ang = Math.atan2(ry - cy, rx - cx);
          const ex = Math.max(margin, Math.min(w - margin, cx + Math.cos(ang) * (w * 0.43)));
          const ey = Math.max(76, Math.min(h - 175, cy + Math.sin(ang) * (h * 0.37)));
          ctx.save();
          ctx.translate(ex, ey);
          ctx.rotate(ang);
          ctx.fillStyle = "#ff4757";
          ctx.beginPath();
          ctx.moveTo(12, 0); ctx.lineTo(-7, -7); ctx.lineTo(-7, 7);
          ctx.closePath();
          ctx.fill();
          ctx.restore();
        }
      }

      if (cfx.player_beam) {
        const tx = cx + cfx.player_beam[0] * scale;
        const ty = cy + cfx.player_beam[1] * scale;
        const a = Math.max(0, Math.min(1, cfx.player_beam[2]));
        ctx.save();
        ctx.globalCompositeOperation = "lighter";
        for (const ox of [-w * 0.16, w * 0.16]) {
          const sx = cx + ox, sy = h - 42;
          ctx.strokeStyle = `rgba(255, 130, 30, ${0.45 * a})`;
          ctx.lineWidth = 10 * a;
          ctx.beginPath(); ctx.moveTo(sx, sy); ctx.lineTo(tx, ty); ctx.stroke();
          ctx.strokeStyle = `rgba(255, 240, 180, ${0.95 * a})`;
          ctx.lineWidth = 3 * a;
          ctx.beginPath(); ctx.moveTo(sx, sy); ctx.lineTo(tx, ty); ctx.stroke();
        }
        const ig = ctx.createRadialGradient(tx, ty, 2, tx, ty, 28 * a);
        ig.addColorStop(0, `rgba(255,255,255,${a})`);
        ig.addColorStop(0.45, `rgba(255,150,40,${0.7 * a})`);
        ig.addColorStop(1, "rgba(255,80,0,0)");
        ctx.fillStyle = ig;
        ctx.beginPath(); ctx.arc(tx, ty, 28 * a, 0, Math.PI * 2); ctx.fill();
        ctx.restore();
      }

      for (const eb of cfx.enemy_beams || []) {
        const ex = cx + eb[0] * scale;
        const ey = cy + eb[1] * scale;
        const a = Math.max(0, Math.min(1, eb[2]));
        ctx.save();
        ctx.globalCompositeOperation = "lighter";
        ctx.strokeStyle = `rgba(38, 255, 102, ${0.42 * a})`;
        ctx.lineWidth = 9 * a;
        ctx.beginPath(); ctx.moveTo(ex, ey); ctx.lineTo(cx, h - 24); ctx.stroke();
        ctx.strokeStyle = `rgba(210, 255, 220, ${0.92 * a})`;
        ctx.lineWidth = 2.6 * a;
        ctx.beginPath(); ctx.moveTo(ex, ey); ctx.lineTo(cx, h - 24); ctx.stroke();
        ctx.restore();
      }

      if (cfx.explosion) {
        const ex = cx + cfx.explosion[0] * scale;
        const ey = cy + cfx.explosion[1] * scale;
        const p = cfx.explosion[2];
        const rad = 24 + p * 120;
        const alpha = Math.max(0, 1 - p);
        ctx.save();
        ctx.globalCompositeOperation = "lighter";
        const eg = ctx.createRadialGradient(ex, ey, 2, ex, ey, rad);
        eg.addColorStop(0, `rgba(255, 255, 240, ${alpha})`);
        eg.addColorStop(0.35, `rgba(255, 150, 35, ${alpha * 0.85})`);
        eg.addColorStop(0.7, `rgba(255, 50, 20, ${alpha * 0.45})`);
        eg.addColorStop(1, "rgba(0,0,0,0)");
        ctx.fillStyle = eg;
        ctx.beginPath(); ctx.arc(ex, ey, rad, 0, Math.PI * 2); ctx.fill();
        ctx.strokeStyle = `rgba(255, 210, 120, ${alpha * 0.7})`;
        ctx.lineWidth = 2.2;
        ctx.beginPath(); ctx.arc(ex, ey, rad * 1.15, 0, Math.PI * 2); ctx.stroke();
        ctx.restore();
      }
    }

    ctx.restore();

    // 6. Center Flight Bore-sight & Mouse Steer Vector
    ctx.strokeStyle = "rgba(242, 166, 73, 0.55)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.moveTo(cx - 12, cy); ctx.lineTo(cx - 4, cy);
    ctx.moveTo(cx + 4, cy); ctx.lineTo(cx + 12, cy);
    ctx.moveTo(cx, cy - 10); ctx.lineTo(cx, cy - 4);
    ctx.stroke();

    if (!navOpen && (Math.abs(mouseSteerX) > 0.01 || Math.abs(mouseSteerY) > 0.01)) {
      const mx = cx + mouseSteerX * 68;
      const my = cy - mouseSteerY * 68;
      ctx.strokeStyle = "rgba(79, 209, 197, 0.5)";
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.lineTo(mx, my);
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(mx, my, 3.5, 0, Math.PI * 2);
      ctx.stroke();
    }

    // 6.5 Animated Station Hangar Entry / Interior / Launch Overlay!
    if (hangarAnim.mode !== "space") {
      renderHangarSequence(w, h, frame.time);
    }

    // 7. Realistic Cockpit Canopy Frame Struts (hidden in 3rd-person external camera!)
    if (!camState.external) {
      drawCockpitFrame(w, h, warp, Boolean(frame.mining_beam));
    } else if (hangarAnim.mode === "space") {
      ctx.save();
      ctx.font = "600 11px monospace";
      const hint = t("cam_ext_hint");
      const tw = ctx.measureText(hint).width;
      const px = (w - tw) * 0.5 - 12;
      const py = 92;
      ctx.fillStyle = "rgba(6, 12, 22, 0.72)";
      ctx.strokeStyle = "rgba(79, 209, 197, 0.45)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.roundRect(px, py, tw + 24, 24, 6);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = "#81e6d9";
      ctx.fillText(hint, px + 12, py + 16);
      ctx.restore();
    }

    // 8. Update heading/pitch, radar & digital cockpit gauges (throttled to ~20fps for low CPU)
    const nowMs = performance.now();
    if (nowMs - lastGaugeDrawMs >= 50) {
      lastGaugeDrawMs = nowMs;
      elHeading.textContent = `${t("hud_heading")} ${String(Math.round(frame.heading)).padStart(3, "0")}°`;
      const pDeg = Math.round(frame.pitch);
      elPitch.textContent = `${t("hud_pitch")} ${pDeg >= 0 ? "+" : ""}${pDeg}°`;
      drawRadar(frame.radar || []);
      drawDigitalCockpitGauges(frame);
    }
  }

  function drawShadedPlanet(x, y, r, bodyId, color, color2, hasRings, sunL) {
    // 1. Multi-band translucent rings (back half behind planet)
    if (hasRings && r > 6) {
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(-0.26);
      ctx.strokeStyle = "rgba(215, 232, 248, 0.30)";
      ctx.lineWidth = Math.max(2, r * 0.12);
      ctx.beginPath();
      ctx.ellipse(0, 0, r * 2.02, r * 0.44, 0, Math.PI, Math.PI * 2);
      ctx.stroke();

      ctx.strokeStyle = "rgba(170, 200, 228, 0.18)";
      ctx.lineWidth = Math.max(1.5, r * 0.06);
      ctx.beginPath();
      ctx.ellipse(0, 0, r * 1.66, r * 0.36, 0, Math.PI, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }

    // 2. Outer atmospheric scattering halo
    if (r > 10) {
      const halo = ctx.createRadialGradient(x, y, r * 0.88, x, y, r * 1.24);
      halo.addColorStop(0, color2 + "55");
      halo.addColorStop(0.55, color + "24");
      halo.addColorStop(1, "rgba(0,0,0,0)");
      ctx.fillStyle = halo;
      ctx.beginPath();
      ctx.arc(x, y, r * 1.24, 0, Math.PI * 2);
      ctx.fill();
    }

    // 3. Crisp Vector Planet SVG clipped to sphere
    const sprite = getSvg(`planet_${bodyId}`);
    ctx.save();
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.clip();

    if (sprite) {
      ctx.drawImage(sprite, x - r * 1.05, y - r * 1.05, r * 2.1, r * 2.1);
    } else {
      ctx.fillStyle = color;
      ctx.fillRect(x - r, y - r, r * 2, r * 2);
    }

    // 4. Real-time sun-direction terminator shadow overlay
    const lx = x + sunL[0] * r * 0.72;
    const ly = y - sunL[1] * r * 0.72;
    const shade = ctx.createRadialGradient(lx, ly, r * 0.22, x, y, r * 1.18);
    shade.addColorStop(0, "rgba(255, 250, 240, 0.14)");
    shade.addColorStop(0.45, "rgba(10, 16, 28, 0.08)");
    shade.addColorStop(0.76, "rgba(4, 8, 16, 0.76)");
    shade.addColorStop(1, "rgba(2, 4, 9, 0.94)");
    ctx.fillStyle = shade;
    ctx.fillRect(x - r - 2, y - r - 2, r * 2 + 4, r * 2 + 4);
    ctx.restore();

    // 5. Crisp lit atmospheric Fresnel rim arc
    ctx.strokeStyle = color2 + "66";
    ctx.lineWidth = Math.max(1, r * 0.03);
    ctx.beginPath();
    ctx.arc(x, y, r, 0, Math.PI * 2);
    ctx.stroke();

    // 6. Multi-band translucent rings (front half in front of planet)
    if (hasRings && r > 6) {
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(-0.26);
      ctx.strokeStyle = "rgba(225, 240, 255, 0.42)";
      ctx.lineWidth = Math.max(2, r * 0.12);
      ctx.beginPath();
      ctx.ellipse(0, 0, r * 2.02, r * 0.44, 0, 0, Math.PI);
      ctx.stroke();

      ctx.strokeStyle = "rgba(180, 212, 238, 0.25)";
      ctx.lineWidth = Math.max(1.5, r * 0.06);
      ctx.beginPath();
      ctx.ellipse(0, 0, r * 1.66, r * 0.36, 0, 0, Math.PI);
      ctx.stroke();
      ctx.restore();
    }
  }

  function drawStation3D(obj, cx, cy, scale, time) {
    const x = cx + obj.sx * scale;
    const y = cy + obj.sy * scale;
    const r = Math.max(8, obj.sr * scale);

    // Subtle parallax tilt as the station passes to the left/right of the canopy
    const parallaxTilt = Math.max(-0.18, Math.min(0.18, -obj.sx * 0.14)) + Math.sin(time * 0.45) * 0.025;

    // Soft ambient docking beacon aura behind station
    if (r > 18) {
      const aura = ctx.createRadialGradient(x, y, r * 0.15, x, y, r * 1.45);
      aura.addColorStop(0, "rgba(92, 225, 230, 0.16)");
      aura.addColorStop(0.6, "rgba(159, 168, 255, 0.06)");
      aura.addColorStop(1, "rgba(0, 0, 0, 0)");
      ctx.fillStyle = aura;
      ctx.beginPath();
      ctx.arc(x, y, r * 1.45, 0, Math.PI * 2);
      ctx.fill();
    }

    // Crisp High-Detail Starbase Sprite (never squashed, no flat sticks!)
    const sprite = getSvg(`station_${obj.kind}`) || getSvg("station_hub");
    if (sprite) {
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(parallaxTilt);
      const drawR = r * 1.55;
      ctx.drawImage(sprite, -drawR, -drawR, drawR * 2, drawR * 2);
      ctx.restore();
    }

    // Subtle pulsing amber navigation strobe
    if (Math.sin(time * 3.8) > 0.35 && r > 12) {
      ctx.fillStyle = "#ffaa55";
      ctx.beginPath();
      ctx.arc(x, y - r * 0.72, Math.max(1.8, Math.min(4.5, r * 0.035)), 0, Math.PI * 2);
      ctx.fill();
    }

    // Station label (skip if currently locked target so it doesn't duplicate the target reticle label)
    if (r > 6 && !obj.target) {
      ctx.fillStyle = "#ffd79e";
      ctx.font = "11px monospace";
      ctx.fillText(`${I.trEntity(obj.id, obj.name)} (${fmtDist(obj.dist)})`, x + r * 0.95 + 10, y - 4);
    }
  }

  function hashId(str) {
    let h = 2166136261;
    for (let i = 0; i < str.length; i++) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return h >>> 0;
  }

  function drawAsteroid(x, y, r, phase, id, ore, sunL) {
    const seed = hashId(id || "ast");
    const sprite = getSvg(`asteroid_${seed % 3}`);
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(phase * 0.55 + (seed % 6));
    if (sprite) {
      const drawR = r * 1.24;
      ctx.drawImage(sprite, -drawR, -drawR, drawR * 2, drawR * 2);
    } else {
      ctx.fillStyle = "#4b443e";
      ctx.beginPath();
      ctx.arc(0, 0, r, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.restore();
  }

  function renderMiningLaser(w, h, cx, mx, my, time) {
    const emitters = [
      [cx - w * 0.16, h - 98],
      [cx + w * 0.16, h - 98],
    ];

    // Spawn incandescent molten rock sparks flying from asteroid impact point
    for (let i = 0; i < 3; i++) {
      const ang = Math.random() * Math.PI * 2;
      const spd = 45 + Math.random() * 140;
      miningSparks.push({
        x: mx + (Math.random() - 0.5) * 10,
        y: my + (Math.random() - 0.5) * 10,
        vx: Math.cos(ang) * spd,
        vy: Math.sin(ang) * spd,
        life: 0.25 + Math.random() * 0.35,
        maxLife: 0.6,
        hot: Math.random() > 0.35,
      });
    }
    if (miningSparks.length > 72) miningSparks.splice(0, miningSparks.length - 72);

    ctx.save();
    ctx.globalCompositeOperation = "lighter";

    for (const [ex, ey] of emitters) {
      // 1. Wide outer cyan-blue plasma energy sheath
      const beamGrad = ctx.createLinearGradient(ex, ey, mx, my);
      beamGrad.addColorStop(0, "rgba(72, 224, 240, 0.25)");
      beamGrad.addColorStop(0.5, "rgba(92, 225, 230, 0.55)");
      beamGrad.addColorStop(1, "rgba(255, 190, 90, 0.72)");
      ctx.strokeStyle = beamGrad;
      ctx.lineWidth = 14 + Math.sin(time * 34) * 3;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(ex, ey);
      ctx.lineTo(mx, my);
      ctx.stroke();

      // 2. Crackling harmonic plasma coil ribbon around beam
      ctx.strokeStyle = "rgba(145, 245, 255, 0.75)";
      ctx.lineWidth = 2.4;
      ctx.beginPath();
      const segs = 12;
      const dx = mx - ex;
      const dy = my - ey;
      const len = Math.max(1, Math.hypot(dx, dy));
      const nx = -dy / len;
      const ny = dx / len;
      for (let s = 0; s <= segs; s++) {
        const t = s / segs;
        const amp = Math.sin(t * Math.PI) * 7.5;
        const wave = Math.sin(t * 16 - time * 42) * amp;
        const px = ex + dx * t + nx * wave;
        const py = ey + dy * t + ny * wave;
        if (s === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.stroke();

      // 3. Razor-bright white-hot focused laser core
      ctx.strokeStyle = "rgba(245, 254, 255, 0.96)";
      ctx.lineWidth = 2.8 + Math.sin(time * 55) * 0.7;
      ctx.beginPath();
      ctx.moveTo(ex, ey);
      ctx.lineTo(mx, my);
      ctx.stroke();

      // Emitter muzzle glow
      const eg = ctx.createRadialGradient(ex, ey, 2, ex, ey, 26);
      eg.addColorStop(0, "rgba(235, 255, 255, 0.95)");
      eg.addColorStop(0.45, "rgba(92, 225, 230, 0.55)");
      eg.addColorStop(1, "rgba(92, 225, 230, 0)");
      ctx.fillStyle = eg;
      ctx.beginPath();
      ctx.arc(ex, ey, 26, 0, Math.PI * 2);
      ctx.fill();
    }

    // 4. Molten Superheated Impact Flare on Asteroid Surface
    const flareR = 34 + Math.sin(time * 38) * 7;
    const fg = ctx.createRadialGradient(mx, my, 2, mx, my, flareR);
    fg.addColorStop(0, "rgba(255, 255, 240, 1)");
    fg.addColorStop(0.28, "rgba(255, 200, 95, 0.9)");
    fg.addColorStop(0.62, "rgba(255, 110, 35, 0.45)");
    fg.addColorStop(1, "rgba(255, 80, 20, 0)");
    ctx.fillStyle = fg;
    ctx.beginPath();
    ctx.arc(mx, my, flareR, 0, Math.PI * 2);
    ctx.fill();

    // 5. Flying incandescent sparks & vaporized ore embers
    for (let i = miningSparks.length - 1; i >= 0; i--) {
      const sp = miningSparks[i];
      sp.x += sp.vx * 0.016;
      sp.y += sp.vy * 0.016;
      sp.life -= 0.016;
      if (sp.life <= 0) {
        miningSparks.splice(i, 1);
        continue;
      }
      const a = Math.min(1, sp.life / sp.maxLife);
      ctx.strokeStyle = sp.hot ? `rgba(255, 215, 120, ${a})` : `rgba(120, 245, 255, ${a})`;
      ctx.lineWidth = sp.hot ? 2.2 : 1.6;
      ctx.beginPath();
      ctx.moveTo(sp.x, sp.y);
      ctx.lineTo(sp.x - sp.vx * 0.035, sp.y - sp.vy * 0.035);
      ctx.stroke();
    }

    ctx.restore();
  }

  function renderWarpSequence(w, h, cx, cy, warp, stage, boostingNow, time) {
    const maxR = Math.hypot(cx, cy);
    const eff = boostingNow && warp < 0.1 ? 0.32 : warp;

    ctx.save();

    // 1. Chromatic Star Trek Warp Plasma Field Backdrop
    const bgGrad = ctx.createRadialGradient(cx, cy, 8, cx, cy, maxR * 0.95);
    if (stage === "arrival") {
      bgGrad.addColorStop(0, `rgba(240, 252, 255, ${eff * 0.92})`);
      bgGrad.addColorStop(0.4, `rgba(92, 225, 230, ${eff * 0.45})`);
      bgGrad.addColorStop(1, "rgba(18, 32, 78, 0)");
    } else if (stage === "transit") {
      bgGrad.addColorStop(0, `rgba(210, 245, 255, ${eff * 0.35})`);
      bgGrad.addColorStop(0.28, `rgba(92, 225, 230, ${eff * 0.32})`);
      bgGrad.addColorStop(0.62, `rgba(110, 122, 255, ${eff * 0.34})`);
      bgGrad.addColorStop(1, `rgba(20, 12, 56, ${eff * 0.55})`);
    } else {
      bgGrad.addColorStop(0, `rgba(140, 225, 255, ${eff * 0.22})`);
      bgGrad.addColorStop(0.5, `rgba(92, 160, 255, ${eff * 0.18})`);
      bgGrad.addColorStop(1, "rgba(0,0,0,0)");
    }
    ctx.fillStyle = bgGrad;
    ctx.fillRect(-20, -20, w + 40, h + 40);

    // 2. High-Speed Chromatic Starlight Streaks (Star Trek Prism Warp Tunnel!)
    const streakCount = stage === "transit" ? 135 : stage === "charging" ? 65 : 42;
    const speedMult = stage === "transit" ? 2.4 : stage === "charging" ? 1.1 : 1.5;
    const colors = ["#ffffff", "#8ef2ff", "#9fa8ff", "#d4b5ff", "#ffd68a"];

    for (let i = 0; i < streakCount; i++) {
      const ang = ((i * 2.399963) % (Math.PI * 2)) + Math.sin(i * 1.7) * 0.08;
      const cycle = ((time * speedMult * (0.7 + (i % 5) * 0.18) + (i * 0.137)) % 1);
      const rStart = 14 + Math.pow(cycle, 2.2) * maxR * 0.92;
      const len = (stage === "transit" ? 95 : 40) * (0.35 + cycle * 1.45) * eff;
      const rEnd = rStart + len;

      const x1 = cx + Math.cos(ang) * rStart;
      const y1 = cy + Math.sin(ang) * rStart;
      const x2 = cx + Math.cos(ang) * rEnd;
      const y2 = cy + Math.sin(ang) * rEnd;

      ctx.strokeStyle = colors[i % colors.length];
      ctx.globalAlpha = Math.min(1, (0.25 + cycle * 0.85) * eff * 1.15);
      ctx.lineWidth = Math.max(1, (1.1 + cycle * 2.6) * (stage === "transit" ? 1.2 : 0.85));
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.stroke();
    }

    // 3. Pulsing 3D Subspace Warp Bubble Rings rushing past the canopy
    if (stage === "transit" || stage === "charging") {
      const ringCount = stage === "transit" ? 7 : 4;
      for (let i = 0; i < ringCount; i++) {
        const rp = ((time * (stage === "transit" ? 1.85 : 0.75) + i / ringCount) % 1);
        const rad = 18 + Math.pow(rp, 2.0) * maxR * 0.95;
        ctx.strokeStyle = i % 2 === 0 ? "rgba(92, 225, 230, 0.55)" : "rgba(159, 168, 255, 0.45)";
        ctx.globalAlpha = (1 - rp) * eff * 0.65;
        ctx.lineWidth = 1.5 + rp * 3.5;
        ctx.beginPath();
        ctx.ellipse(cx, cy, rad * 1.18, rad * 0.86, 0, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    // 4. LCARS Warp Factor & Stability Waveform Banner on Canopy (only during real warp stages, never during normal Turbo/Boost!)
    ctx.globalAlpha = 1;
    if (warp > 0.08 && (stage === "charging" || stage === "transit" || stage === "arrival")) {
      const wf = stage === "transit" ? 9.2 : (1.0 + warp * 8.2);
      const label =
        stage === "charging"
          ? `WARP ÇEKİRDEĞİ YÜKLENİYOR · %${Math.min(99, Math.round((warp / 0.65) * 100))}`
          : stage === "transit"
          ? `WARP FAKTÖRÜ ${wf.toFixed(1)} · ALT-UZAY KORİDORU`
          : `WARP ÇIKIŞI · SİSTEME VARIŞ`;

      ctx.fillStyle = "rgba(8, 14, 28, 0.72)";
      ctx.strokeStyle = "rgba(92, 225, 230, 0.65)";
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.roundRect(cx - 190, 96, 380, 44, 12);
      ctx.fill();
      ctx.stroke();

      ctx.fillStyle = "#e8f8ff";
      ctx.font = "bold 12px monospace";
      ctx.textAlign = "center";
      ctx.fillText(label, cx, 114);

      // Animated warp field harmonic waveform
      ctx.strokeStyle = "#5ce1e6";
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      for (let dx = -120; dx <= 120; dx += 6) {
        const wy = 128 + Math.sin(dx * 0.09 + time * 18) * (4 + warp * 4) * Math.cos((dx / 120) * 1.4);
        if (dx === -120) ctx.moveTo(cx + dx, wy);
        else ctx.lineTo(cx + dx, wy);
      }
      ctx.stroke();
      ctx.textAlign = "left";
    }

    ctx.restore();
  }

  function shipAssetKeyFromName(name) {
    const n = (name || "").toLowerCase();
    if (n.includes("kervan") || n.includes("yük") || n.includes("yuk")) return "ship_yuk_gemisi";
    if (n.includes("kazıcı") || n.includes("madenci")) return "ship_madenci";
    if (n.includes("ufuk") || n.includes("keşif") || n.includes("kesif")) return "ship_kesif";
    return "ship_mekik";
  }

  function drawRemoteShip(x, y, r, obj, time, use3D = false) {
    // When WebGL 3D is active, BOTH other players AND NPC ships are rendered as true 3D WebGL models —
    // only draw the crisp tactical HUD bracket & label overlay here!
    if (use3D) {
      const isPlayer = obj.kind === "player";
      const br = Math.max(isPlayer ? 14 : 10, Math.min(44, r * 1.15));
      ctx.save();
      ctx.strokeStyle = isPlayer ? "#5ce1e6" : "rgba(255, 180, 84, 0.78)";
      ctx.lineWidth = isPlayer ? 1.6 : 1.2;
      ctx.beginPath();
      ctx.moveTo(x, y - br);
      ctx.lineTo(x + br, y);
      ctx.lineTo(x, y + br);
      ctx.lineTo(x - br, y);
      ctx.closePath();
      ctx.stroke();
      if (isPlayer || r > 5) {
        ctx.fillStyle = isPlayer ? "#81e6d9" : "#ffd79e";
        ctx.font = isPlayer ? "bold 11px monospace" : "10px monospace";
        ctx.fillText(`${isPlayer ? "◆ " : ""}${obj.name} (${fmtDist(obj.dist)})`, x + br + 6, y - 4);
      }
      ctx.restore();
      return;
    }

    const key = obj.kind === "npc" ? "ship_yuk_gemisi" : shipAssetKeyFromName(obj.ship_name);
    const sprite = getSvg(key);
    const drawR = Math.max(12, r * 2.3);
    const vx = obj.vx || 0;
    const vy = obj.vy || 0;
    const vLen = Math.hypot(vx, vy);

    // Draw luminous engine contrail streaming behind the ship along its true 3D trajectory
    if (vLen > 0.0005) {
      const nx = vx / vLen;
      const ny = vy / vLen;
      const trailLen = Math.min(85, Math.max(16, drawR * 1.6));
      const tx = x - nx * trailLen;
      const ty = y - ny * trailLen;
      const tg = ctx.createLinearGradient(x, y, tx, ty);
      tg.addColorStop(0, obj.kind === "player" ? "rgba(92, 225, 230, 0.72)" : "rgba(130, 215, 255, 0.65)");
      tg.addColorStop(1, "rgba(92, 225, 230, 0)");
      ctx.strokeStyle = tg;
      ctx.lineWidth = Math.max(1.5, drawR * 0.14);
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(x - nx * drawR * 0.25, y - ny * drawR * 0.25);
      ctx.lineTo(tx, ty);
      ctx.stroke();
    }

    if (sprite) {
      ctx.save();
      ctx.translate(x, y);
      // Sprites naturally face bottom-left (~155 deg); flip horizontally when flying right
      const goingRight = vx > 0.0002;
      if (goingRight) {
        ctx.scale(-1, 1);
      }
      // Align pitch smoothly with actual screen trajectory (compensating for the sprite's 3/4 downward nose angle)
      if (vLen > 0.0005) {
        const localVx = Math.abs(vx);
        const targetPitch = Math.atan2(vy, Math.max(0.001, localVx));
        const baseSpritePitch = 0.42; // ~24 deg natural 3/4 nose slope in sprite
        const rot = Math.max(-0.65, Math.min(0.65, -(targetPitch - baseSpritePitch)));
        ctx.rotate(rot);
      }
      ctx.drawImage(sprite, -drawR, -drawR, drawR * 2, drawR * 2);
      ctx.restore();
    } else {
      ctx.strokeStyle = obj.kind === "player" ? "#5ce1e6" : "#ffaa55";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(x, y - 6);
      ctx.lineTo(x + 6, y + 5);
      ctx.lineTo(x - 6, y + 5);
      ctx.closePath();
      ctx.stroke();
    }
    if (obj.kind === "player") {
      // Crisp cyan tactical bracket around online human pilot ships at any range
      const br = Math.max(14, drawR * 0.85);
      ctx.save();
      ctx.strokeStyle = "#5ce1e6";
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(x, y - br);
      ctx.lineTo(x + br, y);
      ctx.lineTo(x, y + br);
      ctx.lineTo(x - br, y);
      ctx.closePath();
      ctx.stroke();
      ctx.fillStyle = "#81e6d9";
      ctx.font = "bold 11px monospace";
      ctx.fillText(`◆ ${I.trEntity(obj.id, obj.name)} (${fmtDist(obj.dist)})`, x + br + 6, y - 4);
      ctx.restore();
    } else if (drawR > 12) {
      ctx.fillStyle = "#ffd79e";
      ctx.font = "10px monospace";
      ctx.fillText(`${I.trEntity(obj.id, obj.name)} (${fmtDist(obj.dist)})`, x + drawR * 0.75 + 4, y - 4);
    }
  }

  function drawHangarInterior(w, h, time, zoom, alpha) {
    const hangarImg = getSvg("station_hangar");
    ctx.save();
    ctx.globalAlpha = alpha;

    // Gentle living camera sway + mouse look inside the starbase shuttlebay
    const swayX = Math.sin(time * 0.45) * 14 - mouseSteerX * 26;
    const swayY = Math.cos(time * 0.35) * 7 + mouseSteerY * 14;
    const scaleW = w * zoom;
    const scaleH = h * zoom;
    const ox = (w - scaleW) * 0.5 + swayX;
    const oy = (h - scaleH) * 0.5 + swayY;

    if (hangarImg) {
      ctx.drawImage(hangarImg, ox, oy, scaleW, scaleH);
    } else {
      ctx.fillStyle = "#0b1220";
      ctx.fillRect(0, 0, w, h);
    }

    // Animated pulsing cyan atmospheric forcefield shimmer at the hangar mouth
    const pulse = 0.16 + Math.sin(time * 2.8) * 0.08;
    const fx = w * 0.5 + swayX * 0.8;
    const fy = h * 0.51 + swayY * 0.8;
    const ffGrad = ctx.createRadialGradient(fx, fy, 20, fx, fy, w * 0.22 * zoom);
    ffGrad.addColorStop(0, `rgba(92, 225, 230, ${pulse})`);
    ffGrad.addColorStop(0.7, `rgba(159, 168, 255, ${pulse * 0.55})`);
    ffGrad.addColorStop(1, "rgba(0,0,0,0)");
    ctx.fillStyle = ffGrad;
    ctx.fillRect(0, 0, w, h);

    // Sweeping deck landing-strip guide chevrons (living station motion!)
    ctx.strokeStyle = "rgba(92, 225, 230, 0.45)";
    ctx.lineWidth = 2;
    for (let i = 0; i < 6; i++) {
      const phase = ((time * 0.55 + i / 6) % 1);
      const yPos = h * (0.62 + phase * 0.24);
      const halfW = 36 + phase * 115;
      ctx.globalAlpha = alpha * (1 - phase) * 0.65;
      ctx.beginPath();
      ctx.moveTo(fx - halfW, yPos);
      ctx.lineTo(fx, yPos - 10 - phase * 12);
      ctx.lineTo(fx + halfW, yPos);
      ctx.stroke();
    }

    // Ambient gliding maintenance drone lights across the upper shuttlebay
    ctx.globalAlpha = alpha * 0.75;
    for (let i = 0; i < 4; i++) {
      const dx = ((time * (28 + i * 9) + i * 270) % (w * 0.76)) + w * 0.12;
      const dy = h * (0.28 + (i % 2) * 0.12) + Math.sin(time * 1.4 + i) * 12;
      ctx.fillStyle = i % 2 === 0 ? "#ffaa55" : "#5ce1e6";
      ctx.beginPath();
      ctx.arc(dx, dy, 2.5, 0, Math.PI * 2);
      ctx.fill();
    }

    // Docked ship holographic bay showcase badge (top-right inside canopy)
    if (alpha > 0.7 && state) {
      const myShipImg = getSvg(`ship_${state.ship_id}`);
      if (myShipImg) {
        const bx = w - 290;
        const by = 88;
        ctx.globalAlpha = alpha * 0.92;
        ctx.fillStyle = "rgba(9, 15, 28, 0.80)";
        ctx.strokeStyle = "rgba(92, 225, 230, 0.48)";
        ctx.lineWidth = 1.2;
        ctx.beginPath();
        ctx.roundRect(bx, by, 198, 96, 10);
        ctx.fill();
        ctx.stroke();

        const bob = Math.sin(time * 2.1) * 3;
        ctx.drawImage(myShipImg, bx + 8, by + 6 + bob, 82, 82);
        ctx.fillStyle = "#5ce1e6";
        ctx.font = "bold 10px monospace";
        ctx.fillText(isEn() ? "HANGAR LOCKED" : "HANGAR KİLİTLİ", bx + 94, by + 28);
        ctx.fillStyle = "#edf4ff";
        ctx.font = "11px sans-serif";
        ctx.fillText(hangarAnim.stationName.slice(0, 16), bx + 94, by + 48);
        ctx.fillStyle = "#ffaa55";
        ctx.font = "10px monospace";
        ctx.fillText(isEn() ? "SYSTEMS READY" : "SİSTEMLER HAZIR", bx + 94, by + 68);
      }
    }

    ctx.restore();
  }

  function renderHangarSequence(w, h, time) {
    const p = hangarAnim.progress;
    const cx = w * 0.5;
    const cy = h * 0.5;

    if (hangarAnim.mode === "docked") {
      drawHangarInterior(w, h, time, 1.06, 1.0);
      return;
    }

    if (hangarAnim.mode === "entering") {
      // Phase 1 (0..0.45): Rush into glowing cyan hangar forcefield tunnel
      if (p < 0.45) {
        const t = p / 0.45;
        ctx.save();
        // Expanding cyan docking corridor rings streaming past canopy!
        for (let i = 0; i < 6; i++) {
          const rp = (t * 2.2 + i / 6) % 1;
          const rw = w * (0.14 + rp * 1.15);
          const rh = h * (0.10 + rp * 0.95);
          ctx.strokeStyle = `rgba(92, 225, 230, ${(1 - rp) * 0.85})`;
          ctx.lineWidth = 3 + rp * 4;
          ctx.strokeRect(cx - rw * 0.5, cy - rh * 0.5, rw, rh);
        }
        // Bright forcefield entry flash building up
        const flash = Math.pow(t, 2.2);
        ctx.fillStyle = `rgba(180, 245, 255, ${flash * 0.85})`;
        ctx.fillRect(0, 0, w, h);
        ctx.fillStyle = "#edf4ff";
        ctx.font = "bold 14px monospace";
        ctx.textAlign = "center";
        ctx.fillText(`${isEn() ? "DOCKING CORRIDOR" : "KENETLENME KORİDORU"} · ${hangarAnim.stationName.toUpperCase()}`, cx, 118);
        ctx.textAlign = "left";
        ctx.restore();
      } else {
        // Phase 2 (0.45..1.0): Smoothly glide forward & settle inside the Starbase Hangar Bay!
        const t = (p - 0.45) / 0.55;
        const ease = 1 - Math.pow(1 - t, 3);
        const zoom = 1.38 - ease * 0.32;
        drawHangarInterior(w, h, time, zoom, 1.0);
        // Fading cyan forcefield flash
        if (t < 0.4) {
          ctx.fillStyle = `rgba(180, 245, 255, ${(1 - t / 0.4) * 0.78})`;
          ctx.fillRect(0, 0, w, h);
        }
      }
    } else if (hangarAnim.mode === "exiting") {
      // Launch Sequence: accelerate down the hangar deck through forcefield into open space!
      if (p < 0.65) {
        const t = p / 0.65;
        const zoom = 1.06 + t * t * 0.46;
        drawHangarInterior(w, h, time, zoom, 1.0);
        if (t > 0.55) {
          const ft = (t - 0.55) / 0.45;
          ctx.fillStyle = `rgba(170, 242, 255, ${ft * 0.85})`;
          ctx.fillRect(0, 0, w, h);
        }
        ctx.fillStyle = "#5ce1e6";
        ctx.font = "bold 14px monospace";
        ctx.textAlign = "center";
        ctx.fillText(isEn() ? "LAUNCH SEQUENCE · CLEARING HANGAR SHIELD" : "KALKIŞ PROSEDÜRÜ · HANGAR KALKANI GEÇİLİYOR", cx, 118);
        ctx.textAlign = "left";
      } else {
        // Fade out forcefield flash into open space!
        const t = (p - 0.65) / 0.35;
        ctx.fillStyle = `rgba(170, 242, 255, ${(1 - t) * 0.85})`;
        ctx.fillRect(0, 0, w, h);
      }
    }
  }

  function drawCockpitFrame(w, h, warp, miningActive) {
    const frameImg = getSvg("cockpit");
    if (frameImg) {
      ctx.save();
      // Subtle physical inertial cockpit sway as you turn & maneuver
      const targetSwayX = -mouseSteerX * 10;
      const targetSwayY = mouseSteerY * 7;
      cockpitSwayX += (targetSwayX - cockpitSwayX) * 0.09;
      cockpitSwayY += (targetSwayY - cockpitSwayY) * 0.09;
      const pad = 16;
      ctx.drawImage(
        frameImg,
        -pad + cockpitSwayX,
        -pad + cockpitSwayY,
        w + pad * 2,
        h + pad * 2
      );

      // Subtle dynamic interior bounce lighting during warp or mining laser fire
      if (warp > 0.1 || miningActive) {
        const glowGrad = ctx.createRadialGradient(w * 0.5, h * 0.92, 40, w * 0.5, h * 0.85, w * 0.55);
        glowGrad.addColorStop(0, miningActive ? "rgba(92, 225, 230, 0.14)" : `rgba(92, 225, 230, ${warp * 0.22})`);
        glowGrad.addColorStop(1, "rgba(0,0,0,0)");
        ctx.fillStyle = glowGrad;
        ctx.fillRect(0, 0, w, h);
      }
      ctx.restore();
    }
  }

  function drawRadar(blips) {
    const w = radarCanvas.width;
    const h = radarCanvas.height;
    const cx = w * 0.5;
    const cy = h * 0.54;
    const rx = w * 0.44;
    const ry = h * 0.36;

    radarCtx.clearRect(0, 0, w, h);

    // Concentric elliptical rings
    radarCtx.strokeStyle = "rgba(242, 166, 73, 0.28)";
    radarCtx.lineWidth = 1;
    for (const f of [0.35, 0.68, 1.0]) {
      radarCtx.beginPath();
      radarCtx.ellipse(cx, cy, rx * f, ry * f, 0, 0, Math.PI * 2);
      radarCtx.stroke();
    }

    // FOV cone lines
    radarCtx.strokeStyle = "rgba(79, 209, 197, 0.28)";
    radarCtx.beginPath();
    radarCtx.moveTo(cx, cy);
    radarCtx.lineTo(cx - rx * 0.58, cy - ry * 0.85);
    radarCtx.moveTo(cx, cy);
    radarCtx.lineTo(cx + rx * 0.58, cy - ry * 0.85);
    radarCtx.stroke();

    // Blips with vertical elevation stems
    for (const b of blips) {
      const bx = cx + b.x * rx * 0.92;
      const bz = cy - b.z * ry * 0.92;
      const by = bz - b.y * 28;

      const color =
        b.kind === "kragor"
          ? "#ff3b4f"
          : b.kind === "station"
          ? "#f2a649"
          : b.kind === "anomaly"
          ? "#9f7aea"
          : b.kind === "player"
          ? "#4fd1c5"
          : "#8ea3bc";

      // Elevation stem
      radarCtx.strokeStyle = color + "88";
      radarCtx.lineWidth = 1;
      radarCtx.beginPath();
      radarCtx.moveTo(bx, bz);
      radarCtx.lineTo(bx, by);
      radarCtx.stroke();

      // Blip marker
      radarCtx.fillStyle = color;
      radarCtx.beginPath();
      radarCtx.arc(bx, by, b.target ? 4 : 2.8, 0, Math.PI * 2);
      radarCtx.fill();
    }

    // Own ship triangle at center
    radarCtx.fillStyle = "#ffffff";
    radarCtx.beginPath();
    radarCtx.moveTo(cx, cy - 4);
    radarCtx.lineTo(cx + 3.5, cy + 3);
    radarCtx.lineTo(cx - 3.5, cy + 3);
    radarCtx.closePath();
    radarCtx.fill();
  }

  function drawDialHousing(g, cx, cy, r, accentColor) {
    // Machined brushed-gunmetal outer bezel with directional specular sheen
    const bg = g.createLinearGradient(cx - r, cy - r, cx + r, cy + r);
    bg.addColorStop(0, "#475569");
    bg.addColorStop(0.28, "#1e2633");
    bg.addColorStop(0.62, "#0f141d");
    bg.addColorStop(1, "#334155");
    g.fillStyle = bg;
    g.beginPath();
    g.arc(cx, cy, r + 8.5, 0, Math.PI * 2);
    g.fill();

    // Recessed dark carbon-matte dial face
    const fg = g.createRadialGradient(cx, cy - r * 0.2, 4, cx, cy, r + 4);
    fg.addColorStop(0, "#0b1726");
    fg.addColorStop(0.75, "#050b14");
    fg.addColorStop(1, "#02050a");
    g.fillStyle = fg;
    g.beginPath();
    g.arc(cx, cy, r + 4.5, 0, Math.PI * 2);
    g.fill();

    // Inner bevel shadow ring + subtle accent lip
    g.strokeStyle = accentColor || "rgba(79, 209, 197, 0.28)";
    g.lineWidth = 1.1;
    g.beginPath();
    g.arc(cx, cy, r + 4.5, 0, Math.PI * 2);
    g.stroke();

    // 4 tiny corner mounting screws on the machined bezel
    for (const a of [Math.PI * 0.25, Math.PI * 0.75, Math.PI * 1.25, Math.PI * 1.75]) {
      const mx = cx + Math.cos(a) * (r + 6.5);
      const my = cy + Math.sin(a) * (r + 6.5);
      g.fillStyle = "#0b0f17";
      g.beginPath();
      g.arc(mx, my, 1.5, 0, Math.PI * 2);
      g.fill();
      g.fillStyle = "rgba(203, 213, 225, 0.45)";
      g.fillRect(mx - 1, my - 0.3, 2, 0.6);
    }
  }

  function drawDialGlassSheen(g, cx, cy, r) {
    g.save();
    g.beginPath();
    g.arc(cx, cy, r + 3.5, 0, Math.PI * 2);
    g.clip();
    const sg = g.createLinearGradient(cx - r, cy - r, cx + r * 0.4, cy + r * 0.3);
    sg.addColorStop(0, "rgba(224, 242, 254, 0.16)");
    sg.addColorStop(0.42, "rgba(224, 242, 254, 0.03)");
    sg.addColorStop(0.45, "rgba(224, 242, 254, 0)");
    g.fillStyle = sg;
    g.fillRect(cx - r - 4, cy - r - 4, (r + 4) * 2, (r + 4) * 2);
    g.restore();
  }

  let lastGaugeDrawMs = 0;

  function drawSegmentedArc(g, cx, cy, r, startAng, endAng, segments, filledCount, colorFn, dimColor) {
    const gap = 0.048;
    const step = (endAng - startAng) / segments;
    g.lineCap = "butt";
    // Subtle precision tick marks around the inner edge of the arc
    g.strokeStyle = "rgba(148, 163, 184, 0.24)";
    g.lineWidth = 0.8;
    for (let i = 0; i <= segments; i += 2) {
      const a = startAng + i * step;
      const major = i % 4 === 0;
      const r0 = r - (major ? 7.5 : 5.5);
      const r1 = r - 3.5;
      g.beginPath();
      g.moveTo(cx + Math.cos(a) * r0, cy + Math.sin(a) * r0);
      g.lineTo(cx + Math.cos(a) * r1, cy + Math.sin(a) * r1);
      g.stroke();
    }
    // Zero-shadowBlur fast double-stroke glow (20x faster than canvas shadowBlur in Chrome!)
    for (let i = 0; i < segments; i++) {
      const a0 = startAng + i * step + gap * 0.5;
      const a1 = startAng + (i + 1) * step - gap * 0.5;
      const lit = i < filledCount;
      const col = lit ? colorFn(i / Math.max(1, segments - 1)) : dimColor;
      if (lit) {
        g.globalAlpha = 0.24;
        g.strokeStyle = col;
        g.lineWidth = 10.5;
        g.beginPath();
        g.arc(cx, cy, r, a0, a1);
        g.stroke();
        g.globalAlpha = 1.0;
        g.lineWidth = 6.0;
        g.beginPath();
        g.arc(cx, cy, r, a0, a1);
        g.stroke();
      } else {
        g.strokeStyle = col;
        g.lineWidth = 5;
        g.beginPath();
        g.arc(cx, cy, r, a0, a1);
        g.stroke();
      }
    }
  }

  function drawDigitalCockpitGauges(frame) {
    const time = frame.time || 0;
    const maxSpeed = Math.max(1, (state && state.max_speed) || 420);
    const speed = Math.max(0, frame.speed || (state && state.speed) || 0);
    const speedRatio = Math.min(1.25, speed / maxSpeed);
    const boosting = ((keys.ShiftLeft || keys.ShiftRight) && (keys.ArrowUp || keys.KeyW) && !navOpen) || Boolean(state?.autopilot?.turbo);

    // --- 1. LEFT DIGITAL INSTRUMENT CLUSTER: Impulse Speedometer + Throttle + Artificial Horizon ---
    if (gaugeFlightCtx) {
      const g = gaugeFlightCtx;
      const w = gaugeFlightCanvas.width;
      const h = gaugeFlightCanvas.height;
      g.clearRect(0, 0, w, h);

      // Subtle glass instrument gridlines
      g.strokeStyle = "rgba(79, 209, 197, 0.06)";
      g.lineWidth = 1;
      for (let x = 16; x < w; x += 24) {
        g.beginPath(); g.moveTo(x, 0); g.lineTo(x, h); g.stroke();
      }

      // (A) Radial Digital Impulse Speedometer (left)
      const sx = 64, sy = 55, sr = 38;
      const sStart = Math.PI * 0.78;
      const sEnd = Math.PI * 2.22;
      const sSegs = 22;
      const sLit = Math.min(sSegs, Math.round(Math.min(1, speedRatio) * sSegs));

      drawDialHousing(g, sx, sy, sr, boosting ? "rgba(251, 146, 60, 0.55)" : "rgba(79, 209, 197, 0.35)");

      drawSegmentedArc(
        g, sx, sy, sr - 1, sStart, sEnd, sSegs, sLit,
        (f) => (boosting || f > 0.84 ? "#fb923c" : f > 0.55 ? "#38bdf8" : "#4fd1c5"),
        "rgba(79, 209, 197, 0.10)"
      );

      // Center digital LCD speed readout
      g.textAlign = "center";
      g.fillStyle = boosting ? "#fdba74" : "#67e8f9";
      g.font = "bold 19px monospace";
      g.fillText(String(Math.round(speed)).padStart(3, "0"), sx, sy + 4);
      g.textAlign = "center";
      g.fillStyle = "rgba(186, 230, 253, 0.72)";
      g.font = "8.5px monospace";
      g.fillText("m/s", sx, sy + 15);
      g.fillStyle = boosting ? "#fb923c" : "rgba(242, 166, 73, 0.9)";
      g.font = "bold 8px monospace";
      g.fillText(boosting ? "BOOST" : (isEn() ? "IMPULSE" : "İMPULS"), sx, sy + 29);
      drawDialGlassSheen(g, sx, sy, sr);

      // (B) Center Digital Vertical Thrust Bar (10 LED segments)
      const tx = 132, ty = 14, tw = 16, th = 74;
      g.fillStyle = "rgba(3, 9, 18, 0.85)";
      g.strokeStyle = "rgba(79, 209, 197, 0.25)";
      g.lineWidth = 1;
      g.fillRect(tx, ty, tw, th);
      g.strokeRect(tx, ty, tw, th);
      const tSegs = 10;
      const tLit = Math.min(tSegs, Math.round(Math.min(1, speedRatio) * tSegs));
      for (let i = 0; i < tSegs; i++) {
        const syi = ty + th - 4 - (i + 1) * 6.8;
        const lit = i < tLit;
        g.fillStyle = lit ? (i >= 8 ? "#fb923c" : "#4fd1c5") : "rgba(79, 209, 197, 0.10)";
        g.fillRect(tx + 2.5, syi, tw - 5, 4.8);
      }
      g.fillStyle = "rgba(186, 230, 253, 0.65)";
      g.font = "8px monospace";
      g.fillText("THR", tx + tw * 0.5, ty + th + 10);

      // (C) Digital Artificial Horizon / Attitude Display (ADI) (right)
      const ax = 238, ay = 52, ar = 38;
      const pitchDeg = frame.pitch || 0;
      const headingDeg = Math.round(frame.heading || 0);
      const rollRad = -(mouseSteerX * 0.45 + (keys.ArrowRight || keys.KeyD ? 0.25 : 0) - (keys.ArrowLeft || keys.KeyA ? 0.25 : 0));

      drawDialHousing(g, ax, ay, ar, "rgba(79, 209, 197, 0.42)");

      g.save();
      g.beginPath();
      g.arc(ax, ay, ar + 1, 0, Math.PI * 2);
      g.clip();

      g.translate(ax, ay);
      g.rotate(rollRad);
      const pitchPx = Math.max(-34, Math.min(34, pitchDeg * 0.72));

      // Upper sky vs lower ground hemisphere
      g.fillStyle = "rgba(12, 42, 74, 0.78)";
      g.fillRect(-ar - 10, -ar - 40 + pitchPx, (ar + 10) * 2, ar + 40);
      g.fillStyle = "rgba(18, 22, 34, 0.90)";
      g.fillRect(-ar - 10, pitchPx, (ar + 10) * 2, ar + 50);

      // Horizon line
      g.strokeStyle = "#5ce1e6";
      g.lineWidth = 1.6;
      g.beginPath();
      g.moveTo(-ar, pitchPx);
      g.lineTo(ar, pitchPx);
      g.stroke();

      // Pitch ladder rungs (+20°, +10°, -10°, -20°)
      g.strokeStyle = "rgba(103, 232, 249, 0.48)";
      g.lineWidth = 1;
      for (const deg of [-20, -10, 10, 20]) {
        const py = pitchPx - deg * 0.72;
        const hw = Math.abs(deg) === 20 ? 16 : 10;
        g.beginPath();
        g.moveTo(-hw, py);
        g.lineTo(hw, py);
        g.stroke();
      }
      g.restore();

      // ADI bezel ring
      g.strokeStyle = "rgba(79, 209, 197, 0.42)";
      g.lineWidth = 1.4;
      g.beginPath();
      g.arc(ax, ay, ar, 0, Math.PI * 2);
      g.stroke();

      // Fixed starship center nose reticle (amber chevron)
      g.strokeStyle = "#fbbf24";
      g.lineWidth = 2;
      g.beginPath();
      g.moveTo(ax - 15, ay);
      g.lineTo(ax - 5, ay);
      g.lineTo(ax, ay + 4);
      g.lineTo(ax + 5, ay);
      g.lineTo(ax + 15, ay);
      g.stroke();
      drawDialGlassSheen(g, ax, ay, ar);

      // Digital HDG & PITCH micro-badges
      g.fillStyle = "rgba(4, 12, 22, 0.90)";
      g.fillRect(ax - 24, ay - ar - 4, 48, 13);
      g.strokeStyle = "rgba(79, 209, 197, 0.45)";
      g.lineWidth = 0.9;
      g.strokeRect(ax - 24, ay - ar - 4, 48, 13);
      g.fillStyle = "#67e8f9";
      g.font = "bold 9.5px monospace";
      g.fillText(`${String(headingDeg).padStart(3, "0")}°`, ax, ay - ar + 6);

      g.fillStyle = "rgba(251, 191, 36, 0.9)";
      g.font = "bold 9px monospace";
      const pInt = Math.round(pitchDeg);
      g.fillText(`${pInt >= 0 ? "+" : ""}${pInt}°`, ax, ay + ar + 9);
      g.textAlign = "left";
    }

    // --- 2. RIGHT DIGITAL INSTRUMENT CLUSTER: Fuel Reactor + Cargo LED Matrix + Warp Oscilloscope ---
    if (gaugeShipCtx && state) {
      const g = gaugeShipCtx;
      const w = gaugeShipCanvas.width;
      const h = gaugeShipCanvas.height;
      g.clearRect(0, 0, w, h);

      // Subtle grid
      g.strokeStyle = "rgba(242, 166, 73, 0.05)";
      g.lineWidth = 1;
      for (let x = 16; x < w; x += 24) {
        g.beginPath(); g.moveTo(x, 0); g.lineTo(x, h); g.stroke();
      }

      // (A) Radial Digital Fuel Reactor Gauge (left)
      const fx = 58, fy = 55, fr = 38;
      const fuel = Math.max(0, state.fuel || 0);
      const maxFuel = Math.max(1, state.max_fuel || 100);
      const fuelPct = Math.min(1, fuel / maxFuel);
      const lowFuel = fuelPct < 0.22;
      const pulse = lowFuel ? 0.55 + 0.45 * Math.sin(time * 9.0) : 1.0;

      drawDialHousing(g, fx, fy, fr, lowFuel ? `rgba(248, 113, 113, ${0.45 + 0.45 * pulse})` : "rgba(242, 166, 73, 0.38)");

      const fSegs = 20;
      const fLit = Math.min(fSegs, Math.round(fuelPct * fSegs));
      drawSegmentedArc(
        g, fx, fy, fr - 1, Math.PI * 0.78, Math.PI * 2.22, fSegs, fLit,
        (f) => (lowFuel ? "#f87171" : f < 0.25 ? "#fb923c" : "#fbbf24"),
        "rgba(242, 166, 73, 0.10)"
      );

      g.textAlign = "center";
      g.fillStyle = lowFuel ? "#fca5a5" : "#fcd34d";
      g.font = "bold 17.5px monospace";
      g.fillText(`${Math.round(fuelPct * 100)}%`, fx, fy + 3);
      g.textAlign = "center";
      g.fillStyle = "rgba(253, 230, 138, 0.75)";
      g.font = "8.5px monospace";
      g.fillText(`${Math.round(fuel)}/${Math.round(maxFuel)}`, fx, fy + 14);
      g.fillStyle = lowFuel ? "#f87171" : "rgba(242, 166, 73, 0.9)";
      g.font = "bold 8px monospace";
      g.fillText(lowFuel ? (isEn() ? "LOW FUEL" : "DÜŞÜK YAKIT") : (isEn() ? "FUEL CORE" : "YAKIT"), fx, fy + 29);
      drawDialGlassSheen(g, fx, fy, fr);

      // (B) Cargo Bay LED Matrix (top-right)
      const rx = 118, rw = w - 126;
      const cargoUsed = state.cargo_used || 0;
      const cargoCap = Math.max(1, state.cargo_cap || 12);
      const cargoPct = Math.min(1, cargoUsed / cargoCap);
      g.textAlign = "left";
      g.fillStyle = "rgba(186, 230, 253, 0.78)";
      g.font = "bold 9px monospace";
      g.fillText(isEn() ? "CARGO MATRIX" : "AMBAR MATRİSİ", rx, 14);
      g.textAlign = "right";
      g.fillStyle = cargoPct >= 0.95 ? "#fb923c" : "#67e8f9";
      g.fillText(`${cargoUsed}/${cargoCap}t`, rx + rw, 14);

      const cells = 12;
      const litCells = Math.round(cargoPct * cells);
      const cellGap = 3;
      const cellW = (rw - cellGap * (cells - 1)) / cells;
      for (let i = 0; i < cells; i++) {
        const cxCell = rx + i * (cellW + cellGap);
        const lit = i < litCells;
        g.fillStyle = lit ? (cargoPct >= 0.9 ? "#fb923c" : "#22d3ee") : "rgba(79, 209, 197, 0.12)";
        g.fillRect(cxCell, 19, cellW, 13);
      }

      // (C) Live Warp Core Harmonic Oscilloscope (middle-right)
      const wy = 46, wh = 26;
      g.textAlign = "left";
      g.fillStyle = "rgba(186, 230, 253, 0.78)";
      g.font = "bold 9px monospace";
      g.fillText(isEn() ? "WARP CORE" : "WARP ÇEKİRDEĞİ", rx, wy - 3);
      g.textAlign = "right";
      g.fillStyle = "#5ce1e6";
      g.fillText(`${(state.warp_range || 10.5).toFixed(1)} ${t("unit_ly")}`, rx + rw, wy - 3);

      g.fillStyle = "rgba(3, 10, 20, 0.9)";
      g.strokeStyle = "rgba(79, 209, 197, 0.28)";
      g.lineWidth = 1;
      g.fillRect(rx, wy, rw, wh);
      g.strokeRect(rx, wy, rw, wh);

      // Animated subspace sine wave inside oscilloscope
      const warpAmp = (frame.warp > 0.05 || boosting) ? 9.5 : 4.5 + speedRatio * 3.5;
      const warpFreq = (frame.warp > 0.05 || boosting) ? 14.0 : 5.5;
      g.strokeStyle = (frame.warp > 0.05) ? "#a5f3fc" : "#38bdf8";
      g.lineWidth = 1.6;
      g.beginPath();
      for (let px = 0; px <= rw; px += 3) {
        const u = px / rw;
        const env = Math.sin(u * Math.PI);
        const yv = wy + wh * 0.5 + Math.sin(u * 14.0 - time * warpFreq) * warpAmp * env;
        if (px === 0) g.moveTo(rx + px, yv);
        else g.lineTo(rx + px, yv);
      }
      g.stroke();

      // (D) Bottom Digital Credit LED Readout + System Status Dot
      const cyRow = 82;
      g.fillStyle = "rgba(8, 14, 24, 0.9)";
      g.strokeStyle = "rgba(242, 166, 73, 0.32)";
      g.fillRect(rx, cyRow, rw, 18);
      g.strokeRect(rx, cyRow, rw, 18);

      const dotCol = state.docked_station_id ? "#fbbf24" : (frame.warp > 0.05 ? "#38bdf8" : "#4ade80");
      g.fillStyle = dotCol;
      g.beginPath();
      g.arc(rx + 9, cyRow + 9, 3.2, 0, Math.PI * 2);
      g.fill();

      g.textAlign = "left";
      g.fillStyle = "rgba(226, 232, 240, 0.8)";
      g.font = "bold 9px monospace";
      g.fillText(isEn() ? "LATINUM" : "LATİNUM", rx + 18, cyRow + 12);

      g.textAlign = "right";
      g.fillStyle = (state.credits || 0) < 0 ? "#f87171" : "#fbbf24";
      g.font = "bold 11.5px monospace";
      g.fillText(`${fmtNum(state.credits || 0)} ${t("unit_cr")}`, rx + rw - 6, cyRow + 12.5);
      g.textAlign = "left";
    }

    // --- 3. CENTER MASTER RED/AMBER ANNUNCIATOR LED MATRIX ---
    if (state) {
      const setAnn = (id, cls) => {
        const el = document.getElementById(id);
        if (el) el.className = cls ? `ann-cell ${cls}` : "ann-cell";
      };
      const fuelPct = (state.fuel || 0) / Math.max(1, state.max_fuel || 100);
      const isWarp = frame.warp > 0.05 || (state.autopilot && state.status && state.status.startsWith("warp"));
      const isDocked = Boolean(state.docked_station_id);
      const isAuto = Boolean(state.autopilot);
      const isMine = Boolean(state.mining_active);
      const isScan = Boolean(state.exploration && state.exploration.scan_active);
      const canDock = Boolean(state.can_dock_station && !isDocked);

      setAnn("ann-free", !isDocked && !isAuto ? "on-red" : "");
      setAnn("ann-auto", isAuto ? "on-cyan" : "");
      setAnn("ann-warp", isWarp ? "on-red" : "");
      setAnn("ann-boost", boosting ? "on-red" : "");
      setAnn("ann-mine", isMine ? "on-amber" : "");
      setAnn("ann-scan", isScan ? "on-cyan" : "");
      setAnn("ann-dock", isDocked ? "on-amber" : canDock ? "on-red" : "");
      setAnn("ann-fuel", fuelPct < 0.22 ? "on-red" : "on-red");
    }
  }

  // --- Event Listeners ---
  window.addEventListener("keydown", (e) => {
    const tag = document.activeElement?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA") {
      if (e.code === "Escape") {
        document.activeElement.blur();
        if (authOpen) closeAuthModal();
      }
      return;
    }
    if (e.code === "Escape") {
      if (authOpen) {
        e.preventDefault();
        closeAuthModal();
        return;
      }
      if (navOpen) {
        e.preventDefault();
        closeNav();
      }
      return;
    }
    if (authOpen) return;
    if (e.code === "KeyM") {
      e.preventDefault();
      if (navOpen) closeNav();
      else openNav();
      return;
    }
    if (navOpen) return;

    if (e.code in keys) {
      e.preventDefault();
      keys[e.code] = true;
    }
    if (e.code === "KeyV") {
      e.preventDefault();
      toggleCameraMode();
      return;
    }
    if (e.code === "KeyF" && !e.repeat && state && state.can_dock_station && !state.docked_station_id) {
      sendCommand({ cmd: "dock" });
      refreshState();
    }
    if (e.code === "Space" && state) {
      if (state.can_mine) {
        e.preventDefault();
        sendCommand({ cmd: "toggle_mining", active: !state.mining_active });
        refreshState();
      } else if (state.combat?.locked?.in_range && !state.docked_station_id) {
        e.preventDefault();
        const r = sendCommandLocal({ cmd: "fire_weapon" });
        if (r.ok && r.message) refreshState();
      }
    }
    if (e.code === "KeyX" && state && !state.docked_station_id) {
      const r = sendCommandLocal({ cmd: "fire_weapon" });
      if (!r.ok && r.error && !e.repeat) showNavToast(r.error, true);
      if (r.ok && r.message) refreshState();
    }
    if (e.code === "KeyR" && !e.repeat && state && !state.docked_station_id) {
      e.preventDefault();
      if (e.shiftKey) {
        const r = sendCommandLocal({ cmd: "toggle_auto_lock" });
        if (r.message) showNavToast(r.message, false);
      } else {
        const r = sendCommandLocal({ cmd: "cycle_raider_target" });
        if (r.ok && r.message) showNavToast(r.message, false);
        else if (!r.ok && r.error) showNavToast(r.error, true);
      }
      refreshState();
    }
    if (e.code === "KeyT" && state && state.exploration && state.exploration.can_scan_id) {
      e.preventDefault();
      startScanAction();
    }
    if ((e.code === "ShiftLeft" || e.code === "ShiftRight") && !e.repeat && state && state.autopilot && (state.autopilot.stage === "Seyir" || state.autopilot.stage === "Hizalanıyor")) {
      sendCommand({ cmd: "toggle_autopilot_turbo" });
      refreshState();
    }
  });

  window.addEventListener("keyup", (e) => {
    if (e.code in keys) {
      keys[e.code] = false;
    }
  });

  // Mouse steering on cockpit canopy: smooth cursor-offset steering + drag support
  canvas.addEventListener("pointerdown", (e) => {
    if (navOpen || authOpen) return;
    dragActive = true;
    lastPointerX = e.clientX;
    lastPointerY = e.clientY;
    canvas.setPointerCapture(e.pointerId);
  });

  canvas.addEventListener("pointermove", (e) => {
    if (navOpen || authOpen) {
      mouseSteerX = 0;
      mouseSteerY = 0;
      return;
    }
    if (dragActive) {
      const dx = e.clientX - lastPointerX;
      const dy = e.clientY - lastPointerY;
      lastPointerX = e.clientX;
      lastPointerY = e.clientY;
      if (camState.external) {
        camState.orbitYaw += dx * 0.0085;
        camState.orbitPitch = Math.max(-1.1, Math.min(1.15, camState.orbitPitch + dy * 0.0065));
        return;
      }
      dragDeltaX = Math.max(-1, Math.min(1, dx * 0.065));
      dragDeltaY = Math.max(-1, Math.min(1, -dy * 0.065));
      return;
    }
    if (camState.external) {
      mouseSteerX = 0;
      mouseSteerY = 0;
      return;
    }
    if (e.pointerType === "mouse") {
      const rect = canvas.getBoundingClientRect();
      const nx = ((e.clientX - rect.left) / rect.width) * 2 - 1;
      const ny = -(((e.clientY - rect.top) / rect.height) * 2 - 1);
      const deadzone = 0.14;
      const applyDz = (v) => {
        if (Math.abs(v) < deadzone) return 0;
        return Math.sign(v) * ((Math.abs(v) - deadzone) / (1 - deadzone)) * 0.72;
      };
      mouseSteerX = applyDz(nx);
      mouseSteerY = applyDz(ny);
    }
  });

  const endDrag = () => {
    dragActive = false;
    dragDeltaX = 0;
    dragDeltaY = 0;
  };
  canvas.addEventListener("pointerup", endDrag);
  canvas.addEventListener("pointercancel", endDrag);
  canvas.addEventListener("wheel", (e) => {
    if (!camState.external || navOpen || authOpen) return;
    e.preventDefault();
    camState.zoom = Math.max(20, Math.min(72, camState.zoom + e.deltaY * 0.04));
  }, { passive: false });
  canvas.addEventListener("mouseleave", () => {
    if (!dragActive) {
      mouseSteerX = 0;
      mouseSteerY = 0;
    }
  });

  // Mobile touch thrust buttons
  document.querySelectorAll(".touch-btn").forEach((btn) => {
    const axis = btn.dataset.axis;
    const val = Number(btn.dataset.val);
    btn.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      touchThrust[axis] = val;
    });
    const clear = () => {
      touchThrust[axis] = 0;
    };
    btn.addEventListener("pointerup", clear);
    btn.addEventListener("pointercancel", clear);
    btn.addEventListener("pointerleave", clear);
  });

  // UI Buttons
  btnNav.onclick = openNav;
  btnNavClose.onclick = closeNav;

  document.getElementById("nav-tabs").addEventListener("click", (e) => {
    const btn = e.target.closest(".tab-btn");
    if (!btn) return;
    if (window.YorungeAudio) window.YorungeAudio.playLcarsClick();
    document.querySelectorAll(".tab-btn").forEach((b) => b.classList.remove("active"));
    document.querySelectorAll(".tab-panel").forEach((p) => p.classList.remove("active"));
    btn.classList.add("active");
    document.getElementById(`tab-${btn.dataset.tab}`).classList.add("active");
    refreshState(true);
  });

  btnRpCancel.onclick = () => {
    pendingRoute = null;
    rpBar.classList.add("hidden");
  };

  btnRpConfirm.onclick = () => {
    if (!pendingRoute || !pendingRoute.can_start) return;
    const hadLowFuelWarn = pendingRoute.low_fuel_warning;
    const res = sendCommand({
      cmd: "start_autopilot",
      system_id: pendingRoute.system_id,
      station_id: pendingRoute.station_id,
      body_id: pendingRoute.body_id,
      pos: state ? state.pos : undefined,
    });
    if (res.ok) {
      if (hadLowFuelWarn) {
        showNavToast(
          isEn()
            ? "⚠️ Low fuel! Autopilot will stop automatically when fuel runs out."
            : `⚠️ ${hadLowFuelWarn}`,
          true
        );
      }
      // Automatically close menu so player watches launch, warp & arrival from cockpit!
      closeNav();
      refreshState();
    } else {
      rpError.textContent = res.error || "Rota başlatılamadı.";
      rpError.classList.remove("hidden");
    }
  };

  btnDock.onclick = () => {
    sendCommand({ cmd: "dock" });
    refreshState();
  };

  btnUndock.onclick = () => {
    sendCommand({ cmd: "undock" });
    refreshState();
  };

  if (btnFireLaser) {
    btnFireLaser.onclick = () => {
      const r = sendCommandLocal({ cmd: "fire_weapon" });
      if (!r.ok && r.error) showNavToast(r.error, true);
      refreshState();
    };
  }
  if (btnAutoLock) {
    btnAutoLock.onclick = () => {
      const r = sendCommandLocal({ cmd: "toggle_auto_lock" });
      if (r.message) showNavToast(r.message, false);
      refreshState();
    };
  }
  if (btnApTurbo) {
    btnApTurbo.onclick = () => {
      sendCommand({ cmd: "toggle_autopilot_turbo" });
      refreshState();
    };
  }

  btnCancelAp.onclick = () => {
    sendCommand({ cmd: "cancel_autopilot" });
    refreshState();
  };

  btnMine.onclick = () => {
    if (!state) return;
    sendCommand({ cmd: "toggle_mining", active: !state.mining_active });
    refreshState();
  };

  let activeScanBodyId = null;
  function startScanAction() {
    if (!state?.exploration?.can_scan_id) return;
    activeScanBodyId = state.exploration.can_scan_id;
    sendCommandLocal({ cmd: "start_scan" });
    refreshState();
  }
  btnScan.onclick = startScanAction;

  function renderExplorationTab(curSys) {
    const exp = state?.exploration;
    if (!exp) return;
    const pctFmt = (v) => (isEn() ? `${v.toFixed(1)}%` : `%${v.toFixed(1)}`);
    document.getElementById("exp-personal-val").textContent = `${exp.personal_done} / ${exp.personal_total} (${pctFmt(exp.personal_pct)})`;
    document.getElementById("exp-personal-bar").style.width = `${Math.min(100, exp.personal_pct)}%`;
    document.getElementById("exp-shared-val").textContent = `${exp.shared_done} / ${exp.shared_total} (${pctFmt(exp.shared_pct)})`;
    document.getElementById("exp-shared-bar").style.width = `${Math.min(100, exp.shared_pct)}%`;
    document.getElementById("exp-expansion-note").textContent = isEn()
      ? `Unlocked Systems: ${exp.unlocked_systems}/${exp.total_systems} · ${t("exp_expansion_note")}`
      : `Açık Sistemler: ${exp.unlocked_systems}/${exp.total_systems} · ${t("exp_expansion_note")}`;

    const dockedSt = curSys?.stations.find((s) => s.id === state.docked_station_id);
    const canDeliver = Boolean(!deliveringDiscoveries && dockedSt && dockedSt.has_research && exp.pending_data.length > 0);
    const btnDel = document.getElementById("btn-deliver-exp");
    btnDel.disabled = !canDeliver;
    btnDel.textContent = deliveringDiscoveries
      ? (isEn() ? "⏳ Decoding..." : "⏳ Çözümleniyor...")
      : dockedSt?.has_research
      ? t("btn_deliver_exp")
      : (isEn() ? "Dock at Frontier Research" : "Sınır Araştırma'ya Yanaşın");

    // New Star System Discovery Checklist
    const chkEl = document.getElementById("exp-frontier-checklist");
    const chkTitle = document.getElementById("exp-checklist-title");
    const chkBadge = document.getElementById("exp-checklist-badge");
    if (chkEl) {
      const scanned = Array.isArray(exp.scanned_bodies) ? exp.scanned_bodies : [];
      const pending = Array.isArray(exp.pending_data) ? exp.pending_data : [];
      const charted = Array.isArray(exp.charted_routes) ? exp.charted_routes : [];
      const visited = Array.isArray(exp.visited_systems) ? exp.visited_systems : [state.system_id];
      const allSys = Array.isArray(state.systems) ? state.systems : [];
      const researchSt = allSys.flatMap((s) => (s.stations || []).map((st) => ({ ...st, system_id: s.id }))).find((st) => st.has_research)
        || { id: "sinir_arastirma", name: "Sınır Araştırma İstasyonu", system_id: "sinir" };
      const karanlikSys = allSys.find((s) => s.id === "karanlik_kusak");
      const karanlikUnlocked = Boolean(karanlikSys && karanlikSys.unlocked);

      let steps = [];
      let headerTitle = "";
      let badgeTxt = "";

      if (!karanlikUnlocked) {
        // Stage A: Unlock Dark Belt (first star system route via sinir_anomali)
        const nonAnomScanned = scanned.filter((id) => !String(id).endsWith("_anomali")).length;
        const step1Done = nonAnomScanned >= 2;
        const step2Done = visited.includes("sinir") || state.system_id === "sinir";
        const step3Done = scanned.includes("sinir_anomali");
        const hasPendingSinir = pending.some((pd) => pd.body_id === "sinir_anomali" || pd.lane_id === "sinir_karanlik");
        const step4Done = (step3Done && !hasPendingSinir) || charted.includes("sinir_karanlik");

        const curUnscanned = (curSys && curSys.bodies ? curSys.bodies : [])
          .filter((b) => !isWarpAnomalyBody(b) && !scanned.includes(b.id))
          .sort((a, b) => (a.dist_m || 0) - (b.dist_m || 0))[0];

        headerTitle = isEn() ? "New Star System Discovery: Dark Belt Route" : "Yeni Yıldız Sistemi Keşfi: Karanlık Kuşak Rotası";
        const doneCnt = [step1Done, step2Done, step3Done, step4Done].filter(Boolean).length;
        badgeTxt = `${doneCnt}/4`;

        steps = [
          {
            done: step1Done,
            name: isEn() ? `1. Scan 2 celestial bodies with [T] (${Math.min(nonAnomScanned, 2)}/2)` : `1. En az 2 gök cismini [T] ile tara (${Math.min(nonAnomScanned, 2)}/2)`,
            meta: isEn() ? "Unlocks the encrypted Dark Belt Warp Signature coordinates" : "Şifreli Karanlık Kuşak Warp İzi koordinatlarını açar",
            btn: !step1Done && curUnscanned ? { label: isEn() ? "Autopilot" : "Otopilot", sys: state.system_id, body: curUnscanned.id } : null,
          },
          {
            done: step2Done,
            name: isEn() ? "2. Reach Frontier System (via Belt if needed)" : "2. Sınır Sistemi'ne ulaş (Kuşak aktarmalı)",
            meta: isEn() ? "Jump from Merkez → Belt → Frontier System" : "Merkez → Kuşak → Sınır rotasıyla ulaşabilirsin",
            btn: !step2Done ? { label: isEn() ? "Autopilot" : "Otopilot", sys: "sinir", st: "sinir_arastirma" } : null,
          },
          {
            done: step3Done,
            name: isEn() ? "3. Scan Dark Belt Warp Signature with [T]" : "3. Karanlık Kuşak Warp İzi'ni [T] ile tara",
            meta: step1Done
              ? (isEn() ? "Signal decoded! Ready to fly and scan." : "Sinyal çözüldü! Uçup taramaya hazır.")
              : (isEn() ? "Locked — complete step 1 first." : "Kilitli — önce 1. adımı tamamla."),
            btn: !step3Done && step1Done ? { label: isEn() ? "Autopilot" : "Otopilot", sys: "sinir", body: "sinir_anomali" } : null,
          },
          {
            done: step4Done,
            name: isEn() ? "4. Deliver Warp Signature to Frontier Research Station" : "4. Veriyi Sınır Araştırma İstasyonu'na teslim et",
            meta: isEn() ? "Opens the Dark Belt warp lane (+50% First Discovery bonus)" : "Karanlık Kuşak warp rotasını açar (+%50 İlk Keşif bonusu)",
            deliver: !step4Done && step3Done && dockedSt?.has_research,
            btn: !step4Done && step3Done && !dockedSt?.has_research ? { label: isEn() ? "Autopilot" : "Otopilot", sys: researchSt.system_id, st: researchSt.id } : null,
          },
        ];
      } else {
        // Stage B: Discover a brand-new Universea Star System from the active frontier system
        const dynList = (mp.lastSync && Array.isArray(mp.lastSync.dynamic_systems)) ? mp.lastSync.dynamic_systems : [];
        const spawnedParents = new Set(dynList.map((ds) => ds.parent_system_id).filter(Boolean));
        const frontierCandidates = allSys.filter(
          (s) => s.unlocked && (s.bodies || []).some((b) => isWarpAnomalyBody(b) && b.id !== "sinir_anomali")
        );
        const targetSys = frontierCandidates.find((s) => !spawnedParents.has(s.id))
          || frontierCandidates[frontierCandidates.length - 1]
          || karanlikSys;
        const targetAnom = (targetSys && targetSys.bodies || []).find((b) => isWarpAnomalyBody(b) && b.id !== "sinir_anomali");
        const unlockInfo = targetAnom ? getAnomalyUnlockInfo(targetAnom, targetSys) : { unlocked: false, have: 0, need: 3 };

        const step1Done = Boolean(targetSys && (visited.includes(targetSys.id) || state.system_id === targetSys.id));
        const step2Done = Boolean(unlockInfo.unlocked);
        const step3Done = Boolean(targetAnom && scanned.includes(targetAnom.id));
        const hasPendingFront = Boolean(targetAnom && pending.some((pd) => pd.body_id === targetAnom.id || pd.id === `frontier:${targetAnom.id}`));
        const hasChildSystem = Boolean(targetSys && spawnedParents.has(targetSys.id));
        const step4Done = hasChildSystem;

        const targetSysDisp = targetSys ? I.trSystem(targetSys.id, targetSys.name) : "Karanlık Kuşak";
        const targetAnomDisp = targetAnom ? I.trBody(targetAnom.id, targetAnom.name) : (isEn() ? "Frontier Warp Signature" : "Sınır Warp İzi");
        const targetPrimarySt = targetSys && targetSys.stations && targetSys.stations[0] ? targetSys.stations[0] : null;
        const nextUnscannedInTarget = (targetSys && targetSys.bodies ? targetSys.bodies : [])
          .filter((b) => !isWarpAnomalyBody(b) && !scanned.includes(b.id))
          .sort((a, b) => (a.dist_m || 0) - (b.dist_m || 0))[0];

        headerTitle = isEn()
          ? `New Star System Discovery: Beyond ${targetSysDisp}`
          : `Yeni Yıldız Sistemi Keşfi: ${targetSysDisp} Ötesi`;
        const doneCnt = [step1Done, step2Done, step3Done, step4Done].filter(Boolean).length;
        badgeTxt = `${doneCnt}/4`;

        steps = [
          {
            done: step1Done,
            name: isEn() ? `1. Reach frontier system: ${targetSysDisp}` : `1. Uç sisteme ulaş: ${targetSysDisp}`,
            meta: isEn() ? "Jump to the furthest charted system" : "Açık olan en uç yıldız sistemine geç",
            btn: !step1Done && targetSys && targetPrimarySt ? { label: isEn() ? "Autopilot" : "Otopilot", sys: targetSys.id, st: targetPrimarySt.id } : null,
          },
          {
            done: step2Done,
            name: isEn()
              ? `2. Scan ${unlockInfo.need} celestial bodies in ${targetSysDisp} (${unlockInfo.have}/${unlockInfo.need})`
              : `2. ${targetSysDisp} içinde ${unlockInfo.need} gök cismi tara (${unlockInfo.have}/${unlockInfo.need})`,
            meta: isEn() ? "Decodes the encrypted Frontier Warp Signature coordinates (75% survey)" : "Şifreli Sınır Warp İzi rotasını çözer (%75 sistem taraması)",
            btn: !step2Done && targetSys && nextUnscannedInTarget
              ? { label: isEn() ? "Autopilot" : "Otopilot", sys: targetSys.id, body: nextUnscannedInTarget.id }
              : null,
          },
          {
            done: step3Done,
            name: isEn() ? `3. Scan ${targetAnomDisp} with [T]` : `3. ${targetAnomDisp} anomalisini [T] ile tara`,
            meta: step2Done
              ? (isEn() ? "Signal decoded! Ready to fly and scan." : "Sinyal çözüldü! Uçup taramaya hazır.")
              : (isEn() ? "Locked — complete step 2 first." : "Kilitli — önce 2. adımı tamamla."),
            btn: !step3Done && step2Done && targetSys && targetAnom
              ? { label: isEn() ? "Autopilot" : "Otopilot", sys: targetSys.id, body: targetAnom.id }
              : null,
          },
          {
            done: step4Done,
            name: isEn() ? `4. Deliver data to a Research Station (${I.trStation(researchSt.id, researchSt.name)})` : `4. Veriyi Araştırma İstasyonuna teslim et (${I.trStation(researchSt.id, researchSt.name)})`,
            meta: step3Done && !hasPendingFront && !step4Done
              ? (isEn() ? "Data already delivered — waiting for Galactic Council / daily system limit." : "Veri teslim edildi — Konsey onayı veya günlük sistem limiti bekleniyor.")
              : (isEn() ? "Universea AI designs a brand-new star system for the galaxy!" : "Universea AI galaksi için yepyeni bir yıldız sistemi tasarlar!"),
            deliver: !step4Done && step3Done && hasPendingFront && dockedSt?.has_research,
            btn: !step4Done && step3Done && hasPendingFront && !dockedSt?.has_research ? { label: isEn() ? "Autopilot" : "Otopilot", sys: researchSt.system_id, st: researchSt.id } : null,
            waiting: !step4Done && step3Done && !hasPendingFront,
          },
        ];
      }

      if (chkTitle) chkTitle.textContent = headerTitle;
      if (chkBadge) chkBadge.textContent = badgeTxt;
      chkEl.innerHTML = "";
      for (const s of steps) {
        const row = document.createElement("div");
        row.className = "list-item";
        if (s.done) row.style.opacity = "0.72";
        const actionHtml = s.done
          ? `<span class="meta" style="color:var(--green, #48bb78);font-weight:700;">✓ ${isEn() ? "Done" : "Tamam"}</span>`
          : s.deliver
          ? `<button class="hud-btn accent btn-sm" data-exp-deliver="1">${isEn() ? "Deliver Data" : "Veriyi Teslim Et"}</button>`
          : s.btn
          ? `<button class="hud-btn primary btn-sm" data-ap-sys="${s.btn.sys}" ${s.btn.st ? `data-ap-st="${s.btn.st}"` : ""} ${s.btn.body ? `data-ap-body="${s.btn.body}"` : ""}>${escapeHtml(s.btn.label)}</button>`
          : s.waiting
          ? `<span class="meta amber-txt">⏳ ${isEn() ? "Pending" : "Beklemede"}</span>`
          : `<span class="meta">${isEn() ? "Locked" : "Kilitli"}</span>`;
        row.innerHTML = `
          <div class="info">
            <span class="name">${s.done ? "✅" : "⬜"} ${escapeHtml(s.name)}</span>
            <span class="meta">${escapeHtml(s.meta)}</span>
          </div>
          <div class="actions">${actionHtml}</div>
        `;
        chkEl.appendChild(row);
      }
    }

    const pendEl = document.getElementById("pending-exp-list");
    pendEl.innerHTML = "";
    if (exp.pending_data.length === 0) {
      pendEl.innerHTML = `<div class="empty-msg">${t("exp_pending_empty")}</div>`;
    } else {
      for (const pd of exp.pending_data) {
        const row = document.createElement("div");
        row.className = "list-item";
        row.innerHTML = `
          <div class="info">
            <span class="name">${escapeHtml(I.trEntity(pd.id, pd.name))}</span>
            <span class="meta">${isEn() ? `Est. Reward: ${fmtNum(pd.reward)} GPL (+50% First Discovery bonus)` : `Tahmini Ödül: ${fmtNum(pd.reward)} GPL (İlk keşifte +%50 bonus)`}</span>
          </div>
        `;
        pendEl.appendChild(row);
      }
    }

    const sharedEl = document.getElementById("shared-exp-list");
    sharedEl.innerHTML = "";
    if (exp.shared_records.length === 0) {
      sharedEl.innerHTML = `<div class="empty-msg">${t("exp_shared_empty")}</div>`;
    } else {
      for (const rec of exp.shared_records) {
        const row = document.createElement("div");
        row.className = "list-item";
        row.innerHTML = `
          <div class="info">
            <span class="name">${escapeHtml(I.trEntity(rec.id, rec.name))}</span>
            <span class="meta">${isEn() ? "First Discovered By" : "İlk Keşfeden"}: <strong class="amber-txt">${escapeHtml(rec.first_discoverer)}</strong></span>
          </div>
        `;
        sharedEl.appendChild(row);
      }
    }
  }

  document.getElementById("btn-refuel").onclick = () => {
    sendCommand({ cmd: "refuel" });
    refreshState(true);
  };

  const btnRepairHull = document.getElementById("btn-repair-hull");
  if (btnRepairHull) {
    btnRepairHull.onclick = () => {
      sendCommand({ cmd: "repair_hull" });
      refreshState(true);
      if (!mp.token) saveGuestStateToLocalStorage(true);
    };
  }

  const btnEmergencyRefuel = document.getElementById("btn-emergency-refuel");
  if (btnEmergencyRefuel) {
    btnEmergencyRefuel.onclick = () => {
      sendCommand({ cmd: "emergency_refuel" });
      refreshState(true);
    };
  }

  document.getElementById("btn-deliver-exp").onclick = triggerDeliverDiscoveries;

  // --- Main Loop ---
  let lastTime = performance.now();
  let uiAccum = 0;

  function tick(now) {
    const dt = Math.min(0.1, (now - lastTime) / 1000);
    lastTime = now;

    if (document.hidden) {
      requestAnimationFrame(tick);
      return;
    }

    if (wasm) {
      const fwd =
        (keys.ArrowUp || keys.KeyW ? 1 : 0) -
        (keys.ArrowDown || keys.KeyS ? 1 : 0) +
        touchThrust.fwd;
      const strafe =
        (keys.ArrowRight || keys.KeyD ? 1 : 0) -
        (keys.ArrowLeft || keys.KeyA ? 1 : 0) +
        touchThrust.strafe;
      const roll = (keys.KeyE ? 1 : 0) - (keys.KeyQ ? 1 : 0);

      const yaw = navOpen ? 0 : dragActive ? dragDeltaX : mouseSteerX;
      const pitch = navOpen ? 0 : dragActive ? dragDeltaY : mouseSteerY;
      dragDeltaX *= 0.6;
      dragDeltaY *= 0.6;

      wasm.set_input(navOpen ? 0 : fwd, navOpen ? 0 : strafe, yaw, pitch, navOpen ? 0 : roll);
      if (wasm.set_boost) {
        wasm.set_boost(!navOpen && (keys.ShiftLeft || keys.ShiftRight) ? 1 : 0);
      }
      if (!navOpen && keys.KeyX && state && !state.docked_station_id && state.combat?.locked?.in_range) {
        sendCommandLocal({ cmd: "fire_weapon" });
      }
      wasm.step(dt);

      // Advance hangar docking / launch animations smoothly at 60fps
      if (hangarAnim.mode === "entering") {
        hangarAnim.progress = Math.min(1, hangarAnim.progress + dt / 2.0);
        if (hangarAnim.progress >= 1) {
          hangarAnim.mode = "docked";
        }
      } else if (hangarAnim.mode === "exiting") {
        hangarAnim.progress = Math.min(1, hangarAnim.progress + dt / 1.35);
        if (hangarAnim.progress >= 1) {
          hangarAnim.mode = "space";
        }
      }

      const framePtr = wasm.get_render_frame_json();
      const frame = JSON.parse(readWasmString(framePtr));
      renderCockpit(frame);

      if (window.YorungeAudio && state) {
        window.YorungeAudio.updateFlight({
          speedRatio: Math.min(1.5, (frame.speed || 0) / Math.max(1, state.max_speed || 420)),
          boosting: (!navOpen && (keys.ShiftLeft || keys.ShiftRight) && (keys.ArrowUp || keys.KeyW)) || Boolean(state.autopilot?.turbo),
          miningActive: Boolean(frame.mining_beam),
          warp: frame.warp || 0,
          warpStage: frame.warp_stage || "none",
          scanning: Boolean(state.exploration && state.exploration.scan_active),
          docked: Boolean(state.docked_station_id),
          time: frame.time || 0,
        });
      }

      uiAccum += dt;
      if (uiAccum >= 0.30) {
        uiAccum = 0;
        refreshState();
        // If local mining laser extracted new ore while connected to server, commit it authoritatively!
        if (mp.serverAvailable && mp.token && state?.mining_active) {
          const curOre = cargoOwnedQty("cevher");
          if (curOre > mp.lastCargoOre) {
            const delta = curOre - mp.lastCargoOre;
            mp.lastCargoOre = curOre;
            sendCommand({ cmd: "mine_ore", amount: delta });
          }
        }
      }
      if (!mp.token) {
        saveGuestStateToLocalStorage(false);
      }
    }

    requestAnimationFrame(tick);
  }

  function buildGuestSaveSnapshot() {
    if (!state) return null;
    const exp = state.exploration || {};
    return {
      pilot_name: state.pilot_name || "Misafir",
      system_id: state.system_id,
      pos: state.pos,
      credits: state.credits,
      fuel: state.fuel,
      ship_id: state.ship_id,
      owned_ships: state.owned_ships || ["mekik"],
      ship_locations: state.ship_locations || {},
      upgrades: {
        cargo_level: state.upgrades ? state.upgrades.cargo_level : 0,
        fuel_level: state.upgrades ? state.upgrades.fuel_level : 0,
        warp_level: state.upgrades ? state.upgrades.warp_level : 0,
      },
      cargo: (state.cargo || []).map((c) => ({ id: c.id, amount: c.amount })),
      docked_station_id: state.docked_station_id || null,
      active_missions: state.active_missions || [],
      exploration: {
        visited_systems: exp.visited_systems || [state.system_id || "merkez"],
        scanned_bodies: exp.scanned_bodies || [],
        charted_routes: exp.charted_routes || [],
        pending_data: exp.pending_data || [],
        shared_records: exp.shared_records || [],
      },
      warp_lanes: (state.warp_lanes || []).map((l) => ({
        id: l.id,
        discovered: Boolean(l.discovered),
        discovered_by: l.discovered_by || null,
      })),
    };
  }

  function saveGuestStateToLocalStorage(force = false) {
    if (mp.token || !state) return;
    const now = performance.now();
    if (!force && now - lastGuestSaveMs < 1500) return;
    lastGuestSaveMs = now;
    try {
      const snap = buildGuestSaveSnapshot();
      if (snap) localStorage.setItem(ANON_SAVE_KEY, JSON.stringify(snap));
    } catch {
      // ignore storage quota errors
    }
  }

  function loadGuestStateFromLocalStorage() {
    if (mp.token) return false;
    try {
      const raw = localStorage.getItem(ANON_SAVE_KEY);
      if (!raw) return false;
      const saved = JSON.parse(raw);
      if (!saved || typeof saved !== "object") return false;
      sendCommandLocal({
        cmd: "sync_from_server",
        force_pose: true,
        pilot: saved,
        exploration: saved.exploration || undefined,
        warp_lanes: saved.warp_lanes || undefined,
      });
      refreshState();
      return true;
    } catch {
      return false;
    }
  }

  function renderCommsTab() {
    const badge = document.getElementById("mp-status-badge");
    const authStatus = document.getElementById("auth-status");
    const btnCommsOpen = document.getElementById("btn-comms-open-auth");
    const btnCommsLogout = document.getElementById("btn-comms-logout");
    if (mp.serverAvailable && mp.token) {
      badge.textContent = t("auth_badge_online", { name: mp.pilotName });
      badge.className = "mp-badge online";
      const emailPart = mp.email ? ` · ${mp.email}` : "";
      authStatus.textContent = t("auth_status_online", { name: mp.pilotName, email: emailPart });
      if (btnCommsOpen) btnCommsOpen.textContent = t("btn_my_account");
      if (btnCommsLogout) btnCommsLogout.classList.remove("hidden");
    } else if (mp.serverAvailable) {
      badge.textContent = t("auth_badge_guest");
      badge.className = "mp-badge";
      authStatus.textContent = t("auth_status_guest");
      if (btnCommsOpen) btnCommsOpen.textContent = t("btn_open_auth");
      if (btnCommsLogout) btnCommsLogout.classList.add("hidden");
    } else {
      badge.textContent = t("auth_badge_offline");
      badge.className = "mp-badge offline";
      authStatus.textContent = t("auth_status_offline");
      if (btnCommsOpen) btnCommsOpen.textContent = t("btn_open_auth");
      if (btnCommsLogout) btnCommsLogout.classList.add("hidden");
    }

    const dockedEl = document.getElementById("docked-pilots-list");
    const stLog = document.getElementById("station-chat-log");
    const nearbyEl = document.getElementById("nearby-pilots-list");
    const dmLog = document.getElementById("direct-chat-log");

    dockedEl.innerHTML = "";
    stLog.innerHTML = "";
    nearbyEl.innerHTML = "";
    dmLog.innerHTML = "";

    const sync = mp.lastSync;
    if (!sync) {
      stLog.innerHTML = `<div class="empty-msg">${t("chat_need_login")}</div>`;
      dmLog.innerHTML = `<div class="empty-msg">${t("dm_need_login")}</div>`;
      return;
    }

    if (state.docked_station_id) {
      for (const dp of sync.docked_pilots || []) {
        const chip = document.createElement("span");
        chip.className = "cargo-chip";
        chip.textContent = `${dp.pilot_name} · ${I.trShip("", dp.ship_name)}`;
        dockedEl.appendChild(chip);
      }
      const msgs = sync.station_chat || [];
      if (msgs.length === 0) {
        stLog.innerHTML = `<div class="empty-msg">${t("chat_empty")}</div>`;
      } else {
        for (const m of msgs) {
          const line = document.createElement("div");
          line.className = "chat-line";
          line.innerHTML = `<span class="who">${escapeHtml(m.pilot_name)}</span> <span class="ship-tag">[${escapeHtml(I.trShip("", m.ship_name))}]</span>: ${escapeHtml(m.text)}`;
          stLog.appendChild(line);
        }
        stLog.scrollTop = stLog.scrollHeight;
      }
    } else {
      stLog.innerHTML = `<div class="empty-msg">${t("chat_need_dock")}</div>`;
    }

    const rps = sync.remote_players || [];
    if (rps.length === 0) {
      nearbyEl.innerHTML = `<div class="empty-msg">${t("dm_no_pilots")}</div>`;
    } else {
      for (const rp of rps) {
        const row = document.createElement("div");
        row.className = "list-item";
        row.innerHTML = `
          <div class="info">
            <span class="name">${escapeHtml(rp.pilot_name)} <span class="meta">(${escapeHtml(I.trShip("", rp.ship_name))})</span></span>
            <span class="meta">${fmtDist(rp.dist_m)} · ${rp.in_sensor_range ? t("dm_in_range") : t("dm_out_range")}</span>
          </div>
          <div class="actions">
            <button class="hud-btn btn-sm" data-dm-pick="${escapeHtml(rp.pilot_name)}">${t("btn_pick")}</button>
          </div>
        `;
        nearbyEl.appendChild(row);
      }
      nearbyEl.querySelectorAll("[data-dm-pick]").forEach((b) => {
        b.onclick = () => {
          document.getElementById("dm-target-input").value = b.dataset.dmPick;
        };
      });
    }

    const dms = sync.direct_messages || [];
    if (dms.length === 0) {
      dmLog.innerHTML = `<div class="empty-msg">${t("dm_empty")}</div>`;
    } else {
      for (const dm of dms) {
        const line = document.createElement("div");
        line.className = "chat-line";
        line.innerHTML = `<span class="who">${escapeHtml(dm.from)} → ${escapeHtml(dm.to)}</span>: ${escapeHtml(dm.text)}`;
        dmLog.appendChild(line);
      }
      dmLog.scrollTop = dmLog.scrollHeight;
    }

    const lbEl = document.getElementById("comms-credits-leaderboard");
    if (lbEl) {
      const rows = (sync && Array.isArray(sync.credits_leaderboard)) ? sync.credits_leaderboard : [];
      lbEl.innerHTML = "";
      if (rows.length === 0) {
        lbEl.innerHTML = `<div class="empty-msg">${isEn() ? "No registered pilots yet." : "Henüz kayıtlı pilot yok."}</div>`;
      } else {
        rows.forEach((r, i) => {
          const rankBadge = r.rank ? `${r.rank.icon} ${isEn() ? r.rank.title_en : r.rank.title}` : "";
          const row = document.createElement("div");
          row.className = "list-item";
          row.innerHTML = `
            <div class="info">
              <span class="name">#${i + 1} ${r.online ? "🟢" : "⚪"} <strong>${escapeHtml(r.pilot_name)}</strong> <span class="meta">${escapeHtml(rankBadge)}</span></span>
              <span class="meta">${escapeHtml(I.trShip(r.ship_id, r.ship_name))} · ${escapeHtml(I.trSystem(r.system_id, r.system_id))}</span>
            </div>
            <div class="actions">
              <strong class="amber-txt mono">${fmtNum(r.credits)} GPL</strong>
            </div>
          `;
          lbEl.appendChild(row);
        });
      }
    }
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }

  function showAuthModalMsg(text, isError = false) {
    const el = document.getElementById("auth-modal-msg");
    if (!el) return;
    if (!text) {
      el.classList.add("hidden");
      el.textContent = "";
      return;
    }
    el.textContent = text;
    el.className = isError ? "auth-msg error" : "auth-msg";
  }

  function setAuthTab(tab) {
    const tabsEl = document.getElementById("auth-tabs");
    const regForm = document.getElementById("auth-panel-register");
    const logForm = document.getElementById("auth-panel-login");
    const accPanel = document.getElementById("auth-panel-account");
    const guestBtn = document.getElementById("btn-auth-guest");

    if (mp.token) {
      tabsEl.classList.add("hidden");
      regForm.classList.add("hidden");
      logForm.classList.add("hidden");
      accPanel.classList.remove("hidden");
      if (guestBtn) guestBtn.classList.add("hidden");
      document.getElementById("acc-name").textContent = mp.pilotName || "-";
      document.getElementById("acc-email").textContent = mp.email || t("auth_no_email");
      return;
    }

    tabsEl.classList.remove("hidden");
    accPanel.classList.add("hidden");
    if (guestBtn) guestBtn.classList.remove("hidden");
    tabsEl.querySelectorAll(".auth-tab-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.authTab === tab);
    });
    regForm.classList.toggle("hidden", tab !== "register");
    logForm.classList.toggle("hidden", tab !== "login");
  }

  function openAuthModal(tab = "register") {
    authOpen = true;
    showAuthModalMsg("", false);
    setAuthTab(tab);
    document.getElementById("auth-modal").classList.remove("hidden");
    if (!mp.token) {
      const focusEl = document.getElementById(tab === "login" ? "login-email" : "reg-name");
      if (focusEl) setTimeout(() => focusEl.focus(), 20);
    }
  }

  function closeAuthModal() {
    authOpen = false;
    document.getElementById("auth-modal").classList.add("hidden");
  }

  async function registerPilot(pilotName, email, password) {
    if (!mp.serverAvailable) {
      showAuthModalMsg(t("auth_msg_no_server"), true);
      return { ok: false, error: t("auth_msg_no_server") };
    }
    // Include current anonymous progress so server migrates it straight into SQLite!
    saveGuestStateToLocalStorage(true);
    let guestSave = null;
    try {
      const raw = localStorage.getItem(ANON_SAVE_KEY);
      guestSave = raw ? JSON.parse(raw) : buildGuestSaveSnapshot();
    } catch {
      guestSave = buildGuestSaveSnapshot();
    }
    const r = await fetch("/api/register", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        pilot_name: pilotName,
        email,
        password,
        guest_save: guestSave,
      }),
    });
    const data = await r.json();
    if (!data.ok) {
      showAuthModalMsg(I.trMsg(data.error) || (isEn() ? "Registration failed." : "Kayıt başarısız."), true);
      return data;
    }
    mp.token = data.token;
    mp.pilotName = data.pilot_name;
    mp.email = data.email || email;
    localStorage.setItem("yorunge_token", mp.token);
    localStorage.setItem("yorunge_pilot", mp.pilotName);
    localStorage.setItem("yorunge_email", mp.email);
    // Guest progress is now safely stored in SQLite — remove localStorage guest save!
    localStorage.removeItem(ANON_SAVE_KEY);
    mp.hydrated = true;
    applyServerSyncPayload(data.sync);
    renderCommsTab();
    closeAuthModal();
    elNotice.textContent = data.migrated
      ? t("auth_notice_migrated", { name: mp.pilotName })
      : t("auth_notice_registered", { name: mp.pilotName });
    return data;
  }

  async function loginWithEmail(email, password) {
    if (!mp.serverAvailable) {
      showAuthModalMsg(t("auth_msg_no_server"), true);
      return { ok: false, error: t("auth_msg_no_server") };
    }
    const r = await fetch("/api/login", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ email, password }),
    });
    const data = await r.json();
    if (!data.ok) {
      showAuthModalMsg(I.trMsg(data.error) || (isEn() ? "Sign in failed." : "Giriş başarısız."), true);
      return data;
    }
    mp.token = data.token;
    mp.pilotName = data.pilot_name;
    mp.email = data.email || email;
    localStorage.setItem("yorunge_token", mp.token);
    localStorage.setItem("yorunge_pilot", mp.pilotName);
    localStorage.setItem("yorunge_email", mp.email);
    mp.hydrated = true;
    applyServerSyncPayload(data.sync);
    renderCommsTab();
    closeAuthModal();
    elNotice.textContent = t("auth_notice_logged_in", { name: mp.pilotName });
    return data;
  }

  function logoutPilot() {
    mp.token = null;
    mp.pilotName = null;
    mp.email = null;
    mp.lastSync = null;
    mp.hydrated = false;
    localStorage.removeItem("yorunge_token");
    localStorage.removeItem("yorunge_pilot");
    localStorage.removeItem("yorunge_email");
    wasm.init();
    loadGuestStateFromLocalStorage();
    refreshState(true);
    renderCommsTab();
    closeAuthModal();
    elNotice.textContent = t("auth_notice_logged_out");
  }

  async function loginPilot(pilotName, passcode) {
    const r = await fetch("/api/auth", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ pilot_name: pilotName, passcode }),
    });
    const data = await r.json();
    if (!data.ok) {
      elNotice.textContent = data.error || "Giriş başarısız.";
      return data;
    }
    mp.token = data.token;
    mp.pilotName = data.pilot_name;
    localStorage.setItem("yorunge_token", mp.token);
    localStorage.setItem("yorunge_pilot", mp.pilotName);
    applyServerSyncPayload(data.sync);
    renderCommsTab();
    return data;
  }

  async function syncWithServer() {
    if (!mp.serverAvailable || mp.syncing || !state) return;
    if (document.hidden && (mp.hydrated || !mp.token)) return;
    mp.syncing = true;

    // Anonymous / Guest mode: ephemeral in-memory presence only (never saved to SQLite!)
    if (!mp.token) {
      try {
        const r = await fetch("/api/guest_sync", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            guest_secret: mp.guestSecret, guest_id: mp.guestId,
            system_id: state.system_id,
            pos: state.pos,
            ship_name: state.ship_name,
            docked_station_id: state.docked_station_id || null,
          }),
        });
        const data = await r.json();
        if (data.ok && Array.isArray(data.remote_players)) {
          const prevChatCount = ((mp.lastSync && mp.lastSync.station_chat) || []).length + ((mp.lastSync && mp.lastSync.direct_messages) || []).length;
          mp.lastSync = {
            remote_players: data.remote_players,
            docked_pilots: data.docked_pilots || [],
            station_chat: data.station_chat || [],
            direct_messages: data.direct_messages || [],
          };
          sendCommandLocal({ cmd: "sync_from_server", remote_players: data.remote_players });
          const nextChatCount = mp.lastSync.station_chat.length + mp.lastSync.direct_messages.length;
          if (navOpen && activeTab === "comms" && (nextChatCount !== prevChatCount || !uiPointerDown)) {
            renderCommsTab();
          }
        }
      } catch {
        // ignore transient network blip
      } finally {
        mp.syncing = false;
      }
      return;
    }

    const isInitial = !mp.hydrated;
    try {
      const payload = isInitial
        ? { token: mp.token, initial: true }
        : { token: mp.token, pos: state.pos, fuel: state.fuel, hull: state.hull };
      const r = await fetch("/api/sync", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
      if (r.status === 401) {
        mp.token = null;
        mp.pilotName = null;
        mp.email = null;
        mp.hydrated = false;
        localStorage.removeItem("yorunge_token");
        localStorage.removeItem("yorunge_pilot");
        localStorage.removeItem("yorunge_email");
        loadGuestStateFromLocalStorage();
        renderCommsTab();
        return;
      }
      const data = await r.json();
      if (data.ok) {
        mp.hydrated = true;
        applyServerSyncPayload(data, isInitial, true);
      }
    } catch {
      // ignore transient network blip
    } finally {
      mp.syncing = false;
    }
  }

  document.getElementById("mp-status-badge").onclick = () => openAuthModal("register");
  document.getElementById("btn-comms-open-auth").onclick = () => openAuthModal("register");
  document.getElementById("btn-comms-logout").onclick = () => logoutPilot();
  document.getElementById("btn-auth-close").onclick = () => closeAuthModal();
  document.getElementById("btn-auth-guest").onclick = () => closeAuthModal();
  document.getElementById("btn-do-logout").onclick = () => logoutPilot();

  document.getElementById("auth-modal").addEventListener("click", (e) => {
    if (e.target.id === "auth-modal") closeAuthModal();
  });

  document.getElementById("auth-tabs").addEventListener("click", (e) => {
    const btn = e.target.closest("[data-auth-tab]");
    if (!btn) return;
    showAuthModalMsg("", false);
    setAuthTab(btn.dataset.authTab);
  });

  document.getElementById("auth-panel-register").addEventListener("submit", async (e) => {
    e.preventDefault();
    const name = document.getElementById("reg-name").value.trim();
    const email = document.getElementById("reg-email").value.trim();
    const pass = document.getElementById("reg-pass").value;
    showAuthModalMsg(t("auth_msg_registering"), false);
    await registerPilot(name, email, pass);
  });

  document.getElementById("auth-panel-login").addEventListener("submit", async (e) => {
    e.preventDefault();
    const email = document.getElementById("login-email").value.trim();
    const pass = document.getElementById("login-pass").value;
    showAuthModalMsg(t("auth_msg_logging_in"), false);
    await loginWithEmail(email, pass);
  });

  async function sendStationChat() {
    const inp = document.getElementById("station-chat-input");
    const text = inp.value.trim();
    if (!text) return;
    if (!mp.serverAvailable) {
      showNavToast(t("auth_msg_no_server"), true);
      return;
    }
    const body = mp.token ? { token: mp.token, text } : { guest_secret: mp.guestSecret, guest_id: mp.guestId, text };
    try {
      const r = await fetch("/api/chat/station", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });
      const res = await r.json();
      if (res.ok) {
        inp.value = "";
        if (res.sync) applyServerSyncPayload(res.sync, true);
        else await syncWithServer();
        renderCommsTab();
      } else if (res.error) {
        showNavToast(I.trMsg(res.error), true);
      }
    } catch {
      showNavToast(t("server_comm_err"), true);
    }
  }

  async function sendDirectChat() {
    const target = document.getElementById("dm-target-input").value.trim();
    const inp = document.getElementById("dm-text-input");
    const text = inp.value.trim();
    if (!text) return;
    if (!target) {
      showNavToast(isEn() ? "Select or type a target pilot." : "Hedef pilot adını girin veya listeden seçin.", true);
      return;
    }
    if (!mp.serverAvailable) {
      showNavToast(t("auth_msg_no_server"), true);
      return;
    }
    const body = mp.token
      ? { token: mp.token, target_pilot: target, text }
      : { guest_secret: mp.guestSecret, guest_id: mp.guestId, target_pilot: target, text };
    try {
      const r = await fetch("/api/chat/direct", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });
      const res = await r.json();
      if (res.ok) {
        inp.value = "";
        if (res.sync) applyServerSyncPayload(res.sync, true);
        else await syncWithServer();
        renderCommsTab();
      } else if (res.error) {
        showNavToast(I.trMsg(res.error), true);
      }
    } catch {
      showNavToast(t("server_comm_err"), true);
    }
  }

  document.getElementById("btn-station-send").onclick = sendStationChat;
  document.getElementById("btn-dm-send").onclick = sendDirectChat;
  document.getElementById("station-chat-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); sendStationChat(); }
  });
  document.getElementById("dm-text-input").addEventListener("keydown", (e) => {
    if (e.key === "Enter") { e.preventDefault(); sendDirectChat(); }
  });

  async function boot() {
    const resp = await fetch("yorunge.wasm");
    const bytes = await resp.arrayBuffer();
    const inst = await WebAssembly.instantiate(bytes, {});
    wasm = inst.instance.exports;
    memory = wasm.memory;
    wasm.init();
    if (!mp.token) {
      const restored = loadGuestStateFromLocalStorage();
      if (!restored) {
        // Slight lateral/forward stagger so two guest tabs see each other right away
        const side = Math.random() < 0.5 ? -1 : 1;
        const ox = side * (45 + Math.random() * 50);
        const oz = 1120 - (60 + Math.random() * 80);
        sendCommandLocal({ cmd: "sync_from_server", force_pose: true, pilot: { system_id: "merkez", pos: [ox, 20, oz] } });
      }
    }
    refreshState();

    // Detect persistent multiplayer server automatically
    try {
      const h = await fetch("/api/health");
      if (h.ok) {
        const hd = await h.json();
        if (hd.online) {
          mp.serverAvailable = true;
          await syncWithServer();
          renderCommsTab();
          setInterval(syncWithServer, 1000);
          document.addEventListener("visibilitychange", () => {
            if (!document.hidden && mp.serverAvailable && mp.token) {
              pendingVisibilityResync = true;
              syncWithServer();
            }
          });
        }
      }
    } catch {
      mp.serverAvailable = false;
      renderCommsTab();
    }

    // Expose debug hook for automated browser verification
    window.__yorunge = {
      getState: () => state,
      getMp: () => mp,
      loginPilot,
      registerPilot,
      loginWithEmail,
      logoutPilot,
      openAuthModal,
      closeAuthModal,
      saveGuestStateToLocalStorage,
      syncWithServer,
      sendCommand,
      refreshState,
      openNav,
      closeNav,
      toggleCameraMode,
      setCameraMode,
      getCamState: () => camState,
    };
    requestAnimationFrame(tick);
  }

  boot().catch((err) => {
    console.error("Yörünge WASM yükleme hatası:", err);
    elNotice.textContent = "WASM çekirdeği yüklenemedi: " + err.message;
  });
})();
