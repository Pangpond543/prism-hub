// Back up / restore the settings of every Prism app into ONE .zip (made with Windows' own tar.exe).
// Inside: prism-backup.json (what is in it) + <app>/<R|L>/<path below Roaming|Local AppData>. Programs, AI models,
// caches and logs are left out. Restore always saves the current settings first (…\com.prism.hub\backups).
use crate::{apps, sys};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MAX_FILE: u64 = 100 * 1024 * 1024;
const SKIP_DIRS: [&str; 8] = ["test", "cache", "code cache", "gpucache", "logs", "crashpad", "shadercache", "grshadercache"];

fn stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}
pub fn default_name() -> String { format!("Prism settings {}.zip", stamp()) }

/// copy a file or a folder (skipping caches / logs / huge files) → (files, bytes)
fn copy_in(src: &Path, dst: &Path) -> (u64, u64) {
    let Ok(m) = std::fs::symlink_metadata(src) else { return (0, 0) };
    if m.file_type().is_symlink() { return (0, 0); }
    if m.is_file() {
        let n = src.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        // LevelDB (Local Storage / IndexedDB) keeps its data in *.log files: only skip the apps' own logs
        if m.len() > MAX_FILE || n == "prism.log" || n.ends_with(".old.log") || n == "lock" { return (0, 0); }
        if let Some(p) = dst.parent() { let _ = std::fs::create_dir_all(p); }
        return if std::fs::copy(src, dst).is_ok() { (1, m.len()) } else { (0, 0) };
    }
    let (mut f, mut b) = (0, 0);
    if let Ok(rd) = std::fs::read_dir(src) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if e.path().is_dir() && SKIP_DIRS.contains(&n.as_str()) { continue; }
            if e.path().is_dir() && n == "ebwebview" { continue; } // the WebView profile is taken part by part (settings_parts)
            let (x, y) = copy_in(&e.path(), &dst.join(e.file_name()));
            f += x; b += y;
        }
    }
    (f, b)
}

fn hub_files() -> Vec<&'static str> { vec!["settings.json", "usage.json"] }

/// Write a backup of `keys` (+ Prism Hub's own settings) to `dest`.
pub fn create(dest: &Path, keys: &[String]) -> Value {
    let stage = sys::hub_local().join(format!("backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    if std::fs::create_dir_all(&stage).is_err() { return json!({ "ok": false, "reason": "write" }); }
    let mut list = serde_json::Map::new();
    let mut tops = vec!["prism-backup.json".to_string()];
    for k in keys {
        let Some(a) = apps::find(k) else { continue };
        let (mut files, mut bytes) = (0, 0);
        for (root, rel, _) in apps::settings_parts(a) {
            let (f, b) = copy_in(&apps::root_dir(root).join(&rel), &stage.join(&a.key).join(root.to_string()).join(&rel));
            files += f; bytes += b;
        }
        if files > 0 {
            let ver = apps::detect(a).first().map(|i| i.version.clone()).unwrap_or_default();
            list.insert(a.key.clone(), json!({ "name": a.name, "version": ver, "files": files, "bytes": bytes }));
            tops.push(a.key.clone());
        }
    }
    let (mut hf, mut hb) = (0, 0);
    for f in hub_files() { let (x, y) = copy_in(&sys::hub_data().join(f), &stage.join("hub").join(f)); hf += x; hb += y; }
    if hf > 0 { list.insert("hub".into(), json!({ "name": "Prism Hub", "version": env!("CARGO_PKG_VERSION"), "files": hf, "bytes": hb })); tops.push("hub".into()); }
    let manifest = json!({ "format": 1, "made": stamp(), "by": format!("Prism Hub {}", env!("CARGO_PKG_VERSION")), "apps": list });
    let _ = std::fs::write(stage.join("prism-backup.json"), serde_json::to_string_pretty(&manifest).unwrap_or_default());
    let _ = std::fs::remove_file(dest);
    if let Some(p) = dest.parent() { let _ = std::fs::create_dir_all(p); }
    let ok = sys::hidden_cmd(&sys::sys32("tar.exe")).arg("-a").arg("-c").arg("-f").arg(dest).arg("-C").arg(&stage).args(&tops).status().map_or(false, |s| s.success());
    let _ = std::fs::remove_dir_all(&stage);
    let size = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    crate::log(&format!("backup → {} ok={ok} size={size} apps={}", dest.display(), list.len()));
    if !ok || size == 0 { return json!({ "ok": false, "reason": "zip" }); }
    json!({ "ok": true, "path": dest.display().to_string(), "size": size, "manifest": manifest })
}

fn extract(zip: &Path) -> Option<PathBuf> {
    let stage = sys::hub_local().join(format!("restore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).ok()?;
    let ok = sys::hidden_cmd(&sys::sys32("tar.exe")).arg("-x").arg("-f").arg(zip).arg("-C").arg(&stage).status().map_or(false, |s| s.success());
    if ok && stage.join("prism-backup.json").is_file() { Some(stage) } else { let _ = std::fs::remove_dir_all(&stage); None }
}
/// What is inside a backup .zip.
pub fn inspect(zip: &Path) -> Value {
    let stage = sys::hub_local().join(format!("peek-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    let _ = std::fs::create_dir_all(&stage);
    let _ = sys::hidden_cmd(&sys::sys32("tar.exe")).arg("-x").arg("-f").arg(zip).arg("-C").arg(&stage).arg("prism-backup.json").status();
    let m: Option<Value> = std::fs::read_to_string(stage.join("prism-backup.json")).ok().and_then(|s| serde_json::from_str(&s).ok());
    let _ = std::fs::remove_dir_all(&stage);
    match m { Some(m) if m["format"] == 1 => json!({ "ok": true, "path": zip.display().to_string(), "manifest": m }), _ => json!({ "ok": false, "reason": "notbackup" }) }
}

fn copy_tree(src: &Path, dst: &Path) -> bool {
    if src.is_file() { if let Some(p) = dst.parent() { let _ = std::fs::create_dir_all(p); } return std::fs::copy(src, dst).is_ok(); }
    let _ = std::fs::create_dir_all(dst);
    let mut ok = true;
    if let Ok(rd) = std::fs::read_dir(src) { for e in rd.flatten() { ok &= copy_tree(&e.path(), &dst.join(e.file_name())); } }
    ok
}

/// Put the settings of `keys` from the backup back in place. The apps must be closed.
pub fn restore(zip: &Path, keys: &[String]) -> Value {
    let procs = sys::processes();
    let open: Vec<String> = keys.iter().filter_map(|k| apps::find(k)).filter(|a| !apps::running_pids(a, &procs).is_empty()).map(|a| a.key.clone()).collect();
    if !open.is_empty() { return json!({ "ok": false, "reason": "running", "apps": open }); }
    let Some(stage) = extract(zip) else { return json!({ "ok": false, "reason": "notbackup" }) };
    // safety copy of what is there now
    let safety = sys::hub_data().join("backups").join(format!("before restore {}.zip", stamp()));
    let real: Vec<String> = keys.iter().filter(|k| *k != "hub").cloned().collect();
    let pre = create(&safety, &real);
    if pre["ok"] != true && !real.is_empty() { let _ = std::fs::remove_dir_all(&stage); return json!({ "ok": false, "reason": "safety" }); }
    let mut done = vec![];
    for k in keys {
        if k == "hub" {
            for f in hub_files() { let s = stage.join("hub").join(f); if s.is_file() { let _ = std::fs::copy(&s, sys::hub_data().join(f)); } }
            if let Some(v) = std::fs::read_to_string(sys::hub_data().join("settings.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) { crate::settings::save(&v); }
            done.push(k.clone());
            continue;
        }
        let Some(a) = apps::find(k) else { continue };
        let base = stage.join(&a.key);
        if !base.exists() { continue; }
        let mut ok = true;
        for (root, rel, is_dir) in apps::settings_parts(a) {
            let src = base.join(root.to_string()).join(&rel);
            if !src.exists() { continue; }
            let dst = apps::root_dir(root).join(&rel);
            // a LevelDB folder (Local Storage / IndexedDB) must not mix old and new files
            if is_dir && (rel.ends_with("Local Storage") || rel.ends_with("IndexedDB")) { let _ = std::fs::remove_dir_all(&dst); }
            ok &= copy_tree(&src, &dst);
        }
        if ok { done.push(k.clone()); }
    }
    let _ = std::fs::remove_dir_all(&stage);
    crate::log(&format!("restore {} → {:?}", zip.display(), done));
    json!({ "ok": true, "restored": done, "safety": safety.display().to_string() })
}
