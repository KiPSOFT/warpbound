// Auto-approval is deliberately narrower than Council approval.
export const STRATEGIC_WINDOW_SEC = 6 * 3600;
export const AUTO_APPROVAL_NOTE = "Universea otomatik: güvenlik sınırları doğrulandı.";
export const STRATEGIC_KINDS = new Set(["galactic_event", "economy_balance"]);
const record = x => Boolean(x && typeof x === "object" && !Array.isArray(x));
const inRange = (x, min, max) => typeof x === "number" && Number.isFinite(x) && x >= min && x <= max;
const whole = (x, min, max) => Number.isInteger(x) && inRange(x, min, max);
const allowedKeys = (x, keys) => Object.keys(x).every(k => keys.includes(k));
const safeText = (x, max) => typeof x === "string" && x.trim().length > 0 && x.length <= max
  && !/[<>\x00-\x1f\x7f\u202a-\u202e\u2066-\u2069]/u.test(x) && !/(https?:\/\/|www\.)/i.test(x);
const optionalText = (x, max) => x === undefined || x === "" || safeText(x, max);
const KNOWN_TYPES = ["ion_storm", "solar_flare", "radiation_belt"];
const CELESTIAL_TYPES = ["comet_passage", "meteor_outburst", "solar_flare_display"];
// Visual-only galactic events may appear in Core too; effects that change
// combat, hull or economy still have their original independent restrictions.
export function validSkyEvent(sky, world) {
  return record(sky) && allowedKeys(sky, ["system_id", "kind"])
    && typeof sky.system_id === "string" && Object.hasOwn(world.allSystems, sky.system_id)
    && CELESTIAL_TYPES.includes(sky.kind);
}


export function strategicReviewReason(kind, p, world, baseWorld) {
  if (!STRATEGIC_KINDS.has(kind)) return "Bu öneri türü otomatik onay kapsamı dışında.";
  if (!record(p)) return "Önerinin teknik içeriği geçersiz.";
  const common = ["title_en", "summary_en", "announcement", "announcement_en"];
  if (!optionalText(p.title_en, 96) || !optionalText(p.summary_en, 320)
      || !optionalText(p.announcement, 320) || !optionalText(p.announcement_en, 320)) {
    return "Duyuru metni geçersiz veya yayın sınırını aşıyor.";
  }
  const hasCommodity = id => typeof id === "string" && Object.hasOwn(baseWorld.COMMODITIES, id);
  const inNonStarterSystem = id => typeof id === "string" && id !== "merkez" && Object.hasOwn(world.allSystems, id);
  if (kind === "galactic_event") {
    if (!allowedKeys(p, [...common, "duration_hours", "commodity_shock", "hazard", "kragor_raid", "sky_event"])) {
      return "Galaktik olay tanınmayan bir etki içeriyor.";
    }
    if (!whole(p.duration_hours, 1, 12)) return "Otomatik olay süresi 1–12 saat olmalı.";
    if (p.sky_event !== undefined && (!validSkyEvent(p.sky_event, world)
        || p.commodity_shock !== undefined || p.hazard !== undefined || p.kragor_raid !== undefined)) {
      return "Gökyüzü olayı bilinen bir sistemde yalnızca görsel olmalı; tehlike, akın veya ekonomik etkiyle birleştirilemez.";
    }
    if (p.commodity_shock !== undefined) {
      const s = p.commodity_shock;
      if (!record(s) || !allowedKeys(s, ["commodity_id", "stock_delta"]) || !hasCommodity(s.commodity_id)
          || !whole(s.stock_delta, -20, 20) || s.stock_delta === 0) return "Stok değişikliği otomatik sınırı (±20 t) dışında.";
    }
    if (p.hazard !== undefined) {
      const h = p.hazard;
      if (!record(h) || !allowedKeys(h, ["system_id", "type", "label", "label_en", "dps"])
          || !inNonStarterSystem(h.system_id) || !KNOWN_TYPES.includes(h.type) || !inRange(h.dps, 0.5, 2.5)
          || !optionalText(h.label, 64) || !optionalText(h.label_en, 64)) return "Tehlike otomatik sınırları aşıyor veya korunan Merkez’i hedefliyor.";
    }
    if (p.kragor_raid !== undefined) {
      const r = p.kragor_raid;
      if (!record(r) || !allowedKeys(r, ["system_id", "count", "hp", "bounty", "class", "loot", "tons", "label", "clear_others"])
          || !inNonStarterSystem(r.system_id) || !whole(r.count, 1, 2) || !whole(r.hp, 60, 125)
          || !whole(r.bounty, 250, 500) || !["scout", "raider", "heavy"].includes(r.class)
          || !hasCommodity(r.loot) || !whole(r.tons, 1, 2) || !optionalText(r.label, 64)
          || (r.clear_others !== undefined && r.clear_others !== false)) return "Kragor akını otomatik sınırları aşıyor veya korunan Merkez’i hedefliyor.";
    }
    if (p.hazard && p.kragor_raid) return "Bir otomatik olay tehlike ve Kragor akınını birlikte başlatamaz.";
  } else {
    const limits = { reward_multiplier: [0.85, 1.20], price_multiplier: [0.90, 1.15], repair_multiplier: [0.90, 1.15] };
    const keys = Object.keys(limits);
    if (!allowedKeys(p, [...common, ...keys, "commodity_multipliers"])) return "Ekonomi önerisi tanınmayan ayar içeriyor.";
    if (keys.some(k => Object.hasOwn(p, k) && !inRange(p[k], ...limits[k]))) return "Ekonomi çarpanı otomatik sınırın dışında.";
    if (p.commodity_multipliers !== undefined && (!record(p.commodity_multipliers)
        || Object.keys(p.commodity_multipliers).length > 2
        || !Object.entries(p.commodity_multipliers).every(([id, n]) => hasCommodity(id) && inRange(n, 0.90, 1.20)))) {
      return "Otomatik emtia ayarı en fazla iki emtiada, 0,90–1,20 aralığında olmalı.";
    }
    if (!keys.some(k => Object.hasOwn(p, k)) && !Object.keys(p.commodity_multipliers || {}).length) return "Uygulanacak ekonomi değişikliği yok.";
  }
  return null;
}

export function strategicProposalTextIsSafe(p) {
  return safeText(p.title, 96) && optionalText(p.summary, 320);
}

// `applying` exists only inside this batch. A crash rolls back *all* game
// effects and the decision; a second request cannot claim the same proposal.
export async function commitStrategicDecision(db, proposal, now, adminNote, auto, effects) {
  const guarded = `EXISTS (SELECT 1 FROM universea_proposals WHERE id=?1 AND status='applying')`;
  const claim = db.prepare(`UPDATE universea_proposals SET status='applying' WHERE id=?1 AND status='pending'
    AND kind=?2 AND payload_json=?3 AND (?4=0 OR (
      created_unix BETWEEN ?5 AND ?6 AND
      NOT EXISTS (
        SELECT 1 FROM universea_proposals
        WHERE kind=?2 AND status='approved' AND decided_unix>?5 AND admin_note=?7
      ) AND (?2!='galactic_event' OR NOT EXISTS (
        SELECT 1 FROM universea_config WHERE key='active_event_json'
          AND CASE WHEN json_valid(value) THEN COALESCE(json_extract(value, '$.expires_unix'),0) ELSE 0 END > ?6
      ))
    ))`).bind(proposal.id, proposal.kind, proposal.payload_json, auto ? 1 : 0, now - STRATEGIC_WINDOW_SEC, now, AUTO_APPROVAL_NOTE);
  const configWrites = Object.entries(effects.updates).map(([key, value]) =>
    db.prepare(`INSERT INTO universea_config (key,value) SELECT ?2,?3 WHERE ${guarded}
      ON CONFLICT(key) DO UPDATE SET value=excluded.value`).bind(proposal.id, key, String(value)));
  const marketWrites = effects.stock ? [db.prepare(`UPDATE markets SET stock=MAX(5,MIN(220,stock+?2))
      WHERE commodity_id=?3 AND ${guarded}`).bind(proposal.id, effects.stock.delta, effects.stock.commodityId)] : [];
  const writes = [
    claim,
    ...configWrites,
    ...marketWrites,
    db.prepare(`INSERT INTO global_notices (kind,text,text_en,ts_unix) SELECT ?2,?3,?4,?5 WHERE ${guarded}`)
      .bind(proposal.id, effects.notice.kind, effects.notice.text, effects.notice.textEn, now),
    db.prepare("UPDATE universea_proposals SET status='approved', decided_unix=?2, admin_note=?3 WHERE id=?1 AND status='applying'")
      .bind(proposal.id, now, adminNote || ""),
  ];
  const results = await db.batch(writes);
  return results[0].meta.changes === 1;
}
