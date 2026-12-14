use super::*;

pub const DURATION: f64 = 3.2;

pub fn progress(start: Option<f64>, now: f64) -> f64 {
    start.map_or(1., |start| ((now - start) / DURATION).clamp(0., 1.))
}

// The terminal opens the same service tabs as the navigation screen.
pub fn terminal(ui: &mut Ui, station: &str, en: bool, inspecting: bool) -> Option<usize> {
    let mut action = None;
    let cells = [
        (2, tr(en, "Görevler", "Missions")),
        (3, tr(en, "Ticaret", "Trade")),
        (4, tr(en, "Tersane", "Shipyard")),
        (5, tr(en, "Keşif", "Exploration")),
        (6, tr(en, "İkmal", "Services")),
        (7, tr(en, "İletişim", "Comms")),
        (8, tr(en, "Ayrıl", "Undock")),
    ];
    let available = ui.available_width();
    let cols = if available < 365. {
        3
    } else if available < 630. {
        4
    } else {
        7
    };
    let w = ((available - 28.) / cols as f32 - 5.).clamp(48., 102.);
    Frame::NONE
        .fill(Color32::from_rgba_unmultiplied(5, 14, 24, 237))
        .stroke(Stroke::new(1_f32, controls::EDGE))
        .corner_radius(8.)
        .inner_margin(9.)
        .show(ui, |ui| {
            ui.set_width((w + 5.) * cols as f32 - 5.);
            ui.label(RichText::new(station).strong().color(WHITE));
            ui.horizontal_wrapped(|ui| {
                let label = if inspecting {
                    tr(en, "Kokpite dön", "Cockpit")
                } else {
                    tr(en, "3B Hangar", "3D Hangar")
                };
                if controls::sized_button(ui, label, "", GOLD, 108., true).clicked() {
                    action = Some(9);
                }
                if controls::sized_button(
                    ui,
                    tr(en, "Girişi izle", "Replay entry"),
                    "",
                    CYAN,
                    108.,
                    true,
                )
                .clicked()
                {
                    action = Some(10);
                }
            });
            ui.add_space(4.);
            for row in cells.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.;
                    for &(tab, label) in row {
                        let tint = if tab == 8 { GOLD } else { CYAN };
                        if controls::sized_button(ui, label, "", tint, w, true).clicked() {
                            action = Some(tab);
                        }
                    }
                });
            }
        });
    action
}
