use super::Vec3;
use std::f64::consts::PI;

pub(super) struct Pose {
    pub pos: Vec3,
    pub forward: Vec3,
    pub feet: [Vec3; 2],
    pub body: Vec3,
    pub angles: Vec3,
}

// Authored shuttlebay catwalks are physically separate from the flight deck:
// y=3.795 vs -8.0, |x|=15.85..20.75, z=-0.5..52.5. Keep crews in
// nonoverlapping patrol sections between the existing structural braces.
pub(super) const GALLERY_FLOOR: f64 = 3.795;
pub(super) fn gallery_routes() -> [(Vec3, Vec3, f64, f64, f64); 8] {
    let route = |side: f64, a: f64, b: f64, speed, phase, pause| (
        Vec3::new(side * 17.2, GALLERY_FLOOR, a),
        Vec3::new(side * 17.2, GALLERY_FLOOR, b),
        speed, phase, pause,
    );
    [
        route(-1., 1.6, 6.9, 1.35, 0.0, 2.4),
        route( 1., 6.9, 1.6, 1.40, 3.1, 2.2),
        route(-1., 11.6, 20.4, 1.25, 1.4, 3.0),
        route( 1., 20.4, 11.6, 1.30, 5.2, 2.6),
        route(-1., 25.5, 34.6, 1.20, 2.3, 2.8),
        route( 1., 34.6, 25.5, 1.18, 6.7, 2.5),
        route(-1., 40.0, 48.4, 1.35, 0.8, 3.2),
        route( 1., 48.4, 40.0, 1.40, 4.5, 3.0),
    ]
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


#[test]
fn personnel_stay_on_real_guarded_gallery_floor() {
    // Recover the actual walkable horizontal faces from the authored mesh;
    // test both soles for continuous support, not only the route endpoints.
    let mesh = include_bytes!("../../assets/shuttlebay.mesh");
    let n = u32::from_le_bytes(mesh[..4].try_into().unwrap()) as usize;
    let (vertices, indices) = mesh[4..].split_at(n*40);
    let verts: Vec<_> = vertices.chunks_exact(40).map(|v| {
        let c = |i| f32::from_le_bytes(v[i..i+4].try_into().unwrap()) as f64;
        (Vec3::new(c(0), c(4), c(8)), c(16))
    }).collect();
    let floor: Vec<_> = indices.chunks_exact(6).filter_map(|i| {
        let index = |j| u16::from_le_bytes(i[j..j+2].try_into().unwrap()) as usize;
        let tri = [verts[index(0)], verts[index(2)], verts[index(4)]];
        tri.iter().all(|(p, normal)| (p.y-GALLERY_FLOOR).abs() < 0.01 && *normal > 0.95)
            .then_some(tri.map(|(p, _)| p))
    }).collect();
    assert!(!floor.is_empty());
    let on_floor = |p: Vec3| floor.iter().any(|[a,b,c]| {
        let cross = |a: Vec3, b: Vec3| (b.x-a.x)*(p.z-a.z)-(b.z-a.z)*(p.x-a.x);
        let v = [cross(*a,*b),cross(*b,*c),cross(*c,*a)];
        v.iter().all(|&x| x >= -1e-7) || v.iter().all(|&x| x <= 1e-7)
    });
    let routes = gallery_routes();
    for (a, b, speed, phase, pause) in routes {
        assert_eq!(a.y, GALLERY_FLOOR);
        assert_eq!(b.y, GALLERY_FLOOR);
        for i in 0..=720 {
            let pose = pose(a,b,speed,phase,pause,i as f64/6.);
            assert!(pose.pos.x.abs() > 16.5 && pose.pos.y > 3.7, "personnel on flight deck");
            for foot in pose.feet {
                let world = pose.pos.add(pose.forward.scale(foot.z))
                    .add(Vec3::new(pose.forward.z, 0., -pose.forward.x).scale(foot.x));
                assert!(on_floor(world), "unsupported foot: {world:?}");
            }
        }
    }
    // Routes on either side have nonoverlapping patrol ranges, including
    // shoulders and gait, so crew do not cross one another in a narrow lane.
    for (i, (a,b,..)) in routes.iter().enumerate() {
        for (c,d,..) in &routes[i+1..] {
            if a.x.signum() == c.x.signum() {
                assert!(a.z.min(b.z) > c.z.max(d.z) + 1.
                    || c.z.min(d.z) > a.z.max(b.z) + 1.);
            }
        }
    }
}
