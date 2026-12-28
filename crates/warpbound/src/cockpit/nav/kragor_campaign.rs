use super::*;
use yorunge_core::math::Vec3;

pub(in crate::cockpit) fn base_position(base: &Value) -> Option<Vec3> {
    let p = base["pos"].as_array()?;
    if p.len() != 3 {
        return None;
    }
    Some(Vec3::new(p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?))
}

fn timer(seconds: u64, en: bool) -> String {
    let s = seconds;
    let h = s / 3600;
    let m = (s / 60) % 60;
    format!("{h} {} {m:02} {}", tr(en, "sa", "h"), tr(en, "dk", "min"))
}

// Exploration is local to the pilot's current system. The Galactic Board and
// chart keep the entire campaign; recently destroyed bases belong there only.
fn live_local_system<'a>(data: &'a Value, system_id: &str) -> Option<&'a Value> {
    rows(&data["systems"]).iter().find(|system| {
        system["system_id"].as_str() == Some(system_id)
            && rows(&system["bases"]).iter().any(is_live_base)
    })
}

fn is_live_base(base: &Value) -> bool {
    matches!(base["state"].as_str(), Some("active" | "constructing"))
}

fn is_known_live_base(base: &Value) -> bool {
    is_live_base(base) && base["surveyed"] == true
}

// Only the pilot's own confirmed, surviving discoveries may appear here.
// This is a personal return-route list, not the global intelligence feed.
fn known_remote_systems<'a>(data: &'a Value, system_id: &str) -> Vec<&'a Value> {
    rows(&data["systems"]).iter().filter(|system| {
        system["system_id"].as_str().is_some_and(|id| id != system_id && id != "merkez")
            && rows(&system["bases"]).iter().any(is_known_live_base)
    }).collect()
}

pub(super) fn show(
    ui: &mut Ui,
    s: &Simulation,
    net: &network::Network,
    en: bool,
) -> Option<Value> {
    let data = &net.data["kragor_campaign"];
    let local = live_local_system(data, &s.pilot.system_id);
    let known_remote = if net.online() { known_remote_systems(data, &s.pilot.system_id) } else { Vec::new() };
    if local.is_none() && known_remote.is_empty() { return None; }
    let mut cmd = None;
    if let Some(local) = local {
        services::card(ui, |ui| {
            services::title(ui, tr(en, "KRAGOR İSTİHBARATI · BU SİSTEM", "KRAGOR INTELLIGENCE · THIS SYSTEM"));
            ui.label(tr(
                en,
                "İstihbarat yalnızca arama bölgesini verir. Hedefi yakından tara; hasar bütün pilotlar için ortaktır.",
                "Intelligence gives only a search area. Scan up close; damage is shared across all pilots.",
            ));
            {
                let system = local;
                let system_id = s.pilot.system_id.as_str();
                let name = name_localized(system, en);
                let kragor = system["owner"] == "kragor";
                ui.separator();
                ui.colored_label(
                    if kragor { RED } else { CYAN },
                    format!(
                        "{name} · {} · {}/{} {}",
                        if kragor { "Kragor" } else { tr(en, "Galaktik Federasyon", "Galactic Federation") },
                        system["active_bases"],
                        system["threshold"],
                        tr(en, "faal üs", "active bases"),
                    ),
                );
                for base in rows(&system["bases"]).iter().filter(|base| is_live_base(base)) {
                    let Some(id) = base["id"].as_str() else { continue };
                    let area = base[if en { "anchor_name_en" } else { "anchor_name" }].as_str().unwrap_or("");
                    let state = base["state"].as_str().unwrap_or_default();
                    let status = match state {
                        "constructing" => format!(
                            "{} · {}",
                            tr(en, "İnşa halinde", "Under construction"),
                            timer(base["remaining_seconds"].as_u64().unwrap_or(0), en),
                        ),
                        "active" => tr(en, "Faal üs", "Operational base").into(),
                        _ => continue,
                    };
                    ui.push_id(id, |ui| {
                        ui.label(format!("{area} · {status}"));
                        let count = base["guard_count"].as_u64().unwrap_or(2).clamp(2,5);
                        let priority = base["defense_priority"].as_u64()
                            .map(|p| format!(" · {} {p}/5", tr(en, "Öncelik", "Priority")))
                            .unwrap_or_default();
                        ui.label(format!("{}: {count}{priority}", tr(en, "Muhafız", "Guards")));
                        if let Some(pos) = base_position(base) {
                            ui.colored_label(CYAN, tr(en, "Keşfedildi · kayıtlı konum", "Surveyed · saved location"));
                            let distance = s.pilot.pos.dist(pos);
                            ui.label(format!(
                                "{}/{} {} · {:.1} km · {} {} · {} {}",
                                base["hp"], base["max_hp"], tr(en, "gövde", "hull"), distance / 1000.,
                                base["contributors"], tr(en, "pilot", "pilots"), base["your_damage"],
                                tr(en, "hasarın", "your damage"),
                            ));
                            ui.label(tr(en,
                                "Kokpitte üssü nişangâha al. Manuel uçuşta 1,8 km içinde normal ateş tuşunu kullan (X).",
                                "Aim at the base in the cockpit. In manual flight, use normal fire (X) within 1.8 km.",
                            ));
                            // A returning pilot may be far from the saved target.
                            // Route to its public orbital region, not the secret base position.
                            if distance > 8000. {
                                if let Some(body) = base["anchor_id"].as_str()
                                    .and_then(|id| s.universe.system(system_id)?.bodies.iter().find(|b| b.id == id)) {
                                    let preview = yorunge_core::flight::preview_route(
                                        &s.universe, system_id, s.pilot.pos, &s.pilot.ship,
                                        s.pilot.fuel, system_id, None, Some(body.id.as_str()),
                                    );
                                    if panel_button(ui, tr(en, "Üs Bölgesine Uç", "Fly to Base Area"), "", GOLD, 172.,
                                        preview.can_start && preview.low_fuel_warning.is_none()).clicked() {
                                        cmd = Some(json!({"cmd":"start_autopilot","system_id":system_id,"body_id":body.id}));
                                    }
                                }
                            }
                        } else if base["surveyed"] == true {
                            ui.colored_label(CYAN, tr(en, "Keşfedildi · kayıtlı konum eşitleniyor", "Surveyed · loading saved location"));
                        } else {
                            let body = base["anchor_id"].as_str()
                                .and_then(|id| s.universe.system(system_id)?.bodies.iter().find(|b| b.id == id));
                            ui.horizontal_wrapped(|ui| {
                                if let Some(body) = body {
                                    let preview = yorunge_core::flight::preview_route(
                                        &s.universe, system_id, s.pilot.pos, &s.pilot.ship,
                                        s.pilot.fuel, system_id, None, Some(body.id.as_str()),
                                    );
                                    if panel_button(
                                        ui, tr(en, "Arama Bölgesine Uç", "Fly to Search Area"), "", GOLD, 172., preview.can_start,
                                    ).clicked() {
                                        cmd = Some(json!({"cmd":"start_autopilot","system_id":system_id,"body_id":body.id}));
                                    }
                                }
                                let can_scan = net.online() && s.pilot.docked_station_id.is_none()
                                    && s.pilot.autopilot.is_none();
                                if panel_button(
                                    ui, tr(en, "Sinyali Tara", "Scan Signal"), "", CYAN, 116., can_scan,
                                ).on_disabled_hover_text(tr(en, "Pilot hesabıyla manuel uçuşa geç.", "Sign in and switch to manual flight.")).clicked() {
                                    cmd = Some(json!({"cmd":"scan_kragor_base","base_id":id}));
                                }
                            });
                        }
                    });
                }
            }
        });
    }
    if !known_remote.is_empty() {
        services::card(ui, |ui| {
            services::title(ui, tr(en, "KEŞFEDİLMİŞ ÜSLER · DİĞER SİSTEMLER", "DISCOVERED BASES · OTHER SYSTEMS"));
            ui.label(tr(en,
                "Keşiflerin gemi kaybında silinmez. Hedef sisteme dönünce faal üslerin konumu tekrar açılır; yeniden tarama gerekmez.",
                "Your discoveries survive ship loss. Return to the target system to recover surviving base locations without another scan.",
            ));
            for system in known_remote {
                let Some(system_id) = system["system_id"].as_str() else { continue; };
                ui.push_id(("known_kragor", system_id), |ui| {
                    ui.separator();
                    ui.colored_label(GOLD, name_localized(system, en));
                    for base in rows(&system["bases"]).iter().filter(|base| is_known_live_base(base)) {
                        let area = base[if en { "anchor_name_en" } else { "anchor_name" }].as_str().unwrap_or("—");
                        let status = if base["state"] == "constructing" {
                            tr(en, "İnşa halinde", "Under construction")
                        } else { tr(en, "Faal üs", "Operational base") };
                        ui.label(format!("{area} · {status} · {}/{} {}", base["hp"], base["max_hp"], tr(en, "gövde", "hull")));
                    }
                    let preview = yorunge_core::flight::preview_route(
                        &s.universe, &s.pilot.system_id, s.pilot.pos, &s.pilot.ship,
                        s.pilot.fuel, system_id, None, None,
                    );
                    let can_start = net.online() && preview.can_start && preview.low_fuel_warning.is_none();
                    let hint = if let Some(err) = preview.error.or(preview.low_fuel_warning) {
                        if en { english::message(&err) } else { err }
                    } else {
                        format!("{:.0} s · {:.1} {}", preview.estimated_sec,
                            preview.fuel_cost, tr(en, "yakıt", "fuel"))
                    };
                    if panel_button(ui, tr(en, "Sisteme Warp", "Warp to System"), "", GOLD, 160.,
                        can_start)
                        .on_hover_text(&hint).on_disabled_hover_text(hint).clicked() {
                        // Only route to the system using the ordinary charted-route
                        // validator; never disclose or fly to a remote secret position.
                        cmd = Some(json!({"cmd":"start_autopilot","system_id":system_id}));
                    }
                });
            }
        });
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exploration_lists_only_live_bases_in_the_current_system() {
        let data = json!({"systems":[
            {"system_id":"sinir","bases":[{"id":"live","state":"active"},{"id":"old","state":"destroyed"}]},
            {"system_id":"kusak","bases":[{"id":"building","state":"constructing"}]},
            {"system_id":"empty","bases":[{"id":"removed","state":"destroyed"}]},
        ]});
        assert!(live_local_system(&data, "merkez").is_none());
        assert!(live_local_system(&data, "empty").is_none());
        let local = live_local_system(&data, "sinir").unwrap();
        let ids: Vec<_> = rows(&local["bases"]).iter().filter(|b| is_live_base(b))
            .map(|b| b["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["live"]);
        let local = live_local_system(&data, "kusak").unwrap();
        assert_eq!(local["bases"][0]["id"], "building");
        assert_eq!(rows(&data["systems"]).len(), 3, "global campaign stays intact");
    }

    #[test]
    fn personal_return_list_survives_a_rescue_without_showing_unscanned_or_destroyed_bases() {
        let data = json!({"systems":[
            {"system_id":"sinir","bases":[
                {"id":"known","state":"active","surveyed":true,"hp":321,"max_hp":600},
                {"id":"unknown","state":"constructing","surveyed":false},
                {"id":"dead","state":"destroyed","surveyed":true},
            ]},
            {"system_id":"kusak","bases":[{"id":"not_mine","state":"active"}]},
            {"system_id":"empty","bases":[{"id":"destroyed","state":"destroyed","surveyed":true}]},
        ]});
        // A rescue into Core clears local intelligence, but not personally
        // surveyed surviving bases. No remote position is needed for the list.
        assert!(live_local_system(&data, "merkez").is_none());
        let remote = known_remote_systems(&data, "merkez");
        assert_eq!(remote.len(), 1);
        assert_eq!(remote[0]["system_id"], "sinir");
        let ids = rows(&remote[0]["bases"]).iter().filter(|base| is_known_live_base(base))
            .map(|base| base["id"].as_str().unwrap()).collect::<Vec<_>>();
        assert_eq!(ids, ["known"]);
        assert!(base_position(&remote[0]["bases"][0]).is_none());
        assert_eq!(remote[0]["bases"][0]["hp"], 321);
        assert!(known_remote_systems(&data, "sinir").is_empty());
        assert!(live_local_system(&data, "sinir").is_some());
    }
}
