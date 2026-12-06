use std::collections::{BTreeMap, BTreeSet};
use crate::universe::{BodyKind, Universe};

#[derive(Clone, Debug)]
pub struct PendingDiscovery {
    pub id: String,
    pub name: String,
    pub kind: String, // "body" | "route"
    pub reward: i64,
    pub lane_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PersonalExploration {
    pub visited_systems: BTreeSet<String>,
    pub scanned_bodies: BTreeSet<String>,
    pub charted_routes: BTreeSet<String>,
    pub pending_data: Vec<PendingDiscovery>,
}

impl Default for PersonalExploration {
    fn default() -> Self {
        let mut visited = BTreeSet::new();
        visited.insert("merkez".to_string());
        Self {
            visited_systems: visited,
            scanned_bodies: BTreeSet::new(),
            charted_routes: BTreeSet::new(),
            pending_data: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SharedDiscoveryRecord {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub first_discoverer: String,
}

#[derive(Clone, Debug, Default)]
pub struct SharedExploration {
    pub records: BTreeMap<String, SharedDiscoveryRecord>,
}

pub struct ExplorationStats {
    pub personal_done: usize,
    pub personal_total: usize,
    pub personal_pct: f64,
    pub shared_done: usize,
    pub shared_total: usize,
    pub shared_pct: f64,
    pub total_systems: usize,
    pub unlocked_systems: usize,
}

pub fn compute_exploration_stats(
    universe: &Universe,
    personal: &PersonalExploration,
    shared: &SharedExploration,
) -> ExplorationStats {
    // Total systems currently in the universe (expands automatically when new systems are added!)
    let total_systems = universe.systems.len();
    let unlocked_systems = universe.systems.iter().filter(|s| s.unlocked).count();

    // Scannable bodies across all systems + discoverable warp routes
    let total_bodies: usize = universe
        .systems
        .iter()
        .map(|s| s.bodies.iter().filter(|b| b.scannable).count())
        .sum();
    let total_routes: usize = universe
        .warp_lanes
        .iter()
        .filter(|l| l.anomaly_body_id.is_some())
        .count();

    // Personal: visited systems + scanned bodies + charted routes
    let personal_total = total_systems + total_bodies + total_routes;
    let personal_done = (personal.visited_systems.len()
        + personal.scanned_bodies.len()
        + personal.charted_routes.len())
    .min(personal_total);

    // Shared: unique bodies & routes delivered to research stations
    let shared_total = total_bodies + total_routes;
    let shared_done = shared.records.len().min(shared_total);

    let personal_pct = if personal_total > 0 {
        (personal_done as f64 / personal_total as f64) * 100.0
    } else {
        0.0
    };
    let shared_pct = if shared_total > 0 {
        (shared_done as f64 / shared_total as f64) * 100.0
    } else {
        0.0
    };

    ExplorationStats {
        personal_done,
        personal_total,
        personal_pct,
        shared_done,
        shared_total,
        shared_pct,
        total_systems,
        unlocked_systems,
    }
}

pub fn make_discovery_for_body(universe: &Universe, body_id: &str) -> Option<PendingDiscovery> {
    let (_sys, body) = universe.find_body(body_id)?;
    if !body.scannable {
        return None;
    }
    // Check if this body is a warp route anomaly
    let linked_lane = universe
        .warp_lanes
        .iter()
        .find(|l| l.anomaly_body_id.as_deref() == Some(body_id));
    if let Some(lane) = linked_lane {
        Some(PendingDiscovery {
            id: format!("route:{}", lane.id),
            name: format!("Warp Rotası: {}", body.name),
            kind: "route".into(),
            reward: body.scan_reward,
            lane_id: Some(lane.id.clone()),
        })
    } else {
        let kind = if body.kind == BodyKind::Anomaly { "route" } else { "body" };
        Some(PendingDiscovery {
            id: format!("body:{}", body.id),
            name: body.name.clone(),
            kind: kind.into(),
            reward: body.scan_reward,
            lane_id: None,
        })
    }
}

/// Deliver all pending discoveries at a research station.
/// Returns (total_credits_earned, newly_unlocked_route_names, summary_message).
pub fn deliver_pending_discoveries(
    universe: &mut Universe,
    shared: &mut SharedExploration,
    personal: &mut PersonalExploration,
    pilot_name: &str,
) -> (i64, Vec<String>, String) {
    if personal.pending_data.is_empty() {
        return (0, Vec::new(), "Teslim edilecek keşif verisi yok.".into());
    }
    let items: Vec<PendingDiscovery> = personal.pending_data.drain(..).collect();
    let mut total_credits: i64 = 0;
    let mut unlocked_routes = Vec::new();
    let mut first_count = 0usize;

    for item in items {
        let is_first = !shared.records.contains_key(&item.id);
        let payout = if is_first {
            first_count += 1;
            (item.reward as f64 * 1.5).round() as i64
        } else {
            item.reward
        };
        total_credits += payout;

        if is_first {
            shared.records.insert(
                item.id.clone(),
                SharedDiscoveryRecord {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    kind: item.kind.clone(),
                    first_discoverer: pilot_name.to_string(),
                },
            );
        }

        if let Some(lane_id) = &item.lane_id {
            personal.charted_routes.insert(lane_id.clone());
            let mut to_unlock_sys = None;
            if let Some(lane) = universe.warp_lanes.iter_mut().find(|l| l.id == *lane_id) {
                if !lane.discovered {
                    lane.discovered = true;
                    lane.discovered_by = Some(pilot_name.to_string());
                    to_unlock_sys = Some(lane.to_system.clone());
                    unlocked_routes.push(item.name.clone());
                } else if lane.discovered_by.is_none() {
                    lane.discovered_by = Some(pilot_name.to_string());
                }
            }
            if let Some(sys_id) = to_unlock_sys {
                if let Some(sys) = universe.system_mut(&sys_id) {
                    sys.unlocked = true;
                }
            }
        }
    }

    let msg = if !unlocked_routes.is_empty() {
        format!(
            "Keşif verileri teslim edildi (+{} Kr, {} ilk keşif)! Yeni warp rotası ortak haritaya açıldı: {} (İlk Keşfeden: {})",
            total_credits,
            first_count,
            unlocked_routes.join(", "),
            pilot_name
        )
    } else {
        format!(
            "Keşif verileri teslim edildi (+{} Kr, {} ilk keşif).",
            total_credits, first_count
        )
    };
    (total_credits, unlocked_routes, msg)
}
