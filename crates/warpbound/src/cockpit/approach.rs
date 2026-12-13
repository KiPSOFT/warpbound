use super::*;

pub const DURATION: f64 = 3.2;

fn smooth(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

// Perspective projection of successive cross sections of the docking sleeve.
// The camera coasts past the sill, slowing down inside the bay.
pub fn draw(p: &Painter, r: Rect, hangar: TextureId, metal: TextureId, t: f32) {
    let travel = smooth(t / 0.95);
    let z = 2.8 - 2.1 * travel;
    let center = r.center() - vec2(0., r.height() * 0.075);
    let radius = vec2(r.width() * 0.54, r.height() * 0.53);
    let project = |x: f32, y: f32, depth: f32| center + radius * vec2(x, y) / depth;
    let portal = |depth: f32| Rect::from_min_max(project(-1., -1., depth), project(1., 1., depth));
    let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    let blend = smooth(t / 0.16);
    let aperture = smooth((t - 0.12) / 0.35);
    let door = portal(z);
    let image_rect = Rect::from_center_size(
        center.lerp(r.center(), smooth((t - 0.59) / 0.23)),
        r.size() * (1.08 / z).min(1.),
    );
    let bay = p.with_clip_rect(r.intersect(door));
    bay.image(hangar, image_rect, uv, Color32::WHITE.gamma_multiply(blend));
    let light = if aperture < 0.85 { GOLD } else { CYAN };
    for side in [-1., 1.] {
        let inner = project(side * aperture, 0., z);
        let leaf = Rect::from_center_size(
            inner + vec2(side * door.width() * 0.25, 0.),
            vec2(door.width() * 0.5, door.height()),
        );
        bay.image(
            metal,
            leaf,
            uv,
            Color32::from_rgb(107, 128, 148).gamma_multiply(blend),
        );
        let x = inner.x + side * door.width() * 0.022;
        for j in 0..5 {
            let y = door.top() + door.height() * (j as f32 + 0.5) / 5.;
            let panel = Rect::from_center_size(
                pos2(x + side * door.width() * 0.25, y),
                door.size() * vec2(0.46, 0.175),
            );
            bay.rect(
                panel,
                3.,
                Color32::from_black_alpha((92. * blend) as u8),
                Stroke::new(2_f32, DIM.gamma_multiply(0.4 * blend)),
                StrokeKind::Inside,
            );
            bay.line_segment(
                [pos2(x, panel.top()), pos2(x, panel.bottom())],
                Stroke::new(4_f32, light.gamma_multiply(blend)),
            );
        }
    }
    let corners = [
        (-0.72, -1.),
        (0.72, -1.),
        (1., -0.58),
        (1., 0.58),
        (0.72, 1.),
        (-0.72, 1.),
        (-1., 0.58),
        (-1., -0.58),
    ];
    let point = |i: usize, z| {
        let (x, y) = corners[i % 8];
        project(x, y, z)
    };
    for section in 0..7 {
        let far = z - section as f32 * 0.31;
        if far < 0.21 {
            break;
        }
        let near = (far - 0.31).max(0.16);
        for i in 0..8 {
            let a = point(i, far);
            let b = point(i + 1, far);
            let c = point(i + 1, near);
            let d = point(i, near);
            let shade = if i % 2 == 0 {
                Color32::from_rgb(12, 21, 32)
            } else {
                Color32::from_rgb(31, 44, 58)
            };
            p.add(Shape::convex_polygon(
                vec![a, b, c, d],
                shade.gamma_multiply(blend),
                Stroke::new(1_f32, Color32::BLACK.gamma_multiply(blend)),
            ));
            let edge = |a: Pos2, b: Pos2, w: f32, col: Color32| {
                p.line_segment([a, b], Stroke::new(w, col.gamma_multiply(blend)));
            };
            edge(a, b, 2., DIM.gamma_multiply(0.45));
            edge(a, d, 2., DIM.gamma_multiply(0.3));
            if i % 2 == 1 {
                let from = a.lerp(b, 0.23);
                let to = a.lerp(b, 0.77);
                let tint = if section == 0 { light } else { CYAN };
                edge(from, to, 11., tint.gamma_multiply(0.16));
                edge(from, to, 3., tint);
            } else {
                for u in [0.22, 0.78] {
                    let from = a.lerp(b, u);
                    let to = d.lerp(c, u);
                    edge(from, to, 8., CYAN.gamma_multiply(0.12));
                    edge(from, to, 2., CYAN);
                }
                let lamp = a.lerp(b, 0.5);
                p.circle_filled(lamp, 3., GOLD.gamma_multiply(blend));
            }
        }
    }
}
