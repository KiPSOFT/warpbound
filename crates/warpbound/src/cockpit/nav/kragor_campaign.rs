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

pub(super) fn show(
    ui: &mut Ui,
    s: &Simulation,
    net: &network::Network,
    en: bool,
) -> Option<Value> {
    let data = &net.data["kragor_campaign"];
    let local = live_local_system(data, &s.pilot.system_id)?;
    let mut cmd = None;
    services::card(ui, |ui| {
        services::title(ui, tr(en, "KRAGOR İSTİHBARATI", "KRAGOR INTELLIGENCE"));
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
}
