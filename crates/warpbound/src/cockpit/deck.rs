use super::*;
use std::f32::consts::PI;
use yorunge_core::{math::Vec3, universe::BodyKind};

pub(super) fn line(p: &Painter, a: Pos2, b: Pos2, width: f32, c: Color32) {
    p.line_segment([a, b], Stroke::new(width, c));
}
// Recessed avionics: instrument light is chiefly neutral; color indicates
// a real state instead of painting the whole console in neon.
const PANEL_INK: Color32 = Color32::from_rgb(192, 204, 200);
const PANEL_GREEN: Color32 = Color32::from_rgb(108, 177, 141);
const PANEL_AMBER: Color32 = Color32::from_rgb(219, 167, 89);
const PANEL_DIM: Color32 = Color32::from_rgb(91, 110, 111);
fn dial(p: &Painter, c: Pos2, k: f32, ratio: f32, full_scale: f32, label: &str, number: String, color: Color32) {
    // LCD gauge: thin ruled arc and a numeric value, not a raised toy dial.
    let face=Color32::from_rgb(7,13,17);
    p.circle_filled(c,41.*k,face);
    for i in 0..=40 {
        let f=i as f32/40.;
        let dir=Vec2::angled(PI*(0.78+1.44*f));
        let major=i%10==0;
        let tick=if f<=ratio.clamp(0.,1.) {color}else{PANEL_DIM.gamma_multiply(0.75)};
        line(p,c+dir*(if major{32.5}else{35.5})*k,c+dir*39.*k,(if major{1.05}else{0.60})*k,tick);
        if major {text(p,c+dir*25.5*k,format!("{:.0}",full_scale*f),7.0*k,PANEL_DIM);}
    }
    let dir=Vec2::angled(PI*(0.78+1.44*ratio.clamp(0.,1.)));
    let perp=vec2(-dir.y,dir.x);
    p.add(Shape::convex_polygon(vec![c+dir*36.*k+perp*2.*k,c+dir*36.*k-perp*2.*k,c+dir*29.*k],color,Stroke::NONE));
    text(p,c,number,17.0*k,WHITE);
    text(p,c+vec2(0.,16.)*k,label,8.5*k,PANEL_INK);
}
fn screw(p:&Painter,c:Pos2,k:f32){
    p.circle_filled(c+vec2(0.,0.7*k),2.9*k,Color32::from_rgb(5,7,8));
    p.circle_filled(c,2.2*k,Color32::from_rgb(87,90,80));
    p.circle_filled(c-vec2(0.34,0.34)*k,1.5*k,Color32::from_rgb(113,112,100));
    line(p,c-vec2(1.35,0.65)*k,c+vec2(1.35,0.65)*k,0.85*k,Color32::from_rgb(25,29,27));
}
fn module_shape(p:&Painter,r:Rect,chamfer:f32,fill:Color32,stroke:Stroke){
    let x=r.left(); let y=r.top(); let w=r.width();let h=r.height();let c=chamfer;
    p.add(Shape::convex_polygon(
        vec![pos2(x+c,y),pos2(x+w-c,y),pos2(x+w,y+c),pos2(x+w,y+h-c),
            pos2(x+w-c,y+h),pos2(x+c,y+h),pos2(x,y+h-c),pos2(x,y+c)],
        fill,stroke));
}
fn bezel(p: &Painter, r: Rect, k: f32) {
    // Fitted aluminium rack module under a black gasket and an inset glass
    // face. Bevels are lit only on their upper edge. Individual screws make
    // separate units visually serviceable rather than floating HUD cards.
    module_shape(p,r.translate(vec2(0.,2.1*k)),6.*k,Color32::from_rgb(2,4,5),Stroke::NONE);
    module_shape(p,r,6.*k,Color32::from_rgb(64,65,57),Stroke::new(0.8*k,Color32::from_rgb(95,94,83)));
    module_shape(p,r.shrink(2.5*k),4.*k,Color32::from_rgb(29,33,32),Stroke::new(0.65*k,Color32::from_rgb(17,21,20)));
    line(p,r.left_top()+vec2(8.,1.)*k,r.right_top()+vec2(-8.,1.)*k,0.9*k,Color32::from_rgb(135,132,117));
    module_shape(p,r.shrink(7.5*k),2.6*k,Color32::from_rgb(3,6,7),Stroke::new(0.65*k,Color32::from_rgb(13,18,19)));
    let glass=r.shrink(10.5*k);
    p.rect_filled(glass,1.,Color32::from_rgb(9,15,16));
    for i in 0..8 {
        let f=i as f32/8.;
        let y=glass.top()+f*glass.height()*0.22;
        p.rect_filled(Rect::from_min_max(pos2(glass.left()+k,y),pos2(glass.right()-k,y+glass.height()*0.027)),0.,Color32::from_rgba_unmultiplied(157,168,166,(8.-i as f32*0.8).max(0.) as u8));
    }
    for x in [r.left()+5.5*k,r.right()-5.5*k]{
        for y in [r.top()+5.5*k,r.bottom()-5.5*k]{ screw(p,pos2(x,y),k); }
    }
}
// Navigation is intentionally separate from combat markers. A selected known
// destination remains locatable outside the camera frustum without revealing
// hidden combat targets or changing targeting/flight physics.
pub(super) fn nav_window(r: Rect, deck: f32, compact: bool) -> Rect {
    let side = if compact { (r.width() * 0.17).min(65.) }
        else { (r.width() * 0.215).min(275.) };
    let top = if compact { if r.height() < 465. { 78. } else { 190. } } else { 90. };
    let bottom = if compact { if r.height() < 465. { deck + 20. } else { deck + 130. } }
        else { deck + 57. };
    Rect::from_min_max(r.min + vec2(side, top), r.max - vec2(side, bottom))
}

pub(super) fn nav_pointer(r: Rect, safe: Rect, local: Vec3) -> Option<(Pos2, Vec2, bool)> {
    if !safe.is_positive() || local.len_sq() < 0.01 { return None; }
    let projected = r.center() + vec2(local.x as f32, -local.y as f32)
        * (r.height() * 0.83 / local.z.max(1.) as f32);
    // The arrow's inset is deliberately narrower than the real viewport so
    // its label clears the panels. Do not mistake a clearly visible station
    // near the right or left edge for an offscreen destination.
    let viewport = Rect::from_min_max(
        pos2(r.left() + 38., safe.top()),
        pos2(r.right() - 38., (safe.bottom() + 20.).min(r.bottom() - 20.)));
    if local.z > 2.5 && viewport.contains(projected) {
        return Some((projected, Vec2::ZERO, true));
    }
    // For a destination behind the ship turn horizontally toward the shorter
    // yaw direction. Exactly astern can be reached by either turn.
    let dir = if local.z <= 0. {
        vec2(if local.x < 0. { -1. } else { 1. }, 0.)
    } else {
        (projected - r.center()).normalized()
    };
    let outward = if dir.length_sq() < 0.01 { Vec2::X } else { dir };
    let inset = safe.shrink(12.);
    if !inset.is_positive() { return None; }
    let half = inset.size() * 0.5;
    let scale = (half.x / outward.x.abs().max(0.0001))
        .min(half.y / outward.y.abs().max(0.0001));
    Some((inset.center() + outward * scale, outward, false))
}

fn navigation_marker(p: &Painter, r: Rect, safe: Rect, local: Vec3,
    name: &str, distance: f64, blocked: bool, en: bool) {
    let Some((at, dir, on)) = nav_pointer(r, safe, local) else { return; };
    let color = GOLD;
    if on && !blocked {
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let corner = at + vec2(x, y) * 19.;
                line(p, corner, corner - vec2(x * 10., 0.), 2.3, color);
                line(p, corner, corner - vec2(0., y * 10.), 2.3, color);
            }
        }
    } else if !on {
        let side = dir.rot90() * 9.;
        p.add(Shape::convex_polygon(vec![
            at + dir * 12., at - dir * 8. + side, at - dir * 8. - side
        ], color, Stroke::new(1_f32, Color32::BLACK)));
    } else {
        // A navigation cue does not imply line of sight through a solid body.
        p.circle_stroke(at, 13., Stroke::new(2_f32, color));
    }
    let caption = if blocked { tr(en, "ROTA · ENGEL", "NAV · OBSTRUCTED") }
        else if on { tr(en, "HEDEF", "DESTINATION") }
        else { tr(en, "HEDEFE DÖN", "TURN TO TARGET") };
    let title = format!("{name} · {:.2} km", distance / 1000.);
    let max_width = (safe.width() - 4.).max(20.);
    let font = FontId::proportional(if r.width() < 560. { 11. } else { 13. });
    let galley = p.layout(title, font.clone(), WHITE, max_width - 10.);
    let cap = p.layout_no_wrap(caption.into(), FontId::proportional(10.), color);
    let size = vec2(galley.size().x.max(cap.size().x) + 12., galley.size().y + cap.size().y + 8.);
    let center = if on { at + vec2(0., 24. + size.y * 0.5) }
        else { at - dir * (18. + size.x * 0.5 * dir.x.abs() + size.y * 0.5 * dir.y.abs()) };
    let label_area = if on {
        Rect::from_min_max(pos2(r.left()+38., safe.top()),
            pos2(r.right()-38., (safe.bottom()+20.).min(r.bottom()-20.)))
    } else { safe.shrink(2.) };
    let half = size * 0.5;
    let fit = |value: f32, min: f32, max: f32, pad: f32| {
        if min + pad > max - pad { (min + max) * 0.5 } else { value.clamp(min + pad, max - pad) }
    };
    let c = pos2(fit(center.x, label_area.left(), label_area.right(), half.x),
        fit(center.y, label_area.top(), label_area.bottom(), half.y));
    let bg = Rect::from_center_size(c, size);
    p.rect(bg, 4., Color32::from_black_alpha(222), Stroke::new(1_f32, color.gamma_multiply(0.75)), StrokeKind::Inside);
    p.galley(pos2(c.x - cap.size().x * 0.5, bg.top()+3.), cap.clone(), color);
    p.galley(pos2(c.x - galley.size().x * 0.5, bg.top()+4.+cap.size().y), galley, WHITE);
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
        if self.docked && (self.entry.is_some() || self.inspect_bay || self.parking.is_some() || self.departing.is_some() || self.departure_sent.is_some()) { return 0.; }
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
            if selected { return; } // Draw the selected navigation cue last.
            let Some(at) = screen(pos) else { return };
            if !r.contains(at) {
                return;
            }
            let dist = pos.dist(eye);
            if dist > 16000. {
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
            } else if site {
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
                if yorunge_core::traffic::occluded_by_solids(&sys.bodies, eye, rp.pos) {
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
                if yorunge_core::traffic::occluded_by_solids(&sys.bodies, eye, npc.pos) {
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
            if let Some((name, point)) = sys.stations.iter().find(|st| st.id == target)
                .map(|st| (st.name_en.as_deref().filter(|_| self.en).unwrap_or(&st.name), st.pos))
                .or_else(|| sys.bodies.iter().find(|b| b.id == target)
                    .map(|b| (b.name_en.as_deref().filter(|_| self.en).unwrap_or(&b.name), b.pos))) {
                let delta = point.sub(eye);
                let distance = delta.len();
                let ray = delta.norm();
                let blocked = sys.bodies.iter().any(|b| {
                    b.id != target && matches!(b.kind, BodyKind::Star | BodyKind::Planet | BodyKind::Moon)
                        && { let d = b.pos.sub(eye).dot(ray);
                            d > 0. && d < distance && eye.add(ray.scale(d)).dist(b.pos) < b.radius }
                });
                let safe = nav_window(r, if compact {54.} else {172.*k}, compact);
                let name = english::name(self.en, target, name.strip_prefix("🏗️ ").unwrap_or(name));
                navigation_marker(p, r, safe, cam.world_to_local(delta), name,
                    distance, blocked, self.en);
            }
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
            let cols = 5.;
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

            // Col 3: Shield is always present, independent of damage or aggro.
            let shield_max = yorunge_core::combat::MAX_SHIELD;
            let shield = s.shield.clamp(0., shield_max);
            text(p, pos2(col_x(3.), top_y), tr(self.en, "KALKAN", "SHIELD"), fs * 0.85, DIM);
            text(p, pos2(col_x(3.), bot_y), format!("{shield:.0}/{shield_max:.0}"),
                val_fs, if shield == 0. { RED } else { CYAN });

            // Col 4: Target or Autopilot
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
            text(p, pos2(col_x(4.), top_y), t_lbl, fs * 0.85, DIM);
            text(p, pos2(col_x(4.), bot_y), t_short, val_fs * 0.9, t_col);

            // Subtle column dividers
            for i in 1..5 {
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
            Color32::from_gray(138),
        );
        p.rect_filled(Rect::from_min_max(bar.left_top(),pos2(bar.right(),bar.top()+5.*k)),0.,Color32::from_rgb(45,47,42));
        line(p,bar.left_top()+vec2(0.,5.*k),bar.right_top()+vec2(0.,5.*k),1.2*k,Color32::from_rgb(103,102,91));
        line(p,bar.left_bottom()-vec2(0.,3.*k),bar.right_bottom()-vec2(0.,3.*k),1.4*k,Color32::from_rgb(7,10,10));
        let base = bar.center();
        let pos = |x, y| base + vec2(x, y) * k;
        let label = |x, y, t: String, size, c| text(p, pos(x, y), t, size * k, c);
        let cyan = if boost { PANEL_AMBER } else { PANEL_GREEN };
        // Single dark mounting fascia, with screw heads and seams beneath
        // the avionics faceplates rather than three independent cards.
        let rack=Rect::from_center_size(base,vec2(1043.,164.)*k);
        module_shape(p,rack,9.*k,Color32::from_rgb(18,22,21),
            Stroke::new(1.0*k,Color32::from_rgb(69,69,60)));
        for x in [-520.,-125.,125.,520.] {
            line(p,pos(x,-75.),pos(x,75.),0.8*k,Color32::from_rgb(76,76,66));
            for y in [-78.,78.] {screw(p,pos(x,y),k);}
        }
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
            PANEL_INK,
        );
        label(
            -230.,
            -55.,
            english::name(self.en, target, name).into(),
            10.,
            PANEL_AMBER,
        );
        dial(
            p,
            pos(-434., 9.),
            k,
            (speed / spec.max_speed) as f32,
            spec.max_speed as f32,
            "m/s",
            format!("{speed:.0}"),
            cyan,
        );
        let throttle = s.input.thrust_fwd;
        // Graduated push/pull thrust lever travel; marker follows real input.
        let slot=Rect::from_center_size(pos(-333.,9.),vec2(20.,64.)*k);
        p.rect_filled(slot.expand(2.0*k),2.,Color32::from_rgb(40,47,45));
        p.rect_filled(slot,1.,Color32::from_rgb(3,7,8));
        for i in 0..=8 {
            let yy=slot.top()+slot.height()*i as f32/8.;
            let tick=(if i%4==0 {8.}else{4.})*k;
            line(p,pos2(slot.right()+2.*k,yy),pos2(slot.right()+2.*k+tick,yy),0.7*k,PANEL_DIM);
        }
        line(p,pos2(slot.left(),slot.center().y),pos2(slot.right(),slot.center().y),1.1*k,PANEL_INK);
        let yy=slot.center().y-slot.height()*0.5*throttle.clamp(-1.,1.) as f32;
        p.rect_filled(Rect::from_min_max(pos2(slot.left()+2.*k,yy.min(slot.center().y)),pos2(slot.right()-2.*k,yy.max(slot.center().y))),1.,cyan.gamma_multiply(0.62));
        let lever=Rect::from_center_size(pos2(slot.center().x,yy),vec2(28.,5.)*k);
        p.rect_filled(lever.translate(vec2(0.,1.1*k)),1.,Color32::BLACK);
        p.rect_filled(lever,1.,Color32::from_rgb(147,147,127));
        line(p,lever.left_top()+vec2(1.,0.)*k,lever.right_top()-vec2(1.,0.)*k,0.8*k,PANEL_INK);
        label(-333.,-37.,tr(self.en,"İTİŞ","THR").into(),9.,PANEL_DIM);
        label(-333.,49.,format!("{:+.0}%",throttle*100.),9.,WHITE);
        // Inertial pitch/bank display drawn as thin instrument symbology.
        // Space has no blue sky/earth horizon; represent the pilot basis only.
        let horizon=pos(-220.,9.);
        let field=Rect::from_center_size(horizon,vec2(94.,83.)*k);
        p.rect_filled(field,1.,Color32::from_rgb(7,13,17));
        let clipped=p.with_clip_rect(field);
        let roll=a.basis.right.y.atan2(a.basis.up.y) as f32;
        let right=Vec2::angled(roll);
        let down=vec2(-right.y,right.x);
        let pitch=a.basis.pitch_deg() as f32;
        for i in -9i32..=9 {
            let mark=i as f32*10.;
            let y=(mark-pitch)*0.93*k;
            if y.abs()>46.*k {continue;}
            let c=horizon+down*y;
            let len=(if i==0 {39.} else if i%2==0 {21.} else {12.})*k;
            for side in [-1.,1.] {
                line(&clipped,c+right*side*4.*k,c+right*side*len,if i==0 {1.0*k}else{0.65*k},if i==0 {PANEL_INK}else{PANEL_DIM});
            }
            if i!=0 && i%2==0 {text(&clipped,c+right*(len+9.*k),format!("{}",i*10),7.*k,PANEL_DIM);}
        }
        for side in [-1.,1.] {
            line(p,horizon+vec2(side*17.,0.)*k,horizon+vec2(side*4.,0.)*k,1.05*k,PANEL_AMBER);
        }
        p.circle_stroke(horizon,3.1*k,Stroke::new(0.9*k,PANEL_AMBER));
        label(-220.,-39.,format!("{:03.0}°",a.basis.heading_deg()),10.,PANEL_AMBER);
        label(-220.,53.,format!("{pitch:+.0}°"),9.,PANEL_INK);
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
            let x=((i%4) as f32-1.5)*46.;
            let y=-57.+(i/4) as f32*15.;
            // Tiny backlit annunciation strip; not a set of oversized keys.
            let active=if name=="FUEL" {RED}else if matches!(name,"WARP"|"BST"){PANEL_AMBER}else{PANEL_GREEN};
            let lamp=Rect::from_center_size(pos(x-17.,y),vec2(2.7,6.0)*k);
            p.rect_filled(lamp,0.4,if on {active}else{Color32::from_rgb(29,36,37)});
            label(x+2.,y,name.into(),8.1,if on {PANEL_INK}else{PANEL_DIM.gamma_multiply(0.73)});
        }
        line(p,pos(-98.,-33.),pos(98.,-33.),0.6*k,PANEL_DIM.gamma_multiply(0.48));
        let radar = pos(0., 14.);
        for f in [0.35, 0.68, 1.] {
            p.add(Shape::ellipse_stroke(
                radar,
                vec2(98., 37.) * k * f,
                Stroke::new(1_f32, PANEL_DIM.gamma_multiply(0.55)),
            ));
        }
        for x in [-55., 55.] {
            line(p, radar, pos(x, -23.), 1., PANEL_DIM.gamma_multiply(0.65));
        }
        let blip = |point: Vec3, c| {
            let v = a.basis.world_to_local(point.sub(a.pos));
            if v.len() > 15000. {
                return;
            }
            let base = radar + vec2(v.x as f32 * 94., -v.z as f32 * 35.) * (k / 15000.);
            let end = base - vec2(0., v.y as f32 * 28. * k / 15000.);
            line(p, base, end, 1., c);
            p.circle_filled(end, 1.8 * k, c);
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
                "{} {:.0}%",
                tr(self.en,"GÖVDE","HULL"),
                100. * a.hull / a.ship.max_hull()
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
            100.,
            tr(self.en,"YAKIT","FUEL"),
            format!("{:.0}%", fuel * 100.),
            if fuel < 0.22 { RED } else { PANEL_GREEN },
        );
        label(202.,-38.,format!("{:.0}/{:.0}",a.fuel,a.ship.max_fuel()),8.6,PANEL_DIM);
        left(
            271.,
            -29.,
            tr(self.en, "YÜK / KAPASİTE", "CARGO / CAPACITY"),
            DIM,
        );
        right(490., -29., &cargo, PANEL_INK);
        let cargo_meter=Rect::from_center_size(pos(381.,-15.),vec2(220.,7.5)*k);
        p.rect_filled(cargo_meter,1.,Color32::from_rgb(32,42,40));
        let loaded=(a.cargo_used() as f32/a.ship.cargo_capacity().max(1) as f32).clamp(0.,1.);
        p.rect_filled(Rect::from_min_max(cargo_meter.left_top(),pos2(cargo_meter.left()+cargo_meter.width()*loaded,cargo_meter.bottom())),1.,PANEL_GREEN.gamma_multiply(0.77));
        for i in 0..=4 {
            let x=cargo_meter.left()+cargo_meter.width()*i as f32/4.;
            line(p,pos2(x,cargo_meter.bottom()+1.2*k),pos2(x,cargo_meter.bottom()+4.2*k),0.65*k,PANEL_DIM);
        }
        let x=cargo_meter.left()+cargo_meter.width()*loaded;
        line(p,pos2(x,cargo_meter.top()-2.*k),pos2(x,cargo_meter.bottom()+2.*k),1.25*k,WHITE);
        left(271., 0., tr(self.en, "WARP ÇEKİRDEĞİ", "WARP CORE"), DIM);
        right(490., 0., &range, PANEL_INK);
        for y in [14., 55.] {
            p.rect(
                Rect::from_center_size(pos(381., y), vec2(220., 16.) * k),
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
        // Real warp intensity as a status meter, not an invented oscilloscope.
        let fade=warp.clamp(0.,1.);
        let meter=Rect::from_center_size(pos(381.,14.),vec2(215.,7.)*k);
        p.rect_filled(meter,1.,Color32::from_rgb(30,40,41));
        if fade>0.0 {p.rect_filled(Rect::from_min_max(meter.left_top(),pos2(meter.left()+meter.width()*fade,meter.bottom())),1.,PANEL_AMBER);}

        label(381.,14.,if fade>0. {format!("{:.0}%",fade*100.)}else{tr(self.en,"HAZIR","STANDBY").into()},9.,PANEL_INK);

        // Always-visible combat shield readout on the actual instrument panel.
        let shield_max = yorunge_core::combat::MAX_SHIELD;
        let shield = s.shield.clamp(0., shield_max);
        let shield_color = if shield == 0. { RED } else { CYAN };
        left(271., 34., tr(self.en, "KALKAN", "SHIELD"), DIM);
        right(490., 34., &format!("{shield:.0}/{shield_max:.0}"), shield_color);
        let shield_meter = Rect::from_center_size(pos(394., 34.), vec2(92., 6.) * k);
        p.rect_filled(shield_meter, 1., Color32::from_rgb(30, 40, 41));
        p.rect_filled(Rect::from_min_size(shield_meter.min,
            vec2(shield_meter.width() * (shield / shield_max) as f32, shield_meter.height())), 1., shield_color);
        left(290., 55., "LATINUM", DIM);
        p.text(
            pos(484., 55.),
            Align2::RIGHT_CENTER,
            credits,
            FontId::monospace(13. * k),
            GOLD,
        );
        172. * k
    }
}


#[cfg(test)]
mod nav_tests {
    use super::*;
    #[test]
    fn selected_destination_has_direction_when_outside_view_or_behind() {
        for (w,h,compact) in [(1280.,720.,false),(390.,844.,true),(667.,270.,true)] {
            let r=Rect::from_min_size(Pos2::ZERO,vec2(w,h));
            let safe=nav_window(r,if compact {54.} else {172.},compact);
            assert!(safe.is_positive());
            let (_,_,on)=nav_pointer(r,safe,Vec3::new(0.,0.,1000.)).unwrap();
            assert!(on);
            if !compact {
                // Visible near the side of the windscreen, outside the inset
                // arrow corridor: keep the bracket on the actual object.
                let x=(w*0.83-w*0.5) as f64/(h*0.83) as f64*1000.;
                let (at,_,on)=nav_pointer(r,safe,Vec3::new(x,0.,1000.)).unwrap();
                assert!(on && at.x > safe.right());
            }
            for (local,sx,sy) in [
                (Vec3::new(1000.,0.,100.),1.,0.),
                (Vec3::new(-1000.,0.,100.),-1.,0.),
                (Vec3::new(0.,1000.,100.),0.,-1.),
                (Vec3::new(0.,-1000.,100.),0.,1.),
                (Vec3::new(-1.,0.,-1000.),-1.,0.),
                (Vec3::new(0.,0.,-1000.),1.,0.),
            ] {
                let (at,dir,on)=nav_pointer(r,safe,local).unwrap();
                assert!(!on && safe.contains(at));
                assert_eq!(dir.x.signum() * (dir.x.abs()>0.01) as u8 as f32,sx);
                assert_eq!(dir.y.signum() * (dir.y.abs()>0.01) as u8 as f32,sy);
            }
        }
    }
}
