use super::*;

const PANEL: &str = "cockpit-quick-galaxy-chat";
const FIELD: &str = "quick-galaxy-chat-input";

#[derive(Default)]
pub(super) struct QuickChat {
    pub(super) open: bool,
    focus: bool,
}

impl QuickChat {
    pub(super) fn show(&mut self) {
        self.open = true;
        self.focus = true;
    }

    pub(super) fn close(&mut self, ctx: &Context) {
        self.open = false;
        self.focus = false;
        ctx.memory_mut(|m| m.surrender_focus(Id::new(FIELD)));
    }

    pub(super) fn draw(
        &mut self,
        ctx: &Context,
        en: bool,
        touch: bool,
        net: &mut network::Network,
        data: &Value,
        toast: Option<&str>,
    ) -> Option<Value> {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.close(ctx);
            return None;
        }
        let screen = ctx.screen_rect();
        let w = (screen.width() - 40.).clamp(100., 468.);
        let history_h = (screen.height() * 0.26).clamp(42., 188.);
        let system = data["system_id"].as_str().unwrap_or_default();
        let mut close = false;
        let mut result = None;
        egui::Window::new(PANEL)
            .id(Id::new(PANEL))
            .order(Order::Foreground)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .anchor(
                if touch {
                    Align2::CENTER_TOP
                } else {
                    Align2::LEFT_TOP
                },
                if touch { vec2(0., 55.) } else { vec2(14., 62.) },
            )
            .default_width(w)
            .frame(panel().fill(Color32::from_rgba_unmultiplied(11, 18, 30, 244)))
            .show(ctx, |ui| {
                ui.set_width(w);
                ui.horizontal(|ui| {
                    ui.colored_label(
                        CYAN,
                        RichText::new(tr(en, "GALAKSİ SOHBETİ", "GALAXY CHAT")).strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = ui
                            .add(
                                Button::new(tr(en, "Kapat", "Close"))
                                    .min_size(vec2(52., if touch { mobile::TARGET } else { 25. })),
                            )
                            .on_hover_text("Esc")
                            .clicked();
                    });
                });
                ui.separator();
                ScrollArea::vertical()
                    .id_salt("quick-galaxy-history")
                    .stick_to_bottom(true)
                    .max_height(history_h)
                    .min_scrolled_height(history_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if !system.is_empty() {
                            nav::services::galaxy_history(ui, data, en, net);
                        } else {
                            nav::services::galaxy_history(ui, &net.data, en, net);
                        }
                    });
                if !net.can_chat() {
                    ui.colored_label(
                        DIM,
                        tr(en, "Sunucu bağlantısı bekleniyor.", "Waiting for server."),
                    );
                } else if net.sending() {
                    ui.colored_label(DIM, tr(en, "Gönderiliyor…", "Sending…"));
                } else if let Some(message) = toast.filter(|s| !s.is_empty()) {
                    ui.label(RichText::new(message).color(DIM).size(11.));
                }
                let focus = self.focus && net.can_chat();
                self.focus &= !focus;
                result = nav::services::galaxy_compose(ui, en, net, Id::new(FIELD), touch, focus);
            });
        if close {
            self.close(ctx);
        }
        result
    }
}

impl Interface {
    pub(super) fn handle_quick_chat_key(&mut self, key: KeyCode, ctx: &Context) -> bool {
        if self.quick_chat.open {
            if key == KeyCode::Escape {
                self.quick_chat.close(ctx);
            }
            return true;
        }
        if key != KeyCode::KeyC || self.entry.is_some() || self.menu || self.net.session_replaced {
            return false;
        }
        let modifiers = ctx.input(|i| i.modifiers);
        if !ctx.wants_keyboard_input() && !modifiers.command && !modifiers.alt {
            self.quick_chat.show();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, repeat: bool) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat,
            modifiers: Modifiers::NONE,
        }
    }

    fn input(at: f64, width: f32, height: f32, events: Vec<Event>) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
            time: Some(at),
            events,
            ..Default::default()
        }
    }

    fn history() -> Value {
        json!({"remote_players":[], "galaxy_chat":[
            {"id":1,"pilot_name":"Guest 004","text":"Docking corridor is clear","system_id":"merkez"},
            {"id":2,"pilot_name":"Courier","text":"Heading out for the Belt","system_id":"merkez"}
        ]})
    }

    fn contains(shape: &egui::epaint::Shape, needle: &str) -> bool {
        match shape {
            egui::epaint::Shape::Text(t) => t.galley.job.text.contains(needle),
            egui::epaint::Shape::Vec(children) => children.iter().any(|s| contains(s, needle)),
            _ => false,
        }
    }

    #[test]
    fn cockpit_shortcut_focuses_shared_draft_and_sends_exactly_once() {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        ui.en = true;
        ui.net.data = history();
        let mut sim = Simulation::new();
        assert!(ui.handle_quick_chat_key(KeyCode::KeyC, &ctx));
        let mut seen = false;
        for tick in 0..3 {
            let initial = if tick == 0 {
                vec![key(Key::C, false), Event::Text("c".into())]
            } else {
                vec![]
            };
            let out = ctx.run(input(tick as f64 / 10., 1280., 720., initial), |c| {
                ui.show(c, &mut sim, &mut None, (0., 0.));
            });
            seen |= out
                .shapes
                .iter()
                .any(|s| contains(&s.shape, "Docking corridor is clear"));
        }
        assert!(seen, "history must actually be visible");
        assert!(ctx.memory(|m| m.has_focus(Id::new(FIELD))));
        assert_eq!(ui.net.messages[2], "", "opening key leaked into the draft");
        let _ = ctx.run(
            input(0.4, 1280., 720., vec![Event::Text("Selam pilotlar".into())]),
            |c| ui.show(c, &mut sim, &mut None, (0., 0.)),
        );
        let _ = ctx.run(input(0.5, 1280., 720., vec![key(Key::Enter, false)]), |c| {
            ui.show(c, &mut sim, &mut None, (0., 0.))
        });
        assert_eq!(ui.net.queued_galaxy_messages(), ["Selam pilotlar"]);
        let _ = ctx.run(input(0.6, 1280., 720., vec![key(Key::Enter, true)]), |c| {
            ui.show(c, &mut sim, &mut None, (0., 0.))
        });
        assert_eq!(ui.net.queued_galaxy_messages().len(), 1);
        assert!(ui.handle_quick_chat_key(KeyCode::Escape, &ctx));
        assert!(!ui.quick_chat.open && !ui.menu);
        assert!(!ctx.memory(|m| m.has_focus(Id::new(FIELD))));
    }

    #[test]
    fn navigation_composer_sends_only_from_the_focused_input() {
        let ctx = Context::default();
        let mut ui = Interface::new(&ctx);
        ui.net.data = history();
        ui.net.messages[2] = "  Merkez selam  ".into();
        let snapshot = json!({"system_id":"merkez"});
        let mut cmd = None;
        let id = Id::new("galaxy-nav-input");
        let mut frame = |at, events, focus| {
            let _ = ctx.run(input(at, 1280., 720., events), |c| {
                if focus {
                    c.memory_mut(|m| m.request_focus(id));
                }
                CentralPanel::default().show(c, |p| {
                    cmd = nav::services::comms(p, &snapshot, false, &mut ui.net);
                });
            });
            cmd.take()
        };
        assert!(frame(0.1, vec![key(Key::Enter, false)], false).is_none());
        let released = Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert!(frame(0.2, vec![released], true).is_none());
        assert!(ctx.memory(|m| m.has_focus(id)));
        assert_eq!(
            frame(0.3, vec![key(Key::Enter, false)], false).unwrap()["text"],
            "Merkez selam"
        );
    }

    #[test]
    fn quick_chat_fits_portrait_and_short_landscape() {
        for (width, height) in [(320., 568.), (390., 844.), (667., 270.)] {
            let ctx = Context::default();
            let mut quick = QuickChat::default();
            let mut net = network::Network::default();
            net.data = history();
            quick.show();
            for tick in 0..3 {
                let _ = ctx.run(input(tick as f64 / 10., width, height, vec![]), |c| {
                    assert!(quick
                        .draw(c, false, true, &mut net, &Value::Null, None)
                        .is_none());
                });
            }
            let frame = ctx.memory(|m| m.area_rect(Id::new(PANEL))).unwrap();
            assert!(
                frame.left() >= 0.
                    && frame.right() <= width + 1.
                    && frame.top() >= 0.
                    && frame.bottom() <= height,
                "{frame:?}"
            );
            assert!(ctx.memory(|m| m.has_focus(Id::new(FIELD))));
        }
    }
}
