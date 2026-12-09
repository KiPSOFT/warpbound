// WARPBOUND — Bilingual (TR / EN) Localization Module
(() => {
  const LANG_KEY = "warpbound_lang";

  function detectInitialLang() {
    try {
      const saved = localStorage.getItem(LANG_KEY);
      if (saved === "tr" || saved === "en") return saved;
    } catch {}
    const nav = (navigator.language || "tr").toLowerCase();
    return nav.startsWith("en") ? "en" : "tr";
  }

  let currentLang = detectInitialLang();
  const listeners = new Set();

  const UI = {
    tr: {
      page_title: "WARPBOUND — Uzay Simülasyonu",
      brand_title: "WARPBOUND",
      btn_audio_on: "🔊 Ses",
      btn_audio_off: "🔇 Sessiz",
      btn_audio_title: "Ses efektlerini aç/kapat",
      btn_cam_cockpit_html: '🎥 Dış Kamera <kbd>V</kbd>',
      btn_cam_external_html: '🎥 Kokpit <kbd>V</kbd>',
      btn_cam_title: "Kokpit ve 3. Şahıs Dış Kamera arasında geçiş yap (V)",
      cam_ext_hint: "3. ŞAHIS DIŞ KAMERA · Sürükle: 360° Döndür · Tekerlek: Yakınlaş · [V] Kokpit",
      btn_lang_label: "EN",
      btn_lang_title: "Dili değiştir (TR / EN)",
      btn_nav_html: 'Seyrüsefer <kbd>M</kbd>',
      btn_nav_title: "Seyrüsefer ekranını aç (M)",
      hud_heading: "YÖN",
      hud_pitch: "EĞİM",
      mh_title: "AKTİF GÖREV",
      mh_none: "Aktif görev yok",
      mh_none_hint: "Seyrüsefer (M) → Görevler sekmesinden kurye veya nakliye sözleşmesi alabilirsiniz.",
      mh_deliver: "Teslim Et",
      mh_plot: "Rota Çiz",
      mh_ready: "Teslime Hazır!",
      mh_target: "Hedef",
      mh_reward: "Ödül",
      mh_more: "+{n} görev daha",
      ctx_dock_html: 'İstasyona Yanaş <kbd>F</kbd>',
      ctx_undock: "İstasyondan Ayrıl",
      ctx_mine_html: 'Maden Lazeri <kbd>Boşluk</kbd>',
      ctx_mine_stop_html: 'Madeni Durdur <kbd>Boşluk</kbd>',
      ctx_scan_html: 'Cismi Tara <kbd>T</kbd>',
      ctx_cancel_ap: "Otopilotu İptal Et",
      panel_left_header: "İMPULS VE KÖPRÜ KONTROLÜ",
      lbl_impulse: "İMPULS HIZI",
      lbl_locked_target: "KİLİTLİ HEDEF",
      lbl_no_target: "Hedef Yok",
      controls_hint: "Ok tuşları: İtki/Kay · Shift: Hızlandırıcı · Fare: Yön · M: Seyrüsefer",
      radar_label: "ALT-UZAY SENSÖR DİZİSİ · 15 KM",
      panel_right_header: "YILDIZ GEMİSİ VE ÇEKİRDEK",
      lbl_fuel: "YAKIT",
      lbl_ship_cargo: "GEMİ / AMBAR",
      lbl_warp_credits: "WARP / LATİNUM",
      unit_ly: "IY",
      unit_cr: "GPL",
      unit_t: "t",
      fuel_alert_title: "⚠ ACİL DURUM: YAKIT TÜKENDİ!",
      fuel_alert_desc: "Motorlar durdu. Acil yakıt ikmal servisini çağırabilirsiniz (Bedel: {cost} GPL — bakiye yetersizse eksiye düşer).",
      fuel_alert_btn: "Onayla ve Acil İkmal Çağır (-{cost} GPL)",
      nav_title: "SEYRÜSEFER MERKEZİ",
      nav_close_html: 'Kokpite Dön <kbd>Esc</kbd>',
      tab_system: "Sistem Haritası",
      tab_starmap: "Yıldız Haritası",
      tab_missions: "Görevler",
      tab_trade: "Ticaret",
      tab_shipyard: "Tersane",
      tab_exploration: "Keşif",
      tab_refuel: "İkmal",
      tab_comms: "İletişim & Evren",
      cap_system_map: "Mevcut sistemdeki istasyonlar ve gök cisimleri",
      hdr_system_targets: "Sistem Hedefleri",
      cap_star_map: "Yıldız sistemleri ve warp koridorları",
      hdr_star_systems: "Yıldız Sistemleri",
      hdr_active_missions: "Aktif Görevleriniz",
      hdr_board_missions: "İstasyon Görev Panosu (Stok İhtiyaçları)",
      hdr_completed_missions: "Tamamlanan Görevler (Evren Kaydı)",
      completed_missions_empty: "Henüz veritabanına kaydedilmiş tamamlanan görev yok.",
      hdr_cargo_hold: "Ambar Durumu",
      hdr_station_market: "İstasyon Pazarı",
      lbl_dock_required: "Yanaşma gerekli",
      hdr_ship_upgrades: "Gemi Yükseltmeleri",
      hdr_shipyard_ships: "Tersane Gemileri (4 Sınıf)",
      hdr_exp_personal: "Kişisel Keşif",
      lbl_exp_personal_sub: "Ziyaret Edilen Sistem · Taranan Cisim · Rota",
      hdr_exp_shared: "Ortak Evren Keşfi",
      lbl_exp_shared_sub: "Araştırma İstasyonlarına Teslim Edilen",
      exp_expansion_note: "Not: Evrene yeni yıldız sistemleri ve sektörler eklendikçe toplam keşif sayısı otomatik olarak artar.",
      hdr_pending_exp: "Gemideki Tarama Verileri",
      btn_deliver_exp: "Verileri Teslim Et",
      hdr_shared_exp: "Ortak Keşif Kayıtları (İlk Keşfedenler)",
      hdr_refuel: "Yakıt İkmali",
      lbl_current_fuel: "Mevcut Yakıt",
      lbl_credits: "Latinum (GPL)",
      btn_refuel: "Depoyu Doldur",
      hdr_account: "Pilot Hesabı & Ortak Evren",
      btn_open_auth: "Giriş Yap / Kayıt Ol",
      btn_my_account: "Hesabım",
      btn_logout: "Çıkış Yap",
      hdr_station_chat: "Liman Kanalı & Yanaşmış Pilotlar",
      ph_station_chat: "Liman kanalına yaz...",
      btn_send: "Gönder",
      hdr_dm_chat: "Radar Özel Mesaj (Sensör Menzili)",
      ph_dm_target: "Hedef Pilot",
      ph_dm_text: "Özel mesaj yaz...",
      btn_dm_send: "İlet",
      rp_title_default: "Hedef Seçildi",
      btn_cancel: "Vazgeç",
      btn_confirm_ap: "Otopilotu Başlat",
      // Auth Modal
      auth_title: "PİLOT HESABI",
      auth_subtitle: "Anonim oynayın veya hesabınızla bulut veritabanına senkron olun",
      auth_tab_register: "Kayıt Ol",
      auth_tab_login: "Giriş Yap",
      auth_lbl_name: "İsim (Pilot Adı)",
      auth_ph_name: "Örn: Kaptan Kaya",
      auth_lbl_email: "E-posta",
      auth_ph_email: "pilot@warpbound.space",
      auth_lbl_pass: "Şifre",
      auth_ph_pass_reg: "En az 4 karakter",
      auth_ph_pass_login: "Şifreniz",
      auth_reg_hint: "Anonim olarak oynadığınız yerel ilerlemeniz kayıt olduğunuzda otomatik olarak hesabınıza (DB) aktarılır.",
      auth_btn_register: "Kayıt Ol ve İlerlemeyi Aktar",
      auth_btn_login: "Giriş Yap",
      auth_lbl_pilot: "PİLOT",
      auth_lbl_sync: "SENKRON",
      auth_sync_active: "Veritabanı Aktif (SQLite)",
      auth_btn_logout: "Çıkış Yap (Misafir Moduna Dön)",
      auth_btn_guest: "Misafir Olarak Devam Et (Yerel Kayıt)",
      auth_badge_online: "Pilot: {name}",
      auth_badge_guest: "Misafir · Giriş / Kayıt",
      auth_badge_offline: "Misafir (Yerel Kayıt)",
      auth_status_online: "Hesabınız bağlı ({name}{email}). Tüm ilerlemeniz veritabanı ile senkronize ediliyor.",
      auth_status_guest: "Misafir (anonim) moddasınız — ilerlemeniz yalnızca tarayıcıda (localStorage) saklanır. Kayıt olduğunuzda veritabanına aktarılır.",
      auth_status_offline: "Sunucu çevrimdışı — anonim ilerlemeniz tarayıcıda (localStorage) saklanıyor.",
      auth_no_email: "(E-posta yok)",
      auth_msg_registering: "Kayıt oluşturuluyor...",
      auth_msg_logging_in: "Giriş yapılıyor...",
      auth_msg_no_server: "Sunucu bağlantısı yok — bu işlem için sunucu çalışmalıdır.",
      auth_notice_migrated: "Kayıt tamamlandı ({name}) — yerel ilerlemeniz veritabanına aktarıldı!",
      auth_notice_registered: "Kayıt tamamlandı — hoş geldiniz, {name}!",
      auth_notice_logged_in: "Hoş geldiniz, {name} — hesabınız veritabanından yüklendi.",
      auth_notice_logged_out: "Hesaptan çıkıldı — misafir (yerel kayıt) moduna geçildi.",
      // Dynamic nav/list strings
      tag_station: "İstasyon",
      tag_body: "Gök Cismi",
      tag_asteroid: "Asteroit",
      tag_shipyard: "Tersane",
      tag_research: "Araştırma",
      tag_docked: "Yanaşıldı",
      tag_current_sys: "Buradasınız",
      tag_locked_sys: "Kilitli — Keşif Gerekli",
      btn_lock: "Kilitle",
      btn_plot: "Rota Çiz",
      btn_warp: "Warp Rotası",
      btn_accept: "Görevi Al",
      btn_buy: "Al",
      btn_sell: "Sat",
      btn_upgrade: "Yükselt",
      btn_maxed: "Maksimum",
      btn_buy_ship: "Satın Al",
      btn_owned: "Mevcut Gemi",
      btn_pick: "Seç",
      cargo_empty: "Ambar boş.",
      missions_active_empty: "Aktif göreviniz yok. İstasyon görev panosundan iş alabilirsiniz.",
      missions_board_empty: "Şu an panoda açık görev yok.",
      market_dock_prompt: "Ticaret yapmak için bir istasyona yanaşın.",
      market_stock_price: "Stok: {stock} · Alış: {buy} Kr · Satış: {sell} Kr",
      shipyard_dock_note: "Gemi yükseltmesi ve satın alma için Tersane bulunan bir istasyona (örn. Merkez Limanı) yanaşın.",
      upg_cargo: "Ambar Genişletme",
      upg_fuel: "Yakıt Tankı",
      upg_warp: "Warp Çekirdeği",
      upg_level: "Seviye {lvl} / {max}",
      ship_stats: "Ambar: {cargo}t · Yakıt: {fuel} · Warp: {warp} IY · Maden: {mining}x · Tarama: {scan}x",
      ship_net_price: "Takas Sonrası: {net} Kr",
      exp_pending_empty: "Gemide bekleyen tarama verisi yok. Uzayda gök cisimlerine yaklaşıp [T] ile tarayın.",
      exp_shared_empty: "Henüz ortak evrene teslim edilmiş keşif kaydı yok.",
      exp_first_by: "İlk keşfeden: {who}",
      refuel_dock_needed: "Yakıt ikmali yapmak için bir istasyona yanaşın.",
      refuel_full: "Yakıt deposu tamamen dolu.",
      refuel_cost: "{need} birim yakıt ikmali: {cost} Kr",
      chat_need_login: "Liman kanalını görmek için giriş yapın ve bir istasyona yanaşın.",
      chat_need_dock: "Liman kanalını kullanmak için bir istasyona yanaşın.",
      chat_empty: "Liman kanalında henüz mesaj yok.",
      dm_need_login: "Özel mesajlaşma için giriş yapın.",
      dm_no_pilots: "Bu sistemde başka pilot yok.",
      dm_in_range: "Sensör Menzilinde",
      dm_out_range: "Menzil Dışı",
      dm_empty: "Özel mesaj kaydı yok.",
      rp_meta: "Süre: {eta} · Yakıt: {fuel} · {hops}",
      rp_in_system: "Sistem İçi",
      rp_hops: "{n} Sıçrama",
      scan_prompt: "{name} — Tara [T]",
      scanning_label: "TARANIYOR: {name} %{pct}",
      docked_banner: "LİMAN HANGARI · {name}",
      mining_hud: "MADEN LAZERİ AKTİF",
      processing: "İşleniyor...",
      server_comm_err: "Sunucu iletişim hatası.",
    },
    en: {
      page_title: "WARPBOUND — Space Simulation",
      brand_title: "WARPBOUND",
      btn_audio_on: "🔊 Audio",
      btn_audio_off: "🔇 Muted",
      btn_audio_title: "Toggle sound effects",
      btn_cam_cockpit_html: '🎥 Ext. Cam <kbd>V</kbd>',
      btn_cam_external_html: '🎥 Cockpit <kbd>V</kbd>',
      btn_cam_title: "Toggle Cockpit / 3rd-Person External Camera (V)",
      cam_ext_hint: "3RD-PERSON CAMERA · Drag: 360° Orbit · Scroll: Zoom · [V] Cockpit",
      btn_lang_label: "TR",
      btn_lang_title: "Switch language (TR / EN)",
      btn_nav_html: 'Navigation <kbd>M</kbd>',
      btn_nav_title: "Open Navigation Console (M)",
      hud_heading: "HDG",
      hud_pitch: "PITCH",
      mh_title: "ACTIVE MISSION",
      mh_none: "No active missions",
      mh_none_hint: "Open Navigation (M) → Missions tab to accept courier or freight contracts.",
      mh_deliver: "Deliver",
      mh_plot: "Plot Route",
      mh_ready: "Ready to Deliver!",
      mh_target: "Target",
      mh_reward: "Reward",
      mh_more: "+{n} more mission(s)",
      ctx_dock_html: 'Dock at Station <kbd>F</kbd>',
      ctx_undock: "Undock from Station",
      ctx_mine_html: 'Mining Laser <kbd>Space</kbd>',
      ctx_mine_stop_html: 'Stop Mining <kbd>Space</kbd>',
      ctx_scan_html: 'Scan Body <kbd>T</kbd>',
      ctx_cancel_ap: "Cancel Autopilot",
      panel_left_header: "IMPULSE & BRIDGE CONTROL",
      lbl_impulse: "IMPULSE SPEED",
      lbl_locked_target: "LOCKED TARGET",
      lbl_no_target: "No Target",
      controls_hint: "Arrows: Thrust/Strafe · Shift: Boost · Mouse: Steer · M: Navigation",
      radar_label: "SUBSPACE SENSOR ARRAY · 15 KM",
      panel_right_header: "STARSHIP & WARP CORE",
      lbl_fuel: "FUEL",
      lbl_ship_cargo: "SHIP / CARGO",
      lbl_warp_credits: "WARP / LATINUM",
      unit_ly: "LY",
      unit_cr: "GPL",
      unit_t: "t",
      fuel_alert_title: "⚠ EMERGENCY: FUEL DEPLETED!",
      fuel_alert_desc: "Engines offline. Confirm to summon Emergency Refuel Service (Cost: {cost} GPL — debt allowed if funds are low).",
      fuel_alert_btn: "Confirm Emergency Refuel (-{cost} GPL)",
      nav_title: "NAVIGATION CENTER",
      nav_close_html: 'Back to Cockpit <kbd>Esc</kbd>',
      tab_system: "System Map",
      tab_starmap: "Star Map",
      tab_missions: "Missions",
      tab_trade: "Trade",
      tab_shipyard: "Shipyard",
      tab_exploration: "Exploration",
      tab_refuel: "Refuel",
      tab_comms: "Comms & Universe",
      cap_system_map: "Stations and celestial bodies in the current system",
      hdr_system_targets: "System Targets",
      cap_star_map: "Star systems and warp corridors",
      hdr_star_systems: "Star Systems",
      hdr_active_missions: "Your Active Missions",
      hdr_board_missions: "Station Mission Board (Supply Demand)",
      hdr_completed_missions: "Completed Missions (Universe Log)",
      completed_missions_empty: "No completed missions recorded in the database yet.",
      hdr_cargo_hold: "Cargo Hold",
      hdr_station_market: "Station Market",
      lbl_dock_required: "Docking required",
      hdr_ship_upgrades: "Ship Upgrades",
      hdr_shipyard_ships: "Shipyard Vessels (4 Classes)",
      hdr_exp_personal: "Personal Exploration",
      lbl_exp_personal_sub: "Visited Systems · Scanned Bodies · Routes",
      hdr_exp_shared: "Shared Universe Exploration",
      lbl_exp_shared_sub: "Delivered to Research Stations",
      exp_expansion_note: "Note: Total discoveries expand automatically as new star systems and sectors are unlocked.",
      hdr_pending_exp: "Onboard Scan Data",
      btn_deliver_exp: "Deliver Data",
      hdr_shared_exp: "Shared Discovery Records (First Discoverers)",
      hdr_refuel: "Fuel Resupply",
      lbl_current_fuel: "Current Fuel",
      lbl_credits: "Latinum (GPL)",
      btn_refuel: "Fill Tank",
      hdr_account: "Pilot Account & Shared Universe",
      btn_open_auth: "Sign In / Register",
      btn_my_account: "My Account",
      btn_logout: "Log Out",
      hdr_station_chat: "Port Channel & Docked Pilots",
      ph_station_chat: "Message port channel...",
      btn_send: "Send",
      hdr_dm_chat: "Radar Direct Message (Sensor Range)",
      ph_dm_target: "Target Pilot",
      ph_dm_text: "Write direct message...",
      btn_dm_send: "Send",
      rp_title_default: "Target Selected",
      btn_cancel: "Cancel",
      btn_confirm_ap: "Engage Autopilot",
      // Auth Modal
      auth_title: "PILOT ACCOUNT",
      auth_subtitle: "Play anonymously or sync your progress with the cloud database",
      auth_tab_register: "Register",
      auth_tab_login: "Sign In",
      auth_lbl_name: "Name (Pilot Callsign)",
      auth_ph_name: "e.g. Captain Vega",
      auth_lbl_email: "Email",
      auth_ph_email: "pilot@warpbound.space",
      auth_lbl_pass: "Password",
      auth_ph_pass_reg: "At least 4 characters",
      auth_ph_pass_login: "Your password",
      auth_reg_hint: "Your local anonymous progress is automatically migrated to your database account upon registration.",
      auth_btn_register: "Register & Migrate Progress",
      auth_btn_login: "Sign In",
      auth_lbl_pilot: "PILOT",
      auth_lbl_sync: "SYNC",
      auth_sync_active: "Database Active (SQLite)",
      auth_btn_logout: "Log Out (Return to Guest Mode)",
      auth_btn_guest: "Continue as Guest (Local Save)",
      auth_badge_online: "Pilot: {name}",
      auth_badge_guest: "Guest · Sign In / Register",
      auth_badge_offline: "Guest (Local Save)",
      auth_status_online: "Account connected ({name}{email}). All progress is synced to the database.",
      auth_status_guest: "Playing in Guest (anonymous) mode — progress is saved only in localStorage. Register to migrate it to the database.",
      auth_status_offline: "Server offline — anonymous progress is saved locally in your browser.",
      auth_no_email: "(No email)",
      auth_msg_registering: "Creating account...",
      auth_msg_logging_in: "Signing in...",
      auth_msg_no_server: "No server connection — server must be running for this action.",
      auth_notice_migrated: "Registration complete ({name}) — your local progress has been migrated to the database!",
      auth_notice_registered: "Registration complete — welcome, {name}!",
      auth_notice_logged_in: "Welcome back, {name} — account loaded from database.",
      auth_notice_logged_out: "Logged out — switched to Guest (local save) mode.",
      // Dynamic nav/list strings
      tag_station: "Station",
      tag_body: "Celestial Body",
      tag_asteroid: "Asteroid",
      tag_shipyard: "Shipyard",
      tag_research: "Research",
      tag_docked: "Docked",
      tag_current_sys: "Current System",
      tag_locked_sys: "Locked — Exploration Required",
      btn_lock: "Lock",
      btn_plot: "Plot Route",
      btn_warp: "Warp Route",
      btn_accept: "Accept",
      btn_buy: "Buy",
      btn_sell: "Sell",
      btn_upgrade: "Upgrade",
      btn_maxed: "Maxed",
      btn_buy_ship: "Purchase",
      btn_owned: "Current Ship",
      btn_pick: "Select",
      cargo_empty: "Cargo hold is empty.",
      missions_active_empty: "No active missions. Accept a contract from the station mission board.",
      missions_board_empty: "No open contracts on the board right now.",
      market_dock_prompt: "Dock at a station to trade commodities.",
      market_stock_price: "Stock: {stock} · Buy: {buy} Cr · Sell: {sell} Cr",
      shipyard_dock_note: "Dock at a station with a Shipyard (e.g. Core Harbor) to upgrade or purchase ships.",
      upg_cargo: "Cargo Hold Expansion",
      upg_fuel: "Fuel Tank",
      upg_warp: "Warp Core",
      upg_level: "Level {lvl} / {max}",
      ship_stats: "Cargo: {cargo}t · Fuel: {fuel} · Warp: {warp} LY · Mining: {mining}x · Scan: {scan}x",
      ship_net_price: "After Trade-in: {net} Cr",
      exp_pending_empty: "No onboard scan data. Approach celestial bodies in space and press [T] to scan.",
      exp_shared_empty: "No shared universe discoveries delivered yet.",
      exp_first_by: "First discovered by: {who}",
      refuel_dock_needed: "Dock at a station to refuel.",
      refuel_full: "Fuel tank is already full.",
      refuel_cost: "Refuel {need} units: {cost} Cr",
      chat_need_login: "Sign in and dock at a station to access the port channel.",
      chat_need_dock: "Dock at a station to use the port channel.",
      chat_empty: "No messages in the port channel yet.",
      dm_need_login: "Sign in to send direct messages.",
      dm_no_pilots: "No other pilots in this system.",
      dm_in_range: "In Sensor Range",
      dm_out_range: "Out of Range",
      dm_empty: "No direct messages yet.",
      rp_meta: "ETA: {eta} · Fuel: {fuel} · {hops}",
      rp_in_system: "In-System",
      rp_hops: "{n} Jump(s)",
      scan_prompt: "{name} — Scan [T]",
      scanning_label: "SCANNING: {name} {pct}%",
      docked_banner: "STATION HANGAR · {name}",
      mining_hud: "MINING LASER ACTIVE",
      processing: "Processing...",
      server_comm_err: "Server communication error.",
    },
  };

  // Domain entity English translations keyed by stable ID
  const SYSTEMS_EN = {
    merkez: "Core System",
    kusak: "Belt System",
    sinir: "Frontier System",
    karanlik_kusak: "Dark Belt",
  };

  const STATIONS_EN = {
    merkez_limani: "Core Harbor",
    yorunge_pazari: "Orbital Market",
    merkez_tersanesi: "Core Orbital Shipyard",
    kusak_rafinerisi: "Belt Refinery",
    maden_karakolu: "Mining Outpost",
    sinir_arastirma: "Frontier Research Station",
    derin_platform: "Deep Mining Platform",
  };

  const BODIES_EN = {
    merkez_gunesi: "Core Sun",
    kavruk_1: "Scorched I",
    anayurt: "Homeworld",
    kaya: "Crater Moon",
    merkez_kemeri: "Core Asteroid Belt",
    altin_dev: "Golden Ring",
    kizil_cuce: "Red Dwarf",
    volkan_1: "Ember Core",
    demirtasi: "Ironstone",
    kusak_kemeri: "Belt Asteroid Field",
    firtina_devi: "Crimson Storm",
    sinir_yildizi: "Frontier Star A",
    sinir_yildizi_b: "Frontier Star B",
    asit_dunya: "Sulfur Veil",
    mavi_dev: "Blue Giant",
    sinir_kemeri: "Frontier Debris Belt",
    buzul: "Glacier World",
    sinir_anomali: "Dark Belt Warp Signature",
    solgun_yildiz: "Pale Star",
    alaca_dunya: "Twilight World",
    kristal_kemeri: "Crystal Mining Field",
    metan_dunya: "Dark Titan",
    karanlik_anomali: "Unknown Frontier Warp Signature",
  };

  const SHIPS_EN = {
    mekik: {
      name: "Swift M-1 (Shuttle)",
      role: "Courier & Rapid Delivery",
      desc: "Agile starter shuttle. Ideal for small courier runs and fast inter-station deliveries.",
    },
    yuk_gemisi: {
      name: "Caravan Y-4 (Freighter)",
      role: "Heavy Freight & Trade",
      desc: "High-capacity heavy freighter built for large contracts and bulk station trading.",
    },
    madenci: {
      name: "Driller D-3 (Mining Rig)",
      role: "Asteroid Mining",
      desc: "Industrial mining laser and reinforced ore bay for high-yield belt extraction.",
    },
    kesif: {
      name: "Horizon K-7 (Explorer)",
      role: "Deep Space Exploration & Scanning",
      desc: "Long-range warp core and advanced spectrum scanner to chart distant worlds and hidden corridors.",
    },
  };

  const COMMODITIES_EN = {
    cevher: "Raw Ore",
    metal: "Refined Metal",
    gida: "Food Supplies",
    teknoloji: "Tech Module",
    yakit_hucresi: "Fuel Cell",
    tibbi: "Medical Supplies",
  };

  const STATUS_EN = {
    free_flight: "FREE FLIGHT",
    autopilot: "AUTOPILOT",
    warp_charging: "WARP CHARGING",
    warp_transit: "WARP TRANSIT",
    warp_arrival: "WARP ARRIVAL",
    docking: "DOCKING",
    docked: "DOCKED",
  };

  const AP_STAGE_EN = {
    "Hizalanıyor": "Aligning",
    "Warp Yükleniyor": "Charging Warp",
    "Warp Sıçraması": "Warp Transit",
    "Sisteme Varış": "System Arrival",
    "Seyir": "Cruising",
    "Yanaşılıyor": "Docking",
  };

  // Reverse name map for replacing Turkish station/body/commodity names inside server/core sentences
  const TR_TO_EN_NAMES = [
    ["Sınır Araştırma İstasyonu", "Frontier Research Station"],
    ["Derin Maden Platformu", "Deep Mining Platform"],
    ["Karanlık Kuşak Warp İzi", "Dark Belt Warp Signature"],
    ["Kristal Maden Sahası", "Crystal Mining Field"],
    ["Merkez Sistemi", "Core System"],
    ["Kuşak Sistemi", "Belt System"],
    ["Sınır Sistemi", "Frontier System"],
    ["Karanlık Kuşak", "Dark Belt"],
    ["Merkez Limanı", "Core Harbor"],
    ["Yörünge Pazarı", "Orbital Market"],
    ["Kuşak Rafinerisi", "Belt Refinery"],
    ["Maden Karakolu", "Mining Outpost"],
    ["Merkez Güneşi", "Core Sun"],
    ["Kaya Uydusu", "Crater Moon"],
    ["Kızıl Cüce", "Red Dwarf"],
    ["Kuşak Kemeri", "Belt Asteroid Field"],
    ["Sınır Yıldızı", "Frontier Star"],
    ["Mavi Dev", "Blue Giant"],
    ["Solgun Yıldız", "Pale Star"],
    ["Anayurt", "Homeworld"],
    ["Demirtaşı", "Ironstone"],
    ["Buzul", "Glacier World"],
    ["Ham Cevher", "Raw Ore"],
    ["İşlenmiş Metal", "Refined Metal"],
    ["Gıda Erzakı", "Food Supplies"],
    ["Teknoloji Modülü", "Tech Module"],
    ["Yakıt Hücresi", "Fuel Cell"],
    ["Tıbbi Malzeme", "Medical Supplies"],
    ["Kırlangıç M-1 (Mekik)", "Swift M-1 (Shuttle)"],
    ["Kervan Y-4 (Yük Gemisi)", "Caravan Y-4 (Freighter)"],
    ["Kazıcı D-3 (Madenci Gemisi)", "Driller D-3 (Mining Rig)"],
    ["Ufuk K-7 (Keşif Gemisi)", "Horizon K-7 (Explorer)"],
    ["Kırlangıç M-1", "Swift M-1"],
    ["Kervan Y-4", "Caravan Y-4"],
    ["Kazıcı D-3", "Driller D-3"],
    ["Ufuk K-7", "Horizon K-7"],
  ];

  const EXACT_MSG_EN = {
    "Geçersiz JSON": "Invalid JSON.",
    "İsim 2-24 karakter olmalıdır.": "Name must be 2–24 characters.",
    "Geçerli bir e-posta adresi girin.": "Enter a valid email address.",
    "Şifre en az 4 karakter olmalıdır.": "Password must be at least 4 characters.",
    "Bu pilot ismi zaten kullanılıyor.": "This pilot name is already taken.",
    "Bu e-posta adresi zaten kayıtlı.": "This email address is already registered.",
    "E-posta ve şifre gerekli.": "Email and password are required.",
    "Bu e-posta ile kayıtlı hesap bulunamadı.": "No account found with this email.",
    "Şifre hatalı.": "Incorrect password.",
    "Pilot bulunamadı.": "Pilot not found.",
    "Pilot hesabı bulunamadı.": "Pilot account not found.",
    "Sistem bulunamadı.": "System not found.",
    "Yanaşma menzilinde istasyon yok.": "No station within docking range.",
    "İstasyondan ayrılındı.": "Undocked from station.",
    "Rota başlatılamadı.": "Could not start autopilot route.",
    "Otopilot iptal edildi.": "Autopilot cancelled.",
    "İstasyona yanaşın.": "Dock at a station first.",
    "İstasyon bulunamadı.": "Station not found.",
    "Yakıt deposu zaten dolu.": "Fuel tank is already full.",
    "Yetersiz kredi.": "Insufficient credits.",
    "Görev bulunamadı.": "Mission not found.",
    "Ambar kapasitesi yetersiz.": "Insufficient cargo capacity.",
    "Geçersiz mal.": "Invalid commodity.",
    "Ambarda yeterli yer yok.": "Not enough cargo space.",
    "Pazar yok.": "No market available.",
    "Mal bulunamadı.": "Commodity not found.",
    "İstasyon stoğu yetersiz.": "Insufficient station stock.",
    "Ambarda bu maldan yok.": "You don't have this commodity in cargo.",
    "Tersaneli istasyona yanaşın.": "Dock at a station with a Shipyard.",
    "Bu istasyonda tersane yok.": "This station does not have a Shipyard.",
    "Yükseltme yapılamıyor.": "Upgrade unavailable or already maxed.",
    "Geçersiz gemi.": "Invalid ship.",
    "Taranabilir cisim bulunamadı.": "No scannable body found.",
    "Cisim bulunduğunuz yıldız sisteminde değil.": "Body is not in your current star system.",
    "Bu cisim zaten tarandı.": "This body has already been scanned.",
    "Araştırma istasyonuna yanaşın.": "Dock at a Research Station.",
    "Keşif verileri yalnızca Araştırma İstasyonlarına teslim edilebilir.": "Exploration data can only be delivered to Research Stations.",
    "Hedef istasyona yanaşın.": "Dock at the target station.",
    "Yanlış istasyondasınız.": "You are at the wrong station.",
    "Yetersiz yük.": "Insufficient cargo for delivery.",
    "Yanıt çözümlenemedi.": "Could not parse response.",
    "Kokpit sistemleri hazır. Seyrüsefer için [M] tuşuna basın.": "Cockpit systems online. Press [M] for Navigation.",
    "İlk kurye görevi hazır: 4t Tıbbi Malzeme -> Yörünge Pazarı (560 Kr). Ok tuşlarıyla uçun veya M ile rota seçin.":
      "Starter courier mission ready: 4t Medical Supplies -> Orbital Market (560 Cr). Fly with arrow keys or press M to plot a route.",
    "Bir görevin süresi doldu.": "A mission has expired.",
    "Deflektör kalkanı asteroit çarpışmasını savuşturdu!": "Deflector shields absorbed asteroid impact!",
    "Ambar dolu! Cevheri satmak için rafineriye dönün.": "Cargo hold full! Return to a refinery to sell ore.",
    "Otopilot iptal edildi. Manuel uçuş aktif.": "Autopilot cancelled. Manual flight active.",
    "Görevi teslim etmek için hedef istasyona yanaşın.": "Dock at the target station to deliver this mission.",
    "Aktif görev bulunamadı.": "Active mission not found.",
    "Ticaret için bir istasyona yanaşmalısınız.": "You must dock at a station to trade.",
    "Miktar 0 olamaz.": "Amount cannot be 0.",
    "Maden kazmak için istasyondan ayrılın.": "Undock from the station to mine asteroids.",
  };

  function replaceNamesEn(str) {
    let out = String(str || "");
    for (const [tr, en] of TR_TO_EN_NAMES) {
      if (out.includes(tr)) out = out.split(tr).join(en);
    }
    return out;
  }

  function t(key, params) {
    const dict = UI[currentLang] || UI.tr;
    let str = dict[key] !== undefined ? dict[key] : (UI.tr[key] || key);
    if (params) {
      for (const [k, v] of Object.entries(params)) {
        str = str.split(`{${k}}`).join(String(v));
      }
    }
    return str;
  }

  function trSystem(id, fallback) {
    if (currentLang !== "en") return fallback || id;
    return SYSTEMS_EN[id] || replaceNamesEn(fallback || id);
  }

  function trStation(id, fallback) {
    if (currentLang !== "en") return fallback || id;
    return STATIONS_EN[id] || replaceNamesEn(fallback || id);
  }

  function trBody(id, fallback) {
    if (currentLang !== "en") return fallback || id;
    return BODIES_EN[id] || replaceNamesEn(fallback || id);
  }

  function trEntity(id, fallback) {
    if (currentLang !== "en") return fallback || id;
    if (STATIONS_EN[id]) return STATIONS_EN[id];
    if (BODIES_EN[id]) return BODIES_EN[id];
    if (SYSTEMS_EN[id]) return SYSTEMS_EN[id];
    return replaceNamesEn(fallback || id);
  }

  function trShip(id, fallback) {
    if (currentLang !== "en") return fallback || id;
    return (SHIPS_EN[id] && SHIPS_EN[id].name) || replaceNamesEn(fallback || id);
  }

  function trShipRole(id, fallback) {
    if (currentLang !== "en") return fallback || "";
    return (SHIPS_EN[id] && SHIPS_EN[id].role) || fallback || "";
  }

  function trShipDesc(id, fallback) {
    if (currentLang !== "en") return fallback || "";
    return (SHIPS_EN[id] && SHIPS_EN[id].desc) || fallback || "";
  }

  function trCommodity(id, fallback) {
    if (currentLang !== "en") return fallback || id;
    return COMMODITIES_EN[id] || replaceNamesEn(fallback || id);
  }

  function trStatus(code, fallback) {
    if (currentLang !== "en") return fallback || code;
    return STATUS_EN[code] || fallback || code;
  }

  function trApStage(stage, fallback) {
    if (currentLang !== "en") return fallback || stage;
    return AP_STAGE_EN[stage] || fallback || stage;
  }

  function trMissionTitle(title) {
    if (currentLang !== "en" || !title) return title || "";
    let s = replaceNamesEn(title);
    s = s.replace("İlk Kurye Teslimatı", "First Courier Delivery");
    s = s.replace(/Acil (.+) Kuryesi/, "Urgent $1 Courier");
    s = s.replace(/(.+) Nakliye Sözleşmesi/, "$1 Freight Contract");
    return s;
  }

  function trMsg(msg) {
    if (!msg) return "";
    // Display Star Trek currency (Gold-Pressed Latinum -> GPL) consistently in both TR & EN
    const normalized = String(msg).replace(/\bKr\b/g, "GPL");
    if (currentLang !== "en") return normalized;
    if (EXACT_MSG_EN[msg]) return EXACT_MSG_EN[msg].replace(/\bCr\b/g, "GPL");
    let m;
    if ((m = normalized.match(/^Acil ikmal servisi tamamlandı \(\+(\d+) yakıt, -(\d+) GPL\)\.$/))) {
      return `Emergency refuel complete (+${m[1]} fuel, -${m[2]} GPL).`;
    }
    if ((m = msg.match(/^Otopilot (?:sunucuda )?başlatıldı: (.+)$/))) {
      return `Autopilot engaged: ${replaceNamesEn(m[1])}`;
    }
    if ((m = msg.match(/^Warp motoru yükleniyor: (.+?)\.\.\.$/))) {
      return `Charging warp core: ${replaceNamesEn(m[1])}...`;
    }
    if ((m = msg.match(/^Otopilot seyirde: (.+)$/))) {
      return `Autopilot cruising to: ${replaceNamesEn(m[1])}`;
    }
    if ((m = msg.match(/^WARP SIÇRAMASI: (.+?) rotasında\.\.\.$/))) {
      return `WARP TRANSIT: en route to ${replaceNamesEn(m[1])}...`;
    }
    if ((m = msg.match(/^Hedef sisteme varıldı: (.+)$/))) {
      return `Arrived at destination system: ${replaceNamesEn(m[1])}`;
    }
    if ((m = msg.match(/^Ara geçiş tamamlandı \((.+?)\)\. Sonraki sıçrama hazırlanıyor\.\.\.$/))) {
      return `Waystation jump complete (${replaceNamesEn(m[1])}). Charging next jump...`;
    }
    if ((m = msg.match(/^(.+?) sistemine ulaşıldı\.$/))) {
      return `Arrived in ${replaceNamesEn(m[1])}.`;
    }
    if ((m = msg.match(/^(.+?) istasyonuna yanaşılıyor\.\.\.$/))) {
      return `Docking at ${replaceNamesEn(m[1])}...`;
    }
    if ((m = msg.match(/^(.+?) istasyonuna başarıyla yanaşıldı\.$/))) {
      return `Successfully docked at ${replaceNamesEn(m[1])}.`;
    }
    if ((m = msg.match(/^(.+?) istasyonuna yanaşıldı\.$/))) {
      return `Docked at ${replaceNamesEn(m[1])}.`;
    }
    if ((m = msg.match(/^(.+?) istasyonundan ayrılındı\.$/))) {
      return `Undocked from ${replaceNamesEn(m[1])}.`;
    }
    if ((m = msg.match(/^(.+?) hedefine ulaşıldı\.$/))) {
      return `Reached destination: ${replaceNamesEn(m[1])}.`;
    }
    if ((m = msg.match(/^Spektrum taraması başlatıldı: (.+?)\.\.\.$/))) {
      return `Spectrum scan started: ${replaceNamesEn(m[1])}...`;
    }
    if ((m = normalized.match(/^Yakıt dolduruldu \(-(\d+) GPL\)\.$/))) {
      return `Tank refueled (-${m[1]} GPL).`;
    }
    if ((m = normalized.match(/^Yakıt deposu dolduruldu \(\+(\d+) yakıt, -(\d+) GPL\)\.$/))) {
      return `Fuel tank filled (+${m[1]} fuel, -${m[2]} GPL).`;
    }
    if ((m = normalized.match(/^Kısmi ikmal yapıldı \(\+(\d+) yakıt, -(\d+) GPL\)\.$/))) {
      return `Partial refuel complete (+${m[1]} fuel, -${m[2]} GPL).`;
    }
    if ((m = normalized.match(/^Görev alındı: (.+?) \((\d+)t (.+?) -> (.+?), Ödül: (\d+) GPL\)$/))) {
      return `Mission accepted: ${trMissionTitle(m[1])} (${m[2]}t ${replaceNamesEn(m[3])} -> ${replaceNamesEn(m[4])}, Reward: ${m[5]} GPL)`;
    }
    if ((m = normalized.match(/^Görev alındı: (.+)$/))) {
      return `Mission accepted: ${trMissionTitle(m[1])}`;
    }
    if ((m = normalized.match(/^Görev (?:teslim edildi|tamamlandı): (.+) \(\+(\d+) GPL\)!$/))) {
      return `Mission delivered: ${trMissionTitle(m[1])} (+${m[2]} GPL)!`;
    }
    if ((m = normalized.match(/^Bu görev (.+?) istasyonuna teslim edilmelidir\.$/))) {
      return `This mission must be delivered to ${replaceNamesEn(m[1])}.`;
    }
    if ((m = normalized.match(/^Yetersiz yük: (\d+)t (.+?) gerekli, ambarda (\d+)t var\.$/))) {
      return `Insufficient cargo: ${m[1]}t ${replaceNamesEn(m[2])} required, ${m[3]}t in hold.`;
    }
    if ((m = normalized.match(/^Gemi yükseltmesi tamamlandı \(-(\d+) GPL\)\.$/))) {
      return `Ship upgrade installed (-${m[1]} GPL).`;
    }
    if ((m = normalized.match(/^Yeni gemi alındı: (.+)$/))) {
      return `New ship purchased: ${replaceNamesEn(m[1])}`;
    }
    if ((m = normalized.match(/^Tarama kaydedildi: (.+) \((\d+) GPL\)\. Araştırma istasyonuna teslim edin!$/))) {
      return `Scan recorded: ${replaceNamesEn(m[1])} (${m[2]} GPL). Deliver to a Research Station!`;
    }
    if ((m = normalized.match(/^Hoş geldin (.+)! Anonim ilerlemen hesabına aktarıldı\.$/))) {
      return `Welcome ${m[1]}! Your anonymous progress has been migrated to your account.`;
    }
    if ((m = normalized.match(/^(\d+)t (.+) alındı \(-(\d+) GPL\)\.$/))) {
      return `Bought ${m[1]}t ${replaceNamesEn(m[2])} (-${m[3]} GPL).`;
    }
    if ((m = normalized.match(/^(\d+)t (.+) satıldı \(\+(\d+) GPL\)\.$/))) {
      return `Sold ${m[1]}t ${replaceNamesEn(m[2])} (+${m[3]} GPL).`;
    }
    if ((m = normalized.match(/^Asteroitten \+(\d+)t Ham Cevher çıkarıldı \(Ambar: (\d+)\/(\d+)\)\.$/))) {
      return `Extracted +${m[1]}t Raw Ore from asteroid (Cargo: ${m[2]}/${m[3]}).`;
    }
    if ((m = normalized.match(/^Sözleşme süresi doldu: (.+) \(-(\d+) GPL ceza\)!$/))) {
      return `Contract expired: ${trMissionTitle(m[1])} (-${m[2]} GPL penalty)!`;
    }
    if ((m = normalized.match(/^(.+) pilotunun '(.+)' sözleşmesi zaman aşımına uğradı \(-(\d+) GPL ceza\)!$/))) {
      return `GLOBAL ALERT: Pilot ${m[1]}'s contract '${trMissionTitle(m[2])}' expired (-${m[3]} GPL penalty)!`;
    }
    if ((m = normalized.match(/^Deflektör kalkanı (.+?) gemisiyle çarpışmayı engelledi!$/))) {
      return `Deflector shields prevented collision with ${replaceNamesEn(m[1])}!`;
    }
    return replaceNamesEn(normalized);
  }

  function applyDom() {
    document.documentElement.lang = currentLang;
    document.title = t("page_title");
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      el.textContent = t(el.dataset.i18n);
    });
    document.querySelectorAll("[data-i18n-html]").forEach((el) => {
      el.innerHTML = t(el.dataset.i18nHtml);
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
      el.placeholder = t(el.dataset.i18nPlaceholder);
    });
    document.querySelectorAll("[data-i18n-title]").forEach((el) => {
      el.title = t(el.dataset.i18nTitle);
    });
    const langBtn = document.getElementById("btn-lang");
    if (langBtn) {
      langBtn.textContent = `🌐 ${t("btn_lang_label")}`;
      langBtn.title = t("btn_lang_title");
    }
  }

  function setLang(lang) {
    if (lang !== "tr" && lang !== "en") return;
    currentLang = lang;
    try {
      localStorage.setItem(LANG_KEY, lang);
    } catch {}
    applyDom();
    for (const fn of listeners) {
      try { fn(lang); } catch {}
    }
  }

  function toggleLang() {
    setLang(currentLang === "tr" ? "en" : "tr");
  }

  function onChange(fn) {
    listeners.add(fn);
  }

  function registerDynamicTranslations(dynamicSystems, dynamicStations) {
    if (Array.isArray(dynamicSystems)) {
      for (const s of dynamicSystems) {
        if (!s || !s.id) continue;
        if (s.name_en) SYSTEMS_EN[s.id] = s.name_en;
        for (const b of s.bodies || []) {
          if (b && b.id && b.name_en) BODIES_EN[b.id] = b.name_en;
        }
        for (const st of s.stations || []) {
          if (st && st.id && st.name_en) STATIONS_EN[st.id] = st.name_en;
        }
      }
    }
    if (Array.isArray(dynamicStations)) {
      for (const st of dynamicStations) {
        if (st && st.id && st.name_en) STATIONS_EN[st.id] = st.name_en;
      }
    }
  }

  window.I18N = {
    getLang: () => currentLang,
    setLang,
    toggleLang,
    onChange,
    applyDom,
    t,
    trSystem,
    trStation,
    trBody,
    trEntity,
    registerDynamicTranslations,
    trShip,
    trShipRole,
    trShipDesc,
    trCommodity,
    trStatus,
    trApStage,
    trMissionTitle,
    trMsg,
  };
})();
