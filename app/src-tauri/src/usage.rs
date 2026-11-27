// Usage statistics, kept only on this PC (%APPDATA%\com.prism.hub\usage.json):
// per day and app — seconds in front ("a": its window is the active one and someone is at the PC),
// seconds open ("r") and times opened ("n"). Sampled every 5 s while Prism Hub runs (also from the tray).
// The same loop tells the page which apps are open right now.
use crate::{apps, sys};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;

static DATA: Mutex<Option<Value>> = Mutex::new(None);
const TICK: u64 = 5;
fn file() -> std::path::PathBuf { sys::hub_data().join("usage.json") }

fn with<R>(f: impl FnOnce(&mut Value) -> R) -> R {
    let mut g = DATA.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        // a damaged file (cut short, or not the shape we write) starts empty instead of crashing the sampling thread;
        // the damaged copy is kept as usage.broken.json
        let v: Option<Value> = std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok());
        let good = v.as_ref().map_or(false, |v| v["days"].is_object());
        if !good && file().exists() { let _ = std::fs::copy(file(), file().with_extension("broken.json")); crate::log("usage.json damaged — starting a new one"); }
        *g = Some(if good { v.unwrap() } else { json!({ "days": {} }) });
    }
    f(g.as_mut().unwrap())
}
pub fn save() {
    let txt = with(|d| {
        // keep about 400 days
        if let Some(days) = d["days"].as_object_mut() {
            if days.len() > 400 { let mut k: Vec<String> = days.keys().cloned().collect(); k.sort(); for old in &k[..k.len() - 400] { days.remove(old); } }
        }
        serde_json::to_string(d).unwrap_or_default()
    });
    let tmp = file().with_extension("tmp");
    if std::fs::write(&tmp, txt).is_ok() { let _ = std::fs::rename(&tmp, file()); }
}
pub fn get() -> Value { with(|d| d.clone()) }
pub fn clear() { with(|d| *d = json!({ "days": {} })); save(); }

/// Local date "YYYY-MM-DD".
pub fn today() -> String {
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
}

/// Runs forever; `on_change` gets the set of open app keys whenever it changes.
pub fn run(on_change: impl Fn(Vec<String>) + Send + 'static) {
    std::thread::spawn(move || {
        let mut prev: HashSet<String> = HashSet::new();
        let mut first = true;
        let mut n = 0u64;
        loop {
            let procs = sys::processes();
            let fg = sys::foreground_pid();
            let present = sys::idle_secs() < 120;
            let mut open = HashSet::new();
            let track = crate::settings::get()["trackUsage"].as_bool().unwrap_or(true);
            let day = today();
            for a in apps::all() {
                let pids = apps::running_pids(a, &procs);
                if pids.is_empty() { continue; }
                open.insert(a.key.clone());
                if !track || first { continue; }
                let front = present && pids.contains(&fg);
                with(|d| {
                    if !d["days"][&day].is_object() { d["days"][&day] = json!({}); }
                    let e = &mut d["days"][&day][&a.key];
                    if !e.is_object() { *e = json!({ "a": 0, "r": 0, "n": 0 }); }
                    e["r"] = json!(e["r"].as_u64().unwrap_or(0) + TICK);
                    if front { e["a"] = json!(e["a"].as_u64().unwrap_or(0) + TICK); }
                    if !prev.contains(&a.key) { e["n"] = json!(e["n"].as_u64().unwrap_or(0) + 1); }
                });
            }
            if open != prev || first { let mut v: Vec<String> = open.iter().cloned().collect(); v.sort(); on_change(v); }
            prev = open;
            first = false;
            n += 1;
            if n % 12 == 0 && track { save(); }
            std::thread::sleep(std::time::Duration::from_secs(TICK));
        }
    });
}
