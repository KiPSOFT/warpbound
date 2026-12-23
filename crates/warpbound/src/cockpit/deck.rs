use super::*;
use std::f32::consts::PI;
use yorunge_core::{math::Vec3, universe::BodyKind};

pub(super) fn line(p: &Painter, a: Pos2, b: Pos2, width: f32, c: Color32) {
    p.line_segment([a, b], Stroke::new(width, c));
}
fn dial(p: &Painter, c: Pos2, k: f32, ratio: f32, label: &str, number: String, color: Color32) {
    p.circle_filled(c, 46. * k, Color32::BLACK);
    p.circle_stroke(c, 44. * k, Stroke::new(2. * k, DIM.gamma_multiply(0.55)));
    p.circle_stroke(c, 32. * k, Stroke::new(k, color.gamma_multiply(0.45)));
    for i in 0..22 {
        let f = i as f32 / 22.;
        let dir = Vec2::angled(PI * (0.78 + 1.44 * f));
        let tint = if f < ratio {
            color
        } else {
            color.gamma_multiply(0.15)
        };
        line(p, c + dir * 35. * k, c + dir * 41. * k, 5. * k, tint);
    }
    text(p, c - vec2(0., 3. * k), number, 20. * k, WHITE);
    text(p, c + vec2(0., 16. * k), label, 10. * k, color);
}
fn bezel(p: &Painter, r: Rect, k: f32) {
    p.rect_filled(r, 8., Color32::from_rgb(32, 41, 53));
    p.rect_stroke(
        r,
        8.,
        Stroke::new(1_f32, DIM.gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
    p.rect_filled(r.shrink(4. * k), 6., Color32::BLACK);
    let inner = r.shrink(9. * k);
    p.rect_filled(inner, 4., DARK);
    for i in 1..15 {
        let x = inner.left() + inner.width() * i as f32 / 15.;
        line(
            p,
            pos2(x, inner.top()),
            pos2(x, inner.bottom()),
            1.,
            CYAN.gamma_multiply(0.05),
        );
    }
    for i in 0..6 {
        let x = r.center().x + (i as f32 - 2.5) * 32. * k;
        p.rect_filled(
            Rect::from_center_size(pos2(x, r.bottom() - 5. * k), vec2(23., 6.) * k),
            2.,
            Color32::from_rgb(53, 64, 77),
        );
    }
}
impl Interface {
    pub(super) fn paint(
        &mut self,
        p: &Painter,
        r: Rect,
        s: &Simulation,
        orbit: Option<&Orbit>,
        hover: (f64, f64),
    ) -> f32 {
        // Keep the third-person landing shot free of cockpit instruments.
        if self.docked && (self.entry.is_some() || self.inspect_bay) { return 0.; }
        let a = &s.pilot;
        let (eye, cam) = orbit.map_or((a.pos, a.basis), |o| o.camera(a));
        let center = r.center();
        let screen = |pos: Vec3| {
            let v = cam.world_to_local(pos.sub(eye));
            (v.z > 2.5)
                .then(|| center + vec2(v.x as f32, -v.y as f32) * (r.height() * 0.83 / v.z as f32))
        };
        let Some(sys) = s.universe.system(&a.system_id) else {
            return 0.;
        };
        let k = (r.width() / 1040.).min(r.height() / 660.).clamp(0.42, 1.);
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        let target = a.target_id.as_deref().unwrap_or("");
        let mark = |id: &str, name: &str, pos: Vec3, site: bool| {
            let selected = a.target_id.as_deref() == Some(id);

            let Some(at) = screen(pos) else { return };
            if !r.contains(at) {
                return;
            }
            let dist = pos.dist(eye);
            if !selected && dist > 16000. {
                return;
            }
            let ray = pos.sub(eye).norm();
            if sys.bodies.iter().any(|b| {
                matches!(b.kind, BodyKind::Star | BodyKind::Planet | BodyKind::Moon)
                    && b.id != id
                    && {
                        let d = b.pos.sub(eye).dot(ray);
                        d > 0. && d < dist && eye.add(ray.scale(d)).dist(b.pos) < b.radius
                    }
            }) {
                return;
            }
            let color = if id.starts_with("kb_") {
                RED
            } else if selected || site {
                GOLD
            } else {
                CYAN.gamma_multiply(0.8)
            };
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let corner = at + vec2(x, y) * 16.;
                    line(p, corner, corner - vec2(x * 7., 0.), 1.5, color);
                    line(p, corner, corner - vec2(0., y * 7.), 1.5, color);
                }
            }
            text(
                p,
                at + vec2(0., 29.),
                format!(
                    "{} · {:.2} km{}",
                    english::name(self.en, id, name.strip_prefix("🏗️ ").unwrap_or(name)),
                    dist / 1000.,
                    if site { tr(self.en, " · Şantiye", " · Construction site") } else { "" }
                ),
                12.,
                color,
            );
        };
        let compact = orbit.is_some() || mobile::Layout::new(r, self.touch_ui).compact;
        let transit = a.flight_status() == yorunge_core::flight::FlightStatus::WarpTransit;
        if !transit && !self.docked {
            for st in &sys.stations {
                let name = if self.en { st.name_en.as_deref().unwrap_or(&st.name) } else { &st.name };
                mark(&st.id, name, st.pos, st.under_construction);
            }
            for rp in &s.remote_players {
                if rp.system_id != sys.id || rp.docked_station_id.is_some() {
                    continue;
                }
                let Some(at) = screen(rp.pos) else { continue };
                if !r.contains(at) {
                    continue;
                }
                let dist = rp.pos.dist(eye);
                if dist > 45000. {
                    continue;
                }
                let ray = rp.pos.sub(eye).norm();
                if sys.bodies.iter().any(|b| {
                    matches!(b.kind, BodyKind::Star | BodyKind::Planet | BodyKind::Moon) && {
                        let d = b.pos.sub(eye).dot(ray);
                        d > 0. && d < dist && eye.add(ray.scale(d)).dist(b.pos) < b.radius
                    }
                }) {
                    continue;
                }
                let pcol = Color32::from_rgb(72, 245, 196);
                let sz = 11.;
                let pts = [
                    at + vec2(0., -sz),
                    at + vec2(sz, 0.),
                    at + vec2(0., sz),
                    at + vec2(-sz, 0.),
                ];
                for i in 0..4 {
                    line(p, pts[i], pts[(i + 1) % 4], 1.8, pcol);
                }
                text(
                    p,
                    at + vec2(0., -20.),
                    format!("{} · {:.2} km", rp.pilot_name, dist / 1000.),
                    12.,
                    pcol,
                );
            }
            for npc in &s.economy.npcs {
                if npc.system_id != sys.id {
                    continue;
                }
                let Some(at) = screen(npc.pos) else { continue };
                if !r.contains(at) {
                    continue;
                }
                let dist = npc.pos.dist(eye);
                if dist > 18000. {
                    continue;
                }
                let ray = npc.pos.sub(eye).norm();
                if sys.bodies.iter().any(|b| {
                    matches!(b.kind, BodyKind::Star | BodyKind::Planet | BodyKind::Moon) && {
                        let d = b.pos.sub(eye).dot(ray);
                        d > 0. && d < dist && eye.add(ray.scale(d)).dist(b.pos) < b.radius
                    }
                }) {
                    continue;
                }
                let refused = self.net.data["npc_convoys"].as_array().is_some_and(|rows|
                    rows.iter().any(|row| row["id"].as_str() == Some(npc.id.as_str())
                        && row["refused"] == true && row["raided"] != true));
                let ncol = if refused { RED } else { Color32::from_rgb(245, 198, 96) };
                let sz = 8.5;
                line(p, at + vec2(-sz, -sz), at + vec2(-sz + 4.5, -sz), 1.4, ncol);
                line(p, at + vec2(-sz, -sz), at + vec2(-sz, -sz + 4.5), 1.4, ncol);
                line(p, at + vec2(sz, sz), at + vec2(sz - 4.5, sz), 1.4, ncol);
                line(p, at + vec2(sz, sz), at + vec2(sz, sz - 4.5), 1.4, ncol);
                text(
                    p,
                    at + vec2(0., -16.),
                    format!("{} · {:.1} km", npc.name, dist / 1000.),
                    11.,
                    ncol,
                );
            }
            for b in &sys.bodies {
                if a.target_id.as_deref() == Some(&b.id) {
                    let name = if self.en { b.name_en.as_deref().unwrap_or(&b.name) } else { &b.name };
                    mark(&b.id, name, b.pos, false);
                }
            }
            if let Some(systems) = self.net.data["kragor_campaign"]["systems"].as_array() {
                for system in systems.iter().filter(|sys| sys["system_id"].as_str() == Some(a.system_id.as_str())) {
                    if let Some(bases) = system["bases"].as_array() {
                        for base in bases {
                            if let (Some(id), Some(pos)) = (base["id"].as_str(), nav::kragor_campaign::base_position(base)) {
                                let name = if self.en { "Kragor base" } else { "Kragor üssü" };
                                mark(id, name, pos, false);
                            }
                        }
                    }
                }
            }
            effects::targets(
                p,
                r,
                s,
                eye,
                cam,
                if compact {
                    54.
                } else {
                    172. * k
                },
                self.en,
            );
        }
        let boost = (s.input.boost && s.input.thrust_fwd > 0.)
            || a.autopilot.as_ref().is_some_and(|ap| ap.turbo);
        let warp = a.warp_intensity as f32;
        if !self.docked {
            effects::warp(p, r, s, boost, self.en);
        }
        if orbit.is_none() {
            self.sway += (vec2(-hover.0 as f32 * 10., hover.1 as f32 * 7.) - self.sway) * 0.09;
            p.image(
                self.canopy.id(),
                r.expand(16.).translate(self.sway),
                uv,
                Color32::WHITE,
            );
        }
        if compact {
            let h = (52. * k).max(40.);
            let w = (r.width() - 28.).min(660.);
            let strip = Rect::from_center_size(
                pos2(r.center().x, r.bottom() - h * 0.5 - 10.),
                vec2(w, h),
            );
            let accent = if boost { GOLD } else { CYAN };
            p.rect_filled(strip, 10., Color32::from_rgba_unmultiplied(7, 13, 24, 212));
            p.rect_stroke(
                strip,
                10.,
                Stroke::new(1.1_f32, accent.gamma_multiply(0.55)),
                StrokeKind::Inside,
            );
            let speed = a.vel.len();
            let fuel_pct = ((a.fuel / a.ship.max_fuel().max(1.)) * 100.).clamp(0., 100.);
            let hull_pct = ((a.hull / a.ship.max_hull().max(1.)) * 100.).clamp(0., 100.);
            let target_info = sys
                .stations
                .iter()
                .find(|st| st.id == target)
                .map(|st| (english::name(self.en, &st.id, &st.name), st.pos.dist(a.pos)))
                .or_else(|| {
                    sys.bodies
                        .iter()
                        .find(|b| b.id == target)
                        .map(|b| (english::name(self.en, &b.id, &b.name), b.pos.dist(a.pos)))
                });
            let fs = (11.5 * k).max(10.);
            let val_fs = (13.5 * k).max(11.5);
            let cols = 4.;
            let cw = w / cols;
            let col_x = |i: f32| strip.left() + cw * (i + 0.5);
            let top_y = strip.top() + h * 0.30;
            let bot_y = strip.top() + h * 0.68;

            // Col 0: Speed
            text(
                p,
                pos2(col_x(0.), top_y),
                if boost {
                    tr(self.en, "HIZ · TURBO", "SPEED · TURBO")
                } else {
                    tr(self.en, "HIZ", "SPEED")
                },
                fs * 0.85,
                if boost { GOLD } else { DIM },
            );
            text(
                p,
                pos2(col_x(0.), bot_y),
                format!("{speed:.0} m/s"),
                val_fs,
                accent,
            );

            // Col 1: Fuel
            let fuel_col = if fuel_pct < 25. { RED } else { CYAN };
            text(
                p,
                pos2(col_x(1.), top_y),
                tr(self.en, "YAKIT", "FUEL"),
                fs * 0.85,
                DIM,
            );
            text(
                p,
                pos2(col_x(1.), bot_y),
                format!("{fuel_pct:.0}%"),
                val_fs,
                fuel_col,
            );

            // Col 2: Hull
            let hull_col = if hull_pct < 35. {
                RED
            } else if hull_pct < 70. {
                GOLD
            } else {
                Color32::from_rgb(86, 224, 152)
            };
            text(
                p,
                pos2(col_x(2.), top_y),
                tr(self.en, "GÖVDE", "HULL"),
                fs * 0.85,
                DIM,
            );
            text(
                p,
                pos2(col_x(2.), bot_y),
                format!("{hull_pct:.0}%"),
                val_fs,
                hull_col,
            );

            // Col 3: Target or Autopilot
            let (t_lbl, t_val, t_col) = if let Some(ap) = &a.autopilot {
                (
                    tr(self.en, "OTOPİLOT", "AUTOPILOT"),
                    ap.target_name.clone(),
                    GOLD,
                )
            } else if let Some((tname, dist)) = target_info {
                (
                    tr(self.en, "HEDEF", "TARGET"),
                    format!("{tname} · {:.1} km", dist / 1000.),
                    WHITE,
                )
            } else {
                (tr(self.en, "HEDEF", "TARGET"), "—".to_string(), DIM)
            };
            let max_chars = ((cw - 10.) / (val_fs * 0.57)).floor().max(4.) as usize;
            let t_short = if t_val.chars().count() > max_chars {
                format!("{}…", t_val.chars().take(max_chars - 1).collect::<String>())
            } else {
                t_val
            };
            text(p, pos2(col_x(3.), top_y), t_lbl, fs * 0.85, DIM);
            text(p, pos2(col_x(3.), bot_y), t_short, val_fs * 0.9, t_col);

            // Subtle column dividers
            for i in 1..4 {
                let dx = strip.left() + cw * i as f32;
                line(
                    p,
                    pos2(dx, strip.top() + 8.),
                    pos2(dx, strip.bottom() - 8.),
                    1.,
                    DIM.gamma_multiply(0.22),
                );
            }
            return h + 14.;
        }
        let bar = Rect::from_min_max(pos2(r.left(), r.bottom() - 172. * k), r.max);
        p.image(
            self.metal.id(),
            bar,
            Rect::from_min_max(pos2(0., 0.38), pos2(1., 0.62)),
            Color32::from_gray(110),
        );
        line(p, bar.left_top(), bar.right_top(), 2., DIM);
        let base = bar.center();
        let pos = |x, y| base + vec2(x, y) * k;
        let label = |x, y, t: String, size, c| text(p, pos(x, y), t, size * k, c);
        let cyan = if boost { GOLD } else { CYAN };
        for x in [-318., 318., 0.] {
            bezel(
                p,
                Rect::from_center_size(
                    pos(x, 0.),
                    vec2(if x == 0. { 236. } else { 380. }, 154.) * k,
                ),
                k,
            );
        }
        let speed = a.vel.len();
        let spec = a.ship.spec();
        let fuel = (a.fuel / a.ship.max_fuel()) as f32;
        let name = sys
            .stations
            .iter()
            .find(|st| st.id == target)
            .map(|st| st.name.as_str())
            .or_else(|| {
                sys.bodies
                    .iter()
                    .find(|b| b.id == target)
                    .map(|b| b.name.as_str())
            })
            .unwrap_or("—");
        label(
            -418.,
            -55.,
            tr(self.en, "İMPULS VE KÖPRÜ KONTROLÜ", "IMPULSE & FLIGHT").into(),
            10.,
            CYAN,
        );
        label(
            -230.,
            -55.,
            english::name(self.en, target, name).into(),
            10.,
            GOLD,
        );
        dial(
            p,
            pos(-434., 9.),
            k,
            (speed / spec.max_speed) as f32,
            "m/s",
            format!("{speed:.0}"),
            cyan,
        );
        let throttle = s.input.thrust_fwd;
        for i in 0..13 {
            let on = (i as f64 / 13.) < throttle.abs();
            p.rect_filled(
                Rect::from_center_size(pos(-333., 34. - 5. * i as f32), vec2(36., 3.) * k),
                1.,
                if on { cyan } else { DIM.gamma_multiply(0.25) },
            );
        }
        label(-333., 47., format!("{:+.0}%", throttle * 100.), 10., WHITE);
        let horizon = pos(-220., 9.);
        p.circle_filled(horizon, 43. * k, Color32::from_rgb(13, 47, 70));
        let roll = (a.basis.right.y.atan2(a.basis.up.y)) as f32;
        let right = Vec2::angled(roll);
        let down = vec2(-right.y, right.x);
        let pitch = a.basis.pitch_deg() as f32;
        let mut ground = vec![];
        let d = (pitch / 55.).clamp(-0.999, 0.999).asin();
        for i in 0..=40 {
            let t = d + (PI - 2. * d) * i as f32 / 40.;
            ground.push(horizon + (right * t.cos() + down * t.sin()) * 43. * k);
        }
        p.add(Shape::convex_polygon(
            ground,
            Color32::from_rgb(86, 53, 36),
            Stroke::new(k, DIM),
        ));
        for i in -2..=2 {
            let c = horizon + down * i as f32 * 9. * k;
            line(p, c - right * 10. * k, c + right * 10. * k, k, WHITE);
        }
        for sign in [-1., 1.] {
            line(
                p,
                horizon + vec2(sign * 16., 0.) * k,
                horizon + vec2(sign * 5., 0.) * k,
                2. * k,
                GOLD,
            );
            line(
                p,
                horizon + vec2(sign * 5., 0.) * k,
                horizon + vec2(0., 4.) * k,
                2. * k,
                GOLD,
            );
        }
        label(
            -220.,
            -28.,
            format!("{:03.0}°", a.basis.heading_deg()),
            11.,
            CYAN,
        );
        label(-220., 46., format!("{pitch:+.0}°"), 11., WHITE);
        let lamps = [
            ("FLY", !self.docked && a.autopilot.is_none()),
            ("AUTO", a.autopilot.is_some()),
            ("WARP", warp > 0.),
            ("BST", boost),
            ("MINE", a.mining_active),
            ("SCAN", a.scan_active),
            (
                "DOCK",
                self.docked || self.snapshot["can_dock_station"].is_string(),
            ),
            ("FUEL", fuel < 0.25),
        ];
        for (i, (name, on)) in lamps.into_iter().enumerate() {
            let x = ((i % 4) as f32 - 1.5) * 54.;
            let y = -56. + (i / 4) as f32 * 21.;
            let tile = Rect::from_center_size(pos(x, y), vec2(51., 17.) * k);
            if on {
                for i in 1..=8 {
                    p.rect_filled(
                        tile.expand(i as f32 * k),
                        4.,
                        Color32::from_rgba_unmultiplied(255, 34, 34, 13),
                    );
                }
            }
            p.rect(
                tile,
                2.,
                if on {
                    Color32::from_rgb(209, 31, 39)
                } else {
                    Color32::from_rgb(28, 19, 23)
                },
                Stroke::new(
                    k,
                    if on {
                        Color32::from_rgb(255, 181, 163)
                    } else {
                        Color32::from_rgb(64, 39, 44)
                    },
                ),
                StrokeKind::Inside,
            );
            label(
                x,
                y,
                name.into(),
                10.,
                if on {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(113, 73, 78)
                },
            );
        }
        let radar = pos(0., 14.);
        for f in [0.35, 0.68, 1.] {
            p.add(Shape::ellipse_stroke(
                radar,
                vec2(94., 30.) * k * f,
                Stroke::new(1_f32, GOLD.gamma_multiply(0.45)),
            ));
        }
        for x in [-55., 55.] {
            line(p, radar, pos(x, -16.), 1., CYAN.gamma_multiply(0.5));
        }
        let blip = |point: Vec3, c| {
            let v = a.basis.world_to_local(point.sub(a.pos));
            if v.len() > 15000. {
                return;
            }
            let base = radar + vec2(v.x as f32 * 90., -v.z as f32 * 29.) * (k / 15000.);
            let end = base - vec2(0., v.y as f32 * 28. * k / 15000.);
            line(p, base, end, 1., c);
            p.circle_filled(end, 2.6 * k, c);
        };
        for st in &sys.stations {
            blip(st.pos, GOLD);
        }
        for b in &sys.bodies {
            blip(b.pos, DIM);
        }
        for n in &s.economy.npcs {
            if n.system_id == sys.id {
                blip(n.pos, CYAN);
            }
        }
        for n in &s.raiders {
            if n.system_id == sys.id && n.respawn_timer <= 0. {
                blip(n.pos, RED);
            }
        }
        for rp in &s.remote_players {
            if rp.system_id == sys.id && rp.docked_station_id.is_none() {
                blip(rp.pos, Color32::from_rgb(72, 245, 196));
            }
        }
        p.circle_filled(radar, 2. * k, WHITE);
        label(
            0.,
            55.,
            tr(
                self.en,
                "ALT-UZAY SENSÖR DİZİSİ · 15 KM",
                "SUBSPACE ARRAY · 15 KM",
            )
            .into(),
            10.,
            GOLD,
        );
        let left = |x, y, t: &str, c| {
            p.text(
                pos(x, y),
                Align2::LEFT_CENTER,
                t,
                FontId::monospace(10. * k),
                c,
            );
        };
        let right = |x, y, t: &str, c| {
            p.text(
                pos(x, y),
                Align2::RIGHT_CENTER,
                t,
                FontId::monospace(10. * k),
                c,
            );
        };
        let ship = english::name(self.en, spec.id, spec.name);
        let short = ship.split(" (").next().unwrap_or(&ship);
        let credits = nav::services::money(a.credits);
        let cargo = format!("{}/{}t", a.cargo_used(), a.ship.cargo_capacity());
        let range = format!("{:.1} {}", a.ship.warp_range(), tr(self.en, "IY", "LY"));
        left(146., -54., short, CYAN);
        right(
            411.,
            -54.,
            &format!(
                "{:.0}% · {} · {}",
                100. * a.hull / a.ship.max_hull(),
                cargo,
                range
            ),
            WHITE,
        );
        right(490., -54., &credits, GOLD);
        line(
            p,
            pos(145., -43.),
            pos(491., -43.),
            k,
            CYAN.gamma_multiply(0.3),
        );
        dial(
            p,
            pos(202., 11.),
            k,
            fuel,
            "",
            format!("{:.0}%", fuel * 100.),
            if fuel < 0.22 { RED } else { GOLD },
        );
        label(
            202.,
            22.,
            format!("{:.0}/{:.0}", a.fuel, a.ship.max_fuel()),
            9.,
            GOLD,
        );
        label(202., 36., tr(self.en, "YAKIT", "FUEL").into(), 9., GOLD);
        left(
            271.,
            -29.,
            tr(self.en, "AMBAR MATRİSİ", "CARGO MATRIX"),
            DIM,
        );
        right(490., -29., &cargo, CYAN);
        for i in 0..12 {
            let lit = i * a.ship.cargo_capacity() < 12 * a.cargo_used();
            p.rect_filled(
                Rect::from_center_size(pos(279. + i as f32 * 18.5, -15.), vec2(15., 11.) * k),
                1.,
                if lit {
                    GOLD
                } else {
                    Color32::from_rgb(19, 48, 68)
                },
            );
        }
        left(271., 0., tr(self.en, "WARP ÇEKİRDEĞİ", "WARP CORE"), DIM);
        right(490., 0., &range, CYAN);
        for y in [18., 49.] {
            p.rect(
                Rect::from_center_size(pos(381., y), vec2(220., 21.) * k),
                1.,
                Color32::from_rgb(4, 14, 23),
                Stroke::new(
                    k,
                    if y > 40. {
                        GOLD.gamma_multiply(0.35)
                    } else {
                        CYAN.gamma_multiply(0.3)
                    },
                ),
                StrokeKind::Inside,
            );
        }
        let trace = (0..216)
            .map(|i| {
                let x = i as f32;
                pos(
                    273. + x,
                    18. + (x * 0.078 + s.time_sec as f32 * 4.).sin()
                        * (3. + warp * 5.)
                        * (0.65 + 0.35 * (x * 0.024).sin()),
                )
            })
            .collect();
        p.add(Shape::line(
            trace,
            Stroke::new(1.5 * k, Color32::from_rgb(76, 183, 235)),
        ));
        p.circle_filled(pos(280., 49.), 3. * k, Color32::LIGHT_GREEN);
        left(290., 49., "LATINUM", DIM);
        p.text(
            pos(484., 49.),
            Align2::RIGHT_CENTER,
            credits,
            FontId::monospace(13. * k),
            GOLD,
        );
        172. * k
    }
}
