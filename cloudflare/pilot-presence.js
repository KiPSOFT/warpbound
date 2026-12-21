// Sample aggregate online presence, not user sessions or identities.
export const PILOT_ONLINE_SECONDS = 90;
export const GUEST_ONLINE_SECONDS = 180;
const INTERVAL = 300;
const DAY = 86400;
export const PRESENCE_PERIODS = Object.freeze({
  "24h": { duration: DAY, step: INTERVAL },
  "7d": { duration: 7 * DAY, step: 3600 },
  "30d": { duration: 30 * DAY, step: 4 * 3600 },
});

const initialized = new WeakSet();
async function ensurePresence(db) {
  if (initialized.has(db)) return;
  await db.prepare(`CREATE TABLE IF NOT EXISTS pilot_presence_samples (
    bucket_unix INTEGER PRIMARY KEY, sampled_unix INTEGER NOT NULL,
    pilots INTEGER NOT NULL CHECK(pilots>=0), guests INTEGER NOT NULL CHECK(guests>=0)
  )`).run();
  initialized.add(db);
}

const counts = `SELECT (SELECT COUNT(*) FROM pilots WHERE last_seen_unix BETWEEN ?1 AND ?3) AS pilots,
  (SELECT COUNT(*) FROM guests WHERE last_seen_unix BETWEEN ?2 AND ?3) AS guests`;
const presenceArgs = now => [now - PILOT_ONLINE_SECONDS, now - GUEST_ONLINE_SECONDS, now];
const aligned = (time, interval) => Math.floor(time / interval) * interval;

export async function recordPilotPresence(db, now) {
  await ensurePresence(db);
  await db.batch([
    db.prepare(`INSERT INTO pilot_presence_samples(bucket_unix, sampled_unix, pilots, guests)
      SELECT ?4, ?3, pilots, guests FROM (${counts}) WHERE 1
      ON CONFLICT(bucket_unix) DO NOTHING`).bind(...presenceArgs(now), aligned(now, INTERVAL)),
    db.prepare("DELETE FROM pilot_presence_samples WHERE bucket_unix < ?1").bind(now - 31 * DAY),
  ]);
}

export async function readPilotPresence(db, now, period) {
  const config = PRESENCE_PERIODS[period];
  const end = aligned(now, config.step);
  const start = end - config.duration + config.step;
  // Admin can be deployed before the sampler. This only initializes the schema;
  // it never records a sample from an admin visit.
  await ensurePresence(db);
  const [current, history] = await Promise.all([
    db.prepare(counts).bind(...presenceArgs(now)).first(),
    db.prepare(`SELECT CAST(bucket_unix / ?1 AS INTEGER) * ?1 AS t,
      MAX(pilots) AS pilots, MAX(guests) AS guests, COUNT(*) AS samples,
      MAX(sampled_unix) AS latest
      FROM pilot_presence_samples WHERE bucket_unix BETWEEN ?2 AND ?3
      GROUP BY 1 ORDER BY 1`).bind(config.step, start, now).all(),
  ]);
  const byTime = new Map((history.results || []).map(row => [row.t, row]));
  let latest = null;
  const points = Array.from({length:config.duration / config.step},(_,i) => {
    const t = start + i * config.step;
    const sample = byTime.get(t);
    if (sample) latest = sample.latest;
    return {t, pilots:sample?.pilots ?? null, guests:sample?.guests ?? null, samples:sample?.samples ?? 0};
  });
  return { period, step_seconds: config.step, current:{...current,t:now}, latest_sample_unix:latest, points };
}
