//! Procedural structures for a station that is not yet operational.
//! Coordinates are normalized outside; the landing bay uses metres around the
//! existing docking camera. These meshes are cosmetic and never affect flight.
use super::{Mesh, Vec3};

const STEEL: [f32; 4] = [0.46, 0.52, 0.55, 0.0];
const FRAME: [f32; 4] = [0.37, 0.43, 0.47, 0.0];
const PANEL: [f32; 4] = [0.23, 0.28, 0.33, 0.0];
const WHITE: [f32; 4] = [0.62, 0.65, 0.63, 0.0];
const AMBER: [f32; 4] = [1.0, 0.49, 0.075, 0.0];
const STRIPE: [f32; 4] = [0.11, 0.12, 0.12, 0.0];
const BEACON: [f32; 4] = [1.0, 0.47, 0.06, 0.95];

#[derive(Default)]
struct Scaffold {
    vertices: Vec<u8>,
    indices: Vec<u16>,
}

impl Scaffold {
    fn cuboid(&mut self, center: Vec3, edges: [Vec3; 3], color: [f32; 4]) {
        for axis in 0..3 {
            let u = edges[(axis + 1) % 3];
            let v = edges[(axis + 2) % 3];
            for sign in [-1., 1.] {
                let face = edges[axis].scale(sign);
                let normal = face.norm();
                let u = u.scale(sign);
                let i = u16::try_from(self.vertices.len() / 40).unwrap();
                for (s, t) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                    let p = center.add(face).add(u.scale(s)).add(v.scale(t));
                    for f in [p.x, p.y, p.z, normal.x, normal.y, normal.z] {
                        self.vertices.extend_from_slice(&(f as f32).to_le_bytes());
                    }
                    for f in color {
                        self.vertices.extend_from_slice(&f.to_le_bytes());
                    }
                }
                self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
            }
        }
    }

    fn block(&mut self, x: f64, y: f64, z: f64, size: [f64; 3], color: [f32; 4]) {
        self.cuboid(
            Vec3::new(x, y, z),
            [
                Vec3::new(size[0] * 0.5, 0., 0.),
                Vec3::new(0., size[1] * 0.5, 0.),
                Vec3::new(0., 0., size[2] * 0.5),
            ],
            color,
        );
    }

    fn beam(&mut self, a: Vec3, b: Vec3, thickness: f64, color: [f32; 4]) {
        let d = b.sub(a);
        let z = d.norm();
        let reference = if z.y.abs() < 0.95 {
            Vec3::new(0., 1., 0.)
        } else {
            Vec3::new(1., 0., 0.)
        };
        let x = reference.cross(z).norm();
        self.cuboid(
            a.lerp(b, 0.5),
            [
                x.scale(thickness * 0.5),
                z.cross(x).scale(thickness * 0.5),
                d.scale(0.5),
            ],
            color,
        );
    }

    fn mesh(self, device: &wgpu::Device) -> Mesh {
        let mut bytes = ((self.vertices.len() / 40) as u32).to_le_bytes().to_vec();
        bytes.extend(self.vertices);
        for index in self.indices {
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        Mesh::new(device, &bytes)
    }
}

pub(super) fn station(device: &wgpu::Device) -> Mesh {
    let mut m = Scaffold::default();
    // A pressurised core and paired service pods are already installed.
    m.block(0., -0.15, 0., [0.72, 0.30, 1.0], PANEL);
    m.block(0., 0.025, -0.17, [0.34, 0.15, 0.50], WHITE);
    for x in [-0.44, 0.44] {
        m.block(x, -0.14, 0.26, [0.21, 0.23, 0.43], STEEL);
    }
    // Empty outboard modules expose the trusses instead of a solid finished hull.
    for x in [-0.91, 0.91] {
        for z in [-0.83, -0.29, 0.29, 0.83] {
            m.block(x, 0.02, z, [0.078, 0.69, 0.078], STEEL);
            m.block(x, 0.39, z, [0.10, 0.08, 0.10], BEACON);
        }
        for y in [-0.32, 0.31] {
            m.block(x, y, 0., [0.075, 0.075, 1.74], FRAME);
        }
        for (a, b) in [(-0.83, -0.29), (-0.29, 0.29), (0.29, 0.83)] {
            m.beam(Vec3::new(x, -0.31, a), Vec3::new(x, 0.32, b), 0.045, AMBER);
            m.beam(Vec3::new(x, 0.32, a), Vec3::new(x, -0.31, b), 0.032, FRAME);
        }
    }
    for z in [-0.83, 0., 0.83] {
        m.block(0., -0.32, z, [1.9, 0.082, 0.082], STEEL);
        m.block(0., 0.31, z, [1.9, 0.082, 0.082], STEEL);
    }
    for z in [-0.83, 0.83] {
        for i in -5..=5 {
            m.block(
                f64::from(i) * 0.15,
                0.31,
                z,
                [0.095, 0.094, 0.092],
                if i % 2 == 0 { AMBER } else { STRIPE },
            );
        }
        m.block(0., 0.14, z, [0.52, 0.065, 0.08], BEACON);
    }
    m.mesh(device)
}

pub(super) fn hangar(device: &wgpu::Device) -> Mesh {
    let mut m = Scaffold::default();
    // Only the central cargo lane is plated. The outboard pads are still open
    // scaffold, with staged panels and supply pallets rather than parked ships.
    for i in -7..=8 {
        let z = f64::from(i) * 6.;
        m.block(0., -8.1, z, [15.4, 0.8, 5.8], PANEL);
        for side in [-1., 1.] {
            let x = side * 7.7;
            m.block(x, -7.64, z, [0.44, 0.11, 5.95], AMBER);
            for mark in 0..3 {
                m.block(
                    x,
                    -7.57,
                    z - 2. + f64::from(mark) * 2.,
                    [0.48, 0.08, 0.75],
                    STRIPE,
                );
            }
            m.block(side * 13., -8.4, z, [10.8, 0.75, 0.60], FRAME);
            m.block(side * 18., -7.2, z, [0.35, 2.8, 0.46], STEEL);
        }
    }
    for side in [-1., 1.] {
        m.block(side * 17.7, -8.35, 3., [0.64, 0.78, 94.], STEEL);
        m.block(side * 17.7, 7.8, 3., [0.74, 0.75, 94.], FRAME);
        m.block(side * 17.7, -5.9, 3., [0.24, 0.24, 94.], AMBER);
        for z in [-40., -22., -4., 14., 32., 49.] {
            m.block(side * 17.6, 0., z, [1.1, 16., 1.1], STEEL);
            m.beam(
                Vec3::new(side * 17.6, 7.8, z),
                Vec3::new(side * 11.5, 11.8, z),
                0.85,
                AMBER,
            );
            m.block(side * 11.3, 11.7, z, [0.85, 0.45, 1.25], BEACON);
        }
        for z in [-39., -21., -3., 15., 33.] {
            m.beam(
                Vec3::new(side * 17.5, -7.1, z),
                Vec3::new(side * 17.5, 7.7, z + 16.),
                0.48,
                FRAME,
            );
        }
        for (z, h) in [(16., 2.1), (24., 3.4), (40., 2.7), (46., 1.9)] {
            let x = side * 12.1;
            m.block(x, -7.8, z, [4.8, 0.83, 4.6], FRAME);
            m.block(x, -7.2 + h / 2., z, [4.1, h, 3.9], STEEL);
            m.block(x, -7.2 + h, z, [4.30, 0.25, 4.03], AMBER);
            for dx in [-1.3, 0.0, 1.3] {
                m.block(x + dx, -7.2 + h / 2., z - 2., [0.22, h, 0.12], PANEL);
            }
        }
    }
    for z in [-40., -22., -4., 14., 32., 49.] {
        m.block(0., 11.8, z, [23.8, 0.74, 0.80], FRAME);
        for x in [-5.2, 5.2] {
            m.block(x, 11.3, z, [2.1, 0.32, 0.45], BEACON);
        }
    }
    // Far wall is an unfinished assembly with large openings and an unmistakable
    // hazard rail in the view from the landed camera.
    for x in [-13., -7., 7., 13.] {
        m.block(x, 0., 52., [0.91, 16.4, 1.], AMBER);
        m.beam(
            Vec3::new(x, -7.6, 52.),
            Vec3::new(x * 0.58, 7.5, 52.),
            0.37,
            STEEL,
        );
    }
    m.block(0., -3.1, 51.5, [35., 0.59, 1.0], AMBER);
    for i in -8..=8 {
        m.block(f64::from(i) * 2.0, -3.1, 50.96, [0.92, 0.56, 0.13], STRIPE);
    }
    m.mesh(device)
}
