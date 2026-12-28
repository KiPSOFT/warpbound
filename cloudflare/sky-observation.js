// Shared, read-only ephemeris. This is deliberately independent of strategic
// event approval, missions, hazards and economy: even a busy galactic news cycle
// cannot starve the sky of harmless observations. No DB write or client RNG.
import { validSkyEvent } from "./strategic-approval.js";

export const OBSERVATION_PERIOD = 4 * 3600;
export const OBSERVATION_DURATION = 3 * 3600;
// Stable reachable systems; half the passages are in the starting system.
// New discoveries cannot move an event midway through its observation window.
const SYSTEMS = ["merkez", "kusak", "merkez", "sinir"];
const TYPES = ["comet_passage", "meteor_outburst", "solar_flare_display"];
const NAMES = {
  merkez: ["Merkez Sistemi", "Core System"],
  kusak: ["Kuşak Sistemi", "Belt System"],
  sinir: ["Sınır Sistemi", "Frontier System"],
};
const TITLES = {
  comet_passage: ["Kuyruklu yıldız geçişi", "Comet passage"],
  meteor_outburst: ["Meteoroit akışı", "Meteoroid stream"],
  solar_flare_display: ["Güneş korona parlaması", "Solar corona flare"],
};

export function skyObservation(activeEvent, world, now) {
  if (!Number.isFinite(now) || now < 0) return null;
  // Council-approved Universea events retain exact priority and their own
  // timestamps. Never replace the strategic event or mix gameplay effects.
  const event = activeEvent;
  if (event?.sky_event && validSkyEvent({system_id:event.sky_event.system_id, kind:event.sky_event.kind}, world)
      && Number.isFinite(event.started_unix) && Number.isFinite(event.expires_unix)
      && event.started_unix <= now && now < event.expires_unix
      && event.expires_unix-event.started_unix >= 3600
      && event.expires_unix-event.started_unix <= 12*3600) return event;

  let slot = Math.floor(now / OBSERVATION_PERIOD);
  // During the one-hour quiet interval return the actual next scheduled event,
  // not a fictitious active event. Clients only render inside the time window.
  if (now - slot * OBSERVATION_PERIOD >= OBSERVATION_DURATION) slot++;
  const systemId = SYSTEMS[slot % SYSTEMS.length];
  if (!Object.hasOwn(world.allSystems, systemId)) return null;
  const kind = TYPES[slot % TYPES.length];
  const started = slot * OBSERVATION_PERIOD;
  return {
    title: TITLES[kind][0], title_en: TITLES[kind][1],
    started_unix: started, expires_unix: started + OBSERVATION_DURATION,
    sky_event: { system_id: systemId, kind, system_name: NAMES[systemId][0], system_name_en: NAMES[systemId][1] },
  };
}
