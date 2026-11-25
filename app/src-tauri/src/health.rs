// Health check: is every installed app ready to run, and is the PC ready for them? Each finding can carry a fix
// that Prism Hub can do itself (fix id) — the page shows the button.
use crate::{apps, startup, sys};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn item(app: &str, level: &str, th: String, en: String, fix: Option<String>) -> Value {
    json!({ "app": app, "level": level, "th": th, "en": en, "fix": fix })
}

pub fn run() -> Value {
    let mut out = vec![];
    // the PC
    let wv = sys::webview2_version();
    out.push(match &wv {
        Some(v) => item("", "ok", format!("มี WebView2 แล้ว (v{v}) — ใช้แสดงหน้าตาของแอป Prism ส่วนใหญ่"), format!("WebView2 is installed (v{v}) — most Prism apps draw their window with it"), None),
        None => item("", "bad", "ไม่พบ WebView2 — แอป Prism ส่วนใหญ่จะเปิดไม่ขึ้น".into(), "WebView2 is missing — most Prism apps will not open".into(), Some("webview2".into())),
    });
    let vk = sys::sys32("vulkan-1.dll").is_file();
    out.push(if vk { item("", "ok", "การ์ดจอรองรับ Vulkan — ใช้เร่ง AI ใน LLearn / VoiceOpen".into(), "Graphics card supports Vulkan — speeds up AI in LLearn / VoiceOpen".into(), None) }
             else { item("", "warn", "ไม่พบ Vulkan — AI ใน LLearn / VoiceOpen จะใช้ CPU แทน (ช้ากว่า)".into(), "Vulkan not found — AI in LLearn / VoiceOpen falls back to the CPU (slower)".into(), None) });
    let sysdrive = PathBuf::from(std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\");
    let (free, total) = sys::disk_space(&sysdrive);
    let gb = |b: u64| b as f64 / 1e9;
    if total > 0 {
        let lvl = if free < 3_000_000_000 { "bad" } else if free < 10_000_000_000 { "warn" } else { "ok" };
        out.push(item("", lvl, format!("ไดรฟ์ {} ว่าง {:.1} GB จาก {:.0} GB", sysdrive.display(), gb(free), gb(total)), format!("Drive {} has {:.1} GB free of {:.0} GB", sysdrive.display(), gb(free), gb(total)), if lvl == "ok" { None } else { Some("size".into()) }));
    }
    let hk = crate::HOTKEY_OK.load(std::sync::atomic::Ordering::SeqCst);
    let spec = crate::settings::get()["hotkey"].as_str().unwrap_or("").to_string();
    if !spec.is_empty() {
        out.push(if hk { item("hub", "ok", format!("ปุ่มลัดค้นหาด่วน {} ใช้ได้", spec.to_uppercase()), format!("Quick launcher hotkey {} works", spec.to_uppercase()), None) }
                 else { item("hub", "warn", format!("ปุ่มลัด {} ถูกโปรแกรมอื่นใช้อยู่ — เลือกปุ่มอื่นในตั้งค่า", spec.to_uppercase()), format!("Hotkey {} is taken by another program — pick another in Settings", spec.to_uppercase()), Some("hotkey".into())) });
    }

    // every app
    let procs = sys::processes();
    for a in apps::all() {
        let found = apps::detect(a);
        let Some(i) = found.first() else { continue };
        let exe = PathBuf::from(&i.exe);
        let dir = PathBuf::from(&i.dir);
        let k = a.key.as_str();
        let size = std::fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
        if size < 10_000 { out.push(item(k, "bad", format!("{}: ไฟล์โปรแกรมเสีย", a.name), format!("{}: the program file is damaged", a.name), if i.kind == "dev" { None } else { Some(format!("repair:{k}")) })); continue; }
        let missing: Vec<&String> = a.requires.iter().filter(|r| !dir.join(r.replace('/', "\\")).exists()).collect();
        if !missing.is_empty() {
            let m = missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
            out.push(item(k, "bad", format!("{}: ไฟล์ที่ต้องใช้หายไป ({m})", a.name), format!("{}: files it needs are missing ({m})", a.name), if i.kind == "dev" { None } else { Some(format!("repair:{k}")) }));
        } else {
            out.push(item(k, "ok", format!("{}: ไฟล์โปรแกรมครบ (v{})", a.name, i.version), format!("{}: program files complete (v{})", a.name, i.version), None));
        }
        if a.needs.iter().any(|n| n == "webview2") && wv.is_none() { out.push(item(k, "bad", format!("{}: ต้องใช้ WebView2", a.name), format!("{}: needs WebView2", a.name), Some("webview2".into()))); }
        // Desktop shortcut
        let lnk = sys::desktop().join(format!("{}.lnk", a.name));
        match sys::lnk_target(&lnk) {
            None if lnk.exists() => out.push(item(k, "warn", format!("{}: shortcut บน Desktop อ่านไม่ได้", a.name), format!("{}: the Desktop shortcut cannot be read", a.name), Some(format!("shortcut:{k}")))),
            None => out.push(item(k, "warn", format!("{}: ยังไม่มี shortcut บน Desktop", a.name), format!("{}: no Desktop shortcut yet", a.name), Some(format!("shortcut:{k}")))),
            Some(t) if !t.is_file() => out.push(item(k, "bad", format!("{}: shortcut บน Desktop ชี้ไปที่ไฟล์ที่ไม่มีแล้ว", a.name), format!("{}: the Desktop shortcut points to a file that no longer exists", a.name), Some(format!("shortcut:{k}")))),
            Some(t) if !found.iter().any(|f| sys::same_path(&t, Path::new(&f.exe))) => out.push(item(k, "warn", format!("{}: shortcut ชี้ไปอีกที่ ({})", a.name, t.display()), format!("{}: the shortcut points somewhere else ({})", a.name, t.display()), None)),
            Some(_) => {}
        }
        // two copies: easy to update one and open the other
        if found.len() > 1 { out.push(item(k, "warn", format!("{}: พบ {} ที่ในเครื่อง — ตรวจว่าเปิดตัวที่ต้องการ", a.name, found.len()), format!("{}: found in {} places — make sure you open the one you want", a.name, found.len()), None)); }
        // startup entry pointing at a deleted exe
        let st = startup::state(a, Some(i));
        if st["on"] == true && st["targetOk"] != true { out.push(item(k, "bad", format!("{}: ตั้งให้เปิดพร้อม Windows แต่ไฟล์ไม่อยู่แล้ว", a.name), format!("{}: set to start with Windows, but the file is gone", a.name), Some(format!("startup:{k}")))); }
        // data folder writable
        if let Some(d) = apps::data_dirs(a).into_iter().find(|d| d.exists()) {
            let probe = d.join(".prism-hub-probe");
            if std::fs::write(&probe, b"ok").is_err() { out.push(item(k, "bad", format!("{}: เขียนข้อมูลการตั้งค่าไม่ได้ ({})", a.name, d.display()), format!("{}: cannot write its settings ({})", a.name, d.display()), None)); }
            let _ = std::fs::remove_file(&probe);
        }
        let _ = &procs;
    }
    let bad = out.iter().filter(|x| x["level"] == "bad").count();
    let warn = out.iter().filter(|x| x["level"] == "warn").count();
    json!({ "items": out, "bad": bad, "warn": warn })
}

/// Do one fix from the list. → { ok, reason? }
pub fn fix(id: &str) -> Value {
    let (kind, key) = id.split_once(':').unwrap_or((id, ""));
    match kind {
        "webview2" => { sys::shell_open("https://developer.microsoft.com/microsoft-edge/webview2/"); json!({ "ok": true, "opened": true }) }
        "shortcut" => {
            let Some(a) = apps::find(key) else { return json!({ "ok": false }) };
            let Some(i) = apps::detect(a).into_iter().next() else { return json!({ "ok": false, "reason": "missing" }) };
            let lnk = sys::desktop().join(format!("{}.lnk", a.name));
            if lnk.exists() { sys::recycle(&[lnk.clone()]); }
            json!({ "ok": sys::make_lnk(&lnk, Path::new(&i.exe), "", &a.en) })
        }
        "startup" => {
            let Some(a) = apps::find(key) else { return json!({ "ok": false }) };
            match apps::detect(a).into_iter().next() {
                Some(i) => json!({ "ok": startup::set(a, Some(Path::new(&i.exe)), true) }),
                None => json!({ "ok": startup::set(a, None, false) }),
            }
        }
        _ => json!({ "ok": false, "reason": "page" }), // repair / size / hotkey are done by the page
    }
}
