use super::*;

const STARTER: &str = "gorev_ilk_kurye";
const GUEST_KEY: &str = "warpbound_first_flight_guest_v1";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Progress {
    delivered: bool,
    target: Option<String>,
    warp_to: Option<String>,
    warped: bool,
    docked: bool,
    refueled: bool,
}

impl Progress {
    fn from_json(v: &Value) -> Self {
        Self {
            delivered: v["delivered"] == true,
            target: v["target"].as_str().map(str::to_owned),
            warp_to: v["warp_to"].as_str().map(str::to_owned),
            warped: v["warped"] == true,
            docked: v["docked"] == true,
            refueled: v["refueled"] == true,
        }
    }

    fn json(&self) -> Value {
        json!({"delivered":self.delivered,"target":self.target,"warp_to":self.warp_to,
            "warped":self.warped,"docked":self.docked,"refueled":self.refueled})
    }

    fn steps(&self) -> [bool; 5] {
        [
            self.delivered,
            self.target.is_some(),
            self.warped,
            self.docked,
            self.refueled,
        ]
    }

    fn observe(&mut self, s: &Simulation, delivered: bool) {
        let p = &s.pilot;
        self.delivered |= delivered;
        if !self.delivered {
            return;
        }
        // Retain the destination even when docking auto-delivers and removes the mission.
        self.docked |= self
            .target
            .as_deref()
            .zip(p.docked_station_id.as_deref())
            .is_some_and(|(target, station)| target == station);
        let matches_active = |target: &str| {
            p.active_missions
                .iter()
                .any(|m| m.id != STARTER && m.target_station_id == target)
        };
        if !self.docked && !self.target.as_deref().is_some_and(matches_active) {
            if let Some(m) = p
                .active_missions
                .iter()
                .filter(|m| m.id != STARTER)
                .find(|m| m.target_system_id != p.system_id)
                .or_else(|| p.active_missions.iter().find(|m| m.id != STARTER))
            {
                self.target = Some(m.target_station_id.clone());
            }
        }
        if self.target.is_none() {
            return;
        }
        if self.warp_to.as_deref() == Some(p.system_id.as_str()) {
            self.warped = true;
            self.warp_to = None;
        }
        if !self.warped {
            self.warp_to = p
                .autopilot
                .as_ref()
                .filter(|a| a.target_system_id != p.system_id)
                .map(|a| a.target_system_id.clone());
        }
        self.docked |= self
            .target
            .as_deref()
            .zip(p.docked_station_id.as_deref())
            .is_some_and(|(target, station)| target == station);
    }
}

#[derive(Default)]
pub(super) struct Checklist {
    key: Option<String>,
    progress: Option<Progress>,
    pending_refuel: bool,
    collapsed: bool,
    short_expanded: bool,
}

fn account_key(pilot: &str) -> String {
    let encoded: String = pilot.bytes().map(|b| format!("{b:02x}")).collect();
    format!("warpbound_first_flight_account_v1_{encoded}")
}

impl Checklist {
    pub(super) fn observe_refuel(&mut self) {
        self.pending_refuel = true;
    }

    pub(super) fn update(&mut self, s: &Simulation, net: &mut network::Network) {
        if !net.initialized || net.resuming() {
            return;
        }
        let online = net.online();
        let key = if online {
            account_key(&net.name)
        } else {
            GUEST_KEY.into()
        };
        let migrated = std::mem::take(&mut net.first_flight_registered);
        let switched = self.key.as_deref() != Some(key.as_str());
        if switched {
            let guest_progress = if migrated && self.key.as_deref() == Some(GUEST_KEY) {
                self.progress.clone()
            } else {
                None
            };
            self.progress = storage::read(&key)
                .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                .map(|v| Progress::from_json(&v))
                .or(guest_progress);
            self.key = Some(key.clone());
            self.collapsed = false;
            self.short_expanded = false;
        }
        let had = self.progress.clone();
        if self.progress.is_none() && s.pilot.active_missions.iter().any(|m| m.id == STARTER) {
            self.progress = Some(Progress::default());
        }
        let refueled = std::mem::take(&mut self.pending_refuel)
            | std::mem::take(&mut net.first_flight_refueled);
        let Some(progress) = &mut self.progress else {
            return;
        };
        let delivered = if online {
            net.data["completed_missions"]
                .as_array()
                .is_some_and(|items| items.iter().any(|m| m["pilot_name"] == net.name))
        } else {
            !s.completed_missions.is_empty()
        };
        progress.observe(s, delivered);
        if refueled && progress.docked {
            progress.refueled = true;
        }
        if (switched && migrated) || had.as_ref() != Some(progress) {
            storage::write(&key, Some(&progress.json().to_string()));
        }
    }

    pub(super) fn draw(&mut self, ctx: &Context, en: bool, top: f32, short: bool) {
        let Some(progress) = self.progress.as_ref() else {
            return;
        };
        let Some(data) = guide::first_flight_data() else {
            return;
        };
        let Some(items) = data["items"].as_array() else {
            return;
        };
        let steps = progress.steps();
        let done = steps.iter().filter(|&&v| v).count();
        if done == steps.len() {
            return;
        }
        let width = (ctx.screen_rect().width() * 0.42).clamp(152., 222.);
        let success = Color32::from_rgb(104, 227, 167);
        let collapsed = if short {
            !self.short_expanded
        } else {
            self.collapsed
        };
        Area::new("first-flight-checklist".into())
            .fixed_pos(pos2(14., top))
            .show(ctx, |ui| {
                panel().show(ui, |ui| {
                    ui.set_max_width(width);
                    ui.spacing_mut().item_spacing.y = 4.;
                    ui.spacing_mut().interact_size.y = 15.;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{}  {done}/5",
                                data[tr(en, "title_tr", "title_en")]
                                    .as_str()
                                    .unwrap_or_default()
                            ))
                            .size(13.)
                            .strong()
                            .color(GOLD),
                        );
                        let caption = if collapsed { "+" } else { "−" };
                        let toggle =
                            Button::new(caption).min_size(if ctx.screen_rect().width() < 850. {
                                vec2(44., 44.)
                            } else {
                                vec2(18., 15.)
                            });
                        if ui
                            .add(toggle)
                            .on_hover_text(tr(en, "Listeyi aç/kapat", "Expand/collapse checklist"))
                            .clicked()
                        {
                            if short {
                                self.short_expanded = !self.short_expanded;
                            } else {
                                self.collapsed = !self.collapsed;
                            }
                        }
                    });
                    if if short {
                        !self.short_expanded
                    } else {
                        self.collapsed
                    } {
                        return;
                    }
                    ui.add_space(4.);
                    for (i, (item, checked)) in items.iter().zip(steps).enumerate() {
                        ui.horizontal(|ui| {
                            // Draw the check in vectors so it works with every platform font.
                            let (r, _) = ui.allocate_exact_size(vec2(12., 12.), Sense::hover());
                            let col = if checked { success } else { DIM };
                            ui.painter().rect_stroke(
                                r.shrink(1.),
                                2.,
                                Stroke::new(1_f32, col),
                                StrokeKind::Inside,
                            );
                            if checked {
                                ui.painter().line_segment(
                                    [r.min + vec2(3., 6.), r.min + vec2(5., 8.)],
                                    Stroke::new(1.4_f32, col),
                                );
                                ui.painter().line_segment(
                                    [r.min + vec2(5., 8.), r.min + vec2(9., 4.)],
                                    Stroke::new(1.4_f32, col),
                                );
                            }
                            let raw = item[tr(en, "key", "key_en")].as_str().unwrap_or_default();
                            let label = raw.split_once(". ").map_or(raw, |(_, title)| title);
                            let response =
                                ui.label(RichText::new(label).size(11.5).color(if checked {
                                    success
                                } else if steps.iter().position(|&v| !v) == Some(i) {
                                    WHITE
                                } else {
                                    DIM
                                }));
                            if let Some(detail) = item[tr(en, "tr", "en")].as_str() {
                                response.on_hover_text(detail.replace('→', "›"));
                            }
                        });
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checklist_is_visible_until_the_final_step_then_hidden_even_after_reload() {
        fn collect(shape: &egui::epaint::Shape, labels: &mut String) {
            match shape {
                egui::epaint::Shape::Vec(v) => v.iter().for_each(|s| collect(s, labels)),
                egui::epaint::Shape::Text(t) => {
                    labels.push_str(&t.galley.job.text);
                    labels.push('\n');
                }
                _ => {}
            }
        }
        for (en, width, expected, last) in [
            (false, 1440., "İlk Uçuş", "Yakıt ikmali yap"),
            (true, 390., "First Flight", "Refuel at the station"),
        ] {
            let ctx = Context::default();
            let mut hud = Checklist {
                progress: Some(Progress {
                    delivered: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            let input = || RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 750.))),
                ..Default::default()
            };
            let _ = ctx.run(input(), |ctx| hud.draw(ctx, en, 148., false));
            let output = ctx.run(input(), |ctx| hud.draw(ctx, en, 148., false));
            let mut labels = String::new();
            for clip in output.shapes {
                collect(&clip.shape, &mut labels);
            }
            assert!(
                labels.contains(&format!("{expected}  1/5")) && labels.contains(last),
                "{labels}"
            );

            let progress = hud.progress.as_mut().unwrap();
            progress.target = Some("kusak_rafinerisi".into());
            progress.warped = true;
            progress.docked = true;

            let output = ctx.run(input(), |ctx| hud.draw(ctx, en, 148., false));
            labels.clear();
            for clip in output.shapes {
                collect(&clip.shape, &mut labels);
            }
            assert!(labels.contains(&format!("{expected}  4/5")) && labels.contains(last));

            hud.progress.as_mut().unwrap().refueled = true;
            let output = ctx.run(input(), |ctx| hud.draw(ctx, en, 148., false));
            assert!(
                output.shapes.is_empty(),
                "completed checklist still visible"
            );

            let saved = hud.progress.unwrap().json();
            let mut reopened = Checklist {
                progress: Some(Progress::from_json(&saved)),
                ..Default::default()
            };
            let output = Context::default().run(input(), |ctx| reopened.draw(ctx, en, 148., false));
            assert!(output.shapes.is_empty(), "completed checklist reappeared");
        }
    }

    #[test]
    fn checklist_requires_real_flight_and_keeps_autodelivered_dock() {
        let mut s = Simulation::new();
        let mut p = Progress::default();
        p.observe(&s, false);
        assert_eq!(p.steps(), [false; 5]);
        p.observe(&s, true);
        assert_eq!(p.steps(), [true, false, false, false, false]);
        let mut m = s.pilot.active_missions[0].clone();
        m.id = "another".into();
        m.target_station_id = "kusak_rafinerisi".into();
        m.target_system_id = "kusak".into();
        s.pilot.active_missions = vec![m];
        p.observe(&s, false);
        assert_eq!(p.steps(), [true, true, false, false, false]);
        // Another dock should not count as this mission's destination.
        s.pilot.docked_station_id = Some("merkez_limani".into());
        p.observe(&s, false);
        assert!(!p.docked);
        s.pilot.docked_station_id = None;
        let start = s.handle_command_json(r#"{"cmd":"start_autopilot","system_id":"kusak"}"#);
        assert_eq!(serde_json::from_str::<Value>(&start).unwrap()["ok"], true);
        p.observe(&s, false);
        assert_eq!(p.warp_to.as_deref(), Some("kusak"));
        assert!(!p.warped);
        s.pilot.system_id = "kusak".into();
        s.pilot.autopilot = None;
        s.pilot.docked_station_id = Some("kusak_rafinerisi".into());
        s.pilot.active_missions.clear();
        p.observe(&s, false);
        assert_eq!(p.steps(), [true, true, true, true, false]);
        assert_eq!(p, Progress::from_json(&p.json()));
        assert_ne!(account_key("pilot-A"), account_key("pilot-B"));
    }
}
