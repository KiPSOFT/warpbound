//! Schematic layout only. Positions never feed back into navigation.
use super::*;

const HIT_RADIUS: f32 = 12.;

fn arm_point(radius: f32, arm: usize) -> Vec2 {
    let theta = -1.70 + radius * 4.15 + arm as f32 * std::f32::consts::PI;
    vec2(theta.cos(), theta.sin()) * radius
}

fn project(area: Rect, xy: Vec2) -> Pos2 {
    area.center() + vec2(xy.x * area.width(), xy.y * area.height()) * 0.5
}

fn layout(data: &Value, area: Rect) -> Vec<(&Value, Pos2)> {
    let mut systems: Vec<_> = rows(&data["systems"])
        .iter()
        .filter(|s| s["id"].as_str().is_some())
        .collect();
    // Authoritative map positions merely order the arms from inner to outer.
    let radial_key = |s: &Value| {
        s["map_x"]
            .as_f64()
            .unwrap_or_default()
            .hypot(s["map_y"].as_f64().unwrap_or_default())
    };
    systems.sort_by(|a, b| {
        (a["id"] != "merkez")
            .cmp(&(b["id"] != "merkez"))
            .then_with(|| radial_key(a).total_cmp(&radial_key(b)))
            .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
    });
    let outer_count = systems.iter().filter(|s| s["id"] != "merkez").count();
    let mut outer_index = 0;
    systems
        .into_iter()
        .map(|s| {
            if s["id"] == "merkez" {
                return (s, area.center());
            }
            let i = outer_index;
            outer_index += 1;
            let t = (i / 2 + 1) as f32 / outer_count.div_ceil(2).max(1) as f32;
            (s, project(area, arm_point(0.21 + 0.72 * t, i % 2)))
        })
        .collect()
}

fn nearest<'a>(nodes: &[(&'a Value, Pos2)], pointer: Pos2) -> Option<&'a Value> {
    nodes
        .iter()
        .map(|(system, at)| (*system, pointer.distance(*at)))
        .filter(|(_, distance)| *distance <= HIT_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(system, _)| system)
}

pub(super) fn draw(ui: &mut Ui, data: &Value, campaign: &Value, size: Vec2, en: bool) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 8., Color32::from_rgb(9, 13, 18));
    p.rect_stroke(rect, 8., Stroke::new(1_f32, EDGE), StrokeKind::Inside);
    let labels_area = rect.shrink2(vec2(9., 21.));
    let area = labels_area.shrink2(vec2((labels_area.width() * 0.12).max(16.), 16.));
    let nodes = layout(data, area);
    let by_id: std::collections::HashMap<_, _> = nodes
        .iter()
        .filter_map(|(system, at)| system["id"].as_str().map(|id| (id, *at)))
        .collect();
    let kragor_controls = |id: Option<&str>| {
        rows(&campaign["systems"])
            .iter()
            .any(|s| s["system_id"].as_str() == id && s["owner"] == "kragor")
    };
    for arm in 0..2 {
        let path: Vec<_> = (2..=64)
            .map(|i| project(area, arm_point(i as f32 / 64., arm)))
            .collect();
        for (width, alpha) in [(13_f32, 0.04), (5., 0.07), (1., 0.22)] {
            p.add(Shape::line(
                path.clone(),
                Stroke::new(width, CYAN.gamma_multiply(alpha)),
            ));
        }
    }
    let lanes: Vec<_> = rows(&data["warp_lanes"])
        .iter()
        .filter_map(|lane| {
            Some((
                lane,
                *by_id.get(lane["from"].as_str()?)?,
                *by_id.get(lane["to"].as_str()?)?,
            ))
        })
        .collect();
    // Only draw edges supplied by the actual warp graph.
    for (lane, a, b) in &lanes {
        let color = if lane["discovered"] == true {
            CYAN
        } else {
            DIM.gamma_multiply(0.65)
        };
        p.line_segment([*a, *b], Stroke::new(1_f32, color));
    }

    let current = data["system_id"].as_str();
    let target = data["autopilot"]["target_system_id"]
        .as_str()
        .or_else(|| data["target_id"].as_str());
    let hovered = response.hover_pos().and_then(|pos| nearest(&nodes, pos));
    let mut occupied: Vec<Rect> = nodes
        .iter()
        .map(|(_, at)| Rect::from_center_size(*at, Vec2::splat(23.)))
        .collect();
    let mut label_nodes: Vec<_> = nodes.iter().collect();
    label_nodes.sort_by_key(|(system, _)| {
        let id = system["id"].as_str();
        if id == current {
            0
        } else if id == target {
            1
        } else {
            2
        }
    });
    for (system, at) in label_nodes {
        let id = system["id"].as_str();
        let is_current = id == current;
        let is_target = !is_current && id == target;
        let kragor = kragor_controls(id);
        let color = if kragor { RED } else { object_color(system) };
        let color = if system["unlocked"] == false {
            color.gamma_multiply(0.58)
        } else {
            color
        };
        if is_current {
            p.circle_stroke(*at, 10., Stroke::new(1.5_f32, CYAN));
        } else if is_target {
            p.circle_stroke(*at, 10., Stroke::new(1.5_f32, GOLD));
        } else if hovered.is_some_and(|item| std::ptr::eq(item, *system)) {
            p.circle_stroke(*at, 10., Stroke::new(1_f32, WHITE));
        }
        p.circle_filled(*at, if is_current { 6. } else { 5. }, color);
        let label_color = if is_current {
            CYAN
        } else if is_target {
            GOLD
        } else {
            color
        };
        let galley = p.layout_no_wrap(
            name_localized(system, en).to_owned(),
            FontId::monospace(11.),
            label_color,
        );
        let width = galley.size().x;
        if width <= labels_area.width() {
            for offset in [-17., 17., -32., 32., -47., 47.] {
                let x = at.x.clamp(
                    labels_area.left() + width * 0.5,
                    labels_area.right() - width * 0.5,
                );
                let bounds = Rect::from_center_size(pos2(x, at.y + offset), galley.size());
                if labels_area.contains_rect(bounds)
                    && !occupied.iter().any(|b| b.intersects(bounds))
                {
                    p.galley(bounds.min, galley, label_color);
                    occupied.push(bounds.expand(2.));
                    break;
                }
            }
        }
    }

    let unit = tr(en, "IY", "LY");
    for (lane, a, b) in lanes {
        let Some(distance) = lane["distance_ly"].as_f64() else {
            continue;
        };
        let author = lane["discovered_by"]
            .as_str()
            .map(|pilot| format!(" · {pilot}"))
            .unwrap_or_default();
        let galley = p.layout_no_wrap(
            format!("{distance:.1} {unit}{author}"),
            FontId::monospace(10.),
            DIM,
        );
        let bounds = Rect::from_center_size(a.lerp(b, 0.5) + vec2(0., -8.), galley.size());
        if labels_area.contains_rect(bounds) && !occupied.iter().any(|b| b.intersects(bounds)) {
            p.galley(bounds.min, galley, DIM);
            occupied.push(bounds.expand(2.));
        }
    }

    p.text(
        rect.left_top() + vec2(10., 6.),
        Align2::LEFT_TOP,
        tr(en, "GALAKTİK SPİRAL", "GALACTIC SPIRAL"),
        FontId::monospace(12.),
        CYAN,
    );
    p.text(
        rect.left_bottom() + vec2(10., -6.),
        Align2::LEFT_BOTTOM,
        tr(
            en,
            "Şematik · Çizgiler gerçek warp rotalarıdır",
            "Schematic · Lines are actual warp routes",
        ),
        FontId::proportional(11.),
        DIM,
    );
    if let Some(system) = hovered {
        response.on_hover_ui(|ui| {
            ui.strong(name_localized(system, en));
            if kragor_controls(system["id"].as_str()) {
                ui.colored_label(RED, tr(en, "Kragor kontrolünde", "Kragor controlled"));
            }
            if system["id"].as_str() == current {
                ui.label(tr(en, "Bulunduğun sistem", "Current system"));
            } else {
                let distance = system["distance_ly"].as_f64();
                if let Some(distance) = distance {
                    ui.label(format!("{distance:.1} {unit}"));
                }
                if system["unlocked"] == false {
                    ui.colored_label(RED, tr(en, "Kilitli", "Locked"));
                } else if distance
                    .zip(data["warp_range"].as_f64())
                    .is_some_and(|(d, range)| d > range)
                {
                    ui.label(tr(en, "Menzil dışı", "Out of range"));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_is_deterministic_and_uses_the_same_marker_hit_positions() {
        let mut data = json!({"systems": [
            {"id":"merkez","map_x":0.0,"map_y":0.0},
            {"id":"kusak","map_x":7.5,"map_y":2.5,"distance_ly":7.9},
            {"id":"sinir","map_x":14.0,"map_y":-3.5},
            {"id":"dynamic_c","map_x":28.0,"map_y":1.0},
            {"id":"dynamic_a","map_x":28.0,"map_y":1.0}
        ]});
        let area = Rect::from_min_size(pos2(12., 24.), vec2(380., 200.));
        let snapshot = data.clone();
        let points = |d: &Value| {
            layout(d, area)
                .into_iter()
                .map(|(s, pos)| (s["id"].as_str().unwrap().to_owned(), pos))
                .collect::<Vec<_>>()
        };
        let original = points(&data);
        assert_eq!(data, snapshot);
        data["systems"].as_array_mut().unwrap().reverse();
        assert_eq!(points(&data), original);
        assert_eq!(original[0].1, area.center());
        let nodes = layout(&data, area);
        for (i, (s, at)) in nodes.iter().enumerate() {
            assert!(area.contains(*at));
            assert_eq!(nearest(&nodes, *at).unwrap()["id"], s["id"]);
            assert!(nodes
                .iter()
                .skip(i + 1)
                .all(|(_, other)| at.distance(*other) > HIT_RADIUS));
        }
        assert!((original[1].1 - area.center()).dot(original[2].1 - area.center()) < 0.);
        assert!(nearest(&nodes, pos2(0., 0.)).is_none());
    }
}
