//! Hangar-local staging; this shot never changes the authoritative pilot pose.
use super::{Basis, Vec3};

#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    /// Read the existing packed vertex positions once, at ship upload. No CPU
    /// mesh copy, GPU readback or per-frame vertex traversal.
    pub fn from_vertices(vertices: &[u8]) -> Self {
        let mut min = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut max = min.scale(-1.);
        for vertex in vertices.chunks_exact(40) {
            let coord = |i: usize| f32::from_le_bytes(vertex[i..i + 4].try_into().unwrap()) as f64;
            let (x, y, z) = (coord(0), coord(4), coord(8));
            min = Vec3::new(min.x.min(x), min.y.min(y), min.z.min(z));
            max = Vec3::new(max.x.max(x), max.y.max(y), max.z.max(z));
        }
        Self { min, max }
    }
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy)]
pub(super) struct Shot {
    pub ship: Vec3,
    pub axes: Basis,
    pub scale: f64,
    pub eye: Vec3,
    pub camera: Basis,
    // Floor decal parameters consumed by the existing bay shader (no extra pass).
    pub shadow_radius: f64,
    pub shadow: Vec3,
}

pub(super) fn camera(t: f64, aspect: f64) -> Basis {
    let approach = ease((t - 0.04) / 0.83);
    // Begin looking over the stern, then drift to a three-quarter angle. As
    // the viewport narrows, pull back *along* the runway, not through its wall.
    let aspect = aspect.max(0.1);
    let narrow = aspect.min(1.);
    Basis::from_forward(Vec3::new(
        (0.22 + 0.24 * approach) * narrow,
        -(0.27 + 0.08 * approach) * narrow,
        1.,
    ))
}

/// The central landing lane is clear in both authored hangars. The normal
/// bay has a tunnel and moving hatch at z=-44; the construction site doesn't.
pub(super) fn sample(
    bounds: Bounds,
    flight_scale: f64,
    t: f64,
    aspect: f64,
    building: bool,
) -> Shot {
    let t = t.clamp(0., 1.);
    let scale = flight_scale * 0.22; // same relative scale as the fleet in flight
    let floor = if building { -7.85 } else { -8.0 };
    let approach = ease((t - 0.04) / 0.83);
    let settle = ease((t - 0.47) / 0.45);
    let final_height = floor - bounds.min.y * scale + 0.04;
    let ship = Vec3::new(
        -1.15 * (1. - approach),
        final_height + (1.2 - final_height) * (1. - settle),
        (-76.) * (1. - approach) + 20. * approach,
    );

    // A slight flare while descending; fully level before contact.
    let mut axes = Basis::identity();
    axes.pitch(0.055 * (std::f64::consts::PI * settle).sin());
    let model_center = bounds.max.add(bounds.min).scale(0.5 * scale);
    let center = ship.add(axes.local_to_world(model_center));
    let half = bounds.max.sub(bounds.min).scale(0.5 * scale);

    let aspect = aspect.max(0.1);
    let camera = camera(t, aspect);
    let extent = |v: Vec3| {
        half.x * v.dot(axes.right).abs()
            + half.y * v.dot(axes.up).abs()
            + half.z * v.dot(axes.forward).abs()
    };
    let depth = extent(camera.forward);
    let distance = depth
        + (1.66 * extent(camera.right) / (0.68 * aspect))
            .max(1.66 * extent(camera.up) / 0.56)
            .max(3.5);
    Shot {
        ship,
        axes,
        scale,
        eye: center.sub(camera.forward.scale(distance)),
        camera,
        shadow_radius: (half.x * half.z).sqrt() * 1.27,
        shadow: Vec3::new(center.x, center.z, 0.68 * settle),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::player_ship_scale;
    use yorunge_core::ships::ShipClass;

    #[test]
    fn every_hull_fits_the_landing_lane_and_frame() {
        macro_rules! hulls {
            ($($id:literal),*) => { [$(($id, &include_bytes!(concat!("../../assets/", $id, ".mesh"))[..])),*] }
        }
        let assets = hulls!(
            "mekik",
            "madenci",
            "yuk_gemisi",
            "poyraz",
            "siper",
            "atlas",
            "kesif"
        );
        for &class in ShipClass::all() {
            let id = class.spec().id;
            let (_, bytes) = assets.iter().find(|(asset, _)| *asset == id).unwrap();
            let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
            let bounds = Bounds::from_vertices(&bytes[4..4 + n * 40]);
            for building in [false, true] {
                let floor = if building { -7.85 } else { -8.0 };
                for aspect in [0.41, 0.56, 1., 16. / 9., 2.39] {
                    let mut previous: Option<Shot> = None;
                    for frame in 0..=192 {
                        let shot = sample(
                            bounds,
                            player_ship_scale(id),
                            frame as f64 / 192.,
                            aspect,
                            building,
                        );
                        if let Some(prev) = previous {
                            assert!(
                                shot.ship.z >= prev.ship.z && shot.ship.dist(prev.ship) < 1.1,
                                "{id}: jump"
                            );
                            assert!(shot.eye.dist(prev.eye) < 1.4, "{id}: camera jump");
                        }
                        previous = Some(shot);
                        assert!(
                            shot.eye.x.abs() < 10. && shot.eye.y < 9. && shot.eye.y > floor,
                            "{id} aspect={aspect} frame={frame}: {:?}",
                            shot.eye
                        );
                        let mut keel = f64::INFINITY;
                        for x in [bounds.min.x, bounds.max.x] {
                            for y in [bounds.min.y, bounds.max.y] {
                                for z in [bounds.min.z, bounds.max.z] {
                                    let world = shot.ship.add(
                                        shot.axes
                                            .local_to_world(Vec3::new(x, y, z).scale(shot.scale)),
                                    );
                                    keel = keel.min(world.y);
                                    assert!(world.x.abs() < 7.5, "{id}: outside central lane");
                                    let view = shot.camera.world_to_local(world.sub(shot.eye));
                                    assert!(view.z > 2.5, "{id}: near clip");
                                    assert!(
                                        (1.66 * view.x / (aspect * view.z)).abs() <= 0.681,
                                        "{id}: horizontal clipping"
                                    );
                                    assert!(
                                        (1.66 * view.y / view.z).abs() <= 0.561,
                                        "{id}: vertical clipping"
                                    );
                                }
                            }
                        }
                        assert!(keel >= floor, "{id}: hull under deck");
                        if frame == 192 {
                            assert!(keel < floor + 0.05, "{id}: ship hovering above deck");
                        }
                    }
                }
            }
        }
    }
}
