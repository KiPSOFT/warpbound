pub const DURATION: f64 = 3.2;

pub fn progress(start: Option<f64>, now: f64) -> f64 {
    start.map_or(1., |start| ((now - start) / DURATION).clamp(0., 1.))
}
