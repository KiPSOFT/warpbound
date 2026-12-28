use super::deck::line;
use super::*;
use std::f32::consts::TAU;
use yorunge_core::{
    flight::FlightStatus,
    math::{Basis, Vec3},
    universe::StarSystem,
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
    yorunge_core::traffic::occluded_by_solids(&sys.bodies, eye, pos)
}
// The periodic dust volume must fade to zero *before* a particle wraps
// to the opposite side of the cube. In particular A/D strafing exposes
// that seam at oblique camera angles, where both sides can enter the view.
fn flight_dust(offset: Vec3, eye: Vec3) -> Option<(Vec3, f64)> {
    let wrap = |o: f64, c: f64| (o - c).rem_euclid(200.) - 100.;
    let delta = Vec3::new(
        wrap(offset.x, eye.x),
        wrap(offset.y, eye.y),
        wrap(offset.z, eye.z),
    );
    let fade = ((98. - delta.len()) / 24.).clamp(0., 1.);
    (fade > 0.).then_some((delta, fade))
}

// Use the same visible rectangle and focal length for HUD markers and aim assist.
fn target_safe_rect(r: Rect, deck: f32) -> Rect {
    let mut safe = r.shrink(46.);
    safe.min.y += 30.;
    safe.max.y = (r.bottom() - deck - 32.).max(safe.min.y);
    safe
}

pub(super) fn aim_assist_bounds(r: Rect, deck: f32) -> Option<[f64; 4]> {
    let safe = target_safe_rect(r, deck);
    let f = r.height() * 0.83;
    if !safe.is_positive() || f <= 0. { return None; }
    let c = r.center();
    Some([
        ((safe.left() - c.x) / f) as f64,
        ((safe.right() - c.x) / f) as f64,
        ((c.y - safe.bottom()) / f) as f64,
        ((c.y - safe.top()) / f) as f64,
    ])
}

pub(super) const OBSERVATION_COLOR: Color32 = Color32::from_rgb(201, 189, 241);
pub(super) fn celestial_title(kind: yorunge_core::celestial::CelestialKind, en: bool) -> &'static str {
    use yorunge_core::celestial::CelestialKind::*;
    match kind {
        CometPassage => tr(en, "Kuyruklu yıldız geçişi", "Comet passage"),
        MeteorOutburst => tr(en, "Meteoroit akışı", "Meteoroid stream"),
        SolarFlareDisplay => tr(en, "Güneş korona parlaması", "Solar corona flare"),
    }
}

// Shared projection with the selected navigation target but a separate,
// understated observation cue. It is not a lock, scan or weapon target.
fn observation_bearing(p: &Painter, r: Rect, safe: Rect, local: Vec3, label: String,
    blocked: bool, color: Color32, offscreen: bool, en: bool) {
    let Some((at,dir,on))=super::deck::nav_pointer(r,safe,local) else { return; };
    if !on && !offscreen { return; }
    if on {
        p.add(Shape::closed_line(vec![at+vec2(0.,-7.),at+vec2(7.,0.),
            at+vec2(0.,7.),at-vec2(7.,0.)],Stroke::new(1.5_f32,color)));
    } else {
        let side=dir.rot90()*6.;
        p.add(Shape::convex_polygon(vec![at+dir*9.,at-dir*5.+side,at-dir*5.-side],
            color,Stroke::new(1_f32,Color32::BLACK)));
    }
    let label = if blocked { format!("{label} · {}",tr(en,"engel","obstructed")) } else { label };
    let galley=p.layout(label,FontId::proportional(11.),color,(safe.width()-16.).max(40.));
    let size=galley.size()+vec2(10.,6.);
    let c=if on {at-vec2(0.,18.+size.y*0.5)} else {
        at-dir*(13.+size.x*0.5*dir.x.abs()+size.y*0.5*dir.y.abs())
    };
    let fit=|v:f32,min:f32,max:f32,pad:f32| if min+pad>max-pad {(min+max)*0.5} else {v.clamp(min+pad,max-pad)};
    let c=pos2(fit(c.x,safe.left(),safe.right(),size.x*0.5),fit(c.y,safe.top(),safe.bottom(),size.y*0.5));
    let bg=Rect::from_center_size(c,size);
    p.rect_filled(bg,3.,Color32::from_black_alpha(195));
    p.galley(bg.min+vec2(5.,3.),galley,color);
}

pub fn targets(
    p: &Painter,
    r: Rect,
    s: &Simulation,
    eye: Vec3,
    cam: Basis,
    deck: f32,
    en: bool,
) {
    let a = &s.pilot;
    let Some(sys) = s.universe.system(&a.system_id) else {
        return;
    };
    let safe = target_safe_rect(r, deck);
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
    // Celestial observations retain a readable direction even exactly
    // behind the pilot, or if a planetary disk briefly masks the phenomenon.
    let obs_safe=super::deck::nav_window(r,deck,deck<=55.).shrink(10.);
    let observation=s.celestial_observation_point();
    if let Some((kind,point))=observation {
        use yorunge_core::celestial::CelestialKind::*;
        let blocked=kind!=SolarFlareDisplay && occluded(sys,eye,point);
        observation_bearing(p,r,obs_safe,cam.world_to_local(point.sub(eye)),
            celestial_title(kind,en).into(),blocked,OBSERVATION_COLOR,true,en);
    }
    // Show the nearest real named belt, not arbitrary dots in empty sky. A
    // selected belt already has the gold destination label; do not duplicate it.
    // Distant belts receive an unobtrusive label when actually in view.
    if let Some(belt)=sys.bodies.iter().filter(|b| b.kind==yorunge_core::universe::BodyKind::AsteroidBelt
        && !b.hidden_from_chart).min_by(|a,b| a.pos.dist(eye).total_cmp(&b.pos.dist(eye))) {
        let dist=belt.pos.dist(eye);
        if a.target_id.as_deref()!=Some(belt.id.as_str()) && dist<=78000. && obs_safe.is_positive() {
            let label=format!("{} · {:.1} km",tr(en,"Asteroit kuşağı","Asteroid belt"),dist/1000.);
            observation_bearing(p,r,obs_safe,cam.world_to_local(belt.pos.sub(eye)),label,
                occluded(sys,eye,belt.pos),Color32::from_rgb(184,178,162),
                observation.is_none() && (dist<25000. || a.target_id.is_none()),en);
        }
    }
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
        let motion = cam.world_to_local(a.vel.scale(0.012));
        let screen =
            |v: Vec3| r.center() + vec2(v.x as f32, -v.y as f32) * (r.height() * 0.83 / v.z as f32);
        for i in 1..=480 {
            let seed = i as f64;
            let Some((delta, boundary_fade)) = flight_dust(
                Vec3::new(seed * 81.231, seed * 138.727, seed * 33.193),
                eye,
            ) else {
                continue;
            };
            let v = cam.world_to_local(delta);
            if v.z < 12. || v.z > 98. {
                continue;
            }
            let at = screen(v);
            if !r.contains(at) {
                continue;
            }
            // Avoid projecting a streak endpoint through the camera plane.
            let end = v.add(motion);
            let tail = if end.z >= 2.5 {
                screen(end) - at
            } else {
                Vec2::ZERO
            };
            let tail = tail * (22. / tail.length().max(22.));
            let fade = (((98. - v.z) / 50.).min((v.z - 12.) / 15.).min(1.)
                * boundary_fade) as f32;
            line(
                p,
                at,
                at + tail,
                1.1,
                Color32::from_rgb(181, 216, 239).gamma_multiply(fade * speed * 0.72),
            );
        }
    }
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
    // Only surveyed, operational/construction bases arrive with coordinates.
    // Keep their server-synchronized hull readable even while reloading/fire
    // cadence is active; do not reveal anything behind celestial bodies.
    for base in s.kragor_bases.iter().filter(|base| base.system_id == a.system_id
        && base.hp > 0. && base.max_hp > 0. && base.pos.dist(eye) <= 16000.)
    {
        if occluded(sys, eye, base.pos) { continue; }
        let (at, visible) = project(base.pos);
        if !visible { continue; }
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let corner = at + vec2(x, y) * 16.;
                line(p, corner, corner - vec2(x * 7., 0.), 1.5, RED);
                line(p, corner, corner - vec2(0., y * 7.), 1.5, RED);
            }
        }
        let padding = (safe.width() * 0.5).min(93.);
        let x = at.x.clamp(safe.left() + padding, safe.right() - padding);
        let y = (at.y - 44.).max(safe.top() + 7.);
        let title = if base.constructing {
            tr(en, "Kragor şantiyesi", "Kragor construction site")
        } else { tr(en, "Kragor üssü", "Kragor base") };
        let title_at = pos2(x, y);
        let label = format!("{title} · {:.1} km", base.pos.dist(a.pos) / 1000.);
        let hull = format!("{} {:.0}/{:.0}", tr(en, "GÖVDE", "HULL"), base.hp, base.max_hp);
        let hull_at = title_at + vec2(0., 14.);
        text(p, title_at + vec2(1., 1.), &label, 11., Color32::BLACK);
        text(p, title_at, &label, 11., RED);
        text(p, hull_at + vec2(1., 1.), &hull, 11., Color32::BLACK);
        text(p, hull_at, &hull, 11., WHITE);
        let bar = Rect::from_center_size(hull_at + vec2(0., 10.), vec2(90., 4.));
        let fraction = (base.hp / base.max_hp).clamp(0., 1.) as f32;
        p.rect_filled(bar, 1., Color32::BLACK);
        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * fraction, bar.height())), 1., RED);
    }
    let aimed_raider = s.aimed_raider();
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
        if aimed_raider.is_some_and(|target| target.id == enemy.id) {
            let label = if s.centered(enemy.pos) {
                tr(en, "NİŞANDA", "IN SIGHT")
            } else { tr(en, "NİŞAN YARDIMI", "AIM ASSIST") };
            text(p, at + vec2(0., size + 10.), label, 12., GOLD);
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
    // Ship breakup is now rendered only in the depth-tested 3D world.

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
    if let Some(base) = s.aimed_kragor_base() {
        let label = format!("{} · {:.0}/{:.0}", if s.base_in_reticle(base.pos) {
            tr(en, "Üsse ateş et", "Fire at base")
        } else { tr(en, "Yardımlı üs atışı", "Assisted base shot") }, base.hp, base.max_hp);
        return button(ui, &label, "X", RED).clicked().then_some("fire_weapon");
    }
    let aimed = s.aimed_raider();
    if aimed.is_none() {
        if let Some(base) = s.nearby_kragor_base() {
            let dist = base.pos.dist(a.pos);
            let label = if a.autopilot.is_some() {
                tr(en, "Üs: manuel uçuş gerekli", "Base: manual flight required")
            } else if dist > Simulation::KRAGOR_BASE_RANGE {
                tr(en, "Üs menzil dışında", "Base out of range")
            } else if !s.base_in_aim_zone(base.pos) {
                tr(en, "Üsse nişan al", "Aim at base")
            } else {
                tr(en, "Üs: atış hattı kapalı", "Base: firing path blocked")
            };
            ui.colored_label(GOLD, format!("{label} · {:.2}/1.8 km", dist / 1000.));
        }
    }
    let mut enemies = s
        .raiders
        .iter()
        .filter(|e| e.system_id == a.system_id && e.respawn_timer <= 0.);
    let first = enemies.next()?;
    let locked = std::iter::once(first)
        .chain(enemies)
        .find(|e| Some(&e.id) == a.locked_raider_id.as_ref());
    let mut cmd = None;
    let (ready, label) = if let Some(e) = aimed.or(locked) {
        let dist = e.pos.dist(a.pos);
        let ready = aimed.is_some();
        let label = if ready {
            format!(
                "{} · {:.0}%",
                if s.centered(e.pos) { tr(en, "Ateş et", "Fire") }
                else { tr(en, "Yardımlı atış", "Assisted fire") },
                100. * e.hp / e.max_hp.max(1.)
            )
        } else {
            format!(
                "{} · {:.1} km",
                if dist > a.ship.weapon_range() {
                    tr(en, "Menzil dışı", "Out of range")
                } else {
                    tr(en, "Nişan al", "Take aim")
                },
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

#[cfg(test)]
mod dust_tests {
    use super::*;

    #[test]
    fn strafe_dust_is_invisible_on_both_sides_of_wrap() {
        let offset = Vec3::new(200., 100., 100.);
        // Reversing direction or changing camera angle cannot reveal the
        // wrap: the particle has faded in world space on both sides.
        for x in [-0.01, 0., 0.01, 199.99, 200.01] {
            assert!(flight_dust(offset, Vec3::new(x, 0., 0.)).is_none());
        }
        let (delta, fade) = flight_dust(offset, Vec3::new(20., 0., 0.)).unwrap();
        assert!((delta.x - 80.).abs() < 1e-9);
        assert!(fade > 0. && fade < 1.);
        let (next, next_fade) = flight_dust(offset, Vec3::new(20.01, 0., 0.)).unwrap();
        assert!((next.x - delta.x).abs() < 0.011);
        assert!((next_fade - fade).abs() < 0.001);
    }
}
