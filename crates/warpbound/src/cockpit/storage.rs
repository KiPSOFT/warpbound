use super::*;
pub const SAVE: &str = "yorunge_anon_save";
pub const TOKEN: &str = "yorunge_token";
pub const PILOT: &str = "yorunge_pilot";
pub const EMAIL: &str = "yorunge_email";
pub const LANG: &str = "warpbound_lang";
pub const TTS: &str = "warpbound_tts";
#[cfg(target_arch = "wasm32")]
fn key(k: &str) -> String {
    // Keep local guest progress and shared UI preferences on exact keys (shared with /pano.html).
    if k == SAVE
        || k == LANG
        || k == TTS
        || web_sys::window()
            .and_then(|w| w.location().origin().ok())
            .as_deref()
            == Some(network::LIVE)
    {
        k.into()
    } else {
        format!("warpbound_live_{k}")
    }
}
#[cfg(target_arch = "wasm32")]
fn store() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
#[cfg(target_arch = "wasm32")]
pub fn read(k: &str) -> Option<String> {
    store()?.get_item(&key(k)).ok().flatten()
}
#[cfg(target_arch = "wasm32")]
pub fn write(k: &str, v: Option<&str>) -> bool {
    store().is_some_and(|db| {
        match v {
            Some(s) => db.set_item(&key(k), s),
            None => db.remove_item(&key(k)),
        }
        .is_ok()
    })
}
#[cfg(not(target_arch = "wasm32"))]
fn path(k: &str) -> Option<std::path::PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut id = std::collections::hash_map::DefaultHasher::new();
    network::server().hash(&mut id);
    #[cfg(not(test))]
    let root = std::env::home_dir()?.join(".warpbound");
    #[cfg(test)]
    let root = std::env::temp_dir().join(format!("warpbound-test-{}", std::process::id()));
    Some(root.join(format!("{:x}", id.finish())).join(k))
}
#[cfg(not(target_arch = "wasm32"))]
pub fn read(k: &str) -> Option<String> {
    std::fs::read_to_string(path(k)?).ok()
}
#[cfg(not(target_arch = "wasm32"))]
pub fn write(k: &str, v: Option<&str>) -> bool {
    use std::{fs, io::Write};
    let Some(path) = path(k) else { return false };
    let Some(v) = v else {
        return !path.exists() || fs::remove_file(path).is_ok();
    };
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    fs::create_dir_all(path.parent().unwrap())
        .and_then(|_| options.write(true).create(true).truncate(true).open(&temp))
        .and_then(|mut f| f.write_all(v.as_bytes()))
        .and_then(|_| fs::rename(temp, path))
        .is_ok()
}
pub fn random_session_id() -> String {
    let mut bytes = [0u8; 16];
    #[cfg(target_arch = "wasm32")]
    if let Some(win) = web_sys::window() {
        if let Ok(crypto) = win.crypto() {
            let _ = crypto.get_random_values_with_u8_array(&mut bytes);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = getrandom::getrandom(&mut bytes);
    }
    let sid: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    #[cfg(target_arch = "wasm32")]
    if let Some(win) = web_sys::window() {
        if let Ok(Some(ss)) = win.session_storage() {
            let _ = ss.set_item("warpbound_tab_sid", &sid);
        }
    }
    sid
}

pub fn new_delivery_id() -> Option<String> {
    let mut bytes = [0; 16];
    #[cfg(target_arch = "wasm32")]
    web_sys::window()?
        .crypto()
        .ok()?
        .get_random_values_with_u8_array(&mut bytes)
        .ok()?;
    #[cfg(not(target_arch = "wasm32"))]
    getrandom::getrandom(&mut bytes).ok()?;
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn guest() -> Option<(String, String)> {
    let mut bytes = [0; 24];
    #[cfg(target_arch = "wasm32")]
    web_sys::window()?
        .crypto()
        .ok()?
        .get_random_values_with_u8_array(&mut bytes)
        .ok()?;
    #[cfg(not(target_arch = "wasm32"))]
    getrandom::getrandom(&mut bytes).ok()?;
    let id = format!(
        "Misafir-{}",
        1000 + u16::from_le_bytes([bytes[0], bytes[1]]) % 9000
    );
    let secret: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    #[cfg(target_arch = "wasm32")]
    if let Ok(Some(db)) = web_sys::window()?.session_storage() {
        let keep = |key: &str, initial: String| {
            let key = &self::key(key);
            db.get_item(key).ok().flatten().unwrap_or_else(|| {
                let _ = db.set_item(key, &initial);
                initial
            })
        };
        return Some((
            keep("warpbound_guest_id", id),
            keep("warpbound_guest_secret", secret),
        ));
    }
    Some((id, secret))
}
pub fn snapshot(s: &Simulation) -> Option<Value> {
    let mut data: Value = serde_json::from_str(&s.state_json()).ok()?;
    let mut save = json!({});
    for k in [
        "pilot_name",
        "system_id",
        "pos",
        "credits",
        "fuel",
        "hull",
        "ship_id",
        "owned_ships",
        "ship_locations",
        "upgrades",
        "cargo",
        "docked_station_id",
        "active_missions",
        "exploration",
        "warp_lanes",
    ] {
        save[k] = data[k].take();
    }
    save["first_flight_job"] = json!(s.first_flight_job);
    Some(save)
}
pub fn restore(s: &mut Simulation, save: &Value) -> bool {
    let Some(id) = save["system_id"].as_str() else {
        return false;
    };
    if s.universe.system(id).is_none() {
        return false;
    }
    let cmd = json!({"cmd":"sync_from_server","force_pose":true,"pilot":save,"warp_lanes":save["warp_lanes"],"exploration":save["exploration"]});
    let result = s.handle_command_json(&cmd.to_string());
    s.economy
        .board_missions
        .retain(|m| !s.pilot.active_missions.iter().any(|a| a.id == m.id));
    let ok = serde_json::from_str::<Value>(&result).is_ok_and(|v| v["ok"] == true);
    if ok {
        let legacy_offer = || {
            let progress = read("warpbound_first_flight_guest_v1")
                .and_then(|text| serde_json::from_str::<Value>(&text).ok());
            u8::from(s.pilot.active_missions.is_empty()
                && s.pilot.docked_station_id.as_deref() == Some("yorunge_pazari")
                && progress.is_some_and(|v| v["delivered"] == true && v["target"].is_null()))
        };
        let phase = save["first_flight_job"].as_u64().filter(|&p| p <= 3)
            .map_or_else(legacy_offer, |p| p as u8);
        s.set_first_flight_job(phase);
    }
    ok
}
#[test]
fn guest_round_trip() {
    let mut s = Simulation::new();
    s.pilot.credits = 4567;
    s.pilot.fuel = 47.;
    s.pilot.ship.upgrades.cargo_level = 2;
    s.pilot.docked_station_id = Some("merkez_limani".into());
    s.pilot.exploration.scanned_bodies.insert("anayurt".into());
    let save = snapshot(&s).unwrap();
    let mut fresh = Simulation::new();
    assert!(restore(&mut fresh, &save));
    let after = snapshot(&fresh).unwrap();
    for k in [
        "credits",
        "pos",
        "fuel",
        "ship_id",
        "cargo",
        "upgrades",
        "docked_station_id",
        "active_missions",
        "exploration",
        "warp_lanes",
    ] {
        assert_eq!(save[k], after[k], "{k}");
    }
}

#[test]
fn guest_first_warp_offer_and_acceptance_survive_restart() {
    let id = yorunge_core::economy::FIRST_FLIGHT_JOB;
    let mut s = Simulation::new();
    s.pilot.docked_station_id = Some("yorunge_pazari".into());
    s.auto_deliver_missions_if_ready();
    let mut offered = Simulation::new();
    assert!(restore(&mut offered, &snapshot(&s).unwrap()));
    assert_eq!(offered.first_flight_job, 1);
    assert!(offered.accept_mission(id).is_ok());
    let mut accepted = Simulation::new();
    assert!(restore(&mut accepted, &snapshot(&offered).unwrap()));
    assert_eq!(accepted.first_flight_job, 2);
    assert!(accepted.pilot.active_missions.iter().any(|m| m.id == id));
    assert!(accepted.accept_mission(id).is_err());
}
