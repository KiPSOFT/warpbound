use super::*;

pub(super) const TARGET: f32 = 44.;
pub(super) const PAD_WIDTH: f32 = 4. * TARGET + 3. * 4. + 12.;
pub(super) const PAD_HEIGHT: f32 = 2. * TARGET + 4. + 12.;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub compact: bool,
    pub short: bool,
    pub split: bool,
}

impl Layout {
    pub fn new(rect: Rect, touch: bool) -> Self {
        Self {
            compact: rect.width() < 820. || rect.height() < 480. || (touch && rect.width() < 1060.),
            short: rect.height() < 465.,
            split: rect.width() >= 590. && rect.width() > rect.height(),
        }
    }

    pub fn action_bounds(self, rect: Rect, deck: f32, pad: bool) -> (f32, f32, f32) {
        if !pad {
            return (rect.center().x, (rect.width() - 16.).max(1.), deck + 6.);
        }
        if self.split {
            let left = rect.left() + PAD_WIDTH + 16.;
            let width = (rect.right() - 8. - left).max(1.);
            (left + 0.5 * width, width, deck + 6.)
        } else {
            (
                rect.center().x,
                (rect.width() - 16.).max(1.),
                deck + PAD_HEIGHT + 10.,
            )
        }
    }
}

/// Flight buttons must follow the physical finger, not egui's synthetic mouse
/// click, which becomes a context-menu gesture after a long press.
#[derive(Default)]
pub(super) struct PadTouches {
    held: std::collections::BTreeMap<(egui::TouchDeviceId, egui::TouchId), Pos2>,
    released: Vec<(Pos2, Pos2)>,
    touch_frame: bool,
}

impl PadTouches {
    pub fn read(&mut self, ctx: &Context) {
        self.released.clear();
        self.touch_frame = ctx.input(|input| {
            let mut touch_frame = input.any_touches() || !self.held.is_empty();
            for event in &input.events {
                if let Event::Touch {
                    device_id,
                    id,
                    phase,
                    pos,
                    ..
                } = event
                {
                    touch_frame = true;
                    let key = (*device_id, *id);
                    match phase {
                        egui::TouchPhase::Start => {
                            self.held.insert(key, *pos);
                        }
                        egui::TouchPhase::End => {
                            if let Some(start) = self.held.remove(&key) {
                                self.released.push((start, *pos));
                            }
                        }
                        egui::TouchPhase::Cancel => {
                            self.held.remove(&key);
                        }
                        egui::TouchPhase::Move => {}
                    }
                }
            }
            touch_frame
        });
    }

    pub fn button(
        &self,
        ui: &mut Ui,
        icon: Icon,
        label: &str,
        tint: Color32,
        active: bool,
        toggle: bool,
    ) -> bool {
        let (rect, response) = icon_response(ui, label);
        let held = if self.touch_frame {
            self.held.values().any(|start| rect.contains(*start))
        } else {
            response.is_pointer_button_down_on()
        };
        let clicked = if self.touch_frame {
            self.released
                .iter()
                .any(|(start, end)| rect.contains(*start) && rect.contains(*end))
        } else {
            response.clicked()
        };
        paint_icon(ui, rect, icon, tint, active ^ (toggle && clicked), held);
        response.on_hover_text(label);
        if toggle { clicked } else { held }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Camera,
    Forward,
    Back,
    Left,
    Right,
    RollLeft,
    RollRight,
    Boost,
    Cruise,
}

pub(super) fn label_button(ui: &mut Ui, label: &str, width: f32, tint: Color32) -> Response {
    ui.add_sized(
        vec2(width, TARGET),
        Button::new(RichText::new(label).size(12.).strong().color(tint))
            .wrap_mode(TextWrapMode::Truncate)
            .fill(tint.gamma_multiply(0.14))
            .stroke(Stroke::new(1_f32, tint.gamma_multiply(0.55))),
    )
}

pub(super) fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tint: Color32,
    active: bool,
) -> Response {
    let (rect, response) = icon_response(ui, label);
    paint_icon(
        ui,
        rect,
        icon,
        tint,
        active,
        response.is_pointer_button_down_on(),
    );
    response.on_hover_text(label)
}

fn icon_response(ui: &mut Ui, label: &str) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(TARGET), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    (rect, response)
}

fn paint_icon(ui: &Ui, rect: Rect, icon: Icon, tint: Color32, active: bool, down: bool) {
    let p = ui.painter();
    let accent = if active || down { GOLD } else { tint };
    let fill = if active || down {
        Color32::from_rgba_unmultiplied(67, 51, 28, 245)
    } else {
        Color32::from_rgba_unmultiplied(16, 29, 45, 234)
    };
    p.rect(
        rect,
        8.,
        fill,
        Stroke::new(1.1_f32, accent.gamma_multiply(0.7)),
        StrokeKind::Inside,
    );
    let c = rect.center();
    let stroke = Stroke::new(2.0_f32, accent);
    let path = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            stroke,
        ));
    };
    let arrow = |direction: Vec2| {
        let side = vec2(-direction.y, direction.x);
        p.line_segment([c - 8. * direction, c + 8. * direction], stroke);
        p.line_segment([c + 8. * direction, c + 2. * direction + 5. * side], stroke);
        p.line_segment([c + 8. * direction, c + 2. * direction - 5. * side], stroke);
    };
    match icon {
        Icon::Camera => {
            path(&[
                (-10., 6.),
                (-10., -5.),
                (-4., -5.),
                (-2., -8.),
                (4., -8.),
                (6., -5.),
                (10., -5.),
                (10., 6.),
                (-10., 6.),
            ]);
            p.circle_stroke(c, 3.3, stroke);
        }
        Icon::Forward => arrow(vec2(0., -1.)),
        Icon::Back => arrow(vec2(0., 1.)),
        Icon::Left => arrow(vec2(-1., 0.)),
        Icon::Right => arrow(vec2(1., 0.)),
        Icon::RollLeft | Icon::RollRight => {
            let sign = if matches!(icon, Icon::RollRight) {
                -1.
            } else {
                1.
            };
            path(&[
                (7. * sign, 5.),
                (7. * sign, -1.),
                (4. * sign, -5.),
                (-7. * sign, -5.),
            ]);
            path(&[(-2. * sign, -10.), (-7. * sign, -5.), (-2. * sign, 0.)]);
        }
        Icon::Boost => path(&[
            (2., -10.),
            (-6., 0.),
            (0., 0.),
            (-2., 10.),
            (7., -1.),
            (1., -1.),
            (2., -10.),
        ]),
        Icon::Cruise => {
            p.rect_stroke(
                Rect::from_center_size(c + vec2(0., 3.), vec2(15., 10.)),
                2.,
                stroke,
                StrokeKind::Inside,
            );
            path(&[
                (-4., -2.),
                (-4., -5.),
                (-2., -8.),
                (2., -8.),
                (4., -5.),
                (4., -2.),
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_controls_fit_portrait_and_split_in_short_landscape() {
        for (width, height, split) in [
            (320., 568., false),
            (390., 844., false),
            (780., 360., true),
            (844., 390., true),
        ] {
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
            let l = Layout::new(rect, true);
            assert!(l.compact);
            assert_eq!(l.split, split);
            let (center, w, bottom) = l.action_bounds(rect, 54., true);
            assert!(center + w / 2. <= width - 8.);
            assert!(center - w / 2. >= if split { PAD_WIDTH + 16. } else { 8. });
            assert!(bottom >= if split { 60. } else { 54. + PAD_HEIGHT + 10. });
        }
        assert!(!Layout::new(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.)), false).compact);
    }
}
