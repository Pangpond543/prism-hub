// "Open with Windows" for any Prism app: the HKCU Run entry + Task Manager's on/off flag (StartupApproved\Run).
// Same value names and switches the apps use themselves ("Prism Rec" --bar, "Prism VoiceOpen" --tray), so the app's
// own setting and Prism Hub's switch point at the same entry.
use crate::apps::{App, Install};
use crate::sys;
use serde_json::{json, Value};
use std::path::Path;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

fn run() -> &'static str { if sys::sandbox().is_some() { "Software\\Prism\\HubSandbox\\Run" } else { "Software\\Microsoft\\Windows\\CurrentVersion\\Run" } }
fn approved() -> &'static str { if sys::sandbox().is_some() { "Software\\Prism\\HubSandbox\\StartupApproved" } else { "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run" } }

fn cmd_exe(cmd: &str) -> String {
    let c = cmd.trim();
    if let Some(r) = c.strip_prefix('"') { r.split('"').next().unwrap_or("").to_string() } else { c.split(" --").next().unwrap_or(c).trim().to_string() }
}
fn disabled(name: &str) -> bool { matches!(sys::reg_bin(HKEY_CURRENT_USER, approved(), name), Some(b) if b.first().map_or(false, |x| x & 1 == 1)) }

/// Run entries that start this app: its own name first, then any entry whose command runs the same exe file name.
fn entries(name: &str, exe_name: &str) -> Vec<(String, String)> {
    let all = sys::reg_values(HKEY_CURRENT_USER, run());
    let mut v: Vec<(String, String)> = all.iter().filter(|(n, _)| n == name).cloned().collect();
    for (n, c) in all {
        if n == name { continue; }
        if Path::new(&cmd_exe(&c)).file_name().map_or(false, |f| f.to_string_lossy().eq_ignore_ascii_case(exe_name)) { v.push((n, c)); }
    }
    v
}

fn state_for(name: &str, exe_name: &str, here: Option<&Path>) -> Value {
    let e = entries(name, exe_name);
    let Some((n, c)) = e.first() else { return json!({ "on": false }) };
    let target = cmd_exe(c);
    json!({
        "on": !disabled(n), "entry": n, "cmd": c, "disabledInTaskManager": disabled(n),
        "targetOk": Path::new(&target).is_file(),
        "pointsHere": here.map_or(false, |h| sys::same_path(h, Path::new(&target))),
    })
}
pub fn state(a: &App, inst: Option<&Install>) -> Value {
    state_for(&a.startup_name(), &a.exe, inst.map(|i| Path::new(&i.exe)))
}
/// Turn on (pointing at `exe`) or off (removes every entry that starts this app).
pub fn set(a: &App, exe: Option<&Path>, on: bool) -> bool {
    set_raw(&a.startup_name(), &a.exe, exe, &a.startup_args(), on)
}
fn set_raw(name: &str, exe_name: &str, exe: Option<&Path>, args: &str, on: bool) -> bool {
    if on {
        let Some(exe) = exe else { return false };
        let cmd = if args.is_empty() { format!("\"{}\"", exe.display()) } else { format!("\"{}\" {args}", exe.display()) };
        // an older entry for the same exe under another name would start it twice
        for (n, _) in entries(name, exe_name) { if n != name { sys::reg_del(HKEY_CURRENT_USER, run(), &n); } }
        let ok = sys::reg_set_str(HKEY_CURRENT_USER, run(), name, &cmd);
        sys::reg_del(HKEY_CURRENT_USER, approved(), name); // clear a "Disabled" mark Task Manager may have left
        crate::log(&format!("startup on {name}: {cmd} ok={ok}"));
        ok
    } else {
        for (n, _) in entries(name, exe_name) { sys::reg_del(HKEY_CURRENT_USER, run(), &n); sys::reg_del(HKEY_CURRENT_USER, approved(), &n); }
        crate::log(&format!("startup off {name}"));
        true
    }
}

/* ------------------------------------------------------------ Prism Hub itself */
pub fn hub_state() -> Value {
    let me = std::env::current_exe().unwrap_or_default();
    state_for("Prism Hub", "prism-hub.exe", Some(&me))
}
pub fn hub_set(on: bool) -> bool {
    let me = std::env::current_exe().unwrap_or_default();
    set_raw("Prism Hub", "prism-hub.exe", Some(&me), "--tray", on)
}
/// At start: if Hub is set to start with Windows, keep the entry pointing at this exe (the folder may have moved).
pub fn hub_sync() {
    let s = hub_state();
    if s["on"] == true && s["pointsHere"] != true { hub_set(true); }
}
