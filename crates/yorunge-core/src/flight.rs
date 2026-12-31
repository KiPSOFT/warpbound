use crate::math::{Basis, Vec3};
use crate::ships::ShipConfig;
use crate::universe::Universe;

#[derive(Clone, Copy, Debug, Default)]
pub struct FlightInput {
    pub thrust_fwd: f64,   // -1..1 (ArrowDown / ArrowUp)
    pub strafe_right: f64, // -1..1 (ArrowLeft / ArrowRight)
    pub yaw_input: f64,    // -1..1 (mouse horizontal)
    pub pitch_input: f64,  // -1..1 (mouse vertical)
    pub roll_input: f64,   // -1..1 (optional Q/E)
    pub boost: bool,       // Shift: NMS-style Impulse Boost
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightStatus {
    FreeFlight,
    Autopilot,
    WarpCharging,
    WarpTransit,
    WarpArrival,
    Docking,
    Docked,
}

impl FlightStatus {
    pub fn label_tr(self) -> &'static str {
        match self {
            FlightStatus::FreeFlight => "SERBEST UÇUŞ",
            FlightStatus::Autopilot => "OTOPİLOT",
            FlightStatus::WarpCharging => "WARP HAZIRLIĞI",
            FlightStatus::WarpTransit => "WARP SIÇRAMASI",
            FlightStatus::WarpArrival => "WARP VARIŞI",
            FlightStatus::Docking => "YANAŞMA",
            FlightStatus::Docked => "LİMANDA",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            FlightStatus::FreeFlight => "free_flight",
            FlightStatus::Autopilot => "autopilot",
            FlightStatus::WarpCharging => "warp_charging",
            FlightStatus::WarpTransit => "warp_transit",
            FlightStatus::WarpArrival => "warp_arrival",
            FlightStatus::Docking => "docking",
            FlightStatus::Docked => "docked",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutopilotStage {
    Aligning,
    WarpCharging,
    WarpTransit,
    WarpArrival,
    Cruising,
    Docking,
}

#[derive(Clone, Debug)]
pub struct AutopilotState {
    pub target_system_id: String,
    pub target_station_id: Option<String>,
    pub target_body_id: Option<String>,
    pub target_name: String,
    pub remaining_hops: Vec<String>,
    pub stage: AutopilotStage,
    pub stage_timer: f64,
    pub stage_duration: f64,
    pub total_eta_sec: f64,
    pub fuel_cost: f64,
    pub fuel_paid: bool,
    pub warp_distance_ly: f64,
    pub turbo: bool,
    pub server_track: Option<ServerFlightTrack>,
}

/// Playback of the Worker route. Local guest flight keeps its separate physics.
#[derive(Clone, Debug)]
pub struct ServerFlightTrack {
    pub id: String,
    pub points: Vec<Vec3>,
    pub length: f64,
    pub playhead: f64,
    pub server_clock: f64,
    pub duration: f64,
    pub station: bool,
    pub dock_seconds: f64,
    pub warp: bool,
    pub offset: Vec3,
}

impl ServerFlightTrack {
    pub fn parse(value: &crate::json::Json) -> Option<Self> {
        let id = value.get("id")?.as_str()?.to_string();
        let elapsed = value.get("elapsed")?.as_f64()?;
        let duration = value.get("duration")?.as_f64()?;
        let source = value.get("points")?.as_arr()?;
        if !elapsed.is_finite() || !duration.is_finite() || duration <= 0.0 || source.len() > 256 {
            return None;
        }
        let mut points = Vec::with_capacity(source.len());
        for raw in source {
            let p = raw.as_arr()?;
            if p.len() != 3 { return None; }
            let [x,y,z] = [p[0].as_f64()?,p[1].as_f64()?,p[2].as_f64()?];
            if ![x,y,z].iter().all(|n| n.is_finite()) { return None; }
            points.push(Vec3::new(x,y,z));
        }
        let length = points.windows(2).map(|p| p[0].dist(p[1])).sum();
        Some(Self {
            id, points, length, playhead:elapsed, server_clock:elapsed, duration,
            station:value.get("station").and_then(|v| v.as_bool()).unwrap_or(false),
            dock_seconds:value.get("dock_seconds").and_then(|v| v.as_f64()).filter(|v| v.is_finite()).unwrap_or(0.).clamp(0.,duration),
            warp:value.get("warp").and_then(|v| v.as_bool()).unwrap_or(false),
            offset:Vec3::ZERO,
        })
    }

    pub fn point_at(&self, elapsed: f64) -> Option<Vec3> {
        let mut points = self.points.as_slice();
        let mut duration = self.duration;
        let mut length = self.length;
        if self.dock_seconds > 0. && points.len() >= 2 {
            let start = self.duration - self.dock_seconds;
            let a = points[points.len()-2];
            let b = points[points.len()-1];
            if elapsed >= start {
                let t = ((elapsed-start)/self.dock_seconds).clamp(0.,1.);
                return Some(a.lerp(b, 1. - (1.-t).powf(1.6)));
            }
            length -= a.dist(b);
            duration = start.max(0.001);
            points = &points[..points.len()-1];
        }
        let mut left = (elapsed / duration).clamp(0.0,1.0) * length;
        for pair in points.windows(2) {
            let segment = pair[0].dist(pair[1]);
            if segment > 1e-6 && left <= segment {
                return Some(pair[0].lerp(pair[1],left/segment));
            }
            left -= segment;
        }
        points.last().copied()
    }
}

#[derive(Clone, Debug)]
pub struct RoutePreview {
    pub target_system_id: String,
    pub target_station_id: Option<String>,
    pub target_body_id: Option<String>,
    pub target_name: String,
    pub hops: Vec<String>,
    pub is_warp: bool,
    pub distance_ly: f64,
    pub distance_m: f64,
    pub estimated_sec: f64,
    pub fuel_cost: f64,
    pub can_start: bool,
    pub error: Option<String>,
    pub low_fuel_warning: Option<String>,
}

pub fn preview_route(
    universe: &Universe,
    current_system_id: &str,
    current_pos: Vec3,
    ship: &ShipConfig,
    current_fuel: f64,
    target_system_id: &str,
    target_station_id: Option<&str>,
    target_body_id: Option<&str>,
) -> RoutePreview {
    let spec = ship.spec();
    let is_warp = target_system_id != current_system_id;

    let (target_name, target_pos) = if let Some(st_id) = target_station_id {
        if let Some((_sys, st)) = universe.find_station(st_id) {
            (st.name.clone(), st.pos)
        } else {
            return RoutePreview {
                target_system_id: target_system_id.into(),
                target_station_id: target_station_id.map(str::to_string),
                target_body_id: target_body_id.map(str::to_string),
                target_name: "Bilinmeyen İstasyon".into(),
                hops: Vec::new(),
                is_warp,
                distance_ly: 0.0,
                distance_m: 0.0,
                estimated_sec: 0.0,
                fuel_cost: 0.0,
                can_start: false,
                error: Some("Hedef istasyon bulunamadı.".into()),
                low_fuel_warning: None,
            };
        }
    } else if let Some(b_id) = target_body_id {
        if let Some((_sys, b)) = universe.find_body(b_id) {
            (b.name.clone(), b.pos)
        } else {
            return RoutePreview {
                target_system_id: target_system_id.into(),
                target_station_id: None,
                target_body_id: target_body_id.map(str::to_string),
                target_name: "Bilinmeyen Cisim".into(),
                hops: Vec::new(),
                is_warp,
                distance_ly: 0.0,
                distance_m: 0.0,
                estimated_sec: 0.0,
                fuel_cost: 0.0,
                can_start: false,
                error: Some("Hedef gök cismi bulunamadı.".into()),
                low_fuel_warning: None,
            };
        }
    } else if let Some(sys) = universe.system(target_system_id) {
        let pos = sys
            .stations
            .first()
            .map(|s| s.pos)
            .unwrap_or(Vec3::new(0.0, 0.0, 2200.0));
        (sys.name.clone(), pos)
    } else {
        return RoutePreview {
            target_system_id: target_system_id.into(),
            target_station_id: None,
            target_body_id: None,
            target_name: "Bilinmeyen Sistem".into(),
            hops: Vec::new(),
            is_warp,
            distance_ly: 0.0,
            distance_m: 0.0,
            estimated_sec: 0.0,
            fuel_cost: 0.0,
            can_start: false,
            error: Some("Hedef sistem bulunamadı.".into()),
            low_fuel_warning: None,
        };
    };

    let mut error = None;
    let mut distance_ly = 0.0;
    let mut fuel_cost = 0.0;
    let mut est_sec = 0.0;
    let mut hops = Vec::new();
    let distance_m;

    if is_warp {
        match universe.find_warp_route(current_system_id, target_system_id, ship.warp_range()) {
            Ok((route_hops, ly)) => {
                let hop_count = route_hops.len().max(1) as f64;
                hops = route_hops;
                distance_ly = ly;
                let warp_fuel = ly * spec.fuel_burn_rate;
                let approach_dist = 1900.0;
                distance_m = approach_dist;
                let cruise_fuel = (approach_dist / 1000.0) * 0.9;
                fuel_cost = (warp_fuel + cruise_fuel).ceil();
                // Per hop: Align (1.4s) + Charge (3.0s) + Transit (3.4s) + Arrival (1.6s)
                let cruise_sec = approach_dist / (spec.max_speed * 0.95);
                let dock_sec = if target_station_id.is_some() { 2.2 } else { 0.0 };
                est_sec = hop_count * (1.4 + 3.0 + 3.4 + 1.6) + cruise_sec + dock_sec;
            }
            Err(msg) => {
                distance_m = 0.0;
                error = Some(msg);
            }
        }
    } else {
        distance_m = current_pos.dist(target_pos);
        let cruise_speed = spec.max_speed * 1.15;
        let cruise_sec = (distance_m / cruise_speed).max(1.0);
        let dock_sec = if target_station_id.is_some() { 2.2 } else { 0.0 };
        est_sec = 1.2 + cruise_sec + dock_sec;
        fuel_cost = ((distance_m / 1000.0) * 0.85).max(1.0).ceil();
    }

    let mut low_fuel_warning = None;
    if error.is_none() {
        if current_fuel <= 0.5 {
            error = Some("Yakıt tükendi! Otopilot başlatılamaz. Acil ikmal çağırın.".into());
        } else if current_fuel + 1e-6 < fuel_cost {
            low_fuel_warning = Some(format!(
                "Uyarı: Yakıt bu rota için yetersiz ({:.0} gerekli, mevcut {:.0})! Yakıt bitince otopilot otomatik duracak.",
                fuel_cost, current_fuel
            ));
        }
    }

    RoutePreview {
        target_system_id: target_system_id.into(),
        target_station_id: target_station_id.map(str::to_string),
        target_body_id: target_body_id.map(str::to_string),
        target_name,
        hops,
        is_warp,
        distance_ly,
        distance_m,
        estimated_sec: est_sec,
        fuel_cost,
        can_start: error.is_none(),
        error,
        low_fuel_warning,
    }
}

/// Apply No Man's Sky-inspired fluid, agile flight physics with smooth banking & impulse boost.
pub fn step_free_flight(
    pos: &mut Vec3,
    vel: &mut Vec3,
    basis: &mut Basis,
    fuel: &mut f64,
    ship: &ShipConfig,
    input: FlightInput,
    dt: f64,
) {
    let spec = ship.spec();

    // Responsive mouse orientation with dynamic banking into turns (NMS feel!)
    if input.yaw_input.abs() > 1e-4 {
        basis.yaw(input.yaw_input * spec.turn_rate * 1.25 * dt);
        // Subtle natural bank into turn
        basis.roll(input.yaw_input * 0.35 * dt);
    }
    if input.pitch_input.abs() > 1e-4 {
        basis.pitch(input.pitch_input * spec.turn_rate * 1.25 * dt);
    }
    if input.roll_input.abs() > 1e-4 {
        basis.roll(input.roll_input * spec.turn_rate * 1.15 * dt);
    }

    // Smooth auto-horizon leveling when not rolling (arcade-friendly NMS feel)
    if input.roll_input.abs() < 1e-4 && basis.forward.y.abs() < 0.90 {
        let world_up_local = basis.world_to_local(Vec3::new(0.0, 1.0, 0.0));
        let roll_err = world_up_local.x.atan2(world_up_local.y);
        let level_strength = if input.yaw_input.abs() < 0.05 { 1.35 } else { 0.45 };
        basis.roll((roll_err * level_strength * dt).clamp(-1.1 * dt, 1.1 * dt));
    }

    let boosting = input.boost && input.thrust_fwd > 0.1 && *fuel > 0.1;
    let boost_mult = if boosting { 2.05 } else { 1.0 };

    let has_thrust = input.thrust_fwd.abs() > 1e-3 || input.strafe_right.abs() > 1e-3;
    if has_thrust && *fuel > 0.01 {
        // Snappier acceleration & vector alignment toward nose (NMS fluid flight)
        let fwd_accel = basis.forward.scale(input.thrust_fwd * spec.accel * 1.38 * boost_mult);
        let strafe_accel = basis.right.scale(input.strafe_right * spec.strafe_accel * 1.32);
        *vel = vel.add(fwd_accel.add(strafe_accel).scale(dt));

        // Gently curve existing velocity toward nose when thrusting forward (arcade smoothness)
        if input.thrust_fwd > 0.1 && input.strafe_right.abs() < 0.1 {
            let spd = vel.len();
            let desired = basis.forward.scale(spd);
            *vel = vel.lerp(desired, (dt * 3.8).min(1.0));
        }

        let effort = input.thrust_fwd.abs() * (if boosting { 1.8 } else { 1.0 }) + input.strafe_right.abs() * 0.65;
        *fuel = (*fuel - effort * 0.13 * dt).max(0.0);
    }

    // Smooth gradual damping when keys are released
    let damping = if has_thrust { 0.65 } else { 1.75 };
    let decay = (-damping * dt).exp();
    *vel = vel.scale(decay);

    let max_spd = spec.max_speed * boost_mult;
    let speed = vel.len();
    if speed > max_spd {
        *vel = vel.scale(max_spd / speed);
    }
    if !has_thrust && speed < 0.4 {
        *vel = Vec3::ZERO;
    }

    *pos = pos.add(vel.scale(dt));
}

#[cfg(test)]
mod manual_flight_tests {
    use super::*;
    use crate::ships::ShipClass;

    #[test]
    fn lateral_circling_has_no_position_or_orientation_jump() {
        for &class in ShipClass::all() {
            for side in [-1., 1.] {
                let ship = ShipConfig {
                    class,
                    ..Default::default()
                };
                let mut pos = Vec3::ZERO;
                let mut vel = Vec3::ZERO;
                let mut basis = Basis::identity();
                let mut fuel = ship.max_fuel();
                let mut rotated = 0.;
                for tick in 0..1800 {
                    // Different refresh rates, including dropped frames.
                    let dt = [1. / 120., 1. / 60., 1. / 30.][tick % 3];
                    let previous_pos = pos;
                    let previous_basis = basis;
                    step_free_flight(
                        &mut pos,
                        &mut vel,
                        &mut basis,
                        &mut fuel,
                        &ship,
                        FlightInput {
                            strafe_right: side,
                            yaw_input: side * 0.72,
                            ..Default::default()
                        },
                        dt,
                    );
                    let angle = previous_basis.forward.dot(basis.forward).clamp(-1., 1.).acos();
                    rotated += angle;
                    assert!(angle <= ship.spec().turn_rate * 1.25 * dt + 1e-8);
                    assert!(pos.dist(previous_pos) <= ship.spec().max_speed * dt + 1e-8);
                    assert!(basis.forward.dot(basis.right).abs() < 1e-10);
                    assert!(basis.forward.dot(basis.up).abs() < 1e-10);
                }
                assert!(rotated > std::f64::consts::TAU);
            }
        }
    }
}
