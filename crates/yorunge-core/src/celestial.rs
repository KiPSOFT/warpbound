// Temporary and cosmetic, server-selected sky observations. The same event
// uses the server's clock on both guest and authenticated clients.
use crate::{json::Json, math::Vec3, universe::BodyKind, Simulation};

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
    pub fn comet_observation_geometry(&self) -> Option<(Vec3, Vec3)> {
        let (kind, phase, _) = self.local_celestial_event()?;
        if kind != CelestialKind::CometPassage { return None; }
        let system = self.universe.system(&self.pilot.system_id)?;
        let star = system.bodies.iter().find(|b| b.kind == BodyKind::Star)?;
        let seed = system.id.bytes().fold(2166136261u32,|h,b|(h^u32::from(b)).wrapping_mul(16777619));
        let angle = (seed%4096) as f64/4096.*std::f64::consts::TAU + (phase-0.5)*1.4;
        let away = Vec3::new(angle.sin(),0.12,angle.cos()).norm();
        Some((star.pos.add(away.scale(68000.)),away))
    }
    // Pure observation bearing: never stored as a mineable/navigation body,
    // never accepted by targeting or combat. The sky and HUD share geometry.
    pub fn celestial_observation_point(&self) -> Option<(CelestialKind, Vec3)> {
        let (kind, _, _) = self.local_celestial_event()?;
        let system = self.universe.system(&self.pilot.system_id)?;
        let point=match kind {
            CelestialKind::CometPassage=>self.comet_observation_geometry()?.0,
            CelestialKind::SolarFlareDisplay=>system.bodies.iter().find(|b|b.kind==BodyKind::Star)?.pos,
            CelestialKind::MeteorOutburst=>{
                let seed=system.id.bytes().fold(2166136261u32,|h,b|(h^u32::from(b)).wrapping_mul(16777619));
                let f=(seed%4096) as f64;
                self.pilot.pos.add(Vec3::new(f.sin(),0.37,f.cos()).norm().scale(95000.))
            }
        };
        Some((kind,point))
    }
    // Active anywhere in the galaxy, for discovery/status UI. Rendering still
    // uses local_celestial_event and never shows another system’s event.
    pub fn celestial_observation_status(&self) -> Option<(CelestialKind, &str, f64)> {
        let e = self.celestial_event.as_ref()?;
        let now = e.server_time + (self.time_sec-e.local_time).max(0.);
        (now < e.expires).then_some((e.kind,e.system_id.as_str(), e.expires-now))
    }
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
        let (nucleus,away)=s.comet_observation_geometry().unwrap();
        assert_eq!(s.celestial_observation_point().unwrap().1,nucleus);
        assert!((away.len()-1.).abs()<1e-10);
        s.time_sec=100.;
        assert_eq!(s.local_celestial_event().unwrap().2,1000.);
        s.pilot.system_id="kusak".into();
        assert!(s.local_celestial_event().is_none());
        assert_eq!(s.celestial_observation_status(),Some((CelestialKind::CometPassage,"merkez",2600.)));
        assert!(s.celestial_observation_point().is_none());
        s.pilot.system_id="merkez".into();
        s.time_sec=2701.;
        assert!(s.local_celestial_event().is_none());
        assert!(s.celestial_observation_status().is_none());
        s.apply_server_sync(&parse_json(r#"{"server_unix":5000,"active_event":null}"#).unwrap());
        assert!(s.celestial_event.is_none());
    }
    #[test]
    fn independent_observation_is_authoritative_and_future_slot_never_renders() {
        let mut s=Simulation::new();
        let payload=r#"{"server_unix":2000,"active_event":{"started_unix":1000,"expires_unix":4600,"sky_event":{"system_id":"merkez","kind":"solar_flare_display"}},"sky_observation":{"started_unix":2000,"expires_unix":5600,"sky_event":{"system_id":"merkez","kind":"meteor_outburst"}}}"#;
        s.apply_server_sync(&parse_json(payload).unwrap());
        assert_eq!(s.local_celestial_event(),Some((CelestialKind::MeteorOutburst,0.,0.)));
        let future=payload.replace("\"server_unix\":2000","\"server_unix\":1990");
        s.apply_server_sync(&parse_json(&future).unwrap());
        assert!(s.local_celestial_event().is_none());
        assert!(s.celestial_observation_status().is_none());
    }
}
