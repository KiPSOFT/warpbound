// Match the cockpit pointer handlers and tick in web/app.js.
#[derive(Default)]
pub struct Steering {
    last: Option<(f64, f64)>,
    hover: (f64, f64),
    drag: Option<(f64, f64)>,
    touch: bool,
    hover_suspended: bool,
}

fn axis(v: f64) -> f64 {
    v.signum() * (v.abs() - 0.14).max(0.0) / 0.86 * 0.72
}

impl Steering {
    pub fn hover(&self) -> (f64, f64) {
        self.hover
    }

    pub fn set_touch(&mut self, touch: bool) {
        self.touch = touch;
        if touch {
            self.hover = (0., 0.);
        }
    }

    pub fn reset(&mut self) {
        let touch = self.touch;
        *self = Self::default();
        self.touch = touch;
    }

    // Entering a control must stop both the existing hover vector and any
    // drag impulse. Resume hover only at the neutral center or on a deliberate
    // click-drag in the windscreen, not while returning from a menu corner.
    pub fn suspend_hover(&mut self) {
        self.reset();
        self.hover_suspended = true;
    }

    pub fn touch_start(&mut self, x: f64, y: f64) {
        self.touch = true;
        self.last = Some((x, y));
        self.drag = Some((0., 0.));
        self.hover = (0., 0.);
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
        } else if !self.touch && width > 0. && height > 0. {
            let requested = (axis(x / width * 2. - 1.), axis(1. - y / height * 2.));
            if self.hover_suspended && requested != (0., 0.) {
                self.hover = (0., 0.);
            } else {
                self.hover_suspended = false;
                self.hover = requested;
            }
        }
    }
    pub fn button(&mut self, pressed: bool) {
        if !pressed {
            self.last = None;
        }
        if pressed { self.hover_suspended = false; self.hover = (0., 0.); }
        self.drag = pressed.then_some((0., 0.));
    }
    pub fn leave(&mut self) {
        if self.drag.is_none() {
            self.reset();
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
    #[test]
    fn hud_hover_clears_drag_and_requires_neutral_or_deliberate_drag() {
        let mut s = Steering::default();
        s.moved(90., 20., 100., 100.);
        assert_ne!(s.tick(), (0., 0.));
        s.suspend_hover();
        assert_eq!(s.tick(), (0., 0.));
        s.moved(80., 30., 100., 100.);
        assert_eq!(s.tick(), (0., 0.));
        s.moved(50., 50., 100., 100.);
        s.moved(80., 50., 100., 100.);
        assert!(s.tick().0 > 0.);
        s.suspend_hover();
        s.moved(70., 50., 100., 100.);
        s.button(true);
        s.moved(80., 50., 100., 100.);
        assert!(s.tick().0 > 0.);
    }
    #[test]
    fn touch_start_no_snap_and_no_hover_drift() {
        let mut s = Steering::default();
        s.touch_start(20., 20.);
        s.moved(30., 25., 400., 800.);
        assert_ne!(s.tick(), (0., 0.));
        s.button(false);
        assert_eq!(s.tick(), (0., 0.));
        // Synthesized mouse move after finger lift must not cause hover drift
        s.moved(390., 790., 400., 800.);
        assert_eq!(s.tick(), (0., 0.));
        assert_eq!(s.hover(), (0., 0.));
        // Tapping a distant spot must start with zero delta, no snap
        s.touch_start(350., 600.);
        assert_eq!(s.tick(), (0., 0.));
    }
}
