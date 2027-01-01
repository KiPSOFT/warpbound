pub const DURATION: f64 = 6.4;
pub const PARK_DURATION:f64=4.5;
pub const DEPART_DURATION:f64=8.0;

pub fn progress(start: Option<f64>, now: f64) -> f64 {
    start.map_or(1., |start| ((now - start) / DURATION).clamp(0., 1.))
}
