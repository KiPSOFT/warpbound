// Temporary and cosmetic, server-selected sky observations. The same event
// uses the server's clock on both guest and authenticated clients.
use crate::{json::Json, Simulation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CelestialKind { CometPassage, MeteorOutburst, SolarFlareDisplay }

#[derive(Debug)]
pub struct CelestialEvent {
    pub system_id: String,
    pub kind: CelestialKind,
    started: f64,
    expires: f64,
    server_time: f64,
    local_time: f64,
}
impl CelestialEvent {
    pub(crate) fn parse(event: &Json, server_time: f64, local_time: f64) -> Option<Self> {
        let sky = event.get("sky_event")?;
        let system_id = sky.get("system_id")?.as_str()?.to_owned();
        let kind = match sky.get("kind")?.as_str()? {
            "comet_passage" => CelestialKind::CometPassage,
            "meteor_outburst" => CelestialKind::MeteorOutburst,
            "solar_flare_display" => CelestialKind::SolarFlareDisplay,
            _ => return None,
        };
        let started = event.get("started_unix")?.as_f64()?;
        let expires = event.get("expires_unix")?.as_f64()?;
        if !server_time.is_finite() || !started.is_finite() || !expires.is_finite()
            || !(3600. ..=12.*3600.).contains(&(expires-started))
            || server_time < started || server_time >= expires || system_id.is_empty() { return None; }
        Some(Self { system_id,kind,started,expires,server_time,local_time })
    }
}
impl Simulation {
    // Progress is shared across clients; a later arrival observes the same
    // passage rather than a comet starting over. A stale event expires locally.
    pub fn local_celestial_event(&self) -> Option<(CelestialKind, f64, f64)> {
        let e = self.celestial_event.as_ref()?;
        let now = e.server_time + (self.time_sec-e.local_time).max(0.);
        if e.system_id != self.pilot.system_id || now >= e.expires { return None; }
        let elapsed=now-e.started;
        Some((e.kind, elapsed/(e.expires-e.started),elapsed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse_json;
    #[test]
    fn guest_event_matches_server_clock_and_expires_in_its_own_system() {
        let mut s=Simulation::new();
        s.apply_server_sync(&parse_json(r#"{"server_unix":1900,"active_event":{"started_unix":1000,"expires_unix":4600,"sky_event":{"system_id":"merkez","kind":"comet_passage"}}}"#).unwrap());
        assert_eq!(s.local_celestial_event(),Some((CelestialKind::CometPassage,0.25,900.)));
        s.time_sec=100.;
        assert_eq!(s.local_celestial_event().unwrap().2,1000.);
        s.pilot.system_id="kusak".into();
        assert!(s.local_celestial_event().is_none());
        s.pilot.system_id="merkez".into();
        s.time_sec=2701.;
        assert!(s.local_celestial_event().is_none());
        s.apply_server_sync(&parse_json(r#"{"server_unix":5000,"active_event":null}"#).unwrap());
        assert!(s.celestial_event.is_none());
    }
}
