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
pub fn targets(p: &Painter, r: Rect, s: &Simulation, eye: Vec3, cam: Basis, deck: f32) {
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
        let label = format!("{} · {:.2} km", enemy.name, enemy.pos.dist(a.pos) / 1000.);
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
        band(r.left_top(), r.left_bottom(), pos2(r.left() + sx, r.top()), pos2(r.left() + sx, r.bottom()));
        // Right edge
        band(r.right_top(), r.right_bottom(), pos2(r.right() - sx, r.top()), pos2(r.right() - sx, r.bottom()));
        // Top edge
        band(r.left_top(), r.right_top(), pos2(r.left(), r.top() + sy), pos2(r.right(), r.top() + sy));
        // Bottom edge
        band(r.left_bottom(), r.right_bottom(), pos2(r.left(), r.bottom() - sy), pos2(r.right(), r.bottom() - sy));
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
