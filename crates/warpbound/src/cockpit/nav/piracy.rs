use super::*;

pub(super) fn contacts(
    ui: &mut Ui,
    s: &Simulation,
    net: &network::Network,
    en: bool,
) -> Option<Value> {
    let status = &net.data["piracy"];
    if !net.online() || !status.is_object() {
        return None;
    }
    let seconds = status["wanted_seconds"].as_u64().unwrap_or(0);
    if s.pilot.system_id == "merkez" && seconds == 0 {
        return None;
    }
    let range = status["raid_range"].as_f64().unwrap_or(1800.);
    let max_tons = status["max_tons"].as_u64().unwrap_or(5);
    let mut command = None;
    services::card(ui, |ui| {
        services::title(ui, tr(en, "NPC KONVOYLARI", "NPC CONVOYS"));
        if seconds > 0 {
            ui.colored_label(
                Color32::from_rgb(255, 102, 101),
                format!(
                    "{} · {:02}:{:02}",
                    tr(
                        en,
                        "ARANIYORSUNUZ · Merkez limanları kapalı",
                        "WANTED · Merkez ports closed"
                    ),
                    seconds / 60,
                    seconds % 60,
                ),
            );
        }
        if s.pilot.system_id == "merkez" {
            return;
        }
        let mut nearby = false;
        for convoy in rows(&net.data["npc_convoys"]) {
            let Some(key) = convoy["raid_key"].as_str() else {
                continue;
            };
            let Some(id) = convoy["id"].as_str() else {
                continue;
            };
            if convoy["system_id"].as_str() != Some(s.pilot.system_id.as_str()) {
                continue;
            }
            let Some(npc) = s.economy.npcs.iter().find(|npc| npc.id == id) else {
                continue;
            };
            let dist = npc.pos.dist(s.pilot.pos);
            if dist > s.pilot.ship.spec().sensor_range {
                continue;
            }
            nearby = true;
            let taken = convoy["raided"] == true;
            let can_raid = !taken
                && seconds == 0
                && dist <= range
                && s.pilot.docked_station_id.is_none()
                && s.pilot.autopilot.is_none()
                && s.pilot.cargo_free() > 0;
            let label = if en {
                convoy["name_en"].as_str().unwrap_or(&npc.name)
            } else {
                &npc.name
            };
            let confirm_id = ui.make_persistent_id(("raid-confirm", key));
            ui.push_id(key, |ui| {
                let confirm = ui
                    .data(|data| data.get_temp::<bool>(confirm_id))
                    .unwrap_or(false);
                services::row(
                    ui,
                    166.,
                    |ui| {
                        ui.strong(label);
                        let tons = max_tons
                            .min(u64::from(npc.amount))
                            .min(u64::from(s.pilot.cargo_free()));
                        ui.label(format!(
                            "{:.1} km · {} {} t",
                            dist / 1000.,
                            tr(en, "Ele geçirilebilir:", "Seizable:"),
                            tons
                        ));
                        if taken {
                            ui.label(tr(
                                en,
                                "Başka bir baskında kargosunu bıraktı.",
                                "Already surrendered cargo in another raid.",
                            ));
                        }
                    },
                    |ui| {
                        if confirm && can_raid {
                            if controls::sized_button(
                                ui,
                                tr(en, "Baskını Onayla", "Confirm Raid"),
                                "",
                                GOLD,
                                160.,
                                !net.busy(),
                            )
                            .clicked()
                            {
                                command = Some(
                                    json!({"cmd":"raid_convoy","raid_key":key,"confirm":true}),
                                );
                                ui.data_mut(|data| data.remove::<bool>(confirm_id));
                            }
                        } else if controls::sized_button(
                            ui,
                            tr(en, "Kargo Talep Et", "Demand Cargo"),
                            "",
                            GOLD,
                            160.,
                            can_raid,
                        )
                        .clicked()
                        {
                            ui.data_mut(|data| data.insert_temp(confirm_id, true));
                        }
                    },
                );
                if confirm && can_raid {
                    ui.label(tr(
                        en,
                        "Bu bir korsanlık eylemi. Merkez limanları 20 dakika yanaşmanı reddeder.",
                        "This is an act of piracy. Merkez ports will deny docking for 20 minutes.",
                    ));
                    if ui.small_button(tr(en, "Vazgeç", "Cancel")).clicked() {
                        ui.data_mut(|data| data.remove::<bool>(confirm_id));
                    }
                } else if confirm {
                    ui.data_mut(|data| data.remove::<bool>(confirm_id));
                }
            });
        }
        if !nearby {
            ui.label(tr(
                en,
                "Sensör menzilinde konvoy yok.",
                "No convoys in sensor range.",
            ));
        }
        ui.label(tr(en,
            "Baskın için serbest uçuşta 1,8 km yaklaş ve ambarında yer aç. Oyuncu gemileri hedef alınamaz.",
            "In free flight, approach within 1.8 km and leave room in your cargo hold. Player ships cannot be targeted."));
    });
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raid_convoy_renders_at_the_authoritative_server_position() {
        let mut sim = Simulation::new();
        sim.handle_command_json(&json!({
            "cmd":"sync_from_server",
            "npc_convoys":[
                {"id":"uni_npc_kusak_test","system_id":"kusak","name":"Test Convoy",
                 "pos":[6200,200,4100],"origin_pos":[6000,200,4000],"target_pos":[7000,300,4600]}
            ]
        }).to_string());
        let npc = sim
            .economy
            .npcs
            .iter()
            .find(|n| n.id == "uni_npc_kusak_test")
            .unwrap();
        assert_eq!((npc.pos.x, npc.pos.y, npc.pos.z), (6200., 200., 4100.));
        sim.handle_command_json(r#"{"cmd":"sync_from_server","npc_convoys":[]}"#);
        assert!(!sim
            .economy
            .npcs
            .iter()
            .any(|n| n.id == "uni_npc_kusak_test"));
    }
}
