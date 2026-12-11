use crate::flight::{AutopilotStage, FlightStatus};
use crate::json::escape_json;
use crate::math::{Basis, Rng, Vec3};
use crate::universe::{BodyKind, StarSystem, StationKind};

#[derive(Clone, Debug)]
pub struct StarPoint {
    pub dir: Vec3,
    pub brightness: f64,
    pub tint: &'static str,
    pub size: f64,
}

pub fn generate_starfield() -> Vec<StarPoint> {
    let mut rng = Rng::new(0x57A8_F1E1_D001);
    let tints = ["#ffffff", "#dbe9ff", "#fff0d4", "#bfd8ff", "#ffd7b5"];
    let mut stars = Vec::with_capacity(340);
    for i in 0..340 {
        let u = rng.range(-1.0, 1.0);
        let theta = rng.range(0.0, std::f64::consts::TAU);
        let r = (1.0 - u * u).sqrt();
        let dir = Vec3::new(r * theta.cos(), u, r * theta.sin()).norm();
        stars.push(StarPoint {
            dir,
            brightness: rng.range(0.32, 1.0),
            tint: tints[i % tints.len()],
            size: rng.range(0.8, 2.2),
        });
    }
    stars
}

pub struct RemoteShipRender<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub kind: &'a str, // "npc", "player", or "kragor"
    pub ship_name: &'a str,
    pub pos: Vec3,
    pub dir: Vec3,
    pub in_sensor_range: bool,
}

pub struct RaiderRender<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub pos: Vec3,
    pub hp: f64,
    pub max_hp: f64,
    pub locked: bool,
    pub in_range: bool,
    pub firing: f64,
    pub hit_flash: f64,
}

pub struct CombatRenderData<'a> {
    pub raiders: &'a [RaiderRender<'a>],
    pub player_beam_target: Option<Vec3>,
    pub player_beam_intensity: f64,
    pub explosion_pos: Option<Vec3>,
    pub explosion_progress: f64,
}

fn is_occluded_by_body(origin: Vec3, target: Vec3, bodies: &[crate::universe::CelestialBody]) -> bool {
    let seg = target.sub(origin);
    let seg_len = seg.len();
    if seg_len < 1.0 {
        return false;
    }
    let dir = seg.scale(1.0 / seg_len);
    for b in bodies {
        if !matches!(b.kind, BodyKind::Star | BodyKind::Planet | BodyKind::Moon) {
            continue;
        }
        let to_b = b.pos.sub(origin);
        let proj = to_b.dot(dir);
        if proj <= 0.0 || proj >= seg_len {
            continue;
        }
        let closest = origin.add(dir.scale(proj));
        if closest.sub(b.pos).len() < b.radius * 0.98 {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
pub fn build_render_frame_json(
    stars: &[StarPoint],
    system: &StarSystem,
    ship_pos: Vec3,
    ship_vel: Vec3,
    basis: &Basis,
    status: FlightStatus,
    warp_intensity: f64, // 0..1
    warp_stage: Option<AutopilotStage>,
    time_sec: f64,
    target_id: Option<&str>,
    mining_active: bool,
    mining_target_pos: Option<Vec3>,
    scan_progress: f64,
    remote_ships: &[RemoteShipRender<'_>],
    combat: &CombatRenderData<'_>,
) -> String {
    // Use normalized screen coordinates where center is (0,0), focal = 1.0 (~90 deg vertical FOV)
    // Canvas JS scales by half-height (h * 0.5) so aspect ratio works identically on desktop & mobile!
    let mut out = String::with_capacity(16384);
    out.push('{');

    // Camera / Flight telemetry + full 3D camera basis for WebGL 3D planet & station renderer
    let speed = ship_vel.len();
    let local_vel = basis.world_to_local(ship_vel);
    let sun_local = basis.world_to_local(system.sun_dir);
    out.push_str(&format!(
        "\"time\":{:.3},\"speed\":{:.1},\"fwd_speed\":{:.1},\"strafe_speed\":{:.1},\"heading\":{:.1},\"pitch\":{:.1},\"status\":{},\"status_label\":{},\"warp\":{:.3},\"warp_stage\":{},\"sun_local\":[{:.3},{:.3},{:.3}],\"sun_dir\":[{:.4},{:.4},{:.4}],\"sun_color\":{},\"cam\":{{\"pos\":[{:.2},{:.2},{:.2}],\"right\":[{:.5},{:.5},{:.5}],\"up\":[{:.5},{:.5},{:.5}],\"fwd\":[{:.5},{:.5},{:.5}]}},",
        time_sec,
        speed,
        local_vel.z,
        local_vel.x,
        basis.heading_deg(),
        basis.pitch_deg(),
        escape_json(status.code()),
        escape_json(status.label_tr()),
        warp_intensity,
        escape_json(match warp_stage {
            Some(AutopilotStage::WarpCharging) => "charging",
            Some(AutopilotStage::WarpTransit) => "transit",
            Some(AutopilotStage::WarpArrival) => "arrival",
            _ => "none",
        }),
        sun_local.x,
        sun_local.y,
        sun_local.z,
        system.sun_dir.x,
        system.sun_dir.y,
        system.sun_dir.z,
        escape_json(&system.sun_color),
        ship_pos.x,
        ship_pos.y,
        ship_pos.z,
        basis.right.x,
        basis.right.y,
        basis.right.z,
        basis.up.x,
        basis.up.y,
        basis.up.z,
        basis.forward.x,
        basis.forward.y,
        basis.forward.z,
    ));

    // Raw 3D world bodies & stations for true WebGL 3D mesh rendering
    out.push_str("\"world3d\":{\"bodies\":[");
    for (i, b) in system.bodies.iter().enumerate() {
        if i > 0 { out.push(','); }
        let k = match b.kind {
            BodyKind::Star => "star",
            BodyKind::Planet => "planet",
            BodyKind::Moon => "moon",
            BodyKind::AsteroidBelt => "belt",
            BodyKind::Anomaly => "anomaly",
        };
        out.push_str(&format!(
            "{{\"id\":{},\"kind\":{},\"planet_type\":{},\"pos\":[{:.1},{:.1},{:.1}],\"radius\":{:.1},\"color\":{},\"color2\":{},\"rings\":{}}}",
            escape_json(&b.id),
            escape_json(k),
            escape_json(&b.planet_type),
            b.pos.x, b.pos.y, b.pos.z,
            b.radius,
            escape_json(&b.color),
            escape_json(&b.secondary_color),
            if b.has_rings { "true" } else { "false" }
        ));
    }
    out.push_str("],\"stations\":[");
    for (i, st) in system.stations.iter().enumerate() {
        if i > 0 { out.push(','); }
        let k = match st.kind {
            StationKind::TradeHub => "hub",
            StationKind::Outpost => "outpost",
            StationKind::Refinery => "refinery",
            StationKind::MiningPost => "mining",
            StationKind::Research => "research",
            StationKind::Shipyard => "shipyard",
        };
        out.push_str(&format!(
            "{{\"id\":{},\"kind\":{},\"name\":{},\"pos\":[{:.1},{:.1},{:.1}],\"radius\":{:.1}}}",
            escape_json(&st.id),
            escape_json(k),
            escape_json(&st.name),
            st.pos.x, st.pos.y, st.pos.z,
            st.radius
        ));
    }
    out.push_str("],\"ships\":[");
    for (i, rs) in remote_ships.iter().enumerate() {
        if i > 0 { out.push(','); }
        out.push_str(&format!(
            "{{\"id\":{},\"kind\":{},\"ship_name\":{},\"pos\":[{:.1},{:.1},{:.1}],\"dir\":[{:.3},{:.3},{:.3}]}}",
            escape_json(rs.id),
            escape_json(rs.kind),
            escape_json(rs.ship_name),
            rs.pos.x, rs.pos.y, rs.pos.z,
            rs.dir.x, rs.dir.y, rs.dir.z
        ));
    }
    out.push_str("],\"asteroids\":[");
    let mut afirst = true;
    for a in &system.asteroids {
        if a.pos.dist(ship_pos) > 15000.0 {
            continue;
        }
        if !afirst { out.push(','); }
        afirst = false;
        out.push_str(&format!(
            "{{\"pos\":[{:.1},{:.1},{:.1}],\"radius\":{:.1},\"ore\":{},\"phase\":{:.2}}}",
            a.pos.x, a.pos.y, a.pos.z, a.radius, a.ore_remaining, a.rot_phase
        ));
    }
    out.push_str("]},");

    // 1. Stars projected onto screen [-2..2]
    out.push_str("\"stars\":[");
    let mut first = true;
    for s in stars {
        let loc = basis.world_to_local(s.dir);
        if loc.z > 0.08 {
            let sx = loc.x / loc.z;
            let sy = -loc.y / loc.z;
            if sx.abs() < 2.2 && sy.abs() < 1.5 {
                if !first {
                    out.push(',');
                }
                first = false;
                out.push_str(&format!(
                    "[{:.4},{:.4},{:.2},{:.2},{}]",
                    sx,
                    sy,
                    s.size,
                    s.brightness,
                    escape_json(s.tint)
                ));
            }
        }
    }
    out.push_str("],");

    // 2. Local space dust motes for visceral motion sensation
    out.push_str("\"dust\":[");
    let cell = 420.0;
    let mut dust_first = true;
    for i in 0..48 {
        let fx = ((i * 73 + 19) % 100) as f64 / 100.0;
        let fy = ((i * 137 + 41) % 100) as f64 / 100.0;
        let fz = ((i * 211 + 83) % 100) as f64 / 100.0;
        let wrap = |coord: f64, offset: f64| -> f64 {
            let m = ((offset * cell - coord).rem_euclid(cell)) - cell * 0.5;
            m
        };
        let rel = Vec3::new(
            wrap(ship_pos.x, fx),
            wrap(ship_pos.y, fy),
            wrap(ship_pos.z, fz),
        );
        let loc = basis.world_to_local(rel);
        if loc.z > 6.0 && loc.z < 240.0 {
            let sx = loc.x / loc.z;
            let sy = -loc.y / loc.z;
            if sx.abs() < 2.0 && sy.abs() < 1.3 {
                // Previous position for velocity streak
                let prev_rel = rel.add(ship_vel.scale(0.05));
                let ploc = basis.world_to_local(prev_rel);
                let (px, py) = if ploc.z > 2.0 {
                    (ploc.x / ploc.z, -ploc.y / ploc.z)
                } else {
                    (sx, sy)
                };
                if !dust_first {
                    out.push(',');
                }
                dust_first = false;
                let alpha = (1.0 - loc.z / 240.0).clamp(0.1, 0.75);
                out.push_str(&format!(
                    "[{:.4},{:.4},{:.4},{:.4},{:.2}]",
                    sx, sy, px, py, alpha
                ));
            }
        }
    }
    out.push_str("],");

    // 3. Drawable 3D Objects sorted back-to-front (bodies, stations, asteroids, remote ships)
    struct ProjectedObj {
        depth: f64,
        json: String,
    }
    let mut objs: Vec<ProjectedObj> = Vec::new();

    // Celestial Bodies
    for b in &system.bodies {
        let rel = b.pos.sub(ship_pos);
        let dist = rel.len();
        let loc = basis.world_to_local(rel);
        if loc.z > 10.0 {
            let sx = loc.x / loc.z;
            let sy = -loc.y / loc.z;
            let sr = b.radius / loc.z;
            if sx.abs() < 2.6 + sr && sy.abs() < 1.7 + sr {
                let kind_str = match b.kind {
                    BodyKind::Star => "star",
                    BodyKind::Planet => "planet",
                    BodyKind::Moon => "moon",
                    BodyKind::AsteroidBelt => "belt",
                    BodyKind::Anomaly => "anomaly",
                };
                let is_target = target_id == Some(b.id.as_str());
                objs.push(ProjectedObj {
                    depth: loc.z,
                    json: format!(
                        "{{\"type\":{},\"id\":{},\"name\":{},\"sx\":{:.4},\"sy\":{:.4},\"sr\":{:.4},\"dist\":{:.1},\"color\":{},\"color2\":{},\"rings\":{},\"target\":{}}}",
                        escape_json(kind_str),
                        escape_json(&b.id),
                        escape_json(&b.name),
                        sx,
                        sy,
                        sr,
                        dist,
                        escape_json(&b.color),
                        escape_json(&b.secondary_color),
                        if b.has_rings { "true" } else { "false" },
                        if is_target { "true" } else { "false" }
                    ),
                });
            }
        }
    }

    // Stations with genuine 3D projected ring & core vertices for unmistakable perspective shift!
    for st in &system.stations {
        let rel = st.pos.sub(ship_pos);
        let dist = rel.len();
        let loc = basis.world_to_local(rel);
        if loc.z > 12.0 {
            let sx = loc.x / loc.z;
            let sy = -loc.y / loc.z;
            let sr = st.radius / loc.z;
            if sx.abs() < 2.5 + sr && sy.abs() < 1.6 + sr {
                // Build rotating 8-gon habitation ring + axial core + docking spire in world space
                let spin = time_sec * 0.22;
                let mut ring_pts = String::from("[");
                let mut ring_valid = true;
                for i in 0..8 {
                    let a = spin + (i as f64 / 8.0) * std::f64::consts::TAU;
                    let local_offset = Vec3::new(a.cos() * st.radius, a.sin() * st.radius, 0.0);
                    let w = st.pos.add(local_offset).sub(ship_pos);
                    let pl = basis.world_to_local(w);
                    if pl.z <= 4.0 {
                        ring_valid = false;
                        break;
                    }
                    if i > 0 {
                        ring_pts.push(',');
                    }
                    ring_pts.push_str(&format!("[{:.4},{:.4}]", pl.x / pl.z, -pl.y / pl.z));
                }
                ring_pts.push(']');

                // Axial spine endpoints (front/back docking core)
                let spire_f = basis.world_to_local(st.pos.add(Vec3::new(0.0, 0.0, -st.radius * 1.15)).sub(ship_pos));
                let spire_b = basis.world_to_local(st.pos.add(Vec3::new(0.0, 0.0, st.radius * 1.15)).sub(ship_pos));
                let spine_json = if spire_f.z > 4.0 && spire_b.z > 4.0 {
                    format!(
                        "[{:.4},{:.4},{:.4},{:.4}]",
                        spire_f.x / spire_f.z,
                        -spire_f.y / spire_f.z,
                        spire_b.x / spire_b.z,
                        -spire_b.y / spire_b.z
                    )
                } else {
                    "null".into()
                };

                let kind_str = match st.kind {
                    StationKind::TradeHub => "hub",
                    StationKind::Outpost => "outpost",
                    StationKind::Refinery => "refinery",
                    StationKind::MiningPost => "mining",
                    StationKind::Research => "research",
                    StationKind::Shipyard => "shipyard",
                };
                let is_target = target_id == Some(st.id.as_str());
                objs.push(ProjectedObj {
                    depth: loc.z,
                    json: format!(
                        "{{\"type\":\"station\",\"kind\":{},\"id\":{},\"name\":{},\"sx\":{:.4},\"sy\":{:.4},\"sr\":{:.4},\"dist\":{:.1},\"dock_r\":{:.1},\"ring\":{},\"spine\":{},\"target\":{}}}",
                        escape_json(kind_str),
                        escape_json(&st.id),
                        escape_json(&st.name),
                        sx,
                        sy,
                        sr,
                        dist,
                        st.dock_radius,
                        if ring_valid { ring_pts } else { "null".into() },
                        spine_json,
                        if is_target { "true" } else { "false" }
                    ),
                });
            }
        }
    }

    // Asteroids (only project ones within 6500m)
    for ast in &system.asteroids {
        if ast.ore_remaining <= 0.1 {
            continue;
        }
        let rel = ast.pos.sub(ship_pos);
        let dist = rel.len();
        if dist > 6500.0 {
            continue;
        }
        let loc = basis.world_to_local(rel);
        if loc.z > 8.0 {
            let sx = loc.x / loc.z;
            let sy = -loc.y / loc.z;
            let sr = ast.radius / loc.z;
            if sx.abs() < 2.2 + sr && sy.abs() < 1.4 + sr {
                let is_target = target_id == Some(ast.id.as_str());
                objs.push(ProjectedObj {
                    depth: loc.z,
                    json: format!(
                        "{{\"type\":\"asteroid\",\"id\":{},\"sx\":{:.4},\"sy\":{:.4},\"sr\":{:.4},\"dist\":{:.1},\"ore\":{:.0},\"phase\":{:.2},\"target\":{}}}",
                        escape_json(&ast.id),
                        sx,
                        sy,
                        sr,
                        dist,
                        ast.ore_remaining,
                        ast.rot_phase + time_sec * 0.12,
                        if is_target { "true" } else { "false" }
                    ),
                });
            }
        }
    }

    // Remote Ships (NPCs, Kragor raiders & other players) — skip 2D overlay if occluded behind a planet/star!
    for rs in remote_ships {
        let rel = rs.pos.sub(ship_pos);
        let dist = rel.len();
        let max_dist = if rs.kind == "player" { 45000.0 } else { 18000.0 };
        if dist > max_dist || is_occluded_by_body(ship_pos, rs.pos, &system.bodies) {
            continue;
        }
        let loc = basis.world_to_local(rel);
        let min_z = if rs.kind == "player" { 2.5 } else { 10.0 };
        if loc.z > min_z {
            let sx = loc.x / loc.z;
            let sy = -loc.y / loc.z;
            if sx.abs() < 2.1 && sy.abs() < 1.4 {
                let ahead_loc = basis.world_to_local(rs.pos.add(rs.dir.scale(120.0)).sub(ship_pos));
                let (vx, vy) = if ahead_loc.z > 4.0 {
                    let ax = ahead_loc.x / ahead_loc.z;
                    let ay = -ahead_loc.y / ahead_loc.z;
                    (ax - sx, ay - sy)
                } else {
                    (0.0, 0.0)
                };
                objs.push(ProjectedObj {
                    depth: loc.z,
                    json: format!(
                        "{{\"type\":\"ship\",\"kind\":{},\"id\":{},\"name\":{},\"ship_name\":{},\"sx\":{:.4},\"sy\":{:.4},\"vx\":{:.4},\"vy\":{:.4},\"sr\":{:.4},\"dist\":{:.1}}}",
                        escape_json(rs.kind),
                        escape_json(rs.id),
                        escape_json(rs.name),
                        escape_json(rs.ship_name),
                        sx,
                        sy,
                        vx,
                        vy,
                        (26.0 / loc.z).clamp(0.004, 0.14),
                        dist
                    ),
                });
            }
        }
    }

    // Painter's algorithm: farthest first
    objs.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    out.push_str("\"objects\":[");
    for (i, o) in objs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&o.json);
    }
    out.push_str("],");

    // 4. Target indicator (even if offscreen!)
    out.push_str("\"target_indicator\":");
    let mut found_target = None;
    if let Some(tid) = target_id {
        if let Some(st) = system.stations.iter().find(|s| s.id == tid) {
            found_target = Some((st.name.as_str(), st.pos, "station"));
        } else if let Some(b) = system.bodies.iter().find(|b| b.id == tid) {
            found_target = Some((b.name.as_str(), b.pos, "body"));
        } else if let Some(a) = system.asteroids.iter().find(|a| a.id == tid) {
            found_target = Some(("Asteroit", a.pos, "asteroid"));
        }
    }
    if let Some((tname, tpos, tkind)) = found_target {
        let rel = tpos.sub(ship_pos);
        let dist = rel.len();
        let loc = basis.world_to_local(rel);
        let in_front = loc.z > 0.1;
        let (sx, sy) = if in_front {
            (loc.x / loc.z, -loc.y / loc.z)
        } else {
            let ang = (-loc.y).atan2(loc.x);
            (ang.cos() * 1.4, ang.sin() * 0.9)
        };
        out.push_str(&format!(
            "{{\"name\":{},\"kind\":{},\"sx\":{:.4},\"sy\":{:.4},\"dist\":{:.1},\"in_front\":{},\"scan\":{:.3}}},",
            escape_json(tname),
            escape_json(tkind),
            sx,
            sy,
            dist,
            if in_front { "true" } else { "false" },
            scan_progress
        ));
    } else {
        out.push_str("null,");
    }

    // 5. Mining beam projection
    out.push_str("\"mining_beam\":");
    if mining_active {
        if let Some(mpos) = mining_target_pos {
            let loc = basis.world_to_local(mpos.sub(ship_pos));
            if loc.z > 5.0 {
                out.push_str(&format!("[{:.4},{:.4}],", loc.x / loc.z, -loc.y / loc.z));
            } else {
                out.push_str("null,");
            }
        } else {
            out.push_str("null,");
        }
    } else {
        out.push_str("null,");
    }

    // 6. 3D Radar blips (normalized to radar_range = 15000m)
    let radar_range = 15000.0;
    out.push_str("\"radar\":[");
    let mut rfirst = true;
    let push_blip = |out: &mut String, first: &mut bool, kind: &str, id: &str, name: &str, pos: Vec3, is_target: bool| {
        let rel = pos.sub(ship_pos);
        let dist = rel.len();
        if dist > radar_range * 1.6 {
            return;
        }
        let loc = basis.world_to_local(rel);
        let rx = (loc.x / radar_range).clamp(-1.0, 1.0);
        let ry = (loc.y / radar_range).clamp(-1.0, 1.0);
        let rz = (loc.z / radar_range).clamp(-1.0, 1.0);
        if !*first {
            out.push(',');
        }
        *first = false;
        out.push_str(&format!(
            "{{\"kind\":{},\"id\":{},\"name\":{},\"x\":{:.3},\"y\":{:.3},\"z\":{:.3},\"dist\":{:.0},\"target\":{}}}",
            escape_json(kind),
            escape_json(id),
            escape_json(name),
            rx,
            ry,
            rz,
            dist,
            if is_target { "true" } else { "false" }
        ));
    };

    for st in &system.stations {
        push_blip(&mut out, &mut rfirst, "station", &st.id, &st.name, st.pos, target_id == Some(st.id.as_str()));
    }
    for b in &system.bodies {
        if matches!(b.kind, BodyKind::Planet | BodyKind::Moon | BodyKind::AsteroidBelt | BodyKind::Anomaly) {
            let k = if b.kind == BodyKind::Anomaly { "anomaly" } else { "body" };
            push_blip(&mut out, &mut rfirst, k, &b.id, &b.name, b.pos, target_id == Some(b.id.as_str()));
        }
    }
    for rs in remote_ships {
        if rs.in_sensor_range {
            push_blip(&mut out, &mut rfirst, rs.kind, rs.id, rs.name, rs.pos, false);
        }
    }
    out.push_str("],");

    // 7. Combat FX (Kragor raiders HUD projections, player phaser beam, enemy disruptor beams, explosions)
    out.push_str("\"combat_fx\":{\"player_beam\":");
    if combat.player_beam_intensity > 0.01 {
        if let Some(tpos) = combat.player_beam_target {
            let loc = basis.world_to_local(tpos.sub(ship_pos));
            if loc.z > 5.0 {
                out.push_str(&format!("[{:.4},{:.4},{:.2}],", loc.x / loc.z, -loc.y / loc.z, combat.player_beam_intensity));
            } else {
                out.push_str("null,");
            }
        } else {
            out.push_str("null,");
        }
    } else {
        out.push_str("null,");
    }

    out.push_str("\"explosion\":");
    if combat.explosion_progress > 0.0 && combat.explosion_progress < 1.0 {
        if let Some(epos) = combat.explosion_pos {
            let loc = basis.world_to_local(epos.sub(ship_pos));
            if loc.z > 5.0 {
                out.push_str(&format!("[{:.4},{:.4},{:.3}],", loc.x / loc.z, -loc.y / loc.z, combat.explosion_progress));
            } else {
                out.push_str("null,");
            }
        } else {
            out.push_str("null,");
        }
    } else {
        out.push_str("null,");
    }

    out.push_str("\"enemy_beams\":[");
    let mut ebf = true;
    for r in combat.raiders {
        if r.firing > 0.01 {
            let loc = basis.world_to_local(r.pos.sub(ship_pos));
            let (sx, sy) = if loc.z > 5.0 {
                (loc.x / loc.z, -loc.y / loc.z)
            } else {
                let ang = (-loc.y).atan2(loc.x);
                (ang.cos() * 1.4, ang.sin() * 0.9)
            };
            if !ebf { out.push(','); }
            ebf = false;
            out.push_str(&format!("[{:.4},{:.4},{:.2}]", sx, sy, r.firing));
        }
    }
    out.push_str("],\"raiders\":[");
    for (i, r) in combat.raiders.iter().enumerate() {
        if i > 0 { out.push(','); }
        let rel = r.pos.sub(ship_pos);
        let dist = rel.len();
        let loc = basis.world_to_local(rel);
        let in_front = loc.z > 5.0;
        let occluded = is_occluded_by_body(ship_pos, r.pos, &system.bodies);
        let (sx, sy) = if in_front {
            (loc.x / loc.z, -loc.y / loc.z)
        } else {
            let ang = (-loc.y).atan2(loc.x);
            (ang.cos() * 1.4, ang.sin() * 0.9)
        };
        out.push_str(&format!(
            "{{\"id\":{},\"name\":{},\"sx\":{:.4},\"sy\":{:.4},\"dist\":{:.0},\"hp\":{:.0},\"max_hp\":{:.0},\"in_front\":{},\"occluded\":{},\"locked\":{},\"in_range\":{},\"hit\":{:.2}}}",
            escape_json(r.id),
            escape_json(r.name),
            sx,
            sy,
            dist,
            r.hp,
            r.max_hp,
            if in_front { "true" } else { "false" },
            if occluded { "true" } else { "false" },
            if r.locked { "true" } else { "false" },
            if r.in_range { "true" } else { "false" },
            r.hit_flash
        ));
    }
    out.push_str("]}}");
    out
}
