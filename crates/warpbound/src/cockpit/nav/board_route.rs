use super::*;
use yorunge_core::{economy::Commodity, universe::Station};

#[cfg(target_arch = "wasm32")]
pub(in crate::cockpit) fn from_location() -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get("project")
        .filter(|id| valid_id(id))
}

#[cfg(any(target_arch = "wasm32", test))]
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

fn target<'a>(project_id: &str, project: &Value, s: &'a Simulation) -> Option<&'a Station> {
    if project["id"] != project_id
        || !matches!(project["status"].as_str(), Some("active" | "completed"))
    {
        return None;
    }
    let (system, station) = s.universe.find_station(project_id)?;
    (project["system_id"] == system.id.as_str()).then_some(station)
}

pub(super) fn card(
    ui: &mut Ui,
    s: &Simulation,
    projects: &Value,
    id: &str,
    en: bool,
    signed_in: bool,
    dismiss: &mut bool,
) -> Option<Value> {
    let mut command = None;
    services::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            services::title(ui, tr(en, "PANO · SIRADAKİ UÇUŞ", "BOARD · NEXT FLIGHT"));
            *dismiss = ui.small_button(tr(en, "Kaldır", "Dismiss")).clicked();
        });
        if *dismiss {
            return;
        }
        let Some(projects) = projects.as_array() else {
            ui.label(tr(
                en,
                "Şantiye bilgisi bekleniyor. Bağlantı yoksa Pano’dan tekrar dene.",
                "Waiting for site data. If offline, reconnect and try again from the Board.",
            ));
            return;
        };
        let Some((project, station)) = projects
            .iter()
            .find_map(|p| target(id, p, s).map(|st| (p, st)))
        else {
            ui.label(tr(
                en,
                "Bu hedef artık bulunamıyor. Güncel şantiyeler için Pano’yu yenile.",
                "This destination is unavailable. Refresh the Board for current sites.",
            ));
            return;
        };
        let name = if en {
            station.name_en.as_deref().unwrap_or(&station.name)
        } else {
            &station.name
        };
        let system = project[if en { "system_name_en" } else { "system_name" }]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&station.system_id);
        ui.strong(format!("{name} · {system}"));

        if station.under_construction {
            ui.label(tr(
                en,
                "Şantiyenin beklediği malzemeler · ambarında olan",
                "Site still needs · in your cargo hold",
            ));
            for &commodity in Commodity::all() {
                let needed = project["requirements"][commodity.id()]
                    .as_u64()
                    .unwrap_or(0);
                let delivered = project["delivered"][commodity.id()].as_u64().unwrap_or(0);
                let left = needed.saturating_sub(delivered);
                if left > 0 {
                    let title = english::name(en, commodity.id(), commodity.name_tr());
                    ui.label(format!(
                        "{title}: {left} t · {} t",
                        s.pilot.cargo_qty(commodity)
                    ));
                }
            }
            if !signed_in {
                ui.label(tr(
                    en,
                    "Malzeme teslimi için pilot hesabına giriş yap.",
                    "Sign in to a pilot account to deliver materials.",
                ));
            }
        } else {
            ui.label(tr(
                en,
                "İnşaat tamamlandı; istasyon hizmette.",
                "Construction is complete; the station is operational.",
            ));
        }

        if s.pilot.docked_station_id.as_deref() == Some(id) {
            ui.label(tr(
                en,
                "Zaten bu hedefe yanaştın.",
                "You are already docked here.",
            ));
            return;
        }
        let preview = yorunge_core::flight::preview_route(
            &s.universe,
            &s.pilot.system_id,
            s.pilot.pos,
            &s.pilot.ship,
            s.pilot.fuel,
            &station.system_id,
            Some(id),
            None,
        );
        if let Some(error) = preview.error {
            let message = if en { english::message(&error) } else { error };
            ui.colored_label(RED, message);
        } else {
            ui.label(format!(
                "{} {:.0} s · {:.0} {}",
                tr(en, "Tahmini:", "Estimated:"),
                preview.estimated_sec,
                preview.fuel_cost,
                tr(en, "yakıt", "fuel"),
            ));
            if let Some(warning) = preview.low_fuel_warning {
                let message = if en {
                    english::message(&warning)
                } else {
                    warning
                };
                ui.colored_label(GOLD, message);
            }
        }
        if controls::sized_button(
            ui,
            tr(en, "Otopilotu Başlat", "Start Autopilot"),
            "",
            GOLD,
            166.,
            preview.can_start,
        )
        .clicked()
        {
            command = Some(
                json!({"cmd":"start_autopilot","system_id":station.system_id,"station_id":id}),
            );
        }
    });
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_route_requires_a_synced_station_in_the_project_system() {
        let s = Simulation::new();
        let id = "yorunge_pazari";
        let project = json!({"id":id,"system_id":"merkez","status":"completed"});
        assert_eq!(target(id, &project, &s).unwrap().system_id, "merkez");
        let wrong = json!({"id":id,"system_id":"kusak","status":"active"});
        assert!(target(id, &wrong, &s).is_none());
        assert!(target(id, &Value::Null, &s).is_none());
        assert!(!valid_id("../../other"));
        assert!(!valid_id(&"a".repeat(97)));
        assert!(valid_id("ufuk_st1"));
    }
}
