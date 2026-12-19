// The displayed GPL route uses peak balance, never spendable balance.
export const ranks = [
  ["🚀", "Acemi Pilot", "Rookie Pilot", {}],
  ["⚡", "Uzay Kuryesi", "Space Courier", { credits: 2000, missions: 2 }],
  ["🚢", "Kervan Kaptanı", "Caravan Captain", { credits: 5000, missions: 5 }],
  ["🧭", "Sınır Kaşifi", "Frontier Explorer", { credits: 12000, scans: 10 }],
  ["⭐", "Yıldız Komutanı", "Star Commander", { credits: 25000, scans: 18 }],
  ["👑", "Galaktik Amiral", "Galactic Admiral", { credits: 50000, scans: 28 }],
];
const badge = ([icon, title, title_en]) => ({ icon, title, title_en });

export function pilotRank(row, detailed = false) {
  let scans = [];
  try {
    const decoded = JSON.parse(row?.exploration_json || "{}")?.scanned_bodies;
    if (Array.isArray(decoded)) scans = decoded.filter((id) => typeof id === "string" && id !== "");
  } catch { /* Invalid legacy exploration data: no scans. */ }
  const progress = {
    credits: Math.max(Number(row?.credits) || 0, Number(row?.peak_credits) || 0),
    missions: Math.max(0, Number(row?.completed_count) || 0),
    scans: new Set(scans).size,
  };
  const index = ranks.findLastIndex(([, , , goals]) =>
    Object.entries(goals).some(([metric, goal]) => progress[metric] >= goal));
  const current = badge(ranks[Math.max(index, 0)]);
  if (!detailed) return current;
  const next = ranks[Math.max(index, 0) + 1];
  return {
    ...current,
    next: next ? {
      ...badge(next),
      goals: Object.entries(next[3]).map(([metric, goal]) =>
        ({ metric, current: progress[metric], goal })),
    } : null,
  };
}

// Older deployments have no rank column. Add it once without relying on a
// schema.sql redeploy, tolerate another isolate winning the migration race,
// and surface any unrelated database error.
export async function ensurePilotRankSchema(db) {
  const { results = [] } = await db.prepare("PRAGMA table_info(pilots)").all();
  if (!results.some((column) => column.name === "peak_credits")) {
    try {
      await db.prepare("ALTER TABLE pilots ADD COLUMN peak_credits INTEGER NOT NULL DEFAULT 0").run();
    } catch (error) {
      if (!/duplicate column name: peak_credits/i.test(String(error))) throw error;
    }
  }
  await db.prepare(
    "CREATE INDEX IF NOT EXISTS idx_completed_missions_pilot ON completed_missions(pilot_name)"
  ).run();
}

// p is always the pilots table alias. A legacy pilot may not have a record
// until their first save, so pilotRank also considers their present balance.
export const rankColumns = `
  p.exploration_json,
  p.credits,
  p.peak_credits,
  (SELECT COUNT(*) FROM completed_missions WHERE pilot_name=p.pilot_name) AS completed_count`;
