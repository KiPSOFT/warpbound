//! Keep simulated traffic outside the solid celestial surfaces. The visual
//! clearance is deliberately larger than a ship mesh, but smaller than a
//! station approach: planets, moons and stars are obstacles, not belt regions.
use crate::{math::Vec3, universe::{BodyKind, CelestialBody, StarSystem}};

pub(crate) const CLEARANCE: f64 = 180.;

fn solid(b: &CelestialBody) -> bool {
    matches!(b.kind, BodyKind::Star | BodyKind::Planet | BodyKind::Moon)
        && b.radius.is_finite() && b.radius > 0.
}

fn segment_distance(a: Vec3, b: Vec3, center: Vec3) -> f64 {
    let delta = b.sub(a);
    let t = (center.sub(a).dot(delta) / delta.len_sq().max(1e-12)).clamp(0., 1.);
    a.add(delta.scale(t)).dist(center)
}

pub(crate) fn point_clear(sys: &StarSystem, pos: Vec3, margin: f64) -> bool {
    sys.bodies.iter().filter(|b| solid(b)).all(|b| pos.dist(b.pos) >= b.radius + margin)
}

pub(crate) fn segment_clear(sys: &StarSystem, from: Vec3, to: Vec3, margin: f64) -> bool {
    sys.bodies.iter().filter(|b| solid(b))
        .all(|b| segment_distance(from, to, b.pos) >= b.radius + margin - 1e-6)
}

/// Used by both native and JSON cockpit overlays. Checking the *whole* segment
/// (including endpoints) matters for contacts inside the near side of a world;
/// the old projection test ignored any body whose center was behind a contact.
pub fn occluded_by_solids(bodies: &[CelestialBody], eye: Vec3, target: Vec3) -> bool {
    bodies.iter().filter(|b| solid(b))
        .any(|b| segment_distance(eye, target, b.pos) < b.radius)
}

/// Repair an unsafe spawn or a position invalidated by a new server world.
/// Normal valid traffic poses are unchanged, never repeatedly teleported.
pub(crate) fn safe_point(sys: &StarSystem, mut pos: Vec3, margin: f64) -> Vec3 {
    for _ in 0..sys.bodies.len().saturating_mul(4).max(1) {
        let Some(body) = sys.bodies.iter().filter(|b| solid(b))
            .find(|b| pos.dist(b.pos) < b.radius + margin) else { return pos };
        let radial = pos.sub(body.pos);
        let normal = if radial.len_sq() > 1e-8 { radial.norm() } else { Vec3::new(0., 1., 0.) };
        pos = body.pos.add(normal.scale(body.radius + margin + 2.));
    }
    // Overlapping exclusion spheres may oppose each projection. A point above
    // the highest solid sphere is a deterministic safe fallback.
    if !point_clear(sys, pos, margin) {
        let ceiling = sys.bodies.iter().filter(|b| solid(b))
            .map(|b| b.pos.y + b.radius + margin + 2.)
            .fold(pos.y, f64::max);
        pos.y = ceiling;
    }
    pos
}

/// Plan a short piecewise-linear route around all solid worlds, with each leg
/// tested analytically. The deterministic candidate graph is only built when a
/// direct route is blocked, and local freighters cache the selected waypoints.
pub(crate) fn path(sys: &StarSystem, start: Vec3, end: Vec3) -> Option<Vec<Vec3>> {
    if !point_clear(sys, start, CLEARANCE) || !point_clear(sys, end, CLEARANCE) {
        return None;
    }
    if segment_clear(sys, start, end, CLEARANCE) { return Some(vec![start, end]); }
    let forward = end.sub(start).norm();
    let axis = if forward.y.abs() < 0.8 { Vec3::new(0., 1., 0.) } else { Vec3::new(1., 0., 0.) };
    let right = forward.cross(axis).norm();
    let up = right.cross(forward).norm();
    let mut points = vec![start, end];
    for body in sys.bodies.iter().filter(|b| solid(b)) {
        // Far-away worlds cannot block the direct route, but their candidates
        // also permit a safe detour if several nearby worlds overlap.
        let radius = (body.radius + CLEARANCE) * 1.36;
        for axial in [-1., 0., 1.] {
            for k in 0..8 {
                let angle = k as f64 * std::f64::consts::FRAC_PI_4;
                let p = body.pos.add(right.scale(angle.cos()).add(up.scale(angle.sin()))
                    .add(forward.scale(axial)).scale(radius));
                if point_clear(sys, p, CLEARANCE) { points.push(p); }
            }
        }
    }
    let mut costs = vec![f64::INFINITY; points.len()];
    let mut previous = vec![None; points.len()];
    let mut visited = vec![false; points.len()];
    costs[0] = 0.;
    loop {
        let current = (0..points.len()).filter(|&i| !visited[i] && costs[i].is_finite())
            .min_by(|&a, &b| costs[a].total_cmp(&costs[b]).then(a.cmp(&b)))?;
        if current == 1 {
            let mut route = vec![end];
            let mut i = 1;
            while let Some(j) = previous[i] {
                route.push(points[j]);
                i = j;
            }
            route.reverse();
            return Some(route);
        }
        visited[current] = true;
        for next in 1..points.len() {
            if visited[next] { continue; }
            let new_cost = costs[current] + points[current].dist(points[next]);
            if new_cost < costs[next] && segment_clear(sys, points[current], points[next], CLEARANCE) {
                costs[next] = new_cost;
                previous[next] = Some(current);
            }
        }
    }
}

/// Position along a validated path, used for ambient convoys initially spread
/// along their route rather than along the unsafe straight origin/destination chord.
pub(crate) fn sample_path(points: &[Vec3], fraction: f64) -> Vec3 {
    let mut remaining = fraction.clamp(0., 1.) * points.windows(2).map(|p| p[0].dist(p[1])).sum::<f64>();
    for leg in points.windows(2) {
        let len = leg[0].dist(leg[1]);
        if len > 1e-6 && remaining <= len { return leg[0].lerp(leg[1], remaining / len); }
        remaining -= len;
    }
    points.last().copied().unwrap_or(Vec3::ZERO)
}

/// Move an AI patrol/chase one tick with a swept-sphere check. The desired
/// point may sweep through a planet. Try the direct leg, then follow a local
/// tangent around the first obstructing body rather than stepping into it.
pub(crate) fn steer(sys: &StarSystem, from: Vec3, goal: Vec3, budget: f64) -> Vec3 {
    let from = safe_point(sys, from, CLEARANCE);
    let goal = safe_point(sys, goal, CLEARANCE);
    let delta = goal.sub(from);
    let dist = delta.len();
    if dist < 1e-6 || budget <= 0. { return from; }
    let step = budget.min(dist);
    let to = from.add(delta.scale(step / dist));
    if segment_clear(sys, from, to, CLEARANCE) { return to; }
    let Some(blocker) = sys.bodies.iter().filter(|b| solid(b))
        .find(|b| segment_distance(from, to, b.pos) < b.radius + CLEARANCE - 1e-6)
        else { return from };
    let normal = from.sub(blocker.pos).norm();
    let tangent_raw = delta.sub(normal.scale(delta.dot(normal)));
    let fallback = if normal.y.abs() < 0.8 { Vec3::new(0., 1., 0.) } else { Vec3::new(1., 0., 0.) };
    let tangent = if tangent_raw.len_sq() > 1e-8 { tangent_raw.norm() }
        else { fallback.sub(normal.scale(fallback.dot(normal))).norm() };
    let other = normal.cross(tangent).norm();
    // At corners between two bodies alternate tangent directions may be
    // necessary. No fallback is allowed to cross a surface.
    for dir in [tangent, tangent.add(normal.scale(0.35)).norm(), other, other.scale(-1.),
        tangent.scale(-1.), normal] {
        let candidate = from.add(dir.scale(step));
        if segment_clear(sys, from, candidate, CLEARANCE) { return candidate; }
    }
    from
}

/// Exact minimum distance from a sphere center to a horizontal circular orbit.
/// The server uses the same formula with a larger margin for synchronized
/// convoys; a client must not substitute a different actionable track.
pub(crate) fn orbit_clear(sys: &StarSystem, center: Vec3, radius: f64) -> bool {
    radius.is_finite() && radius > 0. && sys.bodies.iter().filter(|b| solid(b)).all(|b| {
        let offset = b.pos.sub(center);
        let horizontal = offset.x.hypot(offset.z);
        (horizontal - radius).hypot(offset.y) >= b.radius + CLEARANCE
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::Universe;

    #[test]
    fn near_hemisphere_contact_is_occluded_even_if_world_center_is_behind_it() {
        let u = Universe::new();
        let sys = u.system("merkez").unwrap();
        let planet = sys.bodies.iter().find(|b| b.id == "anayurt").unwrap();
        let eye = planet.pos.add(Vec3::new(0., 0., -(planet.radius + 1500.)));
        let inside = planet.pos.add(Vec3::new(0., 0., -planet.radius * 0.6));
        let in_front = planet.pos.add(Vec3::new(0., 0., -(planet.radius + 300.)));
        assert!(occluded_by_solids(&sys.bodies, eye, inside));
        assert!(!occluded_by_solids(&sys.bodies, eye, in_front));
    }

    #[test]
    fn traffic_routes_route_around_planets_and_preserve_direct_routes() {
        let u = Universe::new();
        let sys = u.system("merkez").unwrap();
        let p = sys.bodies.iter().find(|b| b.id == "anayurt").unwrap();
        let a = p.pos.add(Vec3::new(0., 0., -p.radius - 800.));
        let b = p.pos.add(Vec3::new(0., 0., p.radius + 800.));
        assert!(!segment_clear(sys, a, b, CLEARANCE));
        let route = path(sys, a, b).unwrap();
        assert!(route.len() > 2);
        assert!(route.windows(2).all(|l| segment_clear(sys, l[0], l[1], CLEARANCE)));
        assert_eq!(route, path(sys, a, b).unwrap());
        for i in 0..1000 {
            assert!(point_clear(sys, sample_path(&route, i as f64 / 999.), CLEARANCE));
        }
        let near = a.add(Vec3::new(0., 100., 0.));
        assert_eq!(path(sys, a, near).unwrap(), vec![a, near]);
    }
}
