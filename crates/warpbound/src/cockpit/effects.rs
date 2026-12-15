use super::deck::line;
use super::*;
use std::f32::consts::TAU;
use yorunge_core::{
    flight::FlightStatus,
    math::{Basis, Vec3},
    universe::{BodyKind, StarSystem},
};

// Interpolate premultiplied colors between concentric ellipses in a single draw.
fn radial(p: &Painter, c: Pos2, radii: Vec2, stops: &[(f32, Color32)]) {
    let mut mesh = Mesh::default();
    const N: u32 = 96;
    for (i, &(radius, color)) in stops.iter().enumerate() {
        for n in 0..N {
            let u = Vec2::angled(TAU * n as f32 / N as f32);
            mesh.colored_vertex(c + u * radii * radius, color);
            if i > 0 {
                let a = (i as u32 - 1) * N + n;
                let b = (i as u32 - 1) * N + (n + 1) % N;
                mesh.add_triangle(a, b, a + N);
                mesh.add_triangle(b, b + N, a + N);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}
pub fn warp(p: &Painter, r: Rect, s: &Simulation, boost: bool, en: bool) {
    use FlightStatus::*;
    let stage = s.pilot.flight_status();
    let warp = s.pilot.warp_intensity as f32;
    if (!boost && warp <= 0.04) || stage == Docked {
        return;
    }
    let c = r.center();
    let radius = r.size().length() * 0.5;
    let time = s.time_sec as f32;
    let eff = if boost && warp < 0.1 { 0.32 } else { warp };
    let tint =
        |red, green, blue, a: f32| Color32::from_rgb(red, green, blue).gamma_multiply(a * eff);
    let transit = stage == WarpTransit;
    let (count, rate, rings) = match stage {
        WarpTransit => (135, 2.4, 7),
        WarpCharging => (65, 1.1, 4),
        _ => (42, 1.5, 0),
    };
    let clear = Color32::TRANSPARENT;
    let stops: &[(f32, Color32)] = match stage {
        WarpArrival => &[
            (0., tint(240, 252, 255, 0.92)),
            (0.4, tint(92, 225, 230, 0.45)),
            (1., clear),
        ],
        WarpTransit => &[
            (0., tint(210, 245, 255, 0.35)),
            (0.28, tint(92, 225, 230, 0.32)),
            (0.62, tint(110, 122, 255, 0.34)),
            (1., tint(20, 12, 56, 0.55)),
            (1.1, tint(20, 12, 56, 0.55)),
        ],
        _ => &[
            (0., tint(140, 225, 255, 0.22)),
            (0.5, tint(92, 160, 255, 0.18)),
            (1., clear),
        ],
    };
    radial(p, c, Vec2::splat(radius * 0.95), stops);
    let palette = [
        Color32::WHITE,
        Color32::from_rgb(142, 242, 255),
        Color32::from_rgb(159, 168, 255),
        Color32::from_rgb(212, 181, 255),
        Color32::from_rgb(255, 214, 138),
    ];
    let mut trails = Mesh::default();
    for i in 0..count {
        let idx = i as f32;
        let dir = Vec2::angled(idx * 2.399963 + (idx * 1.7).sin() * 0.08);
        let cycle = (time * rate * (0.7 + (i % 5) as f32 * 0.18) + idx * 0.137).fract();
        let start = c + dir * (14. + cycle.powf(2.2) * radius * 0.92);
        let len = if transit { 95. } else { 40. } * (0.35 + cycle * 1.45) * eff;
        let alpha = ((0.25 + cycle * 0.85) * eff * 1.15).min(1.);
        let width = (1.1 + cycle * 2.6) * if transit { 1.2 } else { 0.85 };
        let end = start + dir * len;
        let color = palette[i % 5];
        for (span, opacity) in [(2.2, 0.14), (0.55, 1.)] {
            let side = dir.rot90() * width.max(1.) * span;
            let base = trails.vertices.len() as u32;
            for sign in [-1., 1.] {
                trails.colored_vertex(
                    start + side * sign * 0.22,
                    color.gamma_multiply(alpha * opacity * 0.12),
                );
                trails.colored_vertex(end + side * sign, color.gamma_multiply(alpha * opacity));
            }
            trails.add_triangle(base, base + 1, base + 2);
            trails.add_triangle(base + 1, base + 2, base + 3);
        }
    }
    p.add(Shape::mesh(trails));
    for i in 0..rings {
        let phase = (time * if transit { 1.85 } else { 0.75 } + i as f32 / rings as f32).fract();
        let size = 18. + phase * phase * radius * 0.95;
        let col = if i % 2 == 0 {
            CYAN.gamma_multiply(0.55)
        } else {
            palette[2].gamma_multiply(0.45)
        };
        p.add(Shape::ellipse_stroke(
            c,
            vec2(1.18, 0.86) * size,
            Stroke::new(
                1.5 + phase * 3.5,
                col.gamma_multiply((1. - phase) * eff * 0.65),
            ),
        ));
    }
    if warp <= 0.08 {
        return;
    }
    let title = match stage {
        WarpCharging => format!(
            "{} · {:.0}%",
            tr(en, "WARP ÇEKİRDEĞİ YÜKLENİYOR", "WARP CORE CHARGING"),
            (warp / 0.65 * 100.).min(99.)
        ),
        WarpTransit => tr(
            en,
            "WARP FAKTÖRÜ 9.2 · ALT-UZAY KORİDORU",
            "WARP 9.2 · SUBSPACE CORRIDOR",
        )
        .into(),
        WarpArrival => tr(
            en,
            "WARP ÇIKIŞI · SİSTEME VARIŞ",
            "WARP EXIT · SYSTEM ARRIVAL",
        )
        .into(),
        _ => return,
    };
    let at = pos2(c.x, 122.);
    p.rect(
        Rect::from_center_size(at, vec2(380., 46.)),
        10.,
        Color32::from_rgba_unmultiplied(8, 14, 28, 215),
        Stroke::new(1_f32, CYAN),
        StrokeKind::Inside,
    );
    text(p, at - vec2(0., 7.), title, 12., WHITE);
    let points = (-20..=20)
        .map(|i| {
            let x = (i * 6) as f32;
            at + vec2(
                x,
                10. + (x * 0.09 + time * 18.).sin() * (4. + warp * 4.) * (x / 120. * 1.4).cos(),
            )
        })
        .collect();
    p.add(Shape::line(points, Stroke::new(1.8_f32, CYAN)));
}
pub fn occluded(sys: &StarSystem, eye: Vec3, pos: Vec3) -> bool {
    let ray = pos.sub(eye);
    let dir = ray.norm();
    sys.bodies
        .iter()
        .filter(|b| matches!(b.kind, BodyKind::Planet | BodyKind::Star | BodyKind::Moon))
        .any(|b| {
            let d = b.pos.sub(eye).dot(dir);
            d > 0. && d < ray.len() && eye.add(dir.scale(d)).dist(b.pos) < b.radius * 0.98
        })
}

fn soft_disc(p: &Painter, c: Pos2, radius: f32, stops: &[(f32, Color32)]) {
    if radius < 0.75 {
        return;
    }
    let mut mesh = Mesh::default();
    const N: u32 = 18;
    for (i, &(r_frac, color)) in stops.iter().enumerate() {
        for n in 0..N {
            let u = Vec2::angled(TAU * n as f32 / N as f32);
            mesh.colored_vertex(c + u * (radius * r_frac), color);
            if i > 0 {
                let a = (i as u32 - 1) * N + n;
                let b = (i as u32 - 1) * N + (n + 1) % N;
                mesh.add_triangle(a, b, a + N);
                mesh.add_triangle(b, b + N, a + N);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

fn ship_engines(mesh_id: &str) -> (&'static [(f64, f64, f64)], Color32) {
    match mesh_id {
        "yuk_gemisi" => (
            &[
                (-0.61, 0.0, -1.26),
                (-0.20, 0.0, -1.26),
                (0.20, 0.0, -1.26),
                (0.61, 0.0, -1.26),
            ],
            Color32::from_rgb(84, 218, 255),
        ),
        "madenci" => (
            &[(-0.206, 0.0, -1.13), (0.206, 0.0, -1.13)],
            Color32::from_rgb(76, 214, 255),
        ),
        "kesif" => (
            &[(-0.38, 0.22, -0.92), (0.38, 0.22, -0.92)],
            Color32::from_rgb(104, 234, 255),
        ),
        "kragor" => (
            &[(-0.266, 0.0, -0.96), (0.266, 0.0, -0.96)],
            Color32::from_rgb(255, 62, 46),
        ),
        _ => (
            &[(-0.165, 0.0, -1.00), (0.165, 0.0, -1.00)],
            Color32::from_rgb(64, 226, 255),
        ),
    }
}

fn draw_engine_plume(
    p: &Painter,
    r: Rect,
    eye: Vec3,
    cam: Basis,
    origin: Vec3,
    back: Vec3,
    side_axis: Vec3,
    length: f64,
    radius: f64,
    color: Color32,
    alpha: f32,
    t: f32,
    phase: f32,
) {
    if alpha <= 0.02 || length <= 0.5 {
        return;
    }
    let focal = r.height() * 0.83;
    const SEGS: usize = 6;
    let mut pts: Vec<(Pos2, f32, f32)> = Vec::with_capacity(SEGS + 1);
    for i in 0..=SEGS {
        let u = i as f32 / SEGS as f32;
        let jitter = if i == 0 {
            0.
        } else {
            ((t * 26. - u * 11. + phase).sin() as f64) * radius * 0.14 * u as f64
        };
        let world = origin
            .add(back.scale(length * u as f64))
            .add(side_axis.scale(jitter));
        let v = cam.world_to_local(world.sub(eye));
        if v.z <= 2.5 {
            break;
        }
        let s = r.center() + vec2(v.x as f32, -v.y as f32) * (focal / v.z as f32);
        let shimmer = 0.90 + 0.14 * (t * 24. - u * 9. + phase).sin();
        let w = ((radius as f32 * focal / v.z as f32) * (1. - u * 0.82) * shimmer).clamp(0.45, 36.);
        pts.push((s, w, u));
    }
    if pts.len() < 2 {
        return;
    }
    if !r.expand(90.).contains(pts[0].0) && !r.expand(90.).contains(pts[pts.len() - 1].0) {
        return;
    }
    let mut mesh = Mesh::default();
    for (width_mul, col_base, opacity, pow_exp) in [
        (2.15_f32, color, 0.34_f32, 1.25_f32),
        (0.72_f32, WHITE, 0.90_f32, 1.55_f32),
    ] {
        let base_idx = mesh.vertices.len() as u32;
        for (i, &(pos, w, u)) in pts.iter().enumerate() {
            let dir = if i + 1 < pts.len() {
                pts[i + 1].0 - pos
            } else {
                pos - pts[i - 1].0
            };
            let n = if dir.length_sq() > 1e-4 {
                dir.normalized().rot90()
            } else {
                Vec2::X
            };
            let fade = (1. - u).powf(pow_exp) * alpha * opacity;
            let col = col_base.gamma_multiply(fade.clamp(0., 1.));
            let half = n * (w * width_mul).max(0.5);
            mesh.colored_vertex(pos - half, col);
            mesh.colored_vertex(pos + half, col);
            if i > 0 {
                let k = base_idx + ((i - 1) * 2) as u32;
                mesh.add_triangle(k, k + 1, k + 2);
                mesh.add_triangle(k + 1, k + 3, k + 2);
            }
        }
    }
    p.add(Shape::mesh(mesh));
    let (s0, w0, _) = pts[0];
    if w0 > 1.0 {
        soft_disc(
            p,
            s0,
            (w0 * 2.1).min(34.),
            &[
                (0., WHITE.gamma_multiply((alpha * 0.92).min(1.))),
                (0.35, color.gamma_multiply((alpha * 0.58).min(1.))),
                (1., Color32::TRANSPARENT),
            ],
        );
    }
}

fn draw_damage_vfx(
    p: &Painter,
    r: Rect,
    eye: Vec3,
    cam: Basis,
    pos: Vec3,
    right: Vec3,
    up: Vec3,
    fwd: Vec3,
    drift: Vec3,
    scale: f64,
    sev: f32,
    hit_flash: f32,
    t: f32,
    seed: f32,
) {
    let focal = r.height() * 0.83;
    let project_pt = |world: Vec3| -> Option<(Pos2, f32)> {
        let v = cam.world_to_local(world.sub(eye));
        if v.z <= 2.5 {
            return None;
        }
        let s = r.center() + vec2(v.x as f32, -v.y as f32) * (focal / v.z as f32);
        if !r.expand(96.).contains(s) {
            return None;
        }
        Some((s, v.z as f32))
    };
    let breach_offsets = [
        (0.28, 0.14, -0.15),
        (-0.32, -0.06, 0.12),
        (0.10, 0.22, -0.45),
    ];
    // 1) Volumetric billowing smoke puffs (+ glowing internal embers at severe damage)
    if sev > 0.02 {
        let smoke_count = (4. + sev * 8.).round() as usize;
        for i in 0..smoke_count {
            let fi = i as f32;
            let age = (t * 0.72 + seed + fi * 0.193).fract();
            let (ox, oy, oz) = breach_offsets[i % breach_offsets.len()];
            let swirl_a = (fi * 2.1 + age * 4.2 + seed) as f64;
            let spread = scale * (0.12 + age as f64 * 0.58);
            let world = pos
                .add(right.scale(ox * scale + swirl_a.cos() * spread))
                .add(up.scale(oy * scale + swirl_a.sin() * spread * 0.85))
                .add(fwd.scale(oz * scale))
                .add(drift.scale(age as f64 * scale * 4.4));
            let Some((at, z)) = project_pt(world) else {
                continue;
            };
            let world_r = scale * (0.15 + age as f64 * 0.56) * (0.72 + sev as f64 * 0.55);
            let sr = (world_r as f32 * focal / z).clamp(1.6, 56.);
            let fade = (age / 0.12).min(1.) * (1. - age).powf(1.35) * (0.42 + sev * 0.48);
            if age < 0.26 && sev > 0.42 {
                let ember = (1. - age / 0.26) * sev;
                soft_disc(
                    p,
                    at,
                    sr,
                    &[
                        (
                            0.,
                            Color32::from_rgb(235, 118, 42).gamma_multiply((fade * ember * 1.1).min(0.85)),
                        ),
                        (
                            0.42,
                            Color32::from_rgb(56, 54, 62).gamma_multiply(fade * 0.72),
                        ),
                        (1., Color32::TRANSPARENT),
                    ],
                );
            } else {
                soft_disc(
                    p,
                    at,
                    sr,
                    &[
                        (0., Color32::from_rgb(52, 56, 66).gamma_multiply(fade * 0.78)),
                        (
                            0.55,
                            Color32::from_rgb(36, 40, 48).gamma_multiply(fade * 0.42),
                        ),
                        (1., Color32::TRANSPARENT),
                    ],
                );
            }
        }
    }
    // 2) Crackling electrical/fiery hull sparks
    let spark_intensity = sev.max(hit_flash);
    if spark_intensity > 0.04 {
        let spark_count = (4. + sev * 10. + hit_flash * 10.).round() as usize;
        for i in 0..spark_count {
            let fi = i as f32;
            let age = (t * 2.55 + seed * 1.7 + fi * 0.137).fract();
            let prev = (age - 0.065).max(0.);
            let (ox, oy, oz) = breach_offsets[(i + 1) % breach_offsets.len()];
            let a1 = (fi * 3.71 + seed * 5.1) as f64;
            let a2 = (fi * 2.13 + seed * 2.9) as f64;
            let burst = right
                .scale(a1.cos())
                .add(up.scale(a1.sin() * a2.cos()))
                .add(drift.scale(0.65 + a2.sin().abs() * 1.35))
                .norm();
            let base = pos
                .add(right.scale(ox * scale))
                .add(up.scale(oy * scale))
                .add(fwd.scale(oz * scale));
            let travel = scale * (1.8 + spark_intensity as f64 * 1.9);
            let p_head = base
                .add(burst.scale(age as f64 * travel))
                .add(drift.scale((age * age) as f64 * scale * 2.4));
            let p_tail = base
                .add(burst.scale(prev as f64 * travel))
                .add(drift.scale((prev * prev) as f64 * scale * 2.4));
            let (Some((h, z)), Some((tl, _))) = (project_pt(p_head), project_pt(p_tail)) else {
                continue;
            };
            let fade = (1. - age).powf(1.2) * (0.55 + spark_intensity * 0.45);
            let w = (scale as f32 * 0.09 * focal / z).clamp(1.1, 3.2);
            let spark_col = if i % 3 == 0 {
                Color32::from_rgb(255, 224, 130)
            } else {
                Color32::from_rgb(255, 132, 48)
            };
            p.line_segment([tl, h], Stroke::new(w * 1.6, spark_col.gamma_multiply(fade * 0.72)));
            p.line_segment([tl, h], Stroke::new(w * 0.65, WHITE.gamma_multiply(fade)));
        }
    }
}

fn ship_vfx(
    p: &Painter,
    r: Rect,
    s: &Simulation,
    sys: &StarSystem,
    eye: Vec3,
    cam: Basis,
    bank: Option<f64>,
) {
    let a = &s.pilot;
    let t = s.time_sec as f32;
    let boost = (s.input.boost && s.input.thrust_fwd > 0.)
        || a.autopilot.as_ref().is_some_and(|ap| ap.turbo);
    let x = Vec3::new(1., 0., 0.);
    let y = Vec3::new(0., 1., 0.);
    let z = Vec3::new(0., 0., 1.);
    let basis_from_dir = |dir: Vec3| -> (Vec3, Vec3, Vec3) {
        let f = if dir.len() < 0.001 {
            z.scale(-1.)
        } else {
            dir.norm()
        };
        let r = if f.y.abs() > 0.95 { x } else { y }.cross(f).norm();
        (r, f.cross(r), f)
    };
    let render_engines = |mesh_id: &str,
                          pos: Vec3,
                          right: Vec3,
                          up: Vec3,
                          fwd: Vec3,
                          back_dir: Vec3,
                          scale: f64,
                          thrust: f32,
                          is_boost: bool,
                          seed: f32| {
        if thrust <= 0.03 {
            return;
        }
        let (nozzles, base_col) = ship_engines(mesh_id);
        let col = if is_boost {
            Color32::from_rgb(148, 245, 255)
        } else {
            base_col
        };
        let length = scale * (1.1 + thrust as f64 * if is_boost { 5.2 } else { 3.1 });
        let radius = scale * if is_boost { 0.20 } else { 0.14 };
        let alpha = (0.35 + thrust * 0.65).min(1.);
        for (idx, &(nx, ny, nz)) in nozzles.iter().enumerate() {
            let origin = pos
                .add(right.scale(nx * scale))
                .add(up.scale(ny * scale))
                .add(fwd.scale(nz * scale));
            draw_engine_plume(
                p,
                r,
                eye,
                cam,
                origin,
                back_dir,
                right,
                length,
                radius,
                col,
                alpha,
                t,
                seed + idx as f32 * 2.1,
            );
        }
    };

    // 1) Player ship (3rd-person external camera)
    if let Some(bank_ang) = bank {
        let id = a.ship.spec().id;
        let scale = match id {
            "yuk_gemisi" => 16.,
            "kesif" => 15.5,
            "madenci" => 14.5,
            _ => 12.5,
        };
        let b = a.basis;
        let (sb, cb) = bank_ang.sin_cos();
        let right = b.right.scale(cb).add(b.up.scale(sb));
        let up = b.up.scale(cb).sub(b.right.scale(sb));
        let pos = a.pos.add(up.scale((s.time_sec * 2.2).sin() * 0.28));
        let vel_len = a.vel.len();
        let speed_f = (vel_len / 260.).clamp(0., 1.) as f32;
        let thrust = if boost {
            1.0
        } else if s.input.thrust_fwd > 0. || a.autopilot.is_some() {
            speed_f.max(0.45)
        } else {
            (speed_f * 0.78).max(0.14)
        };
        let back_dir = if vel_len > 15. {
            b.forward
                .scale(-0.55)
                .add(a.vel.norm().scale(-0.45))
                .norm()
        } else {
            b.forward.scale(-1.)
        };
        render_engines(id, pos, right, up, b.forward, back_dir, scale, thrust, boost, 0.3);
        let hull_ratio = (a.hull / a.ship.max_hull().max(1.)).clamp(0., 1.) as f32;
        let sev = ((0.72 - hull_ratio) / 0.72).clamp(0., 1.);
        let flash = a.damage_flash.clamp(0., 1.) as f32;
        if sev > 0.02 || flash > 0.05 {
            draw_damage_vfx(
                p, r, eye, cam, pos, right, up, b.forward, back_dir, scale, sev, flash, t, 0.7,
            );
        }
    }

    // 2) NPC convoys
    for (i, n) in s.economy.npcs.iter().filter(|n| n.system_id == sys.id).enumerate() {
        if n.pos.dist(eye) > 16000. || occluded(sys, eye, n.pos) {
            continue;
        }
        let (mesh_id, scale) = match n.ship_id.as_str() {
            "madenci" => ("madenci", 18.),
            "kesif" => ("kesif", 19.5),
            "mekik" => ("mekik", 16.5),
            _ => ("yuk_gemisi", 20.),
        };
        let (right, up, fwd) = basis_from_dir(n.target_pos.sub(n.pos));
        render_engines(
            mesh_id,
            n.pos,
            right,
            up,
            fwd,
            fwd.scale(-1.),
            scale,
            0.78,
            false,
            10. + i as f32 * 1.9,
        );
    }

    // 3) Kragor raiders (crimson engine trails + damage smoke & sparks)
    for (i, enemy) in s
        .raiders
        .iter()
        .filter(|e| e.system_id == sys.id && e.respawn_timer <= 0.)
        .enumerate()
    {
        let dist = enemy.pos.dist(eye);
        if dist > 14000. || occluded(sys, eye, enemy.pos) {
            continue;
        }
        let scale = 26. / enemy.loadout.class.speed();
        let (right, up, fwd) = basis_from_dir(enemy.dir);
        let back = fwd.scale(-1.);
        render_engines(
            "kragor",
            enemy.pos,
            right,
            up,
            fwd,
            back,
            scale,
            if enemy.aggro { 0.95 } else { 0.68 },
            false,
            30. + i as f32 * 2.3,
        );
        if dist <= 9000. {
            let hp_ratio = (enemy.hp / enemy.max_hp.max(1.)).clamp(0., 1.) as f32;
            let sev = ((0.72 - hp_ratio) / 0.72).clamp(0., 1.);
            let flash = (enemy.hit_flash / 0.25).clamp(0., 1.) as f32;
            if sev > 0.02 || flash > 0.05 {
                draw_damage_vfx(
                    p,
                    r,
                    eye,
                    cam,
                    enemy.pos,
                    right,
                    up,
                    fwd,
                    back,
                    scale,
                    sev,
                    flash,
                    t,
                    40. + i as f32 * 3.1,
                );
            }
        }
    }

    // 4) Remote players
    for (i, rp) in s
        .remote_players
        .iter()
        .filter(|rp| rp.system_id == sys.id && rp.docked_station_id.is_none())
        .enumerate()
    {
        if rp.pos.dist(eye) > 16000. || occluded(sys, eye, rp.pos) {
            continue;
        }
        let name = rp.ship_name.to_lowercase();
        let (mesh_id, scale) = if ["kervan", "caravan", "yük", "yuk", "freighter"]
            .iter()
            .any(|k| name.contains(k))
        {
            ("yuk_gemisi", 20.)
        } else if ["kazıcı", "driller", "madenci", "mining"]
            .iter()
            .any(|k| name.contains(k))
        {
            ("madenci", 17.5)
        } else if ["ufuk", "horizon", "keşif", "kesif", "explorer"]
            .iter()
            .any(|k| name.contains(k))
        {
            ("kesif", 19.)
        } else {
            ("mekik", 16.)
        };
        let (right, up, fwd) = basis_from_dir(rp.dir);
        render_engines(
            mesh_id,
            rp.pos,
            right,
            up,
            fwd,
            fwd.scale(-1.),
            scale,
            0.82,
            false,
            60. + i as f32 * 2.7,
        );
    }
}

pub fn targets(
    p: &Painter,
    r: Rect,
    s: &Simulation,
    eye: Vec3,
    cam: Basis,
    bank: Option<f64>,
    deck: f32,
    en: bool,
) {
    let a = &s.pilot;
    let Some(sys) = s.universe.system(&a.system_id) else {
        return;
    };
    let mut safe = r.shrink(46.);
    safe.min.y += 30.;
    safe.max.y = (r.bottom() - deck - 32.).max(safe.min.y);
    if !safe.is_positive() {
        return;
    }
    let project = |point: Vec3| {
        let v = cam.world_to_local(point.sub(eye));
        let dir = vec2(v.x as f32, -v.y as f32);
        let pt = r.center() + dir * (r.height() * 0.83 / v.z.max(1.) as f32);
        let on = v.z > 2.5 && safe.contains(pt);
        if on {
            return (pt, true);
        }
        let u = if dir.length_sq() < 0.0001 {
            Vec2::Y
        } else {
            dir.normalized()
        };
        (safe.center() + u * safe.size() * 0.48, false)
    };
    let beam = |start, end, alpha: f64, color: Color32| {
        let a = alpha.clamp(0., 1.) as f32;
        if a > 0.01 {
            p.line_segment(
                [start, end],
                Stroke::new(9. * a, color.gamma_multiply(0.45 * a)),
            );
            p.line_segment([start, end], Stroke::new(2.5 * a, WHITE.gamma_multiply(a)));
        }
    };
    let t = s.time_sec as f32;
    // Wrap a fixed cloud around the camera. Project the velocity vector too,
    // so strafing, reversing and external views preserve the direction of motion.
    let speed = (a.vel.len() / 420.).clamp(0., 1.) as f32;
    if speed > 0.035 && a.warp_intensity < 0.1 {
        let wrap = |offset: f64, coord: f64| (offset - coord).rem_euclid(200.) - 100.;
        let motion = cam.world_to_local(a.vel.scale(0.012));
        let screen =
            |v: Vec3| r.center() + vec2(v.x as f32, -v.y as f32) * (r.height() * 0.83 / v.z as f32);
        for i in 1..=480 {
            let seed = i as f64;
            let v = cam.world_to_local(Vec3::new(
                wrap(seed * 81.231, eye.x),
                wrap(seed * 138.727, eye.y),
                wrap(seed * 33.193, eye.z),
            ));
            if v.z < 12. || v.z > 98. {
                continue;
            }
            let at = screen(v);
            if !r.contains(at) {
                continue;
            }
            let tail = screen(v.add(motion)) - at;
            let tail = tail * (22. / tail.length().max(22.));
            let fade = ((98. - v.z) / 50.).min((v.z - 12.) / 15.).min(1.) as f32;
            line(
                p,
                at,
                at + tail,
                1.1,
                Color32::from_rgb(181, 216, 239).gamma_multiply(fade * speed * 0.72),
            );
        }
    }
    ship_vfx(p, r, s, sys, eye, cam, bank);
    if a.mining_active {
        if let Some((idx, _)) = s.nearest_mineable_asteroid_idx() {
            let rock = &sys.asteroids[idx];
            let hit = rock.pos.add(a.pos.sub(rock.pos).norm().scale(rock.radius));
            let v_hit = cam.world_to_local(hit.sub(eye));
            let on_view = v_hit.z > 2.5;
            let at = if on_view {
                r.center()
                    + vec2(v_hit.x as f32, -v_hit.y as f32) * (r.height() * 0.83 / v_hit.z as f32)
            } else {
                project(hit).0
            };
            if on_view && r.expand(120.).contains(at) && !occluded(sys, eye, hit) {
                let start = if eye.dist(a.pos) > 1. {
                    project(a.pos).0
                } else {
                    r.center_bottom() + vec2(r.width() * 0.115, -deck)
                };
                let pulse = 0.85 + 0.15 * (t * 19.).sin();
                beam(start, at, pulse as f64, CYAN);
                radial(
                    p,
                    at,
                    Vec2::splat(21. * pulse),
                    &[(0., WHITE), (0.24, CYAN), (1., Color32::TRANSPARENT)],
                );
                for i in 0..9 {
                    let age = (t * 2.7 + i as f32 * 0.317).fract();
                    let dir = Vec2::angled(i as f32 * 2.4);
                    let tip = at + dir * age * 27.;
                    line(p, tip, tip - dir * 4., 1.5, GOLD.gamma_multiply(1. - age));
                }
            } else {
                text(p, project(hit).0, if en { "◆ MINE" } else { "◆ MADEN" }, 11., CYAN);
            }
        }
    }
    for d in s.drops.iter().filter(|d| d.system == a.system_id) {
        let (at, on) = project(d.pos);
        let full = a.cargo_free() < d.tons;
        let col = if full { RED } else { GOLD };
        let size = if on { 10. + 1.8 * (t * 4.).sin() } else { 6. };
        let u = Vec2::X * size;
        let v = Vec2::Y * size;
        p.add(Shape::convex_polygon(
            vec![at - u, at - v, at + u, at + v],
            Color32::from_black_alpha(170),
            Stroke::new(1.6_f32, col),
        ));
        let label = if full {
            if en {
                "CARGO FULL"
            } else {
                "AMBAR DOLU"
            }
        } else {
            english::name(en, d.item.id(), d.item.name_tr())
        };
        text(
            p,
            pos2(at.x.clamp(110., r.width().max(220.) - 110.), at.y + 17.),
            format!(
                "{} · {}t · {:.0}m · {:.0}s",
                label,
                d.tons,
                d.pos.dist(a.pos),
                d.ttl.ceil()
            ),
            11.,
            col,
        );
    }
    if s.shield < yorunge_core::combat::MAX_SHIELD
        || s.raiders
            .iter()
            .any(|r| r.system_id == a.system_id && r.aggro)
    {
        let at = safe.left_bottom() + vec2(56., -18.);
        let label = if en { "SHIELD" } else { "KALKAN" };
        text(p, at, format!("{} {:.0}/40", label, s.shield), 12., CYAN);
        let start = at + vec2(-50., 11.);
        line(p, start, start + vec2(100., 0.), 4., Color32::BLACK);
        line(p, start, start + vec2(s.shield as f32 * 2.5, 0.), 4., CYAN);
    }
    for enemy in &s.raiders {
        if enemy.system_id != a.system_id
            || enemy.respawn_timer > 0.
            || occluded(sys, eye, enemy.pos)
        {
            continue;
        }
        let locked = a.locked_raider_id.as_ref() == Some(&enemy.id);
        let (at, visible) = project(enemy.pos);
        beam(
            at,
            r.center_bottom() - vec2(0., deck),
            enemy.beam_timer / 0.34,
            Color32::GREEN,
        );
        if !visible {
            if locked {
                let u = (at - safe.center()).normalized();
                let side = u.rot90() * 7.;
                p.add(Shape::convex_polygon(
                    vec![at + u * 12., at - u * 7. + side, at - u * 7. - side],
                    RED,
                    Stroke::NONE,
                ));
            }
            continue;
        }
        let (size, width, bar) = if locked {
            (22., 2.2_f32, 64.)
        } else {
            (14., 1.3_f32, 44.)
        };
        let col = if locked {
            RED
        } else {
            RED.gamma_multiply(0.75)
        };
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let corner = at + vec2(x, y) * size;
                p.add(Shape::line(
                    vec![corner - vec2(7. * x, 0.), corner, corner - vec2(0., 7. * y)],
                    Stroke::new(width, col),
                ));
            }
        }
        let hp = (enemy.hp / enemy.max_hp.max(1.)).clamp(0., 1.) as f32;
        let start = at - vec2(bar / 2., size + 12.);
        p.rect_filled(
            Rect::from_min_size(start, vec2(bar, 4.)),
            1.,
            Color32::BLACK,
        );
        p.rect_filled(
            Rect::from_min_size(start, vec2(bar * hp, 4.)),
            1.,
            if enemy.hit_flash > 0.05 {
                WHITE
            } else if hp < 0.35 {
                RED
            } else {
                Color32::from_rgb(46, 213, 115)
            },
        );
        let fraction = (enemy.shield / enemy.loadout.class.shield()) as f32;
        if fraction > 0. {
            line(
                p,
                start + vec2(0., -3.),
                start + vec2(bar * fraction, -3.),
                2.,
                CYAN,
            );
        }
        if locked && s.centered(enemy.pos) && enemy.pos.dist(a.pos) <= a.ship.weapon_range() {
            text(p, at + vec2(0., size + 10.), "+50%", 12., GOLD);
        }
        let call = enemy.name.split_whitespace().last().unwrap_or("");
        let label = format!(
            "Kragor {} {} · {:.2} km",
            enemy.loadout.class.label(en),
            call,
            enemy.pos.dist(a.pos) / 1000.
        );
        let label_at = pos2(
            at.x.clamp(110., r.width().max(220.) - 110.),
            at.y - size - 24.,
        );
        text(p, label_at + vec2(1., 1.), &label, 11., Color32::BLACK);
        text(p, label_at, &label, 11., if locked { RED } else { GOLD });
    }
    if let Some(pos) = a.player_beam_target {
        let (pt, on) = project(pos);
        if on && a.player_beam_timer > 0. && !occluded(sys, eye, pos) {
            for x in [-0.16, 0.16] {
                beam(
                    r.center_bottom() + vec2(r.width() * x, -deck),
                    pt,
                    a.player_beam_timer / 0.24,
                    GOLD,
                );
            }
        }
    }
    if let Some(pos) = a.explosion_pos {
        let (pt, on) = project(pos);
        let alpha = (a.explosion_timer / 0.85).clamp(0., 1.) as f32;
        if on && alpha > 0. && !occluded(sys, eye, pos) {
            radial(
                p,
                pt,
                Vec2::splat(24. + 120. * (1. - alpha)),
                &[
                    (0., WHITE.gamma_multiply(alpha)),
                    (0.35, GOLD.gamma_multiply(alpha * 0.85)),
                    (0.7, RED.gamma_multiply(alpha * 0.45)),
                    (1., Color32::TRANSPARENT),
                ],
            );
        }
    }
}
pub fn damage(p: &Painter, r: Rect, s: &Simulation, en: bool, top_offset: f32) {
    let a = &s.pilot;
    let critical = a.hull / a.ship.max_hull() <= 0.30;
    let pulse = if critical {
        0.22 + 0.14 * ((s.time_sec as f32 * 4.5).sin() * 0.5 + 0.5)
    } else {
        0.
    };
    let flash = (a.damage_flash.clamp(0., 1.) as f32).max(pulse);
    if flash > 0.02 {
        // Vivid 4-edge crimson damage vignette along left, right, top & bottom screen sides!
        let edge_col = Color32::from_rgb(255, 22, 28).gamma_multiply((flash * 0.82).min(0.85));
        let clear = Color32::TRANSPARENT;
        let sx = (r.width() * 0.14).clamp(48., 190.);
        let sy = (r.height() * 0.14).clamp(40., 140.);
        let band = |a0: Pos2, a1: Pos2, b0: Pos2, b1: Pos2| {
            let mut m = Mesh::default();
            m.colored_vertex(a0, edge_col);
            m.colored_vertex(a1, edge_col);
            m.colored_vertex(b0, clear);
            m.colored_vertex(b1, clear);
            m.add_triangle(0, 1, 2);
            m.add_triangle(1, 3, 2);
            p.add(Shape::mesh(m));
        };
        // Left edge
        band(
            r.left_top(),
            r.left_bottom(),
            pos2(r.left() + sx, r.top()),
            pos2(r.left() + sx, r.bottom()),
        );
        // Right edge
        band(
            r.right_top(),
            r.right_bottom(),
            pos2(r.right() - sx, r.top()),
            pos2(r.right() - sx, r.bottom()),
        );
        // Top edge
        band(
            r.left_top(),
            r.right_top(),
            pos2(r.left(), r.top() + sy),
            pos2(r.right(), r.top() + sy),
        );
        // Bottom edge
        band(
            r.left_bottom(),
            r.right_bottom(),
            pos2(r.left(), r.bottom() - sy),
            pos2(r.right(), r.bottom() - sy),
        );
    }
    if !critical && a.hazard_warning.is_none() {
        return;
    }
    let mut label = a.hazard_warning.clone().unwrap_or_default();
    if critical {
        if !label.is_empty() {
            label.push_str(" · ");
        }
        label.push_str(tr(
            en,
            "GÖVDE KRİTİK — TAMİR İÇİN YANAŞIN",
            "HULL CRITICAL — DOCK FOR REPAIR",
        ));
    }
    let galley = p.layout(
        label,
        FontId::proportional(14.),
        WHITE,
        (r.width() - 48.).max(80.),
    );
    let banner = Rect::from_center_size(
        pos2(r.center().x, 78. + top_offset),
        galley.size() + vec2(32., 14.),
    );
    p.rect(
        banner,
        16.,
        Color32::from_rgb(114, 20, 28),
        Stroke::new(1_f32, RED),
        StrokeKind::Inside,
    );
    p.galley(banner.min + vec2(16., 7.), galley, WHITE);
}

pub fn target_controls(ui: &mut Ui, s: &Simulation, en: bool) -> Option<&'static str> {
    let a = &s.pilot;
    let mut enemies = s
        .raiders
        .iter()
        .filter(|e| e.system_id == a.system_id && e.respawn_timer <= 0.);
    let first = enemies.next()?;
    let locked = std::iter::once(first)
        .chain(enemies)
        .find(|e| Some(&e.id) == a.locked_raider_id.as_ref());
    let mut cmd = None;
    let (ready, label) = if let Some(e) = locked {
        let dist = e.pos.dist(a.pos);
        let ready = dist <= a.ship.weapon_range();
        let label = if ready {
            format!(
                "{} · {:.0}%",
                tr(en, "Ateş et", "Fire"),
                100. * e.hp / e.max_hp.max(1.)
            )
        } else {
            format!(
                "{} · {:.1} km",
                tr(en, "Menzil dışı", "Out of range"),
                dist / 1000.
            )
        };
        (ready, label)
    } else {
        (false, tr(en, "Kilit yok", "No lock").into())
    };
    if button(ui, tr(en, "Hedef değiştir", "Cycle target"), "R", WHITE).clicked() {
        cmd = Some("cycle_raider_target");
    }
    let auto = if a.auto_lock_enabled {
        tr(en, "Oto-kilit açık", "Auto-lock on")
    } else {
        tr(en, "Oto-kilit kapalı", "Auto-lock off")
    };
    if button(
        ui,
        auto,
        "Shift+R",
        if a.auto_lock_enabled { GOLD } else { WHITE },
    )
    .clicked()
    {
        cmd = Some("toggle_auto_lock");
    }
    if ui
        .scope(|ui| {
            if !ready {
                ui.disable();
            }
            button(ui, &label, "X", RED)
        })
        .inner
        .clicked()
    {
        cmd = Some("fire_weapon");
    }
    cmd
}
