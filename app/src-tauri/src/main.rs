// Prism Hub — one home for every Prism app. The window is the page in app/renderer (embedded in the exe);
// Rust finds the apps (apps.rs), asks GitHub for new versions (gh.rs), installs / updates / repairs (jobs.rs),
// keeps the tray icon + quick-launcher hotkey (tray.rs), usage statistics (usage.rs), disk use (disk.rs),
// settings backup (backup.rs), health check (health.rs) and "open with Windows" (startup.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(non_snake_case)]

mod apps;
mod backup;
mod disk;
mod gh;
mod health;
mod jobs;
mod settings;
mod startup;
mod sys;
mod tray;
mod update;
mod usage;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const PKG_NAME: &str = "prism-hub"; // app/package.json "name" — the updater refuses anything else
static APP: OnceLock<AppHandle> = OnceLock::new();
pub static HOTKEY_OK: AtomicBool = AtomicBool::new(false);
static LANG_EN: AtomicBool = AtomicBool::new(false);
static TRAY_HINTED: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u128 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0) }
fn log_path() -> PathBuf { sys::hub_local().join("prism.log") }
pub fn log(s: &str) {
    use std::io::Write;
    static L: Mutex<()> = Mutex::new(());
    let _g = L.lock();
    let p = log_path();
    if std::fs::metadata(&p).map(|m| m.len() > 600_000).unwrap_or(false) { let _ = std::fs::rename(&p, p.with_extension("old.log")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) { let _ = writeln!(f, "[{}] {s}", now_ms()); }
}
fn en() -> bool { LANG_EN.load(Ordering::Relaxed) }
fn tr<'a>(th: &'a str, en_s: &'a str) -> &'a str { if en() { en_s } else { th } }
fn win(label: &str) -> Option<WebviewWindow> { APP.get().and_then(|a| a.get_webview_window(label)) }
fn emit(ev: &str, v: Value) { if let Some(a) = APP.get() { let _ = a.emit(ev, v); } }
fn exe_dir() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default() }
fn repo() -> String {
    let cfg: Value = std::fs::read_to_string(apps::app_dir().join("prism.config.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
    let r = cfg["repo"].as_str().unwrap_or("").trim();
    let r = r.trim_start_matches("https://github.com/").trim_end_matches(".git").trim_matches('/');
    if update::valid_repo(r) { r.to_string() } else { String::new() }
}
fn started_in_tray() -> bool { std::env::args().any(|a| a == "--tray") }

/* ------------------------------------------------------------ window / shell */
#[tauri::command]
fn app_log(a: String) { log(&a.chars().take(600).collect::<String>()); }
#[tauri::command]
fn win_min(window: WebviewWindow) { let _ = window.minimize(); }
#[tauri::command]
fn win_max(window: WebviewWindow) { let _ = if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() }; }
#[tauri::command]
fn win_close(app: AppHandle) {
    if settings::b("closeToTray") {
        if let Some(w) = win("main") { let _ = w.hide(); }
        if !TRAY_HINTED.swap(true, Ordering::SeqCst) && settings::get()["trayHinted"] != true {
            settings::update(|s| s["trayHinted"] = json!(true));
            tray::balloon("Prism Hub", tr("ยังทำงานอยู่ที่ถาดข้างนาฬิกา — คลิกไอคอนเพื่อเปิด หรือกด Ctrl+Alt+P เพื่อค้นหาด่วน", "Still running next to the clock — click the icon to open, or press Ctrl+Alt+P for the quick launcher"));
        }
        log("hide to tray");
    } else { quit(&app); }
}
fn quit(app: &AppHandle) { log("quit"); usage::save(); tray::quit(); std::thread::sleep(std::time::Duration::from_millis(120)); app.exit(0); }
#[tauri::command]
fn app_quit(app: AppHandle) { quit(&app); }
#[tauri::command]
fn app_ready(window: WebviewWindow) {
    if window.label() == "main" {
        static FIRST: AtomicBool = AtomicBool::new(true);
        if !(FIRST.swap(false, Ordering::SeqCst) && started_in_tray()) { let _ = window.show(); let _ = window.set_focus(); }
        log("page ready");
    }
}
static PENDING_SETUP: Mutex<Option<PathBuf>> = Mutex::new(None);
#[tauri::command]
fn app_relaunch(app: AppHandle) {
    if let Some(setup) = PENDING_SETUP.lock().ok().and_then(|mut p| p.take()) {
        if setup.exists() && std::process::Command::new(&setup).arg("/S").arg("/RELAUNCH").spawn().is_ok() { tray::quit(); app.exit(0); return; }
    }
    tray::quit();
    app.restart();
}
#[tauri::command]
fn app_lang(a: String) { LANG_EN.store(a == "en", Ordering::Relaxed); rebuild_menu(); }
#[tauri::command]
fn about_info() -> Value {
    json!({ "version": env!("CARGO_PKG_VERSION"), "repo": repo(), "tauri": tauri::VERSION, "test": std::env::var("PRISM_ACT").unwrap_or_default(),
            "apps": apps::all().len(), "manifest": apps::app_dir().join("apps.json").exists(), "sandbox": sys::sandbox().is_some() })
}
#[tauri::command]
fn about_openRepo() { let r = repo(); if !r.is_empty() { sys::shell_open(&format!("https://github.com/{r}")); } }
#[tauri::command(async)]
fn update_check() -> Value { update::check(&repo(), env!("CARGO_PKG_VERSION")) }
#[tauri::command(async)]
fn update_apply(app: AppHandle) -> Value {
    let c = update::check(&repo(), env!("CARGO_PKG_VERSION"));
    if c["ok"] != true { return c; }
    if c["hasUpdate"] != true { return json!({ "ok": false, "reason": "uptodate" }); }
    if !apps::app_dir().join("src-tauri").exists() {
        let (r, setup) = update::apply_release(&c, &exe_dir(), &|step| { let _ = app.emit("update:step", json!({ "step": step, "f": 0 })); });
        if let (Some(s), Ok(mut p)) = (setup, PENDING_SETUP.lock()) { *p = Some(s); }
        log(&format!("UPDATE self result={r}"));
        return r;
    }
    update::apply(c["zip"].as_str().unwrap_or(""), &apps::app_dir(), PKG_NAME, &|step| { let _ = app.emit("update:step", json!({ "step": step, "f": 0 })); })
}

/* ------------------------------------------------------------ apps */
#[tauri::command(async)]
fn hub_state() -> Value {
    json!({ "apps": apps::state_all(), "busy": jobs::busy(), "guideBase": apps::guide_base(), "hubStartup": startup::hub_state(),
            "suite": apps::suite_root().map(|p| p.display().to_string()), "hotkeyOk": HOTKEY_OK.load(Ordering::SeqCst) })
}

/// Release info for one app (cache-first unless force). PRISM_HUB_FAKEVER=code=9.9.9 pretends a newer version.
fn rel_state(a: &apps::App, force: bool) -> Value {
    let inst = apps::detect(a).into_iter().next();
    let cur = inst.as_ref().map(|i| i.version.clone()).unwrap_or_default();
    if a.repo.is_empty() { return json!({ "key": a.key, "ok": false, "reason": "norepo", "current": cur }); }
    let mut r = gh::releases(&a.repo, force);
    if let Ok(f) = std::env::var("PRISM_HUB_FAKEVER") {
        for pair in f.split(',') {
            if let Some((k, v)) = pair.split_once('=') {
                if k == a.key && r["ok"] == true {
                    let mut l = r["latest"].clone();
                    l["version"] = json!(v); l["tag"] = json!(format!("v{v}")); l["name"] = json!(format!("{} {v} (test)", a.name));
                    l["body"] = json!(format!("## {} {v}\n\n### ภาษาไทย\n- รุ่นทดสอบ (PRISM_HUB_FAKEVER)\n\n---\n\n### English\n- Test release (PRISM_HUB_FAKEVER)", a.name));
                    r["latest"] = l.clone();
                    if let Some(arr) = r["releases"].as_array_mut() { arr.insert(0, l); }
                }
            }
        }
    }
    let latest = r["latest"]["version"].as_str().unwrap_or("").to_string();
    r["key"] = json!(a.key);
    r["current"] = json!(cur);
    r["hasUpdate"] = json!(inst.is_some() && !latest.is_empty() && update::newer(&latest, &cur));
    r
}
#[tauri::command(async)]
fn hub_rel(a: Value) -> Value {
    match apps::find(a["key"].as_str().unwrap_or("")) { Some(x) => rel_state(x, a["force"] == true), None => json!({ "ok": false }) }
}
static CHECKING: AtomicBool = AtomicBool::new(false);
/// Ask GitHub about every app at once; results arrive as "hub:rel" events, then "hub:checked".
fn check_all(force: bool, from_timer: bool) {
    if CHECKING.swap(true, Ordering::SeqCst) { return; }
    std::thread::spawn(move || {
        // whatever happens in this thread (even a panic), later checks must still run
        struct Done;
        impl Drop for Done { fn drop(&mut self) { CHECKING.store(false, Ordering::SeqCst); } }
        let _done = Done;
        let hs: Vec<_> = apps::all().iter().filter(|a| !a.repo.is_empty()).map(|a| std::thread::spawn(move || { let r = rel_state(a, force); emit("hub:rel", r.clone()); r })).collect();
        let res: Vec<Value> = hs.into_iter().filter_map(|h| h.join().ok()).collect();
        CHECKING.store(false, Ordering::SeqCst);
        let ups: Vec<&Value> = res.iter().filter(|r| r["hasUpdate"] == true).collect();
        emit("hub:checked", json!({ "updates": ups.len(), "at": now_ms() as u64 }));
        tray::tip(&if ups.is_empty() { "Prism Hub".to_string() } else { format!("Prism Hub — {} {}", ups.len(), tr("แอปมีอัปเดต", "updates")) });
        UPDATES.store(ups.len() as u32, Ordering::SeqCst);
        rebuild_menu();
        // notify once per new version
        let st = settings::get();
        if from_timer && st["notify"] != false {
            let fresh: Vec<(String, String, String)> = ups.iter().filter_map(|r| {
                let k = r["key"].as_str()?.to_string();
                let v = r["latest"]["version"].as_str()?.to_string();
                if st["notified"][&k].as_str() == Some(v.as_str()) { return None; }
                Some((k.clone(), apps::find(&k)?.name.clone(), v))
            }).collect();
            if !fresh.is_empty() {
                let text = fresh.iter().map(|(_, n, v)| format!("{n} v{v}")).collect::<Vec<_>>().join(" · ");
                tray::balloon(tr("มีเวอร์ชันใหม่", "New versions available"), &format!("{text}\n{}", tr("คลิกเพื่อดูและอัปเดต", "Click to see and update")));
                settings::update(|s| { for (k, _, v) in &fresh { s["notified"][k] = json!(v); } });
                log(&format!("notified {text}"));
            }
        }
    });
}
static UPDATES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[tauri::command]
fn hub_check_all(a: Value) -> Value { check_all(a["force"] == true, false); json!({ "ok": true }) }

#[tauri::command(async)]
fn hub_launch(a: Value) -> Value {
    let Some(app) = apps::find(a["key"].as_str().unwrap_or("")) else { return json!({ "ok": false, "reason": "unknown" }) };
    let Some(inst) = apps::detect(app).into_iter().next() else { return json!({ "ok": false, "reason": "missing" }) };
    let mut args: Vec<String> = a["args"].as_array().map(|x| x.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
    if let Some(kind) = a["pick"].as_str().filter(|s| !s.is_empty()) {
        match unsafe { dialog(false, kind, "") } { Some(p) => args.push(p), None => return json!({ "ok": false, "reason": "cancel" }) }
    }
    let pids = apps::running_pids(app, &sys::processes());
    if args.is_empty() && !pids.is_empty() && sys::focus_pids(&pids) { log(&format!("focus {}", app.key)); return json!({ "ok": true, "focused": true }); }
    // tray-only apps (or a file to open): start it again — Prism apps pass this to the copy that is already open
    match sys::launch(Path::new(&inst.exe), &args) {
        Ok(pid) => { log(&format!("launch {} pid={pid} args={args:?}", app.key)); json!({ "ok": true, "pid": pid }) }
        Err(e) => { log(&format!("launch {} failed: {e}", app.key)); json!({ "ok": false, "reason": "start", "detail": e }) }
    }
}
#[tauri::command(async)]
fn hub_close_app(a: Value) -> Value {
    let Some(app) = apps::find(a["key"].as_str().unwrap_or("")) else { return json!({ "ok": false }) };
    let pids = apps::running_pids(app, &sys::processes());
    json!({ "ok": sys::close_pids(&pids, std::time::Duration::from_secs(4)) })
}
#[tauri::command]
fn hub_job(a: Value) -> Value {
    let key = a["key"].as_str().unwrap_or("").to_string();
    let op = a["op"].as_str().unwrap_or("").to_string();
    if !["install", "update", "repair", "uninstall"].contains(&op.as_str()) { return json!({ "ok": false, "reason": "op" }); }
    jobs::start(&key, &op, a.clone(), Arc::new(|v: Value| {
        if v["done"] == true { rebuild_menu(); }
        emit("hub:job", v);
    }))
}
#[tauri::command]
fn hub_cancel(a: Value) -> Value { json!({ "ok": jobs::cancel(a["key"].as_str().unwrap_or("")) }) }

#[tauri::command(async)]
fn hub_open(a: Value) -> Value {
    let what = a["what"].as_str().unwrap_or("");
    if what == "log" { sys::reveal(&log_path()); return json!({ "ok": true }); }
    if what == "backups" { let d = sys::hub_data().join("backups"); let _ = std::fs::create_dir_all(&d); sys::shell_open(&d.display().to_string()); return json!({ "ok": true }); }
    if what == "site" { sys::shell_open(apps::guide_base()); return json!({ "ok": true }); }
    let Some(app) = apps::find(a["key"].as_str().unwrap_or("")) else { return json!({ "ok": false }) };
    let inst = apps::detect(app).into_iter().next();
    match what {
        "folder" => match inst { Some(i) => { sys::reveal(Path::new(&i.exe)); json!({ "ok": true }) } None => json!({ "ok": false, "reason": "missing" }) },
        "data" => match apps::data_dirs(app).into_iter().find(|d| d.exists()) { Some(d) => { sys::shell_open(&d.display().to_string()); json!({ "ok": true }) } None => json!({ "ok": false, "reason": "nodata" }) },
        "guide" => { if app.guide.is_empty() { return json!({ "ok": false, "reason": "noguide" }); } sys::shell_open(&format!("{}{}", apps::guide_base(), app.guide)); json!({ "ok": true }) }
        "github" => { if app.repo.is_empty() { return json!({ "ok": false, "reason": "norepo" }); } sys::shell_open(&format!("https://github.com/{}/releases", app.repo)); json!({ "ok": true }) }
        "release" => {
            let tag = a["tag"].as_str().unwrap_or("");
            if app.repo.is_empty() || tag.chars().any(|c| !(c.is_ascii_alphanumeric() || ".-_".contains(c))) { return json!({ "ok": false }); }
            sys::shell_open(&format!("https://github.com/{}/releases/tag/{tag}", app.repo)); json!({ "ok": true })
        }
        _ => json!({ "ok": false }),
    }
}
#[tauri::command(async)]
fn hub_disk(a: Value) -> Value { match apps::find(a["key"].as_str().unwrap_or("")) { Some(x) => disk::measure(x), None => json!({}) } }
#[tauri::command(async)]
fn hub_clear_cache(a: Value) -> Value { match apps::find(a["key"].as_str().unwrap_or("")) { Some(x) => disk::clear_cache(x), None => json!({ "ok": false }) } }
#[tauri::command(async)]
fn hub_usage() -> Value { json!({ "data": usage::get(), "today": usage::today() }) }
#[tauri::command]
fn hub_usage_clear() -> Value { usage::clear(); json!({ "ok": true }) }

#[tauri::command(async)]
fn hub_startup(a: Value) -> Value {
    let on = a["on"] == true;
    if a["key"] == "hub" { let ok = startup::hub_set(on); return json!({ "ok": ok, "state": startup::hub_state() }); }
    let Some(app) = apps::find(a["key"].as_str().unwrap_or("")) else { return json!({ "ok": false }) };
    let inst = apps::detect(app).into_iter().next();
    if on && inst.is_none() { return json!({ "ok": false, "reason": "missing" }); }
    let ok = startup::set(app, inst.as_ref().map(|i| Path::new(&i.exe)), on);
    json!({ "ok": ok, "state": startup::state(app, inst.as_ref()) })
}
#[tauri::command(async)]
fn hub_health() -> Value { health::run() }
#[tauri::command(async)]
fn hub_fix(a: Value) -> Value { health::fix(a["id"].as_str().unwrap_or("")) }

#[tauri::command(async)]
fn hub_backup(a: Value) -> Value {
    let keys: Vec<String> = a["keys"].as_array().map(|x| x.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
    let dest = match a["path"].as_str() { Some(p) if sys::sandbox().is_some() => PathBuf::from(p), _ => match unsafe { dialog(true, "zip", &backup::default_name()) } { Some(p) => PathBuf::from(p), None => return json!({ "ok": false, "reason": "cancel" }) } };
    backup::create(&dest, &keys)
}
#[tauri::command(async)]
fn hub_backup_open(a: Value) -> Value {
    let p = match a["path"].as_str() { Some(p) if !p.is_empty() => PathBuf::from(p), _ => match unsafe { dialog(false, "zip", "") } { Some(p) => PathBuf::from(p), None => return json!({ "ok": false, "reason": "cancel" }) } };
    backup::inspect(&p)
}
#[tauri::command(async)]
fn hub_restore(a: Value) -> Value {
    let keys: Vec<String> = a["keys"].as_array().map(|x| x.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
    backup::restore(Path::new(a["path"].as_str().unwrap_or("")), &keys)
}

#[tauri::command]
fn hub_settings() -> Value { settings::get() }
#[tauri::command]
fn hub_settings_set(a: Value) -> Value {
    let before = settings::get();
    if a.get("hotkey").is_some() { settings::update(|s| s["hotkeyAuto"] = json!(false)); } // the user chose: never swap it
    let s = settings::merge(&a);
    if before["hotkey"] != s["hotkey"] { apply_hotkey(); }
    if before["checkHours"] != s["checkHours"] { log(&format!("check every {} h", s["checkHours"])); }
    json!({ "settings": s, "hotkeyOk": HOTKEY_OK.load(Ordering::SeqCst) })
}
#[tauri::command(async)]
fn hub_pick_exe(a: Value) -> Value {
    let Some(app) = apps::find(a["key"].as_str().unwrap_or("")) else { return json!({ "ok": false }) };
    let Some(p) = (unsafe { dialog(false, "exe", "") }) else { return json!({ "ok": false, "reason": "cancel" }) };
    let same = Path::new(&p).file_name().map_or(false, |n| n.to_string_lossy().eq_ignore_ascii_case(&app.exe));
    if !same { return json!({ "ok": false, "reason": "wrongexe", "want": app.exe }); }
    settings::update(|s| s["manual"][&app.key] = json!(p));
    json!({ "ok": true, "path": p })
}
#[tauri::command]
fn hub_forget_exe(a: Value) -> Value {
    let k = a["key"].as_str().unwrap_or("").to_string();
    settings::update(|s| { if let Some(m) = s["manual"].as_object_mut() { m.remove(&k); } });
    json!({ "ok": true })
}

/* ------------------------------------------------------------ quick launcher window */
fn quick_show() {
    let Some(q) = win("quick") else { return };
    if let (Some(app), Ok(size)) = (APP.get(), q.outer_size()) {
        let mut pt = windows::Win32::Foundation::POINT::default();
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt); }
        if let Ok(Some(m)) = app.monitor_from_point(pt.x as f64, pt.y as f64) {
            let (mp, ms) = (m.position(), m.size());
            let x = mp.x + (ms.width as i32 - size.width as i32) / 2;
            let y = mp.y + (ms.height as i32 - size.height as i32) * 3 / 10;
            let _ = q.set_position(tauri::PhysicalPosition::new(x, y));
        }
    }
    let _ = q.emit("quick:show", json!({}));
    let _ = q.show();
    let _ = q.set_focus();
}
fn quick_toggle() { if let Some(q) = win("quick") { if q.is_visible().unwrap_or(false) { let _ = q.hide(); } else { quick_show(); } } }
#[tauri::command]
fn quick_hide() { if let Some(q) = win("quick") { let _ = q.hide(); } }
#[tauri::command]
fn quick_open() { quick_show(); }
fn show_main(view: Option<&str>) {
    if let Some(w) = win("main") {
        let _ = w.show();
        if w.is_minimized().unwrap_or(false) { let _ = w.unminimize(); }
        let _ = w.set_focus();
        if let Some(v) = view { let _ = w.emit("hub:nav", json!({ "view": v })); }
    }
}
#[tauri::command]
fn hub_show(a: Value) { quick_hide(); show_main(a["view"].as_str()); if let Some(k) = a["key"].as_str() { if let Some(w) = win("main") { let _ = w.emit("hub:nav", json!({ "key": k })); } } }

/* ------------------------------------------------------------ tray */
fn rebuild_menu() {
    let procs = sys::processes();
    let mut items: Vec<(String, String)> = vec![("show".into(), tr("เปิด Prism Hub", "Open Prism Hub").into()), ("-".into(), String::new())];
    let n = UPDATES.load(Ordering::SeqCst);
    if n > 0 { items.insert(1, ("nav:updates".into(), if en() { format!("{n} app update(s) — see") } else { format!("มีอัปเดต {n} แอป — ดู") })); }
    for a in apps::all() {
        if apps::detect(a).is_empty() { continue; }
        let open = !apps::running_pids(a, &procs).is_empty();
        items.push((format!("launch:{}", a.key), format!("{}{}", a.name, if open { tr("  ● เปิดอยู่", "  ● open") } else { "" })));
    }
    items.push(("-".into(), String::new()));
    let hk = settings::get()["hotkey"].as_str().unwrap_or("").to_uppercase();
    items.push(("quick".into(), if hk.is_empty() { tr("ค้นหาด่วน", "Quick launcher").to_string() } else { format!("{}\t{hk}", tr("ค้นหาด่วน", "Quick launcher")) }));
    items.push(("check".into(), tr("ตรวจหาอัปเดตตอนนี้", "Check for updates now").into()));
    items.push(("-".into(), String::new()));
    items.push(("quit".into(), tr("ออกจาก Prism Hub", "Quit Prism Hub").into()));
    tray::set_menu(items);
}
/// Register the quick-launcher hotkey. If the user never picked one and the default is taken by another program,
/// try the next free one and remember it (settings "hotkeyAuto" stays true until the user chooses in Settings).
const HOTKEY_CHOICES: [&str; 4] = ["ctrl+alt+p", "ctrl+alt+space", "ctrl+alt+h", "alt+shift+p"]; // not Ctrl+Shift+Space: code editors use it
fn apply_hotkey() {
    let st = settings::get();
    let mut spec = st["hotkey"].as_str().unwrap_or("").to_string();
    let mut ok = tray::set_hotkey(&spec);
    if !ok && !spec.is_empty() && st["hotkeyAuto"] != false {
        for alt in HOTKEY_CHOICES.iter().filter(|h| **h != spec) {
            if tray::set_hotkey(alt) { log(&format!("hotkey {spec:?} is taken — using {alt}")); spec = alt.to_string(); ok = true; settings::update(|s| s["hotkey"] = json!(alt)); break; }
        }
    }
    HOTKEY_OK.store(ok && !spec.is_empty(), Ordering::SeqCst);
    log(&format!("hotkey {spec:?} ok={ok}"));
    rebuild_menu();
    emit("hub:hotkey", json!({ "ok": ok, "spec": spec }));
}
fn on_tray(e: tray::Event) {
    match e {
        tray::Event::Click => show_main(None),
        tray::Event::BalloonClick => show_main(Some("updates")),
        tray::Event::Hotkey => quick_toggle(),
        tray::Event::Menu(id) => {
            if id == "show" { show_main(None) }
            else if id == "quick" { quick_show() }
            else if id == "check" { check_all(true, false); show_main(Some("updates")) }
            else if id == "quit" { if let Some(a) = APP.get() { quit(a) } }
            else if let Some(v) = id.strip_prefix("nav:") { show_main(Some(v)) }
            else if let Some(k) = id.strip_prefix("launch:") { let _ = hub_launch(json!({ "key": k })); }
        }
    }
}

/* ------------------------------------------------------------ dialogs */
unsafe fn dialog(save: bool, kind: &str, name: &str) -> Option<String> {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let all = (tr("ทุกไฟล์", "All files").to_string(), "*.*");
    let filters: Vec<(String, &str)> = match kind {
        "py" => vec![(tr("ไฟล์ Python / Notebook", "Python / Notebook").into(), "*.py;*.ipynb"), all],
        "media" => vec![(tr("วิดีโอ / เพลง", "Video / music").into(), "*.mp4;*.mkv;*.webm;*.mov;*.avi;*.m4v;*.ts;*.mp3;*.m4a;*.flac;*.wav;*.ogg;*.opus"), all],
        "exe" => vec![(tr("โปรแกรม", "Programs").into(), "*.exe")],
        "zip" => vec![(tr("ไฟล์สำรอง Prism (.zip)", "Prism backup (.zip)").into(), "*.zip")],
        _ => vec![all],
    };
    let names: Vec<Vec<u16>> = filters.iter().map(|(n, _)| sys::wide(n)).collect();
    let specs: Vec<Vec<u16>> = filters.iter().map(|(_, s)| sys::wide(s)).collect();
    let f: Vec<COMDLG_FILTERSPEC> = names.iter().zip(&specs).map(|(n, s)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(s.as_ptr()) }).collect();
    let owner = win("main").filter(|w| w.is_visible().unwrap_or(false)).and_then(|w| w.hwnd().ok()).map(|h| windows::Win32::Foundation::HWND(h.0 as _));
    let d: IFileDialog = if save {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.cast().ok()?
    } else {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.cast().ok()?
    };
    let o = d.GetOptions().ok()?;
    d.SetOptions(o | FOS_FORCEFILESYSTEM | if save { FOS_OVERWRITEPROMPT } else { FOS_FILEMUSTEXIST }).ok()?;
    let _ = d.SetFileTypes(&f);
    if save {
        let n = sys::wide(name);
        let _ = d.SetFileName(PCWSTR(n.as_ptr()));
        let e = sys::wide("zip");
        let _ = d.SetDefaultExtension(PCWSTR(e.as_ptr()));
    }
    d.Show(owner).ok()?;
    let it = d.GetResult().ok()?;
    let p = it.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s
}

/* ------------------------------------------------------------ single instance + recovery */
fn single_instance() -> bool {
    use windows::Win32::Foundation::*;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let name = sys::wide(if sys::sandbox().is_some() { "Local\\PrismHub.sandbox" } else { "Local\\PrismHub.single" });
        let m = CreateMutexW(None, true, windows::core::PCWSTR(name.as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !started_in_tray() {
                let t = sys::wide("Prism Hub");
                if let Ok(h) = FindWindowW(windows::core::PCWSTR::null(), windows::core::PCWSTR(t.as_ptr())) {
                    let _ = ShowWindow(h, SW_SHOW);
                    let _ = ShowWindow(h, SW_RESTORE);
                    let _ = SetForegroundWindow(h);
                }
            }
            return false;
        }
        std::mem::forget(m);
    }
    true
}
fn watch_page(w: &WebviewWindow) {
    let label = w.label().to_string();
    let _ = w.with_webview(move |wv| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        let Ok(core) = wv.controller().CoreWebView2() else { return };
        let label = label.clone();
        let handler = webview2_com::ProcessFailedEventHandler::create(Box::new(move |sender, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            args.ProcessFailedKind(&mut kind)?;
            static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = COUNT.fetch_add(1, Ordering::SeqCst) + 1;
            log(&format!("WEBVIEW FAILED ({label}): kind={} (#{n})", kind.0));
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED { if let Some(a) = APP.get() { a.restart(); } }
            else if (kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE) && n <= 5 {
                if let Some(s) = sender { let _ = s.Reload(); }
            }
            Ok(())
        }));
        let mut token = Default::default();
        let _ = core.add_ProcessFailed(&handler, &mut token);
    });
}

fn main() {
    if std::env::var("PRISM_MULTI").is_err() && !single_instance() { return; }
    std::panic::set_hook(Box::new(|i| log(&format!("PANIC {i}"))));
    update::clean_old(&exe_dir());
    {
        let exe = std::env::current_exe().unwrap_or_default();
        let mt = std::fs::metadata(&exe).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        log(&format!("START v{} exe={} exe_mtime={} tray={} sandbox={:?} act={:?}", env!("CARGO_PKG_VERSION"), exe.display(), mt, started_in_tray(), sys::sandbox(), std::env::var("PRISM_ACT").ok()));
    }
    startup::hub_sync();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            app_log, win_min, win_max, win_close, app_quit, app_ready, app_relaunch, app_lang, about_info, about_openRepo, update_check, update_apply,
            hub_state, hub_rel, hub_check_all, hub_launch, hub_close_app, hub_job, hub_cancel, hub_open, hub_disk, hub_clear_cache,
            hub_usage, hub_usage_clear, hub_startup, hub_health, hub_fix, hub_backup, hub_backup_open, hub_restore,
            hub_settings, hub_settings_set, hub_pick_exe, hub_forget_exe, quick_hide, quick_open, hub_show
        ])
        .setup(|app| {
            let _ = APP.set(app.handle().clone());
            for l in ["main", "quick"] { if let Some(w) = app.get_webview_window(l) { watch_page(&w); } }
            tray::start("Prism Hub", Arc::new(on_tray));
            apply_hotkey();
            usage::run(|open| { emit("hub:running", json!(open)); rebuild_menu(); });
            // the window shows itself when the page is ready; never stay invisible if the page fails
            if !started_in_tray() {
                std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(6)); if let Some(w) = win("main") { if !w.is_visible().unwrap_or(true) { log("page not ready after 6 s — showing window"); let _ = w.show(); } } });
            }
            // background update check: 4 s after start, then every N hours (default 6)
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(4));
                check_all(false, true);
                let mut last = std::time::Instant::now();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(60));
                    let h = settings::get()["checkHours"].as_u64().unwrap_or(6).clamp(1, 48);
                    if last.elapsed().as_secs() >= h * 3600 { last = std::time::Instant::now(); check_all(true, true); }
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                // Alt+F4 / taskbar close: same as the ✕ button; the quick launcher only hides
                api.prevent_close();
                if w.label() == "quick" { let _ = w.hide(); } else { win_close(w.app_handle().clone()); }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Prism Hub");
}
