// How much disk each app uses: the program folder (and the AI models inside it), its data folders, and the browser
// caches among them that can be emptied (→ Recycle Bin; the app rebuilds them).
use crate::{apps, sys};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn measure(a: &apps::App) -> Value {
    let inst = apps::detect(a).into_iter().next();
    let (mut prog, mut models) = (0u64, 0u64);
    let mut prog_dir = String::new();
    if let Some(i) = &inst {
        let dir = PathBuf::from(&i.dir);
        // a dev copy's exe sits in the source tree: count only the folder the program runs from
        prog = sys::dir_size(&dir).0;
        prog_dir = dir.display().to_string();
        for m in &a.models { models += sys::dir_size(&dir.join(m.replace('/', "\\"))).0; }
    }
    let data: Vec<Value> = apps::data_dirs(a).iter().filter(|d| d.exists()).map(|d| { let (b, f) = sys::dir_size(d); json!({ "path": d.display().to_string(), "bytes": b, "files": f }) }).collect();
    let data_total: u64 = data.iter().map(|d| d["bytes"].as_u64().unwrap_or(0)).sum();
    let cache: u64 = apps::cache_dirs(a).iter().map(|d| sys::dir_size(d).0).sum();
    let (free, total) = inst.as_ref().map(|i| sys::disk_space(Path::new(&i.dir))).unwrap_or((0, 0));
    json!({
        "key": a.key, "installed": inst.is_some(), "program": prog, "programDir": prog_dir, "models": models,
        "data": data_total, "dataDirs": data, "cache": cache, "total": prog + data_total,
        "driveFree": free, "driveTotal": total,
    })
}

/// Empty the app's browser caches (the app must be closed). → bytes moved to the Recycle Bin.
pub fn clear_cache(a: &apps::App) -> Value {
    if !apps::running_pids(a, &sys::processes()).is_empty() { return json!({ "ok": false, "reason": "running" }); }
    let dirs = apps::cache_dirs(a);
    let bytes: u64 = dirs.iter().map(|d| sys::dir_size(d).0).sum();
    let ok = sys::recycle(&dirs);
    crate::log(&format!("clear cache {} {} bytes ok={ok}", a.key, bytes));
    json!({ "ok": ok, "bytes": bytes, "reason": if ok { Value::Null } else { json!("recycle") } })
}
