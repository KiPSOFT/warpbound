//! Render-only, bounded ship breakup. In vacuum fragments coast outwards;
//! luminous gas is brief and irregular, not a spherical atmospheric fireball.
use yorunge_core::{
    math::{Basis, Vec3},
    Simulation,
};

const SIGNAL_SEC: f64 = 0.85; // Existing core combat event lifetime, unchanged.
const LIFE: f64 = 2.55;
const MAX_BLASTS: usize = 3;

#[derive(Clone, Copy)]
struct Blast {
    pos: Vec3,
    start: f64,
    scale: f64,
    drift: Vec3,
    seed: u64,
}

#[derive(Default)]
pub(super) struct History {
    system: String,
    pilot: String,
    last_time: f64,
    last_signal: Option<(Vec3, f64)>,
    active: Vec<Blast>,
}

// Already used by the depth-tested additive/alpha pipelines.
pub(super) type Light = (Vec3, f64, f64, f64, Vec3, Vec3, Vec3);
pub(super) type Puff = (f64, Vec3, f64, f64, Vec3);

pub(super) struct Fragment {
    pub pos: Vec3,
    pub radius: f64,
    pub axes: [Vec3; 3],
}

#[derive(Default)]
pub(super) struct Frame {
    pub fragments: Vec<Fragment>,
    pub smoke: Vec<Puff>,
    pub light: Vec<Light>,
}

fn finite(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

fn hash(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn rand(seed: u64, n: u64) -> f64 {
    (hash(seed.wrapping_add(n.wrapping_mul(0x9e3779b97f4a7c15))) >> 11) as f64
        * (1. / (1u64 << 53) as f64)
}
fn direction(seed: u64, n: u64) -> Vec3 {
    let az = rand(seed, n) * std::f64::consts::TAU;
    let y = 2. * rand(seed, n + 1) - 1.;
    let r = (1. - y * y).sqrt();
    Vec3::new(az.cos() * r, y, az.sin() * r)
}

impl History {
    pub(super) fn update(&mut self, sim: &Simulation, eye: Vec3) -> Frame {
        let p = &sim.pilot;
        let now = sim.time_sec;
        // Do not carry a blast into another galaxy system, pilot session,
        // or a docked hangar. Keep the last signal across a system switch
        // so a still-decaying event cannot be mistaken for a second blast.
        if now + 0.001 < self.last_time || self.pilot != p.pilot_name {
            self.active.clear();
            self.last_signal = None;
            self.pilot.clone_from(&p.pilot_name);
        }
        if self.system != p.system_id {
            self.active.clear();
            self.system.clone_from(&p.system_id);
        }
        self.last_time = now;
        let flying = p.docked_station_id.is_none();
        if !flying {
            self.active.clear();
        }
        self.active.retain(|b| now - b.start < LIFE);
        if let Some(pos) = p.explosion_pos.filter(|v| finite(*v)) {
            if p.explosion_timer > 0. && p.explosion_timer.is_finite() {
                // Infer the same absolute start on every frame. No wall clock,
                // random allocation, replay, extra damage or combat timing.
                let start = now - (SIGNAL_SEC - p.explosion_timer.clamp(0., SIGNAL_SEC));
                let new_signal = self
                    .last_signal
                    .is_none_or(|(prev, t)| prev.dist(pos) > 0.01 || (start - t).abs() > 0.004);
                if new_signal {
                    self.last_signal = Some((pos, start));
                    if flying {
                        let raider = sim.raiders.iter().find(|r| {
                            r.system_id == p.system_id
                                && r.respawn_timer > 0.
                                && r.pos.dist(pos) < 0.1
                        });
                        let scale = raider.map_or(24., |r| 26. / r.loadout.class.speed());
                        let drift = raider.map_or(Vec3::ZERO, |r| r.dir.scale(scale * 0.88));
                        let seed = hash(
                            pos.x.to_bits()
                                ^ pos.y.to_bits().rotate_left(19)
                                ^ pos.z.to_bits().rotate_left(41)
                                ^ start.to_bits(),
                        );
                        if self.active.len() == MAX_BLASTS {
                            self.active.remove(0);
                        }
                        self.active.push(Blast {
                            pos,
                            start,
                            scale,
                            drift,
                            seed,
                        });
                    }
                }
            }
        }
        let mut frame = Frame::default();
        if flying {
            for b in &self.active {
                if b.pos.dist(eye) < 15000. {
                    b.emit(now, eye, &mut frame);
                }
            }
        }
        frame
    }
}

impl Blast {
    fn emit(&self, now: f64, eye: Vec3, frame: &mut Frame) {
        let age = (now - self.start).max(0.);
        if age >= LIFE {
            return;
        }
        let s = self.scale;
        let seed = self.seed;
        let center = self.pos.add(self.drift.scale(age));
        let zero = Vec3::ZERO;
        // Flash burns out quickly; the long-lived effect is ejecta and
        // cooling hull fragments, not a giant circular HUD glow.
        if age < 0.29 {
            let t = age / 0.29;
            let flash = (1. - t).powf(2.7);
            let radius = (s * (2.1 + 1.4 * t)).min(center.dist(eye).max(10.) * 0.54);
            frame.light.push((
                center,
                radius,
                rand(seed, 1) * 6.28,
                7.,
                Vec3::new(1., 0.68, 0.39),
                zero,
                Vec3::new(flash, t, 0.),
            ));
        }
        // Several uneven clouds overlap but have their own world positions,
        // size, cooling curve, lifetime and seed. Staggered ignition avoids
        // an overly round glow, while expanding ejecta coast into vacuum.
        for i in 0..9u64 {
            let n = 20 + 12 * i;
            let lag = rand(seed, n) * 0.15;
            let life = 0.9 + 0.68 * rand(seed, n + 1);
            let t = (age - lag) / life;
            if !(0. ..1.).contains(&t) {
                continue;
            }
            let d = direction(seed, n + 2);
            let velocity = s * (0.7 + rand(seed, n + 4) * 2.9);
            let pos = center.add(d.scale(s * 0.21 + velocity * (age - lag)));
            let radius = (s * (0.46 + t * (1.1 + rand(seed, n + 5) * 0.95)))
                .min(pos.dist(eye).max(10.) * 0.48);
            let opacity =
                (t / 0.06).min(1.) * (1. - t).powf(1.9) * (0.70 + rand(seed, n + 6) * 0.48);
            let color = if i % 4 == 0 {
                Vec3::new(0.55, 0.76, 1.)
            } else {
                Vec3::new(1., 0.51 + rand(seed, n + 7) * 0.25, 0.24)
            };
            frame.light.push((
                pos,
                radius,
                rand(seed, n + 8) * 83.,
                6.,
                color,
                zero,
                Vec3::new(opacity, t, rand(seed, n + 9)),
            ));
        }
        // Only a faint, expanding dusty ejecta cloud remains after the
        // incandescent material cools. Reuse the sorted alpha blend path.
        for i in 0..5u64 {
            let n = 150 + i * 10;
            let t = (age - 0.13) / (LIFE - 0.13);
            if !(0. ..1.).contains(&t) {
                continue;
            }
            let pos = center
                .add(direction(seed, n).scale(s * (0.35 + t * (2.2 + rand(seed, n + 2) * 2.))));
            let radius = (s * (0.9 + 1.8 * t)).min(pos.dist(eye).max(10.) * 0.48);
            let opacity = (t / 0.10).min(1.) * (1. - t).powf(1.35) * 0.22;
            frame.smoke.push((
                pos.sub(eye).len_sq(),
                pos,
                radius,
                rand(seed, n + 3) * 83.,
                Vec3::new(opacity, t, 0.),
            ));
        }
        // Actual glowing shrapnel travels away from the origin at uneven
        // speeds. Trails are short 3D segments, not 2D lines across the HUD.
        for i in 0..18u64 {
            let n = 240 + i * 9;
            let life = 0.58 + 1.53 * rand(seed, n);
            if age >= life {
                continue;
            }
            let dir = direction(seed, n + 1);
            let speed = s * (2.1 + rand(seed, n + 3) * 7.4);
            let pos = |t: f64| {
                self.pos
                    .add(self.drift.scale(t))
                    .add(dir.scale(s * 0.14 + speed * t))
            };
            let head = pos(age);
            let tail = pos((age - 0.025 - 0.07 * rand(seed, n + 4)).max(0.));
            let seg = head.sub(tail);
            if seg.len() < 0.02 {
                continue;
            }
            let a = (1. - age / life).powf(1.25) * (0.62 + rand(seed, n + 5) * 0.54);
            let col = if i % 6 == 0 {
                Vec3::new(0.78, 0.89, 1.)
            } else {
                Vec3::new(1., 0.62, 0.23)
            };
            let width = s * (0.025 + rand(seed, n + 6) * 0.036);
            frame.light.push((
                tail,
                width,
                rand(seed, n + 7),
                2.,
                col,
                seg,
                Vec3::new(a, age / life, 0.),
            ));
        }
        // Heavier dark metal plates tumble in real depth; they survive
        // longer than the gas. Shrink only at the final dissipation frame
        // to avoid an obvious pop when the small cosmetic mesh expires.
        for i in 0..10u64 {
            let n = 460 + i * 11;
            let life = 1.65 + rand(seed, n) * 0.89;
            if age >= life {
                continue;
            }
            let dir = direction(seed, n + 1);
            let speed = s * (1.0 + rand(seed, n + 3) * 4.15);
            let pos = center.add(dir.scale(s * 0.35 + age * speed));
            let basis = Basis::from_forward(direction(seed, n + 4));
            let a = rand(seed, n + 6) * 6.28 + age * (1.7 + rand(seed, n + 7) * 5.2);
            let (sn, cs) = a.sin_cos();
            let right = basis.right.scale(cs).add(basis.up.scale(sn));
            let up = basis.up.scale(cs).sub(basis.right.scale(sn));
            let end_fade = ((life - age) / 0.23).min(1.);
            frame.fragments.push(Fragment {
                pos,
                radius: s * (0.13 + rand(seed, n + 8) * 0.24) * end_fade,
                axes: [right, up, basis.forward],
            });
        }
    }
}

/// An original torn armor plate mesh, a thin uneven prism with hard cut
/// faces. Existing ship material and vertex layout, no texture allocation.
pub(super) fn fragment_mesh() -> Vec<u8> {
    let positions = [
        Vec3::new(-1., -0.12, -0.45),
        Vec3::new(0.62, -0.10, -0.72),
        Vec3::new(0.92, -0.10, 0.34),
        Vec3::new(-0.22, -0.11, 0.60),
        Vec3::new(-1., 0.13, -0.45),
        Vec3::new(0.62, 0.11, -0.72),
        Vec3::new(0.92, 0.17, 0.34),
        Vec3::new(-0.22, 0.08, 0.60),
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 6, 5],
        [4, 7, 6],
        [0, 4, 5],
        [0, 5, 1],
        [1, 5, 6],
        [1, 6, 2],
        [2, 6, 7],
        [2, 7, 3],
        [3, 7, 4],
        [3, 4, 0],
    ];
    let count = (faces.len() * 3) as u32;
    let mut bytes = count.to_le_bytes().to_vec();
    for (i, tri) in faces.iter().enumerate() {
        let [a, b, c] = tri.map(|j| positions[j]);
        let normal = b.sub(a).cross(c.sub(a)).norm();
        let color = if i < 4 {
            [0.25, 0.29, 0.32, 0.10]
        } else {
            [0.38, 0.23, 0.16, 0.08]
        };
        for p in [a, b, c] {
            for f in [
                p.x, p.y, p.z, normal.x, normal.y, normal.z, color[0], color[1], color[2], color[3],
            ] {
                bytes.extend_from_slice(&(f as f32).to_le_bytes());
            }
        }
    }
    for i in 0..count as u16 {
        bytes.extend_from_slice(&i.to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blast_tracks_one_event_and_retains_fragments_after_core_signal() {
        let mut sim = Simulation::new();
        let mut history = History::default();
        let pos = sim.pilot.pos.add(Vec3::new(0., 0., 900.));
        sim.pilot.explosion_pos = Some(pos);
        sim.pilot.explosion_timer = SIGNAL_SEC;
        let early = history.update(&sim, sim.pilot.pos);
        assert_eq!(history.active.len(), 1);
        assert!(early.light.iter().any(|v| v.3 == 7.));
        assert_eq!(early.fragments.len(), 10);
        sim.time_sec = 0.25;
        sim.pilot.explosion_timer = SIGNAL_SEC - 0.25;
        let fire = history.update(&sim, sim.pilot.pos);
        assert_eq!(history.active.len(), 1);
        assert!(fire.light.iter().any(|v| v.3 == 6.));
        assert!(fire.light.iter().any(|v| v.3 == 2.));
        assert!(!fire.smoke.is_empty());
        sim.time_sec = 1.10;
        sim.pilot.explosion_timer = 0.;
        sim.pilot.explosion_pos = None;
        let fading = history.update(&sim, sim.pilot.pos);
        assert!(!fading.light.iter().any(|v| v.3 == 7.));
        assert!(!fading.fragments.is_empty());
        assert!(fading.fragments[0].pos.dist(pos) > early.fragments[0].pos.dist(pos));
        sim.time_sec = LIFE + 0.01;
        assert!(history.update(&sim, sim.pilot.pos).fragments.is_empty());
    }

    #[test]
    fn bounded_events_do_not_leak_across_systems_or_berths() {
        let mut sim = Simulation::new();
        let mut history = History::default();
        for i in 0..7 {
            sim.time_sec = i as f64 * 0.18;
            sim.pilot.explosion_pos = Some(sim.pilot.pos.add(Vec3::new(3. * i as f64, 0., 450.)));
            sim.pilot.explosion_timer = SIGNAL_SEC;
            history.update(&sim, sim.pilot.pos);
        }
        assert_eq!(history.active.len(), MAX_BLASTS);
        sim.pilot.system_id = "kusak".into();
        assert!(history.update(&sim, sim.pilot.pos).fragments.is_empty());
        sim.time_sec += 0.15;
        sim.pilot.explosion_timer = SIGNAL_SEC;
        sim.pilot.explosion_pos = Some(sim.pilot.pos.add(Vec3::new(1., 1., 120.)));
        assert!(!history.update(&sim, sim.pilot.pos).fragments.is_empty());
        sim.pilot.docked_station_id = Some("dummy".into());
        assert!(history.update(&sim, sim.pilot.pos).fragments.is_empty());
        sim.pilot.docked_station_id = None;
        assert!(history.update(&sim, sim.pilot.pos).fragments.is_empty());
    }

    #[test]
    fn fragment_uses_existing_mesh_format() {
        let bytes = fragment_mesh();
        let verts = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        assert_eq!(verts, 36);
        assert_eq!(bytes.len(), 4 + verts * 40 + verts * 2);
        assert!(bytes[4 + verts * 40..]
            .chunks_exact(2)
            .all(|i| u16::from_le_bytes(i.try_into().unwrap()) < verts as u16));
    }
}
