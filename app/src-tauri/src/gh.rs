// GitHub releases of each app, with a cache: %APPDATA%\com.prism.hub\gh-cache.json.
// GitHub allows 60 requests an hour without an account; a request answered "not changed" (ETag → 304) is free,
// so every check sends the ETag it got last time. Offline / rate-limited → the cached list is shown, marked stale.
use crate::sys;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

static CACHE: Mutex<Option<HashMap<String, Value>>> = Mutex::new(None);
fn file() -> std::path::PathBuf { crate::sys::hub_data().join("gh-cache.json") }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn with_cache<R>(f: impl FnOnce(&mut HashMap<String, Value>) -> R) -> R {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str::<HashMap<String, Value>>(&s).ok()).unwrap_or_default());
    }
    f(g.as_mut().unwrap())
}
fn persist() {
    let txt = with_cache(|c| serde_json::to_string(c).unwrap_or_default());
    let tmp = file().with_extension("tmp");
    if std::fs::write(&tmp, txt).is_ok() { let _ = std::fs::rename(&tmp, file()); }
}

/// Raw GET through Windows' curl.exe → (status, headers, body). status 0 = no network.
fn get(url: &str, etag: Option<&str>) -> (u32, String, String) {
    if !crate::update::allowed(url) || sys::flag("PRISM_HUB_OFFLINE") { return (0, String::new(), String::new()); }
    // one file per request: the checks run side by side, and prism-cam / prism-rec (same length) used to share a name
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let hdr = std::env::temp_dir().join(format!("prism-hub-h-{}-{}.txt", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let mut c = sys::hidden_cmd(&sys::sys32("curl.exe"));
    c.args(["-sL", "--proto", "=https", "--proto-redir", "=https", "--max-time", "20", "-A", "prism-hub", "-H", "Accept: application/vnd.github+json", "-D"]).arg(&hdr);
    if let Some(e) = etag { c.args(["-H", &format!("If-None-Match: {e}")]); }
    c.args(["-w", "\n%{http_code}"]).arg(url);
    let out = c.output();
    let headers = std::fs::read_to_string(&hdr).unwrap_or_default();
    let _ = std::fs::remove_file(&hdr);
    match out {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).to_string();
            let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
            (code.trim().parse().unwrap_or(0), headers, body.to_string())
        }
        Err(_) => (0, headers, String::new()),
    }
}
fn header(h: &str, name: &str) -> Option<String> {
    // after redirects curl writes several header blocks; the last one counts
    h.lines().rev().find_map(|l| { let (k, v) = l.split_once(':')?; if k.trim().eq_ignore_ascii_case(name) { Some(v.trim().to_string()) } else { None } })
}

fn simplify(list: &Value) -> Vec<Value> {
    list.as_array().cloned().unwrap_or_default().into_iter().filter(|r| r["draft"] != true).map(|r| {
        let tag = r["tag_name"].as_str().unwrap_or("").to_string();
        json!({
            "tag": tag, "version": tag.trim_start_matches(['v', 'V']), "name": r["name"].as_str().unwrap_or(""),
            "date": r["published_at"].as_str().unwrap_or(""), "body": r["body"].as_str().unwrap_or(""), "pre": r["prerelease"] == true,
            "url": r["html_url"].as_str().unwrap_or(""),
            "assets": r["assets"].as_array().cloned().unwrap_or_default().iter().map(|a| json!({
                "name": a["name"].as_str().unwrap_or(""), "url": a["browser_download_url"].as_str().unwrap_or(""), "size": a["size"].as_u64().unwrap_or(0),
                "downloads": a["download_count"].as_u64().unwrap_or(0),
            })).collect::<Vec<_>>(),
        })
    }).collect()
}

/// → { ok, releases:[…newest first], latest, at, stale, reason? }. `force` = ask GitHub even if the cache is fresh.
pub fn releases(repo: &str, force: bool) -> Value {
    if !crate::update::valid_repo(repo) { return json!({ "ok": false, "reason": "norepo" }); }
    let cached = with_cache(|c| c.get(repo).cloned());
    let fresh_secs = 10 * 60;
    if let Some(c) = &cached { if !force && now().saturating_sub(c["at"].as_u64().unwrap_or(0)) < fresh_secs { return finish(c.clone(), false, None); } }
    let etag = cached.as_ref().and_then(|c| c["etag"].as_str().map(|s| s.to_string()));
    let (code, headers, body) = get(&format!("https://api.github.com/repos/{repo}/releases?per_page=30"), etag.as_deref());
    match code {
        200 => {
            let list: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            let entry = json!({ "at": now(), "etag": header(&headers, "etag").unwrap_or_default(), "releases": simplify(&list) });
            with_cache(|c| { c.insert(repo.to_string(), entry.clone()); });
            persist();
            finish(entry, false, None)
        }
        304 => {
            let mut e = cached.unwrap_or(json!({}));
            e["at"] = json!(now());
            with_cache(|c| { c.insert(repo.to_string(), e.clone()); });
            persist();
            finish(e, false, None)
        }
        _ => {
            let reason = if code == 0 { "network" } else if code == 404 { "notfound" } else if code == 403 || code == 429 { "ratelimit" } else { "network" };
            match cached { Some(c) => finish(c, true, Some(reason)), None => json!({ "ok": false, "reason": reason }) }
        }
    }
}
fn finish(entry: Value, stale: bool, reason: Option<&str>) -> Value {
    let mut rels = entry["releases"].as_array().cloned().unwrap_or_default();
    rels.sort_by(|a, b| crate::update::nums(b["version"].as_str().unwrap_or("")).cmp(&crate::update::nums(a["version"].as_str().unwrap_or(""))));
    let latest = rels.iter().find(|r| r["pre"] != true).cloned().unwrap_or(Value::Null);
    json!({ "ok": true, "releases": rels, "latest": latest, "at": entry["at"], "stale": stale, "reason": reason })
}
