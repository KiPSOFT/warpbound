use super::Vec3;
use std::f64::consts::PI;

pub(super) struct Pose {
    pub pos: Vec3,
    pub forward: Vec3,
    pub feet: [Vec3; 2],
    pub body: Vec3,
    pub angles: Vec3,
}

// Absolute progress of each ankle. One foot stays planted throughout each step.
fn step(u: f64, n: f64) -> [(f64, f64); 2] {
    let k = u.floor();
    let f = u - k;
    let mut feet = [(k.min(n), 0.); 2];
    let from = (k - 1.).max(0.);
    feet[k as usize % 2] = (
        from + ((k + 1.).min(n) - from) * f * f * (3. - 2. * f),
        (PI * f).sin().powi(2),
    );
    feet
}

pub(super) fn pose(a: Vec3, b: Vec3, speed: f64, phase: f64, pause: f64, time: f64) -> Pose {
    let dist = b.sub(a).len();
    let n = (dist / 0.66).round().max(2.);
    let stride = dist / n;
    let dt = stride / speed;
    let walk = (n + 1.) * dt;
    let half = walk + pause;
    let t = (time + phase).rem_euclid(2. * half);
    let (start, end) = if t < half { (a, b) } else { (b, a) };
    let dir = end.sub(start).norm();
    let t = t % half;
    let u = (t / dt).min(n + 1.);
    // Half steps accelerate from and decelerate to a two-foot stance.
    let d = stride
        * if u < 1. {
            0.5 * u * u
        } else if u > n {
            n - 0.5 * (n + 1. - u).powi(2)
        } else {
            u - 0.5
        };
    let turn = ((t - walk - (pause - 1.7)) / 1.7).clamp(0., 1.);
    let angle = PI * turn * turn * (3. - 2. * turn);
    let facing = dir.x.atan2(dir.z) + angle;
    let steps = step(u, n);
    let pivots = step(turn * 5., 4.);
    let yaw = pivots.map(|(k, _)| k * PI / 4. - angle);
    let feet = std::array::from_fn(|i| {
        let x = if i == 0 { -0.101 } else { 0.101 };
        Vec3::new(
            x * yaw[i].cos(),
            0.095 + 0.119 * steps[i].1 + 0.055 * pivots[i].1,
            steps[i].0 * stride - d - x * yaw[i].sin(),
        )
    });
    let swing = (steps[0].0 - steps[1].0).clamp(-1., 1.);
    // Lower the pelvis smoothly at double support, keeping the soles independent.
    let hip = 0.949 - 0.14 * stride.powi(2) * swing.powi(2);
    let idle = (PI * ((t - walk) / (pause - 1.25)).clamp(0., 1.))
        .sin()
        .powi(2);
    Pose {
        pos: start.add(dir.scale(d)),
        forward: Vec3::new(facing.sin(), 0., facing.cos()),
        feet,
        body: Vec3::new(hip, swing, idle),
        angles: Vec3::new(yaw[0], yaw[1], 0.018 * (steps[0].1 - steps[1].1)),
    }
}

#[test]
fn planted_feet_and_continuous_turns() {
    let sample = |t| pose(Vec3::ZERO, Vec3::new(0., 0., 6.6), 1.32, 0., 2.4, t);
    let mut prev = sample(0.);
    for i in 1..=15800 {
        let p = sample(i as f64 * 0.001);
        assert!((p.pos.sub(prev.pos)).len() < 0.002 && p.forward.sub(prev.forward).len() < 0.004);
        assert!(p.feet.iter().any(|f| (f.y - 0.095).abs() < 1e-8));
        for j in 0..2 {
            let world = |q: &Pose| {
                q.pos
                    .add(q.forward.scale(q.feet[j].z))
                    .add(Vec3::new(q.forward.z, 0., -q.forward.x).scale(q.feet[j].x))
            };
            let delta = world(&p).sub(world(&prev)).len();
            assert!(delta < 0.005);
            if p.feet[j].y == 0.095 && prev.feet[j].y == 0.095 {
                assert!(delta < 1e-8);
            }
        }
        prev = p;
    }
}
