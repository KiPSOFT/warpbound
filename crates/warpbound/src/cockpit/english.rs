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
    if let Some(s) = EN["messages"][text].as_str() {
        return s.to_owned();
    }
    let mut out = text
        .replace("İlk Kurye Teslimatı", "First Courier Delivery")
        .replace("Nakliye Sözleşmesi", "Freight Contract")
        .replace("Otopilot başlatıldı", "Autopilot engaged")
        .replace("Hedef kilitlendi", "Target locked");
    for pair in EN["replacements"].as_array().unwrap() {
        let from = pair[0].as_str().unwrap();
        if out.contains(from) {
            out = out.replace(from, pair[1].as_str().unwrap());
        }
    }
    out
}
pub fn translate(d: &mut Value) {
    if let Some(id) = d["system_id"].as_str() {
        d["system_name"] = name(true, id, "").into();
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
                v["name"] = name(true, &id, v["name"].as_str().unwrap_or_default()).into();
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
