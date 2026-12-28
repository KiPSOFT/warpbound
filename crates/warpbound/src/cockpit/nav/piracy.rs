use super::*;

pub(super) fn contacts(ui: &mut Ui, s: &Simulation, net: &network::Network, en: bool) {
    let status = &net.data["piracy"];
    if !net.online() || !status.is_object() {
        return;
    }
    let seconds = status["wanted_seconds"].as_u64().unwrap_or(0);
    if s.pilot.system_id == "merkez" && seconds == 0 {
        return;
    }
    let max_tons = status["max_tons"].as_u64().unwrap_or(5);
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
            let label = if en {
                convoy["name_en"].as_str().unwrap_or(&npc.name)
            } else {
                &npc.name
            };
            let port = convoy[if en {
                "route_port_name_en"
            } else {
                "route_port_name"
            }]
            .as_str()
            .unwrap_or("");
            let tons = max_tons
                .min(u64::from(npc.amount))
                .min(u64::from(s.pilot.cargo_free()));
            ui.push_id(key, |ui| {
                ui.strong(label);
                ui.label(format!(
                    "{dist:.1} km · {}: {port}",
                    tr(en, "Koridor", "Corridor"),
                    dist = dist / 1000.
                ));
                if let (Some(hp), Some(max)) = (convoy["hp"].as_u64(), convoy["max_hp"].as_u64()) {
                    ui.label(format!("{} {hp}/{max}", tr(en, "Gövde", "Hull")));
                }
                if let Some(max) = convoy["max_shield"].as_u64().filter(|&v| v > 0) {
                    let shield = convoy["shield"].as_u64().unwrap_or(0);
                    ui.colored_label(
                        CYAN,
                        format!("{} {shield}/{max}", tr(en, "Kalkan", "Shield")),
                    );
                }
                if convoy["raided"] == true {
                    ui.label(tr(
                        en,
                        "Başka bir baskında kargosunu bıraktı.",
                        "Already surrendered cargo in another raid.",
                    ));
                } else if convoy["refused"] == true {
                    ui.label(tr(
                        en,
                        "Kargo talebini reddetti.",
                        "Refused your cargo demand.",
                    ));
                } else {
                    ui.label(format!(
                        "{} {tons} t",
                        tr(en, "Ele geçirilebilir:", "Seizable:")
                    ));
                }
                ui.add_space(4.);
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
            "Kokpitten 3,6 km içinde H ile uyar. Reddederse 1,8 km içinde nişan al ve X ile ateş et. Oyuncu gemileri hedef alınamaz.",
            "Hail from the cockpit with H within 3.6 km. If refused, aim and fire with X within 1.8 km. Player ships cannot be targeted."));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raid_convoy_renders_at_the_authoritative_server_position() {
        let mut sim = Simulation::new();
        // This fixture represents an actionable server dispatch, whose complete
        // orbit must be clear. Isolate coordinates from unrelated world bodies.
        sim.universe.systems.iter_mut().find(|s| s.id == "kusak").unwrap().bodies.clear();
        sim.handle_command_json(&json!({
            "cmd":"sync_from_server",
            "npc_convoys":[
                {"id":"uni_npc_kusak_test","system_id":"kusak","name":"Test Convoy","raid_key":"fixture",
                 "pos":[6200,200,4100],"origin_pos":[6000,200,4000],"target_pos":[7000,300,4600],
                 "orbit":{"center":[5400,200,4100],"radius":800,"phase":0,"angular_speed":0.1}}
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
