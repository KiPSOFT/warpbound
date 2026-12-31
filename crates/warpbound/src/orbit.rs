use yorunge_core::{
    math::{Basis, Vec3},
    PilotState,
};
pub struct Orbit {
    yaw: f64,
    pitch: f64,
    distance: f64,
    pub bank: f64,
    last: Option<(f64, f64)>,
    dragging: bool,
}
impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.48,
            pitch: 0.24,
            distance: 36.,
            bank: 0.,
            last: None,
            dragging: false,
        }
    }
}
impl Orbit {
    pub fn button(&mut self, down: bool) {
        if down && !self.dragging {
            self.last = None;
        }
        self.dragging = down;
        if !down {
            self.last = None;
        }
    }
    pub fn touch_start(&mut self, x: f64, y: f64) {
        self.last = Some((x, y));
        self.dragging = true;
    }
    pub fn moved(&mut self, x: f64, y: f64) {
        if let Some((px, py)) = self.last.replace((x, y)) {
            if self.dragging {
                self.yaw += (x - px) * 0.0085;
                self.pitch = (self.pitch + (y - py) * 0.0065).clamp(-1.1, 1.15);
            }
        }
    }
    pub fn zoom(&mut self, delta: f64) {
        self.distance = (self.distance - delta * 0.04).clamp(20., 72.);
    }
    pub fn camera(&self, pilot: &PilotState) -> (Vec3, Basis) {
        let b = pilot.basis;
        // Keep an existing external view, but gently guide it behind the
        // hull for the narrow entrance rather than cutting to a new camera.
        let align = pilot.autopilot.as_ref().filter(|ap| ap.target_station_id.is_some()
            && ap.target_system_id==pilot.system_id).map_or(0.,|ap| {
            let terminal = ap.server_track.as_ref().map_or(5.,|track| track.dock_seconds.max(4.));
            let t = ((terminal+4.-ap.total_eta_sec)/4.).clamp(0.,1.);
            t*t*(3.-2.*t)
        });
        let yaw = (self.yaw+std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)-std::f64::consts::PI;
        let (sy, cy) = (yaw*(1.-align)).sin_cos();
        let (sp, cp) = (self.pitch*(1.-align)+0.08*align).sin_cos();
        let offset = b
            .right
            .scale(sy * cp)
            .add(b.up.scale(sp))
            .sub(b.forward.scale(cy * cp))
            .scale((self.distance*(1.-align)+30.*align) * 1.46);
        let forward = b.up.scale(2.4).sub(offset).norm();
        let right = b.up.cross(forward).norm();
        (
            pilot.pos.add(offset),
            Basis {
                right,
                up: forward.cross(right),
                forward,
            },
        )
    }
}
