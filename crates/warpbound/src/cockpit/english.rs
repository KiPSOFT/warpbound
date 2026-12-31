use serde_json::Value;
use std::sync::LazyLock;
static EN: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../assets/en.json")).unwrap());
pub fn name<'a>(en: bool, id: &str, original: &'a str) -> &'a str {
    if !en {
        return original;
    }
    EN["names"][id]
        .as_str()
        .or_else(|| EN["ships"][id]["name"].as_str())
        .unwrap_or(original)
}
pub fn message(text: &str) -> String {
    if text.starts_with("Hangar dolu.") {
        return "Hangar full. Docking clearance denied; wait outside until a berth is available.".into();
    }
    if let Some(s) = EN["messages"][text].as_str() {
        return s.to_owned();
    }
    let mut out = text
        .replace("İlk Kurye Teslimatı", "First Courier Delivery")
        .replace("İlk Warp Teslimatı", "First Warp Delivery")
        .replace("Nakliye Sözleşmesi", "Freight Contract")
        .replace("Otopilot başlatıldı", "Autopilot engaged")
        .replace("(yakıt:", "(fuel:")
        .replace("Hedef kilitlendi", "Target locked");
    for pair in EN["replacements"].as_array().unwrap() {
        let from = pair[0].as_str().unwrap();
        if out.contains(from) {
            out = out.replace(from, pair[1].as_str().unwrap());
        }
    }
    out
}
pub(super) fn mission_time(en: bool, m: &Value) -> String {
    if m["id"] == yorunge_core::economy::FIRST_FLIGHT_JOB {
        super::tr(en, "Süresiz", "No time limit").to_owned()
    } else {
        format!("{:.0} s", m["time_remaining"].as_f64().unwrap_or_default())
    }
}

pub fn translate(d: &mut Value) {
    if let Some(id) = d["system_id"].as_str() {
        let dynamic_name = d["systems"].as_array()
            .and_then(|systems| systems.iter().find(|sys| sys["id"] == id))
            .and_then(|sys| sys["name_en"].as_str())
            .filter(|s| !s.is_empty());
        d["system_name"] = dynamic_name
            .unwrap_or_else(|| name(true, id, d["system_name"].as_str().unwrap_or(id)))
            .into();
    }
    for key in [
        "systems",
        "market",
        "cargo",
        "ships_catalog",
        "stations",
        "bodies",
    ] {
        if let Some(items) = d[key].as_array_mut() {
            for v in items {
                let id = v["id"].as_str().unwrap_or_default().to_owned();
                if let Some(t) = EN["ships"][&id]["desc"].as_str() {
                    v["desc"] = t.into();
                    v["role"] = EN["ships"][&id]["role"].clone();
                }
                v["name"] = v["name_en"].as_str().filter(|s| !s.is_empty())
                    .unwrap_or_else(|| name(true, &id, v["name"].as_str().unwrap_or_default()))
                    .into();
                if key == "systems" {
                    translate(v);
                }
            }
        }
    }
    for key in ["active_missions", "board_missions"] {
        if let Some(items) = d[key].as_array_mut() {
            for m in items {
                for field in ["title", "target_station_name", "commodity_name"] {
                    if let Some(t) = m[field].as_str() {
                        m[field] = message(t).into();
                    }
                }
            }
        }
    }
}
