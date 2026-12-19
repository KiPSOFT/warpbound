use super::*;
use services::{card, row, title};
use yorunge_core::economy::Commodity;

fn secondary(ui: &mut Ui, label: impl Into<String>) {
    ui.label(RichText::new(label.into()).size(12.).color(DIM));
}

fn cargo_needed(project: &Value, commodity: Commodity, s: &Simulation) -> (u64, u64, u64) {
    let needed = project["requirements"][commodity.id()]
        .as_u64()
        .unwrap_or(0);
    let delivered = project["delivered"][commodity.id()]
        .as_u64()
        .unwrap_or(0)
        .min(needed);
    let available = (needed - delivered).min(u64::from(s.pilot.cargo_qty(commodity)));
    (needed, delivered, available)
}


pub(in crate::cockpit) fn docked_site(s: &Simulation) -> Option<&yorunge_core::universe::Station> {
    let id = s.pilot.docked_station_id.as_deref()?;
    s.universe
        .find_station(id)
        .map(|(_, station)| station)
        .filter(|station| station.under_construction)
}

fn founder_for<'a>(project: &'a Value, name: Option<&str>) -> Option<&'a Value> {
    let name = name.filter(|name| !name.is_empty())?;
    rows(&project["founders"]).iter().find(|founder| {
        founder["pilot_name"].as_str() == Some(name)
            && founder["tons"].as_u64().is_some_and(|tons| tons > 0)
    })
}

fn own_founder(project: &Value, pilot_name: Option<&str>, en: bool) -> Option<String> {
    let founder = founder_for(project, pilot_name)?;
    Some(format!(
        "{} · {} · {} t · {:.1}% {}",
        tr(en, "Kurucu ortağısınız", "You are a founder"),
        founder["pilot_name"].as_str()?,
        founder["tons"].as_u64()?,
        founder["perk_pct"].as_f64().unwrap_or(0.).clamp(0., 30.),
        tr(en, "açılışta ayrıcalık", "perk at opening"),
    ))
}

pub(in crate::cockpit) fn docked_status(
    ui: &mut Ui,
    s: &Simulation,
    net: &network::Network,
    en: bool,
    show_link: bool,
) -> bool {
    let Some(station) = docked_site(s) else {
        return false;
    };
    let station_name = if en {
        station.name_en.as_deref().unwrap_or(&station.name)
    } else {
        &station.name
    };
    let projects = net.data["station_projects"].as_array();
    let project = projects
        .and_then(|rows| rows.iter().find(|project| project["id"] == station.id));
    let pilot_name = net.online().then_some(s.pilot.pilot_name.as_str());
    status_banner(ui, station_name, project, pilot_name, en, show_link)
}

fn status_banner(
    ui: &mut Ui,
    station_name: &str,
    project: Option<&Value>,
    identity: Option<&str>,
    en: bool,
    show_link: bool,
) -> bool {
    let mut go_to_deliveries = false;
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(33, 26, 16, 235))
        .stroke(Stroke::new(1_f32, GOLD.gamma_multiply(0.65)))
        .corner_radius(8.)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.;
            let status = tr(en, "İNŞA HALİNDE", "UNDER CONSTRUCTION");
            let progress = project.and_then(|p| p["progress_pct"].as_f64());
            ui.colored_label(
                GOLD,
                RichText::new(match progress {
                    Some(progress) => format!(
                        "{status} · {station_name} · {:.0}%",
                        progress.clamp(0., 100.)
                    ),
                    None => format!("{status} · {station_name}"),
                })
                .strong(),
            );
            ui.label(tr(
                en,
                "Pazar, tersane, yakıt ve tamir kapalı. Bu hizmetler için ödeme alınmaz.",
                "Market, shipyard, fuel and repairs are closed. No service payments are accepted.",
            ));
            secondary(ui, tr(
                en,
                "Malzeme teslimatı GPL kazandırmaz; katkınız kurucu payına yazılır.",
                "Material deliveries pay no GPL; they count toward your founder share.",
            ));
            if let Some(founder) = project.and_then(|p| own_founder(p, identity, en)) {
                ui.colored_label(CYAN, RichText::new(founder).strong());
            } else if identity.is_some() && project.is_none() {
                secondary(ui, tr(en, "Kurucu kaydı bekleniyor…", "Waiting for founder records…"));
            } else if identity.is_some() {
                secondary(ui, tr(
                    en,
                    "Adınızı kuruculara eklemek için malzeme teslim edin.",
                    "Deliver materials to add your name to the founders.",
                ));
            } else {
                secondary(ui, tr(
                    en,
                    "Teslimat ve kurucu kaydı için pilot hesabınıza giriş yapın.",
                    "Sign in to deliver materials and have your name recorded as a founder.",
                ));
            }
            if show_link {
                go_to_deliveries = panel_button(
                    ui,
                    tr(en, "Şantiye Teslimatları", "Construction Deliveries"),
                    "",
                    GOLD,
                    0.,
                    true,
                ).clicked();
            }
        });
    go_to_deliveries
}

pub(super) fn projects(
    ui: &mut Ui,
    s: &Simulation,
    net: &network::Network,
    en: bool,
) -> Option<Value> {
    let mut command = None;
    let docked_id = s.pilot.docked_station_id.as_deref();
    for project in rows(&net.data["station_projects"]).iter().filter(|project| {
        project["system_id"] == s.pilot.system_id.as_str()
            && docked_id.is_none_or(|id| project["id"].as_str() == Some(id))
    }) {
        let Some(id) = project["id"].as_str() else {
            continue;
        };
        let active = project["status"] == "active";
        let docked = s.pilot.docked_station_id.as_deref() == Some(id);
        let progress = project["progress_pct"]
            .as_f64()
            .unwrap_or(0.)
            .clamp(0., 100.);
        ui.push_id(id, |ui| {
            card(ui, |ui| {
                title(
                    ui,
                    if active {
                        tr(en, "İSTASYON İNŞAATI", "STATION CONSTRUCTION")
                    } else {
                        tr(en, "İSTASYON HİZMETE AÇILDI", "STATION OPERATIONAL")
                    },
                );
                ui.strong(name_localized(project, en));
                if active {
                    let delivered = project["total_delivered"].as_u64().unwrap_or(0);
                    let required = project["total_required"].as_u64().unwrap_or(0);
                    ui.add(
                        ProgressBar::new(progress as f32 / 100.)
                            .text(format!("{delivered} / {required} t · {progress:.0}%"))
                            .fill(GOLD),
                    );
                    if docked {
                        secondary(ui, tr(
                            en,
                            "Şantiye malzemelerini buradan teslim edebilirsiniz.",
                            "Deliver construction materials here.",
                        ));
                    }
                    let available = Commodity::all().iter()
                        .map(|&commodity| cargo_needed(project, commodity, s).2)
                        .sum::<u64>();
                    for &commodity in Commodity::all() {
                        let (needed, delivered, _) = cargo_needed(project, commodity, s);
                        if needed > 0 {
                            let item = english::name(en, commodity.id(), commodity.name_tr());
                            secondary(ui, format!("{item} · {delivered}/{needed} t"));
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if docked {
                            if !net.online() {
                                secondary(ui, tr(en, "Malzeme teslimi için pilot hesabınıza giriş yapın.", "Sign in to a pilot account to deliver materials."));
                            } else if net.frontier_busy() {
                                ui.spinner();
                                secondary(ui, tr(en, "Sunucu yanıtı bekleniyor…", "Waiting for the server…"));
                            } else if available == 0 {
                                secondary(ui, tr(en, "Ambarda şantiyenin ihtiyaç duyduğu malzeme yok.", "Your cargo hold has none of the required materials."));
                            }
                            if net.online() {
                                let label = format!("{} ({available} t)", tr(en, "Malzeme Teslim Et", "Deliver Materials"));
                                if panel_button(
                                    ui, &label, "", GOLD, 188., !net.frontier_busy() && available > 0,
                                ).clicked() {
                                    command = Some(json!({"cmd":"contribute_station","project_id":id}));
                                }
                            }
                        } else {
                            let preview = yorunge_core::flight::preview_route(
                                &s.universe, &s.pilot.system_id, s.pilot.pos, &s.pilot.ship,
                                s.pilot.fuel, &s.pilot.system_id, Some(id), None,
                            );
                            if panel_button(
                                ui, tr(en, "Şantiyeye Uç", "Fly to Site"), "", GOLD, 122., preview.can_start,
                            ).clicked() {
                                command = Some(json!({"cmd":"start_autopilot","system_id":s.pilot.system_id,"station_id":id}));
                            }
                        }
                    });
                }

                let founders = rows(&project["founders"]);
                if !founders.is_empty() {
                    let own = founder_for(
                        project, net.online().then_some(s.pilot.pilot_name.as_str()),
                    );
                    egui::CollapsingHeader::new(tr(en, "Kurucu Ortaklar", "Founders"))
                        .default_open(docked)
                        .show(ui, |ui| {
                            for f in founders {
                                let pilot = f["pilot_name"].as_str().unwrap_or_default();
                                let share = f["share_pct"].as_f64().unwrap_or(0.);
                                let perk = f["perk_pct"].as_f64().unwrap_or(0.).clamp(0., 30.);
                                let tons = f["tons"].as_u64().unwrap_or(0);
                                let status = if active {
                                    tr(en, "Açılışta ayrıcalık", "Perk at opening")
                                } else {
                                    tr(en, "Görev bonusu ve ikmal indirimi", "Mission bonus and service discount")
                                };
                                let is_you = own.is_some_and(|own| std::ptr::eq(own, f));
                                let label = format!(
                                    "{pilot}{} · {tons} t · {share:.1}% {} · {perk:.1}% {status}",
                                    if is_you {
                                        tr(en, " (siz)", " (you)")
                                    } else {
                                        ""
                                    },
                                    tr(en, "pay", "share"),
                                );
                                if is_you {
                                    ui.colored_label(CYAN, RichText::new(label).strong());
                                } else {
                                    secondary(ui, label);
                                }
                            }
                        });
                }
            });
        });
    }
    command
}

pub(super) fn founder_perk(net: &network::Network, s: &Simulation) -> f64 {
    if !net.online() {
        return 0.;
    }
    let Some(station_id) = s.pilot.docked_station_id.as_deref() else {
        return 0.;
    };
    rows(&net.data["station_projects"])
        .iter()
        .find(|project| project["id"] == station_id && project["status"] == "completed")
        .and_then(|project| {
            rows(&project["founders"])
                .iter()
                .find(|f| f["pilot_name"] == s.pilot.pilot_name.as_str())
        })
        .and_then(|founder| founder["perk_ratio"].as_f64())
        .unwrap_or_default()
        .clamp(0., 0.30)
}

fn valid_planet_name(name: &str) -> bool {
    let name = name.trim();
    (2..=32).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "ÇĞİÖŞÜçğıöşü '-".contains(c))
}

pub(super) fn name_planets(
    ui: &mut Ui,
    d: &Value,
    net: &mut network::Network,
    en: bool,
) -> Option<Value> {
    if !net.can_name_planets() {
        return None;
    }
    let mut command = None;
    let waiting = net.frontier_busy();
    let bodies = rows(&net.data["exploration"]["namable_bodies"]);
    card(ui, |ui| {
        title(ui, tr(en, "GEZEGEN İSİMLENDİRME", "NAME A PLANET"));
        secondary(
            ui,
            tr(
                en,
                "Ad kalıcıdır. 2–32 harf, rakam, boşluk, kısa çizgi veya kesme işareti kullanın.",
                "Names are permanent. Use 2–32 letters, digits, spaces, hyphens or apostrophes.",
            ),
        );
        for body in bodies {
            let Some(id) = body["body_id"].as_str() else {
                continue;
            };
            let system = rows(&d["systems"])
                .iter()
                .find(|s| s["id"] == body["system_id"]);
            let current = system
                .and_then(|s| rows(&s["bodies"]).iter().find(|b| b["id"] == id))
                .map(|b| name_localized(b, en))
                .or_else(|| body["current_name"].as_str())
                .unwrap_or(id);
            let input = net.planet_names.entry(id.into()).or_default();
            ui.push_id(id, |ui| {
                row(
                    ui,
                    287.,
                    |ui| {
                        ui.strong(current);
                        if let Some(sys) = system {
                            secondary(ui, name_localized(sys, en));
                        }
                    },
                    |ui| {
                        ui.add_enabled(!waiting, TextEdit::singleline(input)
                            .min_size(vec2(0.,if touch_panel(ui) { NAV_TOUCH } else { 0. }))
                            .char_limit(32)
                            .desired_width(152.)
                            .hint_text(tr(en, "Gezegen adı", "Planet name")));
                        if panel_button(
                            ui, tr(en, "Adı Kaydet", "Save Name"), "", GOLD, 112.,
                            !waiting && valid_planet_name(input),
                        ).clicked() {
                            command = Some(json!({"cmd":"name_planet","body_id":id,"custom_name":input.trim()}));
                        }
                    },
                );
            });
        }
        if waiting {
            ui.spinner();
        }
    });
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planet_names_match_server_length_and_alphabet() {
        assert!(valid_planet_name("  Öz'lü-2 "));
        assert!(!valid_planet_name("X"));
        assert!(!valid_planet_name("Artemis!"));
        assert!(!valid_planet_name(&"Ç".repeat(33)));
    }


    #[test]
    fn docked_banner_distinguishes_founders_guests_and_operational_ports() {
        let mut s = Simulation::new();
        s.pilot.docked_station_id = Some("merkez_limani".into());
        assert!(docked_site(&s).is_none());
        s.universe.systems[0].stations[0].under_construction = true;
        assert!(docked_site(&s).is_some());

        let project = json!({
            "progress_pct": 38,
            "founders": [
                {"pilot_name":"Deniz","tons":3,"perk_pct":9.4},
                {"pilot_name":"Ece","tons":7,"perk_pct":21.8},
                {"pilot_name":"Ada","tons":0,"perk_pct":0}
            ]
        });
        fn labels(shape: &egui::epaint::Shape, output: &mut String) {
            match shape {
                egui::epaint::Shape::Vec(children) => {
                    for child in children {
                        labels(child, output);
                    }
                }
                egui::epaint::Shape::Text(text) => {
                    output.push_str(&text.galley.job.text);
                    output.push('\n');
                }
                _ => {}
            }
        }
        let render = |name: Option<&str>| {
            let ctx = Context::default();
            let frame = ctx.run(RawInput::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    status_banner(ui, "Test Karakolu", Some(&project), name, true, true);
                });
            });
            let mut output = String::new();
            for clip in frame.shapes {
                labels(&clip.shape, &mut output);
            }
            output
        };
        let founder = render(Some("Deniz"));
        assert!(founder.contains("UNDER CONSTRUCTION · Test Karakolu · 38%"), "{founder}");
        assert!(founder.contains("No service payments"), "{founder}");
        assert!(founder.contains("pay no GPL"), "{founder}");
        assert!(founder.contains("You are a founder · Deniz · 3 t · 9.4% perk at opening"), "{founder}");
        assert!(!founder.contains("Ece"), "{founder}");
        assert!(render(None).contains("Sign in to deliver materials"));
        let unconfirmed = render(Some("Ada"));
        assert!(unconfirmed.contains("Deliver materials to add your name"));
        assert!(!unconfirmed.contains("You are a founder"));
    }

    #[test]
    fn contribution_is_limited_to_cargo_and_outstanding_tons() {
        let mut sim = Simulation::new();
        sim.pilot.cargo.clear();
        sim.pilot.add_cargo(Commodity::Metal, 6);
        let project = json!({"requirements":{"metal":20},"delivered":{"metal":17}});
        assert_eq!(cargo_needed(&project, Commodity::Metal, &sim), (20, 17, 3));
        assert_eq!(cargo_needed(&project, Commodity::Gida, &sim), (0, 0, 0));
    }
}
