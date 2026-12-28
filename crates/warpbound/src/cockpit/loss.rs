use super::*;

const TITLE_HOLD: f64 = 1.45;
const BLACK_AT: f64 = 2.05;
const BLACK_HOLD: f64 = 0.30;
const REVEAL_TIME: f64 = 0.85;

#[derive(Default)]
pub(super) struct Transition {
    seen: u64,
    online: bool,
    pub active: bool,
    started: Option<f64>,
    reveal: Option<f64>,
}

impl Transition {
    /// Only a real destruction increments the transient simulation epoch.
    /// Authentication replaces the Simulation, so treat that epoch as a new
    /// baseline instead of replaying a loss from the restored guest save.
    pub fn observe(&mut self, epoch: u64, online: bool, waiting: bool, replaced: bool) -> bool {
        if self.online != online {
            self.online = online;
            self.seen = epoch;
            self.active = false;
            self.started = None;
            self.reveal = None;
            return false;
        }
        if replaced {
            self.active = false;
            self.started = None;
            self.reveal = None;
            self.seen = epoch;
            return false;
        }
        let new_loss = epoch != self.seen;
        self.seen = epoch;
        if new_loss || (waiting && !self.active) {
            self.active = true;
            self.started = None;
            self.reveal = None;
            return true;
        }
        false
    }

    pub fn draw(&mut self, ctx: &Context, rect: Rect, now: f64, en: bool, waiting: bool) {
        if !self.active { return; }
        let started = *self.started.get_or_insert(now);
        let elapsed = (now - started).max(0.);
        // Reveal nothing until the actual rescue has been confirmed. This is
        // independent of frame rate/network latency or an app/tab resume.
        if !waiting && elapsed >= BLACK_AT + BLACK_HOLD && self.reveal.is_none() {
            self.reveal = Some(now);
        }
        let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("ship-loss-screen")));
        if let Some(reveal) = self.reveal {
            let t = ((now - reveal) / REVEAL_TIME).clamp(0., 1.);
            p.rect_filled(rect, 0., Color32::from_black_alpha((255. * (1. - t)) as u8));
            if t >= 1. {
                self.active = false;
                self.started = None;
                self.reveal = None;
            }
        } else {
            let fade = ((elapsed - TITLE_HOLD) / (BLACK_AT - TITLE_HOLD)).clamp(0., 1.);
            let shade = (1. - fade) as f32;
            p.rect_filled(rect, 0., Color32::from_rgb((19. * shade) as u8, (8. * shade) as u8, (12. * shade) as u8));
            if elapsed < BLACK_AT {
                let size = (rect.width() / 18.).clamp(17., 29.);
                let at = rect.center() - vec2(0., 15.);
                text(&p, at, tr(en, "GEMİNİZİ KAYBETTİNİZ", "YOU LOST YOUR SHIP"), size,
                    WHITE.gamma_multiply(shade));
                text(&p, at + vec2(0., size + 6.), tr(en, "Acil kurtarma devrede", "Emergency recovery initiated"),
                    (size * 0.52).max(10.), RED.gamma_multiply(shade));
            } else if waiting && elapsed > 4.0 {
                text(&p, rect.center(), tr(en, "Kurtarma onayı bekleniyor…", "Waiting for rescue confirmation…"),
                    (rect.width() / 28.).clamp(11., 15.), DIM);
            }
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loss_is_one_shot_per_session_and_never_replays_on_login_or_logout() {
        let mut l = Transition::default();
        assert!(!l.observe(0, false, false, false));
        assert!(l.observe(1, false, false, false));
        assert!(l.active);
        assert!(!l.observe(1, false, false, false));
        l.active = false;
        assert!(!l.observe(1, false, false, false));
        assert!(!l.observe(0, true, false, false));
        assert!(l.observe(1, true, true, false));
        assert!(!l.observe(1, true, true, false));
        assert!(!l.observe(1, false, false, false)); // restored guest
        assert!(!l.active);
        assert!(l.observe(2, false, false, false));
    }

    #[test]
    fn online_loss_holds_black_until_rescue_even_after_a_long_pause() {
        let mut l = Transition::default();
        assert!(!l.observe(0, true, false, false));
        assert!(l.observe(1, true, true, false));
        let ctx = Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(320., 568.));
        for (time, waiting, active) in [(0., true, true), (2.2, true, true), (30., true, true),
            (30.1, false, true), (30.8, false, true), (31.1, false, false)] {
            let _ = ctx.run(RawInput { time: Some(time), screen_rect: Some(rect), ..Default::default() },
                |ctx| l.draw(ctx, rect, time, true, waiting));
            assert_eq!(l.active, active, "time {time}");
        }
    }
}
