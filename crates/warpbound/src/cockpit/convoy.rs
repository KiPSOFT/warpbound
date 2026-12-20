use super::*;
use yorunge_core::economy::NpcShip;

fn contact<'a>(
    s: &'a Simulation,
    net: &'a network::Network,
    fire: bool,
) -> Option<(&'a NpcShip, &'a Value)> {
    let p = &s.pilot;
    let status = &net.data["piracy"];
    if !net.online()
        || !status.is_object()
        || status["wanted_seconds"].as_u64().unwrap_or(0) > 0
        || p.docked_station_id.is_some()
        || p.autopilot.is_some()
        || p.system_id == "merkez"
        || p.cargo_free() == 0
    {
        return None;
    }
    let range = status[if fire { "raid_range" } else { "hail_range" }]
        .as_f64()
        .unwrap_or(if fire { 1800. } else { 3600. });
    net.data["npc_convoys"]
        .as_array()?
        .iter()
        .filter_map(|row| {
            let id = row["id"].as_str()?;
            row["raid_key"].as_str()?;
            if row["raided"] == true || (fire && row["refused"] != true) {
                return None;
            }
            let npc = s
                .economy
                .npcs
                .iter()
                .find(|n| n.id == id && n.system_id == p.system_id)?;
            (npc.pos.dist(p.pos) <= range && (!fire || s.can_aim_at_convoy(npc.pos)))
                .then_some((npc, row))
        })
        .min_by(|(a, _), (b, _)| {
            // When several contacts are nearby, prefer the one in the reticle.
            s.can_aim_at_convoy(b.pos)
                .cmp(&s.can_aim_at_convoy(a.pos))
                .then_with(|| a.pos.dist(p.pos).total_cmp(&b.pos.dist(p.pos)))
                .then_with(|| a.id.cmp(&b.id))
        })
}

impl Interface {
    pub(super) fn hail_convoy(&mut self, s: &Simulation) {
        let Some((_, row)) = contact(s, &self.net, false) else {
            return;
        };
        if row["refused"] != true {
            self.net.queue_flight_action(
                s,
                json!({"cmd":"raid_convoy","raid_key":row["raid_key"],"confirm":true}),
            );
        }
    }

    pub(super) fn try_fire_convoy(&mut self, s: &mut Simulation) -> bool {
        let Some((npc, row)) = contact(s, &self.net, true) else {
            return false;
        };
        if s.time_sec >= self.next_convoy_shot && s.pilot.weapon_cd <= 0. {
            let pos = npc.pos;
            if self
                .net
                .queue_flight_action(s, json!({"cmd":"fire_convoy","raid_key":row["raid_key"]}))
            {
                self.next_convoy_shot = s.time_sec + 2.1;
                s.paint_kragor_base_shot(pos);
            }
        }
        true
    }
}

pub(super) fn controls(
    ui: &mut Ui,
    s: &Simulation,
    net: &network::Network,
    en: bool,
) -> Option<&'static str> {
    if let Some((_, row)) = contact(s, net, true) {
        let hp = row["hp"].as_u64().unwrap_or(0);
        let max_hp = row["max_hp"].as_u64().unwrap_or(0);
        let shield = row["shield"].as_u64().unwrap_or(0);
        let label = format!(
            "{} · {hp}/{max_hp}",
            tr(en, "Konvoya ateş et", "Fire at convoy")
        );
        if row["max_shield"].as_u64().unwrap_or(0) > 0 {
            ui.colored_label(CYAN, format!("{} {shield}", tr(en, "Kalkan", "Shield")));
        }
        return button(ui, &label, "X", RED)
            .clicked()
            .then_some("fire_weapon");
    }
    if let Some((npc, row)) = contact(s, net, false) {
        let dist = npc.pos.dist(s.pilot.pos) / 1000.;
        let label = if row["refused"] == true {
            format!(
                "{} · {dist:.1} km",
                tr(en, "Reddetti, nişan al", "Refused, take aim")
            )
        } else {
            format!("{} · {dist:.1} km", tr(en, "Konvoyu uyar", "Hail convoy"))
        };
        if row["refused"] == true {
            ui.label(egui::RichText::new(label).color(GOLD));
        } else {
            let tip = tr(
                en,
                "Kargo talep et. Baskın, Merkez limanlarında 20 dakika aranma yaratır.",
                "Demand cargo. Raiding makes you wanted at Core ports for 20 minutes.",
            );
            if button(ui, &label, "H", GOLD).on_hover_text(tip).clicked() {
                return Some("hail_convoy");
            }
        }
    }
    None
}
