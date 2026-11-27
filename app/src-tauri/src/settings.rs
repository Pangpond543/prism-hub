// Prism Hub settings: %APPDATA%\com.prism.hub\settings.json (a JSON object; missing keys = defaults).
use serde_json::{json, Value};
use std::sync::Mutex;

static S: Mutex<Option<Value>> = Mutex::new(None);
fn file() -> std::path::PathBuf { crate::sys::hub_data().join("settings.json") }

pub fn defaults() -> Value {
    json!({
        "closeToTray": true,      // ✕ hides to the tray icon instead of quitting
        "notify": true,           // Windows notification when an app has a new version
        "hotkey": "ctrl+alt+p",   // quick launcher
        "checkHours": 6,          // background update check
        "showDev": true,          // list apps built from source on this PC
        "manual": {},             // key → exe the user picked by hand
        "notified": {},           // key → version already announced
        "trackUsage": true,       // usage statistics (stays on this PC)
    })
}
pub fn get() -> Value {
    let mut g = S.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        let mut v = defaults();
        if let Some(saved) = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
            // a value of the wrong kind (hand-edited / damaged file, e.g. "manual": []) keeps the default — writing
            // s["manual"][key] into a non-object would crash the thread that does it
            if let (Some(o), Some(s)) = (v.as_object_mut(), saved.as_object()) {
                for (k, x) in s {
                    let same_kind = match o.get(k) { None => true, Some(d) => std::mem::discriminant(d) == std::mem::discriminant(x) || (d.is_number() && x.is_number()) };
                    if same_kind { o.insert(k.clone(), x.clone()); } else { crate::log(&format!("settings: {k} has the wrong type — default kept")); }
                }
            }
        }
        *g = Some(v);
    }
    g.clone().unwrap()
}
pub fn save(v: &Value) {
    *S.lock().unwrap_or_else(|e| e.into_inner()) = Some(v.clone());
    let tmp = file().with_extension("tmp");
    if std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default()).is_ok() { let _ = std::fs::rename(&tmp, file()); }
}
/// Merge a partial object from the page.
pub fn merge(part: &Value) -> Value {
    let mut v = get();
    if let (Some(o), Some(p)) = (v.as_object_mut(), part.as_object()) {
        // the page never sends "manual" / "notified" maps of another kind; keep them objects whatever arrives
        for (k, x) in p { if (k == "manual" || k == "notified") && !x.is_object() { continue; } o.insert(k.clone(), x.clone()); }
    }
    save(&v);
    v
}
pub fn update(f: impl FnOnce(&mut Value)) -> Value { let mut v = get(); f(&mut v); save(&v); v }
pub fn b(k: &str) -> bool { get()[k].as_bool().unwrap_or(false) }
