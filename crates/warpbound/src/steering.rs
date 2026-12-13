// Match the cockpit pointer handlers and tick in web/app.js.
#[derive(Default)]
pub struct Steering {
    last: Option<(f64, f64)>,
    hover: (f64, f64),
    drag: Option<(f64, f64)>,
}

fn axis(v: f64) -> f64 {
    v.signum() * (v.abs() - 0.14).max(0.0) / 0.86 * 0.72
}

impl Steering {
    pub fn hover(&self) -> (f64, f64) {
        self.hover
    }

    pub fn moved(&mut self, x: f64, y: f64, width: f64, height: f64) {
        let previous = self.last.replace((x, y));
        if let Some(delta) = &mut self.drag {
            if let Some((px, py)) = previous {
                *delta = (
                    ((x - px) * 0.065).clamp(-1., 1.),
                    ((py - y) * 0.065).clamp(-1., 1.),
                );
            }
        } else if width > 0. && height > 0. {
            self.hover = (axis(x / width * 2. - 1.), axis(1. - y / height * 2.));
        }
    }
    pub fn button(&mut self, pressed: bool) {
        self.drag = pressed.then_some((0., 0.));
    }
    pub fn leave(&mut self) {
        if self.drag.is_none() {
            *self = Self::default();
        }
    }
    pub fn tick(&mut self) -> (f64, f64) {
        if let Some(delta) = &mut self.drag {
            let value = *delta;
            delta.0 *= 0.6;
            delta.1 *= 0.6;
            value
        } else {
            self.hover
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_deadzone_and_edges() {
        let mut s = Steering::default();
        s.moved(56., 45., 100., 100.);
        assert_eq!(s.tick(), (0., 0.));
        s.moved(0., 0., 100., 100.);
        assert_eq!(s.tick(), (-0.72, 0.72));
        s.leave();
        assert_eq!(s.tick(), (0., 0.));
    }
    #[test]
    fn drag_clamps_and_decays() {
        let mut s = Steering::default();
        s.moved(50., 50., 100., 100.);
        s.button(true);
        s.moved(70., 60., 100., 100.);
        assert_eq!(s.tick(), (1., -0.65));
        assert_eq!(s.tick(), (0.6, -0.39));
        s.button(false);
        assert_eq!(s.tick(), (0., 0.));
    }
}
