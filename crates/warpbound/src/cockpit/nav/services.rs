use super::*;
const BORDER: Color32 = Color32::from_rgb(33, 51, 74);
const BG: Color32 = Color32::from_rgb(11, 18, 30);
const TILE: Color32 = Color32::from_rgb(16, 25, 40);
pub(super) fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .inner_margin(16)
        .corner_radius(10)
        .fill(BG)
        .stroke(Stroke::new(1_f32, BORDER))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.;
            body(ui);
        });
}
fn pair(ui: &mut Ui, mut body: impl FnMut(&mut Ui, usize)) {
    if ui.available_width() < 790. {
        body(ui, 0);
        body(ui, 1);
        return;
    }
    let width = ui.available_width() - 18.;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 18.;
        for (i, f) in [0.535, 0.465].into_iter().enumerate() {
            ui.allocate_ui_with_layout(vec2(width * f, 0.), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width * f);
                ui.spacing_mut().item_spacing.x = 8.;
                body(ui, i);
            });
        }
    });
}
pub(super) fn title(ui: &mut Ui, t: &str) {
    ui.label(
        RichText::new(t)
            .strong()
            .size(13.)
            .extra_letter_spacing(1.15)
            .color(CYAN),
    );
}
fn meta(ui: &mut Ui, t: impl ToString) {
    ui.label(RichText::new(t.to_string()).color(DIM).size(12.));
}
fn heading(ui: &mut Ui, t: &str, value: String) {
    if touch_panel(ui) {
        title(ui,t);
        ui.label(RichText::new(value).monospace().color(GOLD));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        title(ui, t);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).monospace().color(GOLD));
        });
    });
}
fn list(ui: &mut Ui, id: &str, h: f32, body: impl FnOnce(&mut Ui)) {
    // The main navigation panel already scrolls. Nested touch scrollers
    // otherwise trap a drag inside a mission or chat list.
    if touch_panel(ui) {
        ui.push_id(id, body);
        return;
    }
    ScrollArea::vertical()
        .id_salt(id)
        .min_scrolled_height(h)
        .max_height(h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 10.).max(120.));
            body(ui);
        });
}
fn chat_log(ui: &mut Ui, id: &str, height: f32, body: impl FnOnce(&mut Ui)) {
    if touch_panel(ui) {
        ui.push_id(id, body);
    } else {
        ScrollArea::vertical()
            .id_salt(id)
            .stick_to_bottom(true)
            .min_scrolled_height(height.min(150.))
            .max_height(height)
            .auto_shrink([false,false])
            .show(ui, body);
    }
}
pub(super) fn row(
    ui: &mut Ui,
    right: f32,
    info: impl FnOnce(&mut Ui),
    actions: impl FnOnce(&mut Ui),
) {
    Frame::new()
        .inner_margin(Margin::symmetric(12, 9))
        .fill(TILE)
        .corner_radius(8)
        .stroke(Stroke::new(1_f32, Color32::from_rgb(38, 58, 84)))
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_width(width);
            ui.spacing_mut().item_spacing = vec2(8., 3.);
            if touch_panel(ui) || width < right + 148. {
                info(ui);
                ui.add_space(5.);
                ui.horizontal_wrapped(|ui| {
                    if touch_panel(ui) { ui.spacing_mut().item_spacing = vec2(8.,7.); }
                    actions(ui);
                });
            } else {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(width - right - 8., 0.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(width - right - 8.);
                            ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                            info(ui);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        vec2(right, 26.),
                        Layout::left_to_right(Align::Center),
                        actions,
                    );
                });
            }
        });
}
pub(super) fn station(d: &Value) -> Option<&Value> {
    rows(&d["systems"])
        .iter()
        .flat_map(|sys| rows(&sys["stations"]))
        .find(|st| st["id"] == d["docked_station_id"])
}
fn act(ui: &mut Ui, t: &str, color: Color32, w: f32, enabled: bool) -> bool {
    panel_button(ui, t, "", color, w, enabled).clicked()
}
pub(in crate::cockpit) fn money(n: i64) -> String {
    let mut result = String::new();
    for (i, ch) in n.unsigned_abs().to_string().chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.insert(0, '.');
        }
        result.insert(0, ch);
    }
    if n < 0 {
        result.insert(0, '-');
    }
    format!("{result} GPL")
}
pub(super) fn trade(ui: &mut Ui, s: &Simulation, d: &Value, en: bool) -> Option<Value> {
    let mut cmd = None;
    card(ui, |ui| {
        heading(
            ui,
            tr(en, "AMBAR DURUMU", "CARGO HOLD"),
            format!("{} / {} t", d["cargo_used"], d["cargo_cap"]),
        );
        if rows(&d["cargo"]).is_empty() {
            meta(ui, tr(en, "Ambar boş.", "Cargo hold empty."));
        }
        ui.horizontal_wrapped(|ui| {
            for v in rows(&d["cargo"]) {
                Frame::new()
                    .corner_radius(5)
                    .inner_margin(5)
                    .fill(TILE)
                    .show(ui, |ui| {
                        ui.label(format!("{}  ·  {} t", name(v), v["amount"]));
                    });
            }
        });
    });
    card(ui, |ui| {
        let st = station(d);
        heading(
            ui,
            tr(en, "İSTASYON PAZARI", "STATION MARKET"),
            st.map(name)
                .unwrap_or(tr(en, "Yanaşma gerekli", "Docking required"))
                .into(),
        );
        if super::frontier::docked_site(s).is_some() {
            meta(ui, tr(en, "Şantiyede pazar yok. Malzemeleri Görevler sekmesinden teslim edin.", "There is no market at the construction site. Deliver materials in Missions."));
            return;
        }
        if st.is_none() {
            meta(
                ui,
                tr(
                    en,
                    "Ticaret yapmak için bir istasyona yanaşın.",
                    "Dock at a station to trade.",
                ),
            );
            return;
        }
        for item in rows(&d["market"]) {
            let owned = item["owned"].as_u64().unwrap_or(0);
            let buy = item["buy_price"].as_i64().unwrap_or(0);
            let sell = item["sell_price"].as_i64().unwrap_or(0);
            row(
                ui,
                354.,
                |ui| {
                    ui.strong(name(item));
                    meta(
                        ui,
                        format!(
                            "{} {} t  ·  {} {} t",
                            tr(en, "Stok", "Stock"),
                            item["stock"],
                            tr(en, "Sizde", "Owned"),
                            owned
                        ),
                    );
                    meta(
                        ui,
                        format!(
                            "{} {}  ·  {} {}",
                            tr(en, "Alış", "Buy"),
                            money(buy),
                            tr(en, "Satış", "Sell"),
                            money(sell)
                        ),
                    );
                },
                |ui| {
                    for (is_buy, amount, label, width, color) in [
                        (true, 1, tr(en, "+1 Al", "+1 Buy"), 70., WHITE),
                        (true, 5, tr(en, "+5 Al", "+5 Buy"), 70., WHITE),
                        (false, 1, tr(en, "-1 Sat", "-1 Sell"), 70., CYAN),
                        (false, owned, tr(en, "Hepsini Sat", "Sell All"), 106., GOLD),
                    ] {
                        let enabled = if is_buy {
                            amount <= s.pilot.cargo_free() as u64
                                && item["stock"].as_f64().unwrap_or(0.) >= amount as f64
                                && s.pilot.credits >= buy * amount as i64
                        } else {
                            owned > 0
                        };
                        if act(ui, label, color, width, enabled) {
                            cmd = Some(
                                json!({"cmd":if is_buy{"buy_commodity"}else{"sell_commodity"},"commodity":item["id"],"amount":amount}),
                            );
                        }
                    }
                },
            );
        }
    });
    cmd
}
pub(super) fn missions(
    ui: &mut Ui,
    d: &Value,
    en: bool,
    history: &[(String, i64)],
) -> Option<Value> {
    let mut cmd = None;
    let docked_id = d["docked_station_id"].as_str();
    pair(ui, |ui, side| {
        card(ui, |ui| {
            let active = side == 0;
            if !active && docked_id.is_none() {
                meta(ui, tr(en, "Görev almak için bir istasyona yanaşın.", "Dock at a station to accept missions."));
                return;
            }
            title(
                ui,
                if active {
                    tr(en, "AKTİF GÖREVLERİNİZ", "ACTIVE MISSIONS")
                } else {
                    tr(
                        en,
                        "BU İSTASYONUN GÖREV PANOSU",
                        "THIS STATION'S MISSION BOARD",
                    )
                },
            );
            let key = if active {
                "active_missions"
            } else {
                "board_missions"
            };
            list(ui, key, 324., |ui| {
                let mut empty = true;
                for m in rows(&d[key]) {
                    let here = docked_id.is_some_and(|id| m["target_station_id"].as_str() == Some(id));
                    if !active && (here || m["origin_station_id"].as_str() != docked_id) {
                        continue;
                    }
                    empty = false;
                    let have = rows(&d["cargo"])
                        .iter()
                        .find(|v| v["id"] == m["commodity"])
                        .and_then(|v| v["amount"].as_u64())
                        .unwrap_or(0);
                    let needed = m["amount"].as_u64().unwrap_or(0);
                    let courier = m["kind"] == "kurye";
                    row(
                        ui,
                        90.,
                        |ui| {
                            let badge = if courier {
                                tr(en, "KURYE", "COURIER")
                            } else {
                                tr(en, "NAKLİYE", "FREIGHT")
                            };
                            let mut job = egui::text::LayoutJob::default();
                            let tint = if courier { CYAN } else { GOLD };
                            job.append(
                                &format!(" {badge} "),
                                0.,
                                TextFormat {
                                    font_id: FontId::monospace(11.),
                                    color: tint,
                                    background: tint.gamma_multiply(0.16),
                                    ..Default::default()
                                },
                            );
                            job.append(
                                m["title"].as_str().unwrap_or_default(),
                                6.,
                                TextFormat {
                                    font_id: FontId::proportional(13.),
                                    color: WHITE,
                                    ..Default::default()
                                },
                            );
                            ui.label(job);
                            let qty = if active {
                                format!("{have}/{needed}")
                            } else {
                                needed.to_string()
                            };
                            let source = if active {
                                ""
                            } else if m["cargo_provided"] == true {
                                tr(en, " (Yük verilir)", " (Provided)")
                            } else {
                                tr(en, " (Tedarik/Maden)", " (Source/Mine)")
                            };
                            let system_id = m["target_system_id"].as_str().unwrap_or_default();
                            let system = rows(&d["systems"]).iter().find(|s| s["id"].as_str() == Some(system_id));
                            let system_name = system.and_then(|s| s["name"].as_str())
                                .unwrap_or_else(|| english::name(en, system_id, system_id));
                            let station_id = m["target_station_id"].as_str().unwrap_or_default();
                            let station = system.and_then(|s| rows(&s["stations"]).iter()
                                .find(|st| st["id"].as_str() == Some(station_id)));
                            let station_name = station.and_then(|st| st["name"].as_str())
                                .unwrap_or_else(|| english::name(en, station_id,
                                    m["target_station_name"].as_str().unwrap_or_default()));
                            let dest = if here {
                                tr(en, "Bu istasyona teslim", "Deliver here").to_owned()
                            } else if system_name.is_empty() {
                                format!("{} {station_name}", tr(en, "Hedef", "Target"))
                            } else {
                                format!("{} {station_name} ({system_name})", tr(en, "Hedef", "Target"))
                            };
                            meta(ui, dest);
                            meta(ui, format!(
                                "{qty} t {}{source} · {} · {}",
                                m["commodity_name"].as_str().unwrap_or_default(),
                                english::mission_time(en, m),
                                money(m["reward"].as_i64().unwrap_or_default())
                            ));
                        },
                        |ui| {
                            if !active {
                                if act(ui, tr(en, "Görevi Al", "Accept"), GOLD, 90., true) {
                                    cmd = Some(json!({"cmd":"accept_mission","id":m["id"]}));
                                }
                            } else if here {
                                if act(
                                    ui,
                                    if have >= needed {
                                        tr(en, "Teslim Et", "Deliver")
                                    } else {
                                        tr(en, "Eksik Yük", "Short")
                                    },
                                    CYAN,
                                    90.,
                                    have >= needed,
                                ) {
                                    cmd = Some(json!({"cmd":"deliver_mission","id":m["id"]}));
                                }
                            } else if act(ui, tr(en, "Otopilot", "Autopilot"), GOLD, 90., true) {
                                cmd = Some(
                                    json!({"cmd":"start_autopilot","system_id":m["target_system_id"],"station_id":m["target_station_id"]}),
                                );
                            }
                        },
                    );
                }
                if empty {
                    meta(
                        ui,
                        if active {
                            tr(en, "Aktif göreviniz yok.", "No active missions.")
                        } else {
                            tr(en, "Bu istasyonun şu anda açık görevi yok.", "This station has no open missions.")
                        },
                    );
                }
            });
        })
    });
    // The station view shows local work, not the galaxy-wide mission history.
    if docked_id.is_some() {
        return cmd;
    }
    card(ui, |ui| {
        title(ui, tr(en, "TAMAMLANAN GÖREVLER", "COMPLETED MISSIONS"));
        if history.is_empty() {
            meta(
                ui,
                tr(
                    en,
                    "Henüz tamamlanan görev yok.",
                    "No missions completed yet.",
                ),
            );
        } else {
            list(ui, "completed", 150., |ui| {
                for (label, reward) in history.iter().rev() {
                    heading(
                        ui,
                        &if en {
                            english::message(label)
                        } else {
                            label.clone()
                        },
                        format!("+{}", money(*reward)),
                    );
                }
            });
        }
    });
    cmd
}
pub(super) fn shipyard(
    ui: &mut Ui,
    s: &Simulation,
    d: &Value,
    en: bool,
    ships: &std::collections::HashMap<&'static str, TextureHandle>,
) -> Option<Value> {
    let mut cmd = None;
    if super::frontier::docked_site(s).is_some() {
        card(ui, |ui| {
            title(ui, tr(en, "TERSANE KAPALI", "SHIPYARD CLOSED"));
            meta(ui, tr(
                en,
                "İnşaat tamamlanana kadar gemi alınamaz, değiştirilemez veya yükseltilemez.",
                "Ships cannot be bought, switched, or upgraded until construction is complete.",
            ));
        });
        return None;
    }
    let yard = station(d).is_some_and(|v| v["has_shipyard"] == true);
    pair(ui, |ui, side| {
        card(ui, |ui| {
            if side == 0 {
                title(ui, tr(en, "GEMİ YÜKSELTMELERİ", "SHIP UPGRADES"));
                let u = &d["upgrades"];
                for (kind, label, detail) in [
                    (
                        "cargo",
                        tr(en, "Ambar Genişletme", "Cargo expansion"),
                        format!("{} t", d["cargo_cap"]),
                    ),
                    (
                        "fuel",
                        tr(en, "Yakıt Tankı", "Fuel tank"),
                        format!("{:.0}", s.pilot.ship.max_fuel()),
                    ),
                    (
                        "warp",
                        tr(en, "Warp Çekirdeği", "Warp core"),
                        format!("{:.1} LY", s.pilot.ship.warp_range()),
                    ),
                    (
                        "weapon",
                        tr(en, "Fazer / Lazer Silahı", "Phaser / Combat laser"),
                        format!(
                            "{} {} · {:.1} km",
                            tr(en, "Hasar", "Damage"),
                            u["weapon_damage"],
                            s.pilot.ship.weapon_range() / 1000.
                        ),
                    ),
                ] {
                    let level = u[format!("{kind}_level")].as_u64().unwrap_or_default();
                    let cost = u[format!("{kind}_cost")]
                        .as_i64()
                        .filter(|_| level < u["max_level"].as_u64().unwrap_or(4));
                    row(
                        ui,
                        88.,
                        |ui| {
                            ui.strong(format!("{label}  ({level}/{})", u["max_level"]));
                            meta(
                                ui,
                                format!(
                                    "{}  ·  {}",
                                    detail,
                                    cost.map(money).unwrap_or_else(|| tr(
                                        en,
                                        "MAKSİMUM",
                                        "MAXIMUM"
                                    )
                                    .into())
                                ),
                            );
                        },
                        |ui| {
                            if act(
                                ui,
                                if cost.is_some() {
                                    tr(en, "Yükselt", "Upgrade")
                                } else {
                                    tr(en, "Maksimum", "Maxed")
                                },
                                GOLD,
                                88.,
                                yard && cost.is_some_and(|v| v <= s.pilot.credits),
                            ) {
                                cmd = Some(json!({"cmd":"buy_upgrade","kind":kind}));
                            }
                        },
                    );
                }
                if !yard {
                    meta(
                        ui,
                        tr(
                            en,
                            "Yükseltme için tersanesi olan bir istasyona yanaşın.",
                            "Dock at a shipyard to upgrade.",
                        ),
                    );
                }
            } else {
                let catalog = rows(&d["ships_catalog"]);
                title(
                    ui,
                    &format!(
                        "{} ({} {})",
                        tr(en, "TERSANE GEMİLERİ", "SHIPYARD"),
                        catalog.len(),
                        tr(en, "SINIF", "CLASSES"),
                    ),
                );
                let fleet_height = if ui.ctx().screen_rect().height() >= 780. { 440. } else { 324. };
                list(ui, "fleet", fleet_height, |ui| {
                    for v in catalog {
                        let id = v["id"].as_str().unwrap_or("");
                        let active = v["active"] == true;
                        let owned = v["owned"] == true;
                        let parked = v["parked_station_id"].as_str().unwrap_or("merkez_limani");
                        let here = d["docked_station_id"] == parked;
                        let price = v["price"].as_i64().unwrap_or_default();
                        row(
                            ui,
                            102.,
                            |ui| {
                                ui.horizontal(|ui| {
                                    if let Some(img) = ships.get(id) {
                                        Frame::new()
                                            .fill(BG)
                                            .corner_radius(7)
                                            .stroke(Stroke::new(1_f32, EDGE))
                                            .show(ui, |ui| {
                                                ui.image((img.id(), vec2(62., 62.)));
                                            });
                                    }
                                    ui.vertical(|ui| {
                                        ui.strong(name(v));
                                        meta(ui, v["role"].as_str().unwrap_or(""));
                                        meta(
                                            ui,
                                            format!(
                                                "{} t · {} {} · {} LY",
                                                v["cargo"],
                                                v["fuel"],
                                                tr(en, "yakıt", "fuel"),
                                                v["warp"]
                                            ),
                                        );
                                        meta(
                                            ui,
                                            format!(
                                                "{} {}× · {} {}×",
                                                tr(en, "Maden", "Mining"),
                                                v["mining"],
                                                tr(en, "Tarama", "Scan"),
                                                v["scan"]
                                            ),
                                        );
                                        if owned && !active {
                                            ui.colored_label(
                                                GOLD,
                                                english::name(
                                                    en,
                                                    parked,
                                                    v["parked_station_name"]
                                                        .as_str()
                                                        .unwrap_or("Merkez Limanı"),
                                                ),
                                            );
                                        }
                                        meta(
                                            ui,
                                            format!(
                                                "{} {} · {} {}",
                                                v["speed"],
                                                tr(en, "m/sn", "m/s"),
                                                v["hull"],
                                                tr(en, "gövde", "hull"),
                                            ),
                                        );
                                        meta(ui, v["desc"].as_str().unwrap_or(""));
                                    });
                                });
                            },
                            |ui| {
                                let label = if active {
                                    tr(en, "Aktif Gemi", "Active")
                                } else if owned && here {
                                    tr(en, "Gemiyi Kullan", "Use ship")
                                } else if owned {
                                    tr(en, "Parkta", "Parked")
                                } else if yard {
                                    tr(en, "Satın Al", "Buy")
                                } else {
                                    tr(en, "Tersane Gerekli", "Dock at yard")
                                };
                                ui.vertical_centered(|ui| {
                                    if !owned && !active {
                                        ui.colored_label(GOLD, money(price));
                                    }
                                    if act(
                                        ui,
                                        label,
                                        if owned { CYAN } else { GOLD },
                                        102.,
                                        !active
                                            && if owned {
                                                here
                                            } else {
                                                yard && price <= s.pilot.credits
                                            },
                                    ) {
                                        cmd = Some(json!({"cmd":"buy_ship","ship_id":id}));
                                    }
                                });
                            },
                        );
                    }
                });
            }
        })
    });
    cmd
}
fn service_cost(missing: f64, rate: f64, perk: f64) -> i64 {
    if missing < 0.5 {
        return 0;
    }
    let cost = (missing * rate).ceil();
    if perk > 0. {
        (cost * (1. - perk)).round().max(1.) as i64
    } else {
        cost as i64
    }
}

pub(super) fn refuel(ui: &mut Ui, s: &Simulation, d: &Value, en: bool, perk: f64) -> Option<Value> {
    let mut cmd = None;
    let a = &s.pilot;
    let st = station(d);
    if super::frontier::docked_site(s).is_some() {
        card(ui, |ui| {
            title(ui, tr(en, "İSTASYON İNŞAATI", "STATION CONSTRUCTION"));
            meta(ui, tr(en, "Yakıt ve tamir hizmetleri istasyon tamamlandığında açılır.", "Fuel and repair services open when construction is complete."));
        });
        return None;
    }
    pair(ui, |ui, side| {
        card(ui, |ui| {
            let fuel = side == 0;
            let (now, max) = if fuel {
                (a.fuel, a.ship.max_fuel())
            } else {
                (a.hull, a.ship.max_hull())
            };
            let missing = (max - now).max(0.);
            let rate = if fuel {
                st.and_then(|v| v["fuel_price"].as_f64()).unwrap_or(2.2)
            } else {
                4. * d["repair_multiplier"].as_f64().unwrap_or(1.0)
            };
            let cost = service_cost(missing, rate, perk);
            if perk > 0. && cost > 0 {
                meta(ui, format!(
                    "{} {:.1}% · {}",
                    tr(en, "Kurucu indirimi", "Founder discount"),
                    perk * 100.,
                    money(cost),
                ));
            }
            title(
                ui,
                if fuel {
                    tr(en, "YAKIT İKMALİ", "REFUEL")
                } else {
                    tr(en, "GÖVDE TAMİRİ", "HULL REPAIR")
                },
            );
            let status = if st.is_none() {
                if fuel {
                    tr(
                        en,
                        "Yakıt ikmali yapmak için bir istasyona yanaşın.",
                        "Dock at a station to refuel.",
                    )
                } else {
                    tr(
                        en,
                        "Gövde tamiri için herhangi bir istasyona yanaşın.",
                        "Dock at any station for repairs.",
                    )
                }
                .into()
            } else if missing < 0.5 {
                if fuel {
                    tr(en, "Yakıt deponuz tamamen dolu.", "Fuel tank full.")
                } else {
                    tr(en, "Gövdeniz sağlam.", "Hull intact.")
                }
                .into()
            } else if fuel {
                format!(
                    "{} · {:.2} GPL/{} · {}",
                    name(st.unwrap()),
                    rate,
                    tr(en, "birim", "unit"),
                    money(cost)
                )
            } else if a.credits < cost {
                tr(
                    en,
                    "Tamir için yeterli Latinum yok.",
                    "Insufficient Latinum for repair.",
                )
                .into()
            } else {
                format!(
                    "{missing:.0} {} · {rate:.1} GPL/{}",
                    tr(en, "hasar", "damage"),
                    tr(en, "birim", "unit")
                )
            };
            ui.label(status);
            ui.columns(2, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    Frame::new()
                        .inner_margin(10)
                        .corner_radius(5)
                        .fill(TILE)
                        .show(col, |ui| {
                            ui.set_width(ui.available_width());
                            let (label, value) = if i == 0 {
                                (
                                    if fuel {
                                        tr(en, "Mevcut Yakıt", "Fuel")
                                    } else {
                                        tr(en, "Gövde Bütünlüğü", "Hull integrity")
                                    },
                                    format!("{now:.0} / {max:.0}"),
                                )
                            } else if fuel {
                                ("Latinum (GPL)", money(a.credits))
                            } else {
                                (tr(en, "Tamir Maliyeti", "Repair cost"), money(cost))
                            };
                            meta(ui, label);
                            ui.label(
                                RichText::new(value)
                                    .monospace()
                                    .strong()
                                    .size(16.)
                                    .color(GOLD),
                            );
                        });
                }
            });
            if act(
                ui,
                if fuel {
                    tr(en, "Depoyu Doldur", "Fill tank")
                } else {
                    tr(en, "Gövdeyi Tamir Et", "Repair hull")
                },
                if fuel { GOLD } else { CYAN },
                130.,
                st.is_some() && missing >= 0.5 && (fuel || cost <= a.credits),
            ) {
                cmd = Some(json!({"cmd":if fuel{"refuel"}else{"repair_hull"}}));
            }
            if fuel
                && st.is_none()
                && now <= 0.
                && panel_button(
                    ui,
                    &format!(
                        "{} · {}",
                        tr(en, "Acil ikmal", "Emergency fuel"),
                        money(cost)
                    ),
                    "",
                    RED,
                    0.,
                    true,
                )
                .clicked()
            {
                cmd = Some(json!({"cmd":"emergency_refuel"}));
            }
        })
    });
    cmd
}

fn step_checkbox(ui: &mut Ui, done: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(18., 18.), Sense::hover());
    let p = ui.painter();
    if done {
        let ok_col = Color32::from_rgb(72, 232, 168);
        p.rect(
            rect,
            4.5,
            Color32::from_rgba_unmultiplied(18, 78, 62, 230),
            Stroke::new(1.4_f32, ok_col),
            StrokeKind::Inside,
        );
        let c = rect.center();
        let st = Stroke::new(2.1_f32, ok_col);
        p.line_segment([c + vec2(-4.4, 0.2), c + vec2(-1.2, 3.5)], st);
        p.line_segment([c + vec2(-1.2, 3.5), c + vec2(4.6, -3.4)], st);
    } else {
        p.rect(
            rect,
            4.5,
            Color32::from_rgb(12, 20, 34),
            Stroke::new(1.3_f32, Color32::from_rgb(78, 104, 138)),
            StrokeKind::Inside,
        );
    }
}

pub(super) fn explore(
    ui: &mut Ui,
    s: &Simulation,
    d: &Value,
    en: bool,
    close: &mut bool,
    pending_proposals: &Value,
    delivering: bool,
) -> Option<Value> {
    let mut cmd = None;
    let ex = &d["exploration"];
    let pending = rows(&ex["pending_data"]);
    let research = station(d).is_some_and(|st| st["has_research"] == true);
    let deliver = json!({"cmd":"deliver_discoveries"});
    pair(ui, |ui, i| {
        card(ui, |ui| {
            let (key, t, detail, color) = if i == 0 {
                (
                    "personal",
                    tr(en, "KİŞİSEL KEŞİF", "PERSONAL EXPLORATION"),
                    tr(
                        en,
                        "Ziyaret edilen sistem · Taranan cisim · Rota",
                        "Systems visited · Scans · Routes",
                    ),
                    GOLD,
                )
            } else {
                (
                    "shared",
                    tr(en, "ORTAK EVREN KEŞFİ", "SHARED EXPLORATION"),
                    tr(
                        en,
                        "Araştırma istasyonlarına teslim edilen",
                        "Delivered to research stations",
                    ),
                    CYAN,
                )
            };
            let pct = ex[format!("{key}_pct")].as_f64().unwrap_or_default();
            title(ui, t);
            ui.horizontal_wrapped(|ui| {
                meta(ui, detail);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} / {} ({pct:.1}%)",
                            ex[format!("{key}_done")],
                            ex[format!("{key}_total")]
                        ))
                        .monospace()
                        .color(color),
                    );
                });
            });
            ui.add(
                ProgressBar::new(pct as f32 / 100.)
                    .desired_height(6.)
                    .fill(color),
            );
        })
    });
    ui.label(format!(
        "{} {}/{} · {}",
        tr(en, "Açık Sistemler", "Unlocked systems"),
        ex["unlocked_systems"],
        ex["total_systems"],
        tr(
            en,
            "Yeni sistemler açıldıkça keşif toplamı artar.",
            "New systems increase exploration totals."
        )
    ));
    let proposals = rows(pending_proposals);
    if !proposals.is_empty() {
        Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(46, 26, 72, 210))
            .stroke(Stroke::new(1.2_f32, GOLD.gamma_multiply(0.75)))
            .corner_radius(10.)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(tr(
                        en,
                        "⏳ GALAKTİK KONSEY ONAYINDA",
                        "⏳ PENDING GALACTIC COUNCIL APPROVAL",
                    ))
                    .strong()
                    .size(13.)
                    .color(GOLD),
                );
                for pr in proposals {
                    let p_title = pr["title"].as_str().unwrap_or("Yeni Yıldız Sistemi");
                    let p_sum = pr["summary"].as_str().unwrap_or("");
                    ui.label(
                        RichText::new(if p_sum.is_empty() {
                            format!("• {p_title}")
                        } else {
                            format!("• {p_title} — {p_sum}")
                        })
                        .size(12.)
                        .color(WHITE),
                    );
                }
            });
    }
    let systems = rows(&d["systems"]);
    let frontier = systems.iter().rev().find(|v| {
        v["unlocked"] == true
            && rows(&v["bodies"])
                .iter()
                .any(|b| b["id"].as_str().is_some_and(|id| id.ends_with("_anomali")))
    });
    if let Some(sys) = frontier {
        let first = sys["id"] == "sinir";
        let scanned = &s.pilot.exploration.scanned_bodies;
        let scan_sys = if first {
            systems
                .iter()
                .find(|v| v["id"] == d["system_id"])
                .unwrap_or(sys)
        } else {
            sys
        };
        let ordinary: Vec<_> = rows(&scan_sys["bodies"])
            .iter()
            .filter(|b| !b["id"].as_str().unwrap_or_default().ends_with("_anomali"))
            .collect();
        let seen = |b: &Value| scanned.contains(b["id"].as_str().unwrap_or_default());
        let have = if first {
            scanned
                .iter()
                .filter(|id| !id.ends_with("_anomali"))
                .count()
        } else {
            ordinary.iter().filter(|b| seen(b)).count()
        };
        let need = if first {
            2
        } else {
            ((ordinary.len() * 3).div_ceil(4))
                .max(3)
                .min(ordinary.len())
        };
        let next = ordinary.iter().filter(|b| !seen(b)).min_by(|a, b| {
            a["dist_m"]
                .as_f64()
                .partial_cmp(&b["dist_m"].as_f64())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let anomaly = rows(&sys["bodies"])
            .iter()
            .find(|b| b["id"].as_str().unwrap_or_default().ends_with("_anomali"))?;
        let visited =
            sys["id"] == d["system_id"] || rows(&ex["visited_systems"]).contains(&sys["id"]);
        let anom_id = anomaly["id"].as_str().unwrap_or_default();
        let delivered = seen(anomaly)
            && !pending.iter().any(|p| {
                p["body_id"] == anomaly["id"]
                    || p["id"] == format!("body:{anom_id}")
                    || p["id"] == format!("frontier:{anom_id}")
                    || (first && p["lane_id"] == "sinir_karanlik")
            });
        let mut steps=[
(have>=need,format!("{} ({}/{need})",tr(en,"Gök cisimlerini [T] ile tara","Scan bodies with [T]"),have.min(need)),tr(en,"Şifreli warp izinin koordinatlarını açar.","Reveals the encrypted warp signature."),next.map(|b|json!({"cmd":"start_autopilot","system_id":scan_sys["id"],"body_id":b["id"]}))),
(visited,format!("{} · {}",tr(en,"Sisteme ulaş","Reach system"),name(sys)),if first{tr(en,"Merkez → Kuşak → Sınır","Center → Belt → Frontier")}else{tr(en,"En uç yıldız sistemine geç.","Travel to the frontier.")},Some(if first{json!({"cmd":"start_autopilot","system_id":"sinir","station_id":"sinir_arastirma"})}else{json!({"cmd":"start_autopilot","system_id":sys["id"]})})),
(seen(anomaly),format!("{} · {}",name(anomaly),tr(en,"[T] ile tara","Scan with [T]")),if have>=need{tr(en,"Sinyal çözüldü.","Signal decoded.")}else{tr(en,"Önce gök cismi taramalarını tamamla.","Complete the body scans first.")},(have>=need).then(||json!({"cmd":"start_autopilot","system_id":sys["id"],"body_id":anomaly["id"]}))),
(delivered,tr(en,"Veriyi Sınır Araştırma İstasyonu'na teslim et","Deliver data to Frontier Research").into(),if first{tr(en,"Karanlık Kuşak rotasını açar.","Unlocks the Dark Belt route.")}else{tr(en,"Yeni sistem üretimi için sunucu bağlantısı gerekir.","New system generation requires a server.")},seen(anomaly).then(||if research{deliver.clone()}else{json!({"cmd":"start_autopilot","system_id":"sinir","station_id":"sinir_arastirma"})}))
];
        if !first {
            steps.swap(0, 1);
        }
        card(ui, |ui| {
            heading(
                ui,
                &format!(
                    "{} · {}",
                    tr(en, "YENİ YILDIZ SİSTEMİ KEŞFİ", "NEW SYSTEM DISCOVERY"),
                    if first {
                        tr(en, "KARANLIK KUŞAK", "DARK BELT")
                    } else {
                        name(sys)
                    }
                ),
                format!("{}/4", steps.iter().filter(|v| v.0).count()),
            );
            for (i, (done, t, detail, action)) in steps.into_iter().enumerate() {
                row(
                    ui,
                    112.,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 9.;
                            step_checkbox(ui, done);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.;
                                ui.label(
                                    RichText::new(format!("{}. {t}", i + 1))
                                        .strong()
                                        .size(13.)
                                        .color(if done {
                                            Color32::from_rgb(218, 242, 234)
                                        } else {
                                            WHITE
                                        }),
                                );
                                meta(ui, detail);
                            });
                        });
                    },
                    |ui| {
                        if done {
                            ui.colored_label(
                                Color32::from_rgb(72, 232, 168),
                                tr(en, "✓ Tamam", "✓ Done"),
                            );
                        } else if let Some(a) = action {
                            let scan = !ex["can_scan_id"].is_null()
                                && a["body_id"] == ex["can_scan_id"]
                                && station(d).is_none();
                            let is_del = !scan && a == deliver;
                            if is_del && delivering {
                                ui.spinner();
                            }
                            let label = if scan {
                                tr(en, "Tara", "Scan")
                            } else if is_del {
                                if delivering {
                                    tr(en, "Çözümleniyor…", "Decoding…")
                                } else {
                                    tr(en, "Teslim Et", "Deliver")
                                }
                            } else {
                                tr(en, "Otopilot", "Autopilot")
                            };
                            if act(
                                ui,
                                label,
                                GOLD,
                                if is_del && delivering { 104. } else { 96. },
                                !is_del || (!pending.is_empty() && !delivering),
                            ) {
                                *close = a != deliver;
                                cmd = Some(if scan { json!({"cmd":"start_scan"}) } else { a });
                            }
                        } else {
                            meta(ui, tr(en, "Kilitli", "Locked"));
                        }
                    },
                );
            }
        });
    }
    pair(ui, |ui, i| {
        card(ui, |ui| {
            let data = if i == 0 {
                ui.horizontal_wrapped(|ui| {
                    title(ui, tr(en, "GEMİDEKİ TARAMA VERİLERİ", "ONBOARD SCANS"));
                    if delivering {
                        ui.spinner();
                    }
                    if act(
                        ui,
                        if research {
                            if delivering {
                                tr(en, "Çözümleniyor…", "Decoding…")
                            } else {
                                tr(en, "Teslim Et", "Deliver")
                            }
                        } else {
                            tr(
                                en,
                                "Sınır Araştırma'ya Yanaşın",
                                "Dock at Frontier Research",
                            )
                        },
                        GOLD,
                        160.,
                        research && !pending.is_empty() && !delivering,
                    ) {
                        cmd = Some(deliver.clone());
                    }
                });
                pending
            } else {
                title(
                    ui,
                    tr(
                        en,
                        "ORTAK KEŞİF KAYITLARI (İLK KEŞFEDENLER)",
                        "FIRST DISCOVERIES",
                    ),
                );
                rows(&ex["shared_records"])
            };
            list(ui, if i == 0 { "pending" } else { "shared" }, 185., |ui| {
                if data.is_empty() {
                    meta(
                        ui,
                        if i == 0 {
                            tr(
                                en,
                                "Bekleyen veri yok. Gök cisimlerine yaklaşıp [T] ile tarayın.",
                                "No data. Approach a body and scan with [T].",
                            )
                        } else {
                            tr(en, "Henüz kayıt yok.", "No records yet.")
                        },
                    );
                }
                for v in data {
                    row(
                        ui,
                        0.,
                        |ui| {
                            ui.strong(name(v));
                            meta(
                                ui,
                                if i == 0 {
                                    money(v["reward"].as_i64().unwrap_or_default())
                                } else {
                                    format!(
                                        "{} · {}",
                                        tr(en, "İlk keşfeden", "First discoverer"),
                                        v["first_discoverer"].as_str().unwrap_or("—")
                                    )
                                },
                            );
                        },
                        |_| {},
                    );
                }
            });
        })
    });
    cmd
}
pub(super) fn comms(ui: &mut Ui, d: &Value, en: bool, n: &mut network::Network) -> Option<Value> {
    let mut command = None;
    let online = n.online();
    card(ui, |ui| {
        title(
            ui,
            tr(
                en,
                "PİLOT HESABI & ORTAK EVREN",
                "PILOT ACCOUNT & SHARED UNIVERSE",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            if online {
                ui.colored_label(CYAN, format!("{} · {}", n.name, n.email));
            } else {
                meta(
                    ui,
                    tr(
                        en,
                        "Misafir uçuşu · İlerleme bu cihazda kayıtlı",
                        "Guest flight · Progress saved on this device",
                    ),
                );
            }
            if act(
                ui,
                if online {
                    tr(en, "Hesabım", "Account")
                } else {
                    tr(en, "Giriş / Kayıt", "Sign in / Register")
                },
                GOLD,
                130.,
                true,
            ) {
                command = Some(json!({"cmd":"account"}));
            }
            if act(ui, tr(en, "Pano", "Board"), WHITE, 72., true) {
                account::board(en);
            }
            if online && act(ui, tr(en, "Çıkış Yap", "Log out"), RED, 88., true) {
                command = Some(json!({"cmd":"logout"}));
            }
        });
    });
    card(ui, |ui| {
        title(
            ui,
            tr(
                en,
                "GALAKSİ & SEKTÖR TELSİZ KANALI",
                "GALAXY & SECTOR RADIO STREAM",
            ),
        );
        let can_gal = n.can_chat();
        if !can_gal {
            meta(
                ui,
                tr(en, "Sunucu bağlantısı bekleniyor.", "Waiting for server."),
            );
        }
        chat_log(ui,"galaxy_chat",175.,|ui| {
                let cur_sys = d["system_id"].as_str().unwrap_or_default();
                let local_matches = |lv: &Value| {
                    lv["system_id"].as_str().is_none_or(|sid| sid == cur_sys)
                };
                let msgs = rows(&n.data["galaxy_chat"]);
                if msgs.is_empty() && !n.local_comms.iter().any(local_matches) {
                    meta(
                        ui,
                        tr(
                            en,
                            "Henüz galaksi mesajı yok. İlk selamı sen gönder!",
                            "No galaxy messages yet. Say hello!",
                        ),
                    );
                }
                let render_local = |ui: &mut Ui, v: &Value| {
                    let role = v["role"].as_str().unwrap_or_default();
                    let pilot = v["pilot_name"].as_str().unwrap_or_default();
                    let txt = if en {
                        v["text_en"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| v["text_tr"].as_str())
                    } else {
                        v["text_tr"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| v["text_en"].as_str())
                    }
                    .unwrap_or_default();
                    let (col, icon) = if role == "kragor" {
                        (RED, "⚔")
                    } else {
                        (GOLD, "🚢")
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(col, format!("{icon} {pilot}"));
                        ui.label(
                            RichText::new(tr(en, "[Yakın Telsiz]", "[Local Hail]"))
                                .size(11.)
                                .color(DIM),
                        );
                        ui.label(txt);
                    });
                };
                let mut local_idx = 0usize;
                if let Some(first_id) = msgs.first().and_then(|v| v["id"].as_i64()) {
                    while let Some(lv) = n.local_comms.get(local_idx) {
                        if !local_matches(lv) {
                            local_idx += 1;
                            continue;
                        }
                        let after = lv["after_id"].as_i64().unwrap_or(0);
                        if after == 0 || after < first_id {
                            render_local(ui, lv);
                            local_idx += 1;
                        } else {
                            break;
                        }
                    }
                }
                for v in msgs {
                    let ship = v["ship_name"].as_str().unwrap_or_default();
                    let pilot = v["pilot_name"].as_str().unwrap_or_default();
                    let raw_text = v["text"].as_str().unwrap_or_default();
                    ui.horizontal_wrapped(|ui| match ship {
                        "__kragor__" => {
                            let txt = if let Some((t_tr, t_en)) = raw_text.split_once("  |  EN: ") {
                                if en {
                                    t_en.trim()
                                } else {
                                    t_tr.trim()
                                }
                            } else {
                                raw_text
                            };
                            ui.colored_label(RED, format!("⚔ {pilot}"));
                            ui.label(txt);
                        }
                        "__npc__" => {
                            let txt = if let Some((t_tr, t_en)) = raw_text.split_once("  |  EN: ") {
                                if en {
                                    t_en.trim()
                                } else {
                                    t_tr.trim()
                                }
                            } else {
                                raw_text
                            };
                            ui.colored_label(GOLD, format!("🚢 {pilot}"));
                            ui.label(txt);
                        }
                        _ => {
                            let sys_id = v["system_id"]
                                .as_str()
                                .filter(|s| !s.is_empty())
                                .or_else(|| ship.strip_prefix("__sys__:"));
                            if let Some(sid) = sys_id.filter(|s| !s.is_empty()) {
                                let sys_tr = v["system_name"]
                                    .as_str()
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or(sid);
                                let sys_label = if en {
                                    v["system_name_en"]
                                        .as_str()
                                        .filter(|s| !s.is_empty())
                                        .unwrap_or_else(|| english::name(true, sid, sys_tr))
                                } else {
                                    sys_tr
                                };
                                ui.colored_label(
                                    Color32::from_rgb(142, 176, 218),
                                    format!("[{sys_label}]"),
                                );
                            }
                            ui.colored_label(CYAN, pilot);
                            ui.label(raw_text);
                        }
                    });
                    if let Some(vid) = v["id"].as_i64() {
                        while let Some(lv) = n.local_comms.get(local_idx) {
                            if !local_matches(lv) {
                                local_idx += 1;
                                continue;
                            }
                            if lv["after_id"].as_i64().unwrap_or(0) <= vid {
                                render_local(ui, lv);
                                local_idx += 1;
                            } else {
                                break;
                            }
                        }
                    }
                }
                while let Some(lv) = n.local_comms.get(local_idx) {
                    if local_matches(lv) {
                        render_local(ui, lv);
                    }
                    local_idx += 1;
                }
            });
        ui.add_enabled_ui(can_gal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut n.messages[2])
                        .min_size(vec2(0.,if touch_panel(ui) { NAV_TOUCH } else { 0. }))
                        .char_limit(240)
                        .desired_width((ui.available_width() - 88.).max(100.))
                        .hint_text(tr(
                            en,
                            "Galaksiye mesaj yaz…",
                            "Broadcast to galaxy…",
                        )),
                );
                let msg = n.messages[2].trim();
                if act(
                    ui,
                    tr(en, "Gönder", "Send"),
                    CYAN,
                    68.,
                    !msg.is_empty() && !n.sending(),
                ) {
                    command = Some(json!({"cmd":"galaxy","text":msg}));
                }
            });
        });
    });
    pair(ui, |ui, i| {
        card(ui, |ui| {
            let port = i == 0;
            let key = if port {
                "station_chat"
            } else {
                "direct_messages"
            };
            title(
                ui,
                if port {
                    tr(
                        en,
                        "LİMAN KANALI & YANAŞMIŞ PİLOTLAR",
                        "PORT CHANNEL & DOCKED PILOTS",
                    )
                } else {
                    tr(en, "RADAR ÖZEL MESAJ", "RADAR DIRECT MESSAGE")
                },
            );
            let can = n.can_chat() && (!port || !d["docked_station_id"].is_null());
            if !can {
                meta(
                    ui,
                    if !n.can_chat() {
                        tr(en, "Sunucu bağlantısı bekleniyor.", "Waiting for server.")
                    } else {
                        tr(en, "Kanal için istasyona yanaşın.", "Dock to chat.")
                    },
                );
            } else {
                ui.horizontal_wrapped(|ui| {
                    for v in rows(
                        &n.data[if port {
                            "docked_pilots"
                        } else {
                            "remote_players"
                        }],
                    ) {
                        let who = v["pilot_name"]
                            .as_str()
                            .or_else(|| v.as_str())
                            .unwrap_or_default();
                        if port {
                            if let Some((icon, rank)) = account::localized_badge(&v["rank"], en) {
                                ui.label(RichText::new(format!("{icon} {who} · {rank}")).strong().color(GOLD));
                            } else {
                                meta(ui, who);
                            }
                        } else if v["in_sensor_range"] == true {
                            let selected = if touch_panel(ui) {
                                panel_button(ui,who,"",CYAN,0.,true).clicked()
                            } else { ui.small_button(who).clicked() };
                            if selected { n.target = who.into(); }
                        }
                    }
                });
            }
            chat_log(ui,key,156.,|ui| {
                    for v in rows(&n.data[key]) {
                        let sender = if port {
                            v["pilot_name"].as_str().unwrap_or_default().to_owned()
                        } else {
                            format!(
                                "{} → {}",
                                v["from"].as_str().unwrap_or_default(),
                                v["to"].as_str().unwrap_or_default()
                            )
                        };
                        ui.colored_label(GOLD, sender);
                        ui.label(v["text"].as_str().unwrap_or_default());
                    }
                });
            ui.add_enabled_ui(can, |ui| {
                let touch = touch_panel(ui);
                if touch && !port {
                    ui.add(TextEdit::singleline(&mut n.target).desired_width(ui.available_width())
                        .min_size(vec2(0.,NAV_TOUCH)).hint_text(tr(en,"Hedef pilot","Pilot")));
                }
                ui.horizontal_wrapped(|ui| {
                    if !touch && !port {
                        ui.add(TextEdit::singleline(&mut n.target).desired_width(91.)
                            .hint_text(tr(en,"Hedef pilot","Pilot")));
                    }
                    ui.add(TextEdit::singleline(&mut n.messages[i]).char_limit(240)
                        .desired_width((ui.available_width()-88.).max(72.))
                        .min_size(vec2(0.,if touch { NAV_TOUCH } else { 0. }))
                        .hint_text(tr(en,"Mesaj yaz…","Message…")));
                    let msg=n.messages[i].trim();
                    if act(ui,tr(en,"Gönder","Send"),if port{GOLD}else{CYAN},64.,
                        !msg.is_empty()&&(port||!n.target.trim().is_empty())&&!n.sending()) {
                        command = Some(json!({"cmd":if port{"station"}else{"direct"},"text":msg,"target_pilot":n.target.trim()}));
                    }
                });
            });
        })
    });
    card(ui, |ui| {
        title(ui, tr(en, "PİLOT RÜTBESİ & BAKİYE", "PILOT RANK & BALANCE"));
        let srv_rank = &n.data["pilot"]["rank"];
        let rank_str = if let (Some(ic), Some(t)) = (srv_rank["icon"].as_str(), srv_rank["title"].as_str()) {
            let title = if en { srv_rank["title_en"].as_str().unwrap_or(t) } else { t };
            format!("{ic} {title} · ")
        } else {
            String::new()
        };
        heading(
            ui,
            &format!("{rank_str}{}", d["pilot_name"].as_str().unwrap_or("Pilot")),
            money(d["credits"].as_i64().unwrap_or_default()),
        );
    });
    card(ui, |ui| {
        title(
            ui,
            &format!(
                "{} · v{}",
                tr(en, "MASAÜSTÜ UYGULAMASI & GITHUB", "DESKTOP APP & GITHUB"),
                account::VERSION
            ),
        );
        meta(
            ui,
            tr(
                en,
                "Warpbound'u tarayıcı olmadan tam performansla yerel (native) uygulama olarak oynayabilir veya kaynak kodunu inceleyebilirsin.",
                "Play Warpbound natively at full performance without a browser, or browse the source code on GitHub.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            if act(ui, "GitHub", WHITE, 82., true) {
                account::open_url(account::GITHUB_URL);
            }
            if act(ui, "⬇ macOS (.dmg)", CYAN, 126., true) {
                account::open_url(account::DOWNLOAD_MACOS);
            }
            if act(ui, "⬇ Windows (.msi)", CYAN, 136., true) {
                account::open_url(account::DOWNLOAD_WINDOWS);
            }
            if act(ui, "⬇ Linux (.AppImage)", CYAN, 148., true) {
                account::open_url(account::DOWNLOAD_LINUX);
            }
            if act(ui, tr(en, "Tüm Sürümler", "All Releases"), GOLD, 118., true) {
                account::open_url(account::RELEASES_URL);
            }
        });
    });
    command
}
