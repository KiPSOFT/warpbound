//! Hangar-local staging; this shot never changes the authoritative pilot pose.
use super::{Basis, Vec3};

#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    pub(super) min: Vec3,
    pub(super) max: Vec3,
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
    let approach = ease((t - 0.34) / 0.53);
    // Begin looking over the stern, then drift to a three-quarter angle. As
    // the viewport narrows, pull back *along* the runway, not through its wall.
    let aspect = aspect.max(0.1);
    let narrow = aspect.min(1.);
    let intro = 1. - ease(t / 0.29);
    Basis::from_forward(Vec3::new(
        (0.045 + 0.415 * approach) * narrow + 0.11 * intro,
        -(0.11 + 0.24 * approach) * narrow - 0.08 * intro,
        1.,
    ))
}

/// The central landing lane is clear in both authored hangars. The normal
/// bay has a tunnel and moving hatch at z=-44; the construction site doesn't.
pub(super) fn mouth(building: bool) -> f64 {
    if building {
        -45.
    } else {
        -92.5
    }
}

/// Inner envelope of the continuous cinematic port. The outer lintel and
/// collar remain visible; only shell geometry *inside* this envelope opens.
/// Shared with the station fragment shader via objX.xyz (width, floor, top).
pub(super) const PORT: Vec3 = Vec3::new(14.5, -9.2, 11.0);

/// Slide the tunnel's pressure doors fully aside before an arriving hull
/// reaches them, with a continuous ease and extra visual opening margin.
pub(super) fn gate_open(t: f64) -> f64 {
    ease((t - 0.06) / 0.27)
}

/// The authored station shells all have their external docking collars facing
/// -Z. Align each collar to the same continuous hangar-local coordinate space.
/// The station's cinematic scale ensures the existing tunnel fits the aperture;
/// the actual (world/nav) station radius and geometry remain unchanged.
pub(super) fn exterior(id: &str) -> (Vec3, f64, Vec3) {
    let (front, width, height, offset, building) = match id {
        "hub" => (-0.57, 0.49, 0.30, Vec3::ZERO, false),
        "research" => (-0.54, 0.39, 0.27, Vec3::ZERO, false),
        // The relocated collar is outside the forward terminal. These
        // dimensions include its Blender fit_radius scale (~0.90017).
        "outpost" => (-0.91818, 0.35107, 0.24305, Vec3::ZERO, false),
        "mining" => (-0.50, 0.40, 0.28, Vec3::ZERO, false),
        "refinery" => (-0.72, 0.41, 0.29, Vec3::ZERO, false),
        "shipyard" => (-0.77, 0.36, 0.25, Vec3::ZERO, false),
        _ => (-0.91, 1.84, 0.84, Vec3::new(0., 0.10, 0.), true),
    };
    let scale = if building {
        65.
    } else {
        f64::max(38. / width, 28. / height)
    };
    let origin = Vec3::new(
        offset.x * scale,
        offset.y * scale,
        mouth(building) - front * scale,
    );
    // Nonzero tint.x selects the stationary cinematic exterior in STATION.VS.
    // Its X/Y offset and PORT bounds define an unobstructed channel through
    // the entire shell, not only faces behind the nominal collar plane.
    (origin, scale, Vec3::new(1., origin.x, origin.y))
}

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
    let travel = (t / 0.90).clamp(0., 1.);
    // One decelerating curve, no restart or discontinuity at the airlock.
    let approach = 1. - (1. - travel).powf(2.5);
    let settle = ease((t - 0.58) / 0.34);
    let final_height = floor - bounds.min.y * scale + 0.04;
    let start_z = mouth(building) - 250.;
    let intro = 1. - ease(t / 0.29);
    let ship = Vec3::new(
        -1.15 * (1. - approach) - 35. * intro,
        final_height + (1.2 - final_height) * (1. - settle) + 32. * intro,
        start_z * (1. - approach) + 20. * approach,
    );

    // A slight flare while descending; fully level before contact.
    let mut axes = Basis::identity();
    axes.yaw(0.13 * intro);
    axes.pitch(-0.10 * intro + 0.055 * (std::f64::consts::PI * settle).sin());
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
            .max(3.5)
        + 11. * (1. - ease(t / 0.37));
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

/// The existing six painted pads, in the same order used for parked visitors.
pub(crate) fn parking_pad(building: bool, slot: usize) -> (Vec3, Basis) {
    if building {
        return (Vec3::new(if slot == 0 {-3.55} else {3.55}, -7.85, if slot==0 {11.} else {34.}), Basis::identity());
    }
    let pads = [(-11.5,21.,0.65,0.76),(-9.8,36.5,0.55,0.84),(-9.3,47.,0.42,0.91),
                (11.5,21.,-0.65,0.76),(9.8,36.5,-0.55,0.84),(9.3,47.,-0.42,0.91)];
    let (x,z,dx,dz)=pads[slot.min(5)];
    (Vec3::new(x,-7.78,z),Basis::from_forward(Vec3::new(dx,0.,dz)))
}

pub(super) fn parked_pose(bounds: Bounds, scale: f64, building: bool, slot:usize) -> (Vec3,Basis,f64) {
    let (mut pos,basis)=parking_pad(building,slot);
    let half_x=bounds.min.x.abs().max(bounds.max.x.abs());
    let half_z=bounds.min.z.abs().max(bounds.max.z.abs());
    let width=half_x*basis.right.x.abs()+half_z*basis.forward.x.abs();
    let depth=half_x*basis.right.z.abs()+half_z*basis.forward.z.abs();
    let scale=(scale*0.16).min(1.83/width).min(2.25/depth);
    pos.y += -bounds.min.y*scale+0.05;
    (pos,basis,scale)
}

/// A real local hangar movement, rather than replaying the approach from
/// outside the station. Translate on the lit runway, slide over the marked
/// berth and settle; lift out of exactly that berth on departure.
pub(super) fn parking_shot(bounds:Bounds, flight_scale:f64, building:bool,slot:usize,
    progress:f64, departure:bool, exit_z:f64, approach_scale:f64, aspect:f64) -> Shot {
    let t=progress.clamp(0.,1.);
    let (pad,park_axes,park_scale)=parked_pose(bounds,flight_scale,building,slot);
    let entry_scale=flight_scale/approach_scale.max(0.1);
    // Match the last world-space final-approach hull height exactly.
    let floor=if building {-7.85}else{-8.};
    let center=Vec3::new(0.,floor+1.2-bounds.min.y*entry_scale,20.);
    let taxi=Vec3::new(0.,-1.,pad.z);
    let hover=Vec3::new(pad.x,-1.,pad.z);
    let (ship,axes,scale,eye)=if !departure {
        let p=if t<0.38 {center.lerp(taxi,ease(t/0.38))}
            else if t<0.77 { taxi.lerp(hover,ease((t-0.38)/0.39)) }
            else {hover.lerp(pad,ease((t-0.77)/0.23))};
        let orient=ease((t-0.38)/0.55);
        let axes=Basis::from_forward(Vec3::new(0.,0.,1.).lerp(park_axes.forward,orient));
        let scale=entry_scale*(1.-ease(t/0.65))+park_scale*ease(t/0.65);
        // The camera stays in a clear central corridor rather than sliding
        // through the pedestrian gallery alongside the parked ship.
        // Move closer along the clear lane and follow the taxi lateral motion.
        // The reduced hangar-local model stays readable instead of vanishing.
        let eye=Vec3::new(p.x*0.56,0.8,p.z-(scale*4.0).max(6.5));
        (p,axes,scale,eye)
    } else {
        let p=if t<0.19 {pad.lerp(hover,ease(t/0.19))}
            else if t<0.42 {hover.lerp(taxi,ease((t-0.19)/0.23))}
            else if t<0.57 {taxi}
            else {taxi.lerp(Vec3::new(0.,0.,exit_z),ease((t-0.57)/0.43))};
        let a=park_axes.forward.x.atan2(park_axes.forward.z);
        let angle=a*(1.-ease((t-0.19)/0.23))+std::f64::consts::PI*ease((t-0.42)/0.15);
        let axes=Basis::from_forward(Vec3::new(angle.sin(),0.,angle.cos()));
        let scale=park_scale*(1.-ease((t-0.57)/0.43))+entry_scale*ease((t-0.57)/0.43);
        // Sweep around the hull while it turns toward the door, remaining
        // on the runway. After rotation keep behind it until clear of the port.
        let cam_turn=ease((t-0.42)/0.15);
        let cam_distance=(scale*4.0).max(6.5);
        let eye=Vec3::new(p.x*0.56+5.*(std::f64::consts::PI*cam_turn).sin(),1.4,
            p.z-cam_distance*(std::f64::consts::PI*cam_turn).cos());
        (p,axes,scale,eye)
    };
    let center=ship.add(axes.local_to_world(bounds.max.add(bounds.min).scale(scale*0.5)));
    let camera=Basis::from_forward(center.sub(eye).norm());
    let half=bounds.max.sub(bounds.min).scale(scale*0.5);
    // Pull the camera back for very narrow viewports, along the lane.
    let eye=eye.sub(camera.forward.scale((1./aspect.max(0.45)-1.).max(0.)*3.));
    Shot{ship,axes,scale,eye,camera,shadow_radius:(half.x*half.z).sqrt()*1.27,
        shadow:Vec3::new(center.x,center.z,(0.68-(ship.y-pad.y).max(0.)*0.065).max(0.05))}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::player_ship_scale;
    use yorunge_core::ships::ShipClass;

    // Test actual uploaded triangle geometry, not just the nominal corridor.
    // We clip any potentially overlapping triangle to the swept hull/eye box;
    // for the cinematic exterior, discard only the same channel as STATION.FS.
    #[derive(Clone)]
    struct Triangle {
        vertices: [Vec3; 3],
        bounds: Bounds,
    }

    fn bounds(points: impl IntoIterator<Item = Vec3>) -> Bounds {
        let mut min = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut max = min.scale(-1.);
        for p in points {
            min = Vec3::new(min.x.min(p.x), min.y.min(p.y), min.z.min(p.z));
            max = Vec3::new(max.x.max(p.x), max.y.max(p.y), max.z.max(p.z));
        }
        Bounds { min, max }
    }

    fn triangles(bytes: &[u8], origin: Vec3, scale: f64) -> Vec<Triangle> {
        let n = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        let (vertices, indices) = bytes[4..].split_at(n * 40);
        let points: Vec<_> = vertices.chunks_exact(40).map(|v| {
            let c = |i| f32::from_le_bytes(v[i..i+4].try_into().unwrap()) as f64;
            origin.add(Vec3::new(c(0), c(4), c(8)).scale(scale))
        }).collect();
        indices.chunks_exact(6).map(|i| {
            let idx = |j| u16::from_le_bytes(i[j..j+2].try_into().unwrap()) as usize;
            let vertices = [points[idx(0)], points[idx(2)], points[idx(4)]];
            Triangle { vertices, bounds: bounds(vertices) }
        }).collect()
    }

    fn inside_port(p: Vec3) -> bool {
        p.x.abs() < PORT.x && p.y > PORT.y && p.y < PORT.z
    }

    fn coord(p: Vec3, axis: usize) -> f64 {
        [p.x, p.y, p.z][axis]
    }

    fn clip(poly: &[Vec3], axis: usize, cut: f64, sign: f64) -> Vec<Vec3> {
        let Some(last) = poly.last() else { return Vec::new() };
        let mut prev = *last;
        let mut d = (coord(prev, axis) - cut) * sign;
        let mut out = Vec::with_capacity(poly.len() + 1);
        for &p in poly {
            let e = (coord(p, axis) - cut) * sign;
            if (d >= 0.) != (e >= 0.) {
                out.push(prev.add(p.sub(prev).scale(d / (d - e))));
            }
            if e >= 0. {
                out.push(p);
            }
            prev = p;
            d = e;
        }
        out
    }

    fn intersects(triangles: &[Triangle], box_: Bounds, cut_port: bool) -> bool {
        triangles.iter().any(|tri| {
            let a = tri.bounds;
            if a.max.x < box_.min.x || a.min.x > box_.max.x
                || a.max.y < box_.min.y || a.min.y > box_.max.y
                || a.max.z < box_.min.z || a.min.z > box_.max.z
            {
                return false;
            }
            // The aperture is convex. A fully discarded triangle need not
            // be clipped at all; surviving intersections are tested exactly.
            if cut_port && tri.vertices.iter().all(|&p| inside_port(p)) {
                return false;
            }
            let mut p = tri.vertices.to_vec();
            for i in 0..3 {
                p = clip(&p, i, coord(box_.min, i), 1.);
                p = clip(&p, i, coord(box_.max, i), -1.);
                if p.is_empty() { return false; }
            }
            !cut_port || p.iter().any(|&p| !inside_port(p))
        })
    }

    fn hull_box(b: Bounds, shot: Shot) -> Bounds {
        let mut points = Vec::with_capacity(8);
        for x in [b.min.x, b.max.x] {
            for y in [b.min.y, b.max.y] {
                for z in [b.min.z, b.max.z] {
                    points.push(shot.ship.add(shot.axes.local_to_world(Vec3::new(x,y,z).scale(shot.scale))));
                }
            }
        }
        bounds(points)
    }

    fn eye_box(eye: Vec3) -> Bounds {
        let margin = Vec3::new(0.2, 0.2, 0.2);
        Bounds { min: eye.sub(margin), max: eye.add(margin) }
    }

    #[test]
    fn parking_and_departure_share_one_berth_and_avoid_geometry() {
        macro_rules! assets { ($($id:literal),*) => { [$(($id,&include_bytes!(concat!("../../assets/",$id,".mesh"))[..])),*] } }
        let ships=assets!("mekik","madenci","yuk_gemisi","poyraz","siper","atlas","kesif");
        let bay=triangles(include_bytes!("../../assets/bay.mesh"),Vec3::ZERO,1.);
        let hangar=triangles(include_bytes!("../../assets/shuttlebay.mesh"),Vec3::ZERO,1.);
        let gallery=triangles(include_bytes!("../../assets/pedestrian_gallery.mesh"),Vec3::ZERO,1.);
        let construction=triangles(include_bytes!("../../assets/construction_hangar.mesh"),Vec3::ZERO,1.);
        let sim=yorunge_core::Simulation::new();
        let mut st=sim.universe.find_station("yorunge_pazari").unwrap().1.clone();
        for building in [false,true] {
            st.under_construction=building;
            let port=st.docking_port();let exit=(port.approach.z-port.origin.z)/port.scale;
            for (id,mesh) in ships {
                let n=u32::from_le_bytes(mesh[..4].try_into().unwrap()) as usize;
                let hull=Bounds::from_vertices(&mesh[4..4+n*40]);
                let scale=player_ship_scale(id);
                for slot in 0..st.hangar_capacity() as usize {
                    let arrival=parking_shot(hull,scale,building,slot,1.,false,exit,port.scale,16./9.);
                    let depart=parking_shot(hull,scale,building,slot,0.,true,exit,port.scale,16./9.);
                    assert!(arrival.ship.dist(depart.ship)<1e-6);
                    assert!(arrival.axes.forward.dist(depart.axes.forward)<1e-6);
                    assert!((arrival.scale-depart.scale).abs()<1e-6);
                    let end=parking_shot(hull,scale,building,slot,1.,true,exit,port.scale,16./9.);
                    assert!(end.ship.dist(Vec3::new(0.,0.,exit))<1e-6&&end.axes.forward.z < -0.99);
                    for leaving in [false,true] { for frame in 0..=64 {
                        let shot=parking_shot(hull,scale,building,slot,frame as f64/64.,leaving,exit,port.scale,16./9.);
                        let b=hull_box(hull,shot);
                        let hit=if building {intersects(&construction,b,false)} else {
                            intersects(&bay,b,false)||intersects(&hangar,b,false)||intersects(&gallery,b,false)
                        };
                        if hit {
                            for (name,g) in [("bay",&bay),("hangar",&hangar),("gallery",&gallery),("construction",&construction)] {
                                if let Some(tri)=g.iter().find(|tri|intersects(std::slice::from_ref(*tri),b,false)) { eprintln!("{name} {:?}",tri.bounds); }
                            }
                        }
                        assert!(!hit,"{} slot {} building={} leaving={} frame {} hull {:?}",id,slot,building,leaving,frame,b);
                        let camera=eye_box(shot.eye);
                        assert!(!(if building {intersects(&construction,camera,false)} else {
                            intersects(&bay,camera,false)||intersects(&hangar,camera,false)||intersects(&gallery,camera,false)
                        }),"{id} slot {slot} building={building} leaving={leaving} frame {frame} camera {:?}",shot.eye);
                    }}
                }
            }
        }
    }

    #[test]
    fn every_station_hull_and_camera_cross_real_open_geometry() {
        macro_rules! assets {
            ($($id:literal),*) => { [$(($id, &include_bytes!(concat!("../../assets/", $id, ".mesh"))[..])),*] }
        }
        let ships = assets!("mekik", "madenci", "yuk_gemisi", "poyraz", "siper", "atlas", "kesif");
        let stations = assets!("hub", "research", "outpost", "mining", "refinery", "shipyard", "construction_station");
        let bay = triangles(include_bytes!("../../assets/bay.mesh"), Vec3::ZERO, 1.);
        let hangar = triangles(include_bytes!("../../assets/shuttlebay.mesh"), Vec3::ZERO, 1.);
        let gallery = triangles(include_bytes!("../../assets/pedestrian_gallery.mesh"), Vec3::ZERO, 1.);
        let construction = triangles(include_bytes!("../../assets/construction_hangar.mesh"), Vec3::ZERO, 1.);
        // The gate begins opening while the ship is still outside the
        // pressure tunnel and finishes before any hull reaches it.
        let hatch_mesh = include_bytes!("../../assets/hatch.mesh");
        let hatch_n = u32::from_le_bytes(hatch_mesh[..4].try_into().unwrap()) as usize;
        let hatch = Bounds::from_vertices(&hatch_mesh[4..4 + hatch_n * 40]);
        for (station, mesh) in stations {
            let building = station == "construction_station";
            let (origin, scale, _) = exterior(station);
            let shell: Vec<_> = triangles(mesh, origin, scale).into_iter()
                .filter(|t| !t.vertices.iter().all(|&p| inside_port(p))).collect();
            // All operational stations share the very same internal mesh.
            let check_interior = station == "hub" || building;
            for (id, hull) in ships {
                let n = u32::from_le_bytes(hull[..4].try_into().unwrap()) as usize;
                let hull = Bounds::from_vertices(&hull[4..4+n*40]);
                for frame in 0..=192 {
                    let t = frame as f64 / 192.;
                    let shot = sample(hull, player_ship_scale(id), t, 16. / 9., building);
                    let box_ = hull_box(hull, shot);
                    // Test physical structure in the station entry, even
                    // after the exterior is no longer drawn behind the camera.
                    assert!(!intersects(&shell, box_, true), "{station}/{id} exterior hull frame {frame}");
                    if building {
                        assert!(!intersects(&construction, box_, false), "{station}/{id} hull frame {frame}");
                    } else if check_interior {
                        assert!(!intersects(&bay, box_, false) && !intersects(&hangar, box_, false)
                             && !intersects(&gallery, box_, false), "{station}/{id} inner hull frame {frame}");
                        if box_.max.z >= -44. + hatch.min.z && box_.min.z <= -44. + hatch.max.z {
                            assert_eq!(gate_open(t), 1., "{station}/{id} hatch opened too late at {frame}");
                        }
                    }
                    // Camera positioning depends on aspect ratio. Even the
                    // narrowest mobile viewport must not cross a closed shell.
                    for aspect in [0.41, 0.56, 1., 16. / 9., 2.39] {
                        let shot = sample(hull, player_ship_scale(id), t, aspect, building);
                        let camera = eye_box(shot.eye);
                        if shot.eye.z < mouth(building) + 9. {
                            assert!(!intersects(&shell, camera, true), "{station}/{id} camera exterior frame {frame}, aspect {aspect}");
                        }
                        if building {
                            assert!(!intersects(&construction, camera, false), "{station}/{id} camera interior frame {frame}, aspect {aspect}");
                        } else if check_interior {
                            assert!(!intersects(&bay, camera, false) && !intersects(&hangar, camera, false)
                                && !intersects(&gallery, camera, false), "{station}/{id} camera interior frame {frame}, aspect {aspect}");
                            if camera.max.z >= -44. + hatch.min.z && camera.min.z <= -44. + hatch.max.z {
                                assert_eq!(gate_open(t), 1., "{station}/{id} camera met closed hatch frame {frame}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn world_space_final_approach_clears_authored_hangar() {
        use yorunge_core::{Simulation,universe::StationKind::*};
        macro_rules! assets {
            ($($id:literal),*) => { [$(($id, &include_bytes!(concat!("../../assets/", $id, ".mesh"))[..])),*] }
        }
        let ships = assets!("mekik","madenci","yuk_gemisi","poyraz","siper","atlas","kesif");
        let station_meshes = assets!("hub","research","outpost","mining","refinery","shipyard","construction_station");
        let sim=Simulation::new();
        let mut st=sim.universe.find_station("yorunge_pazari").unwrap().1.clone();
        // Minimum authored station radius; larger ports have more clearance.
        let bay=triangles(include_bytes!("../../assets/bay.mesh"),Vec3::ZERO,1.);
        let hangar=triangles(include_bytes!("../../assets/shuttlebay.mesh"),Vec3::ZERO,1.);
        let gallery=triangles(include_bytes!("../../assets/pedestrian_gallery.mesh"),Vec3::ZERO,1.);
        let construction=triangles(include_bytes!("../../assets/construction_hangar.mesh"),Vec3::ZERO,1.);
        for ((name,mesh),kind) in station_meshes.into_iter().zip([TradeHub,Research,Outpost,MiningPost,Refinery,Shipyard,Outpost]) {
            st.kind=kind;
            st.under_construction=name=="construction_station";
            let port=st.docking_port();
            let (origin,scale,_)=exterior(name);
            let shell=triangles(mesh,origin,scale);
            let a=port.approach.sub(port.origin).scale(1./port.scale);
            let b=port.berth.sub(port.origin).scale(1./port.scale);
            for (id,hull) in ships {
                let n=u32::from_le_bytes(hull[..4].try_into().unwrap()) as usize;
                let hull=Bounds::from_vertices(&hull[4..4+n*40]);
                for i in 0..=96 {
                    let t=i as f64/96.;
                    let mut pos=a.lerp(b,t);
                    let size=player_ship_scale(id)/port.scale;
                    let settle=(pos.z/20.).clamp(0.,1.);
                    let settle=settle*settle*(3.-2.*settle);
                    let floor=if st.under_construction {-7.85}else{-8.};
                    pos.y=pos.y*(1.-settle)+(floor+1.2-hull.min.y*size)*settle;
                    let shot=Shot{ship:pos,axes:Basis::identity(),scale:size,
                        eye:pos.sub(Vec3::new(0.,-3.5,43.8).scale(1./port.scale)),
                        camera:Basis::identity(),shadow_radius:0.,shadow:Vec3::ZERO};
                    let bounds=hull_box(hull,shot);
                    assert!(!intersects(&shell,bounds,true),"{name}/{id} shell {i}: {:?}",pos);
                    let inner=if st.under_construction {intersects(&construction,bounds,false)}
                        else {intersects(&bay,bounds,false)||intersects(&hangar,bounds,false)||intersects(&gallery,bounds,false)};
                    assert!(!inner,"{name}/{id} runway {i}: {:?}",pos);
                }
            }
        }
    }

    #[test]
    fn pedestrian_geometry_and_body_envelopes_are_separate_from_flight_deck() {
        use crate::world::crew::{gallery_routes, pose, GALLERY_FLOOR};
        let gallery = triangles(include_bytes!("../../assets/pedestrian_gallery.mesh"), Vec3::ZERO, 1.);
        assert!(gallery.iter().all(|t| t.vertices.iter().all(|p|
            p.x.abs() > 15.5 && p.y > 3.7
        )), "new gallery geometry must not extend into the ship pads");
        let hangar = triangles(include_bytes!("../../assets/shuttlebay.mesh"), Vec3::ZERO, 1.);
        // The body envelope excludes the soles themselves (floor support is
        // separately tested); check against the real braces and handrails.
        for (a, b, speed, phase, pause) in gallery_routes() {
            for i in 0..=480 {
                let p = pose(a,b,speed,phase,pause,i as f64/4.).pos;
                let box_ = Bounds {
                    min: Vec3::new(p.x-0.35, GALLERY_FLOOR+0.06, p.z-0.36),
                    max: Vec3::new(p.x+0.35, GALLERY_FLOOR+1.83, p.z+0.36),
                };
                assert!(!intersects(&hangar, box_, false) && !intersects(&gallery, box_, false),
                    "personnel body intersects a gallery obstruction: {p:?}");
            }
        }
    }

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
                    let mut entered = false;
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
                                shot.ship.z >= prev.ship.z && shot.ship.dist(prev.ship) < 5.6,
                                "{id}: jump"
                            );
                            assert!(shot.eye.dist(prev.eye) < 5.9, "{id}: camera jump");
                        }
                        previous = Some(shot);
                        entered |= shot.eye.z > mouth(building);
                        assert!(
                            (shot.eye.z < mouth(building)
                                || (shot.eye.x.abs() < 10. && shot.eye.y < 9.))
                                && shot.eye.y > floor,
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
                                    assert!(
                                        world.z < mouth(building) || world.x.abs() < 7.5,
                                        "{id}: outside central lane"
                                    );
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
                    assert!(entered && previous.unwrap().ship.z > mouth(building));
                }
            }
        }
    }
}
