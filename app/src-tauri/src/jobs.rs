// Install / update / repair / uninstall an app from its GitHub release, one job per app, with progress + cancel.
// Never touches a dev copy (an app built from source in the Prism folder). Setup installs run the app's own
// Setup.exe silently (/S); Portable copies are unpacked over their folder (prism.config.json is kept).
use crate::apps::{self, App, Install};
use crate::{gh, sys, update};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

pub type Emit = Arc<dyn Fn(Value) + Send + Sync>;
struct Ctl { cancel: Arc<AtomicBool>, pid: Arc<AtomicU32> }
static JOBS: Mutex<Option<HashMap<String, Ctl>>> = Mutex::new(None);
fn jobs<R>(f: impl FnOnce(&mut HashMap<String, Ctl>) -> R) -> R { let mut g = JOBS.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(HashMap::new)) }
pub fn busy() -> Vec<String> { jobs(|j| j.keys().cloned().collect()) }

pub fn cancel(key: &str) -> bool {
    jobs(|j| {
        let Some(c) = j.get(key) else { return false };
        c.cancel.store(true, Ordering::SeqCst);
        let pid = c.pid.load(Ordering::SeqCst);
        if pid != 0 { sys::close_pids(&[pid], Duration::from_millis(10)); }
        true
    })
}

/// Start a job in the background. op = install | update | repair | uninstall. opts: { close: bool, data: bool }
/// → { ok:false, reason } when it cannot start (busy / running / dev …) or { ok:true } once started.
pub fn start(key: &str, op: &str, opts: Value, emit: Emit) -> Value {
    let Some(a) = apps::find(key) else { return json!({ "ok": false, "reason": "unknown" }) };
    if jobs(|j| j.contains_key(key)) { return json!({ "ok": false, "reason": "busy" }); }
    let inst = apps::detect(a).into_iter().next();
    if op != "install" && inst.is_none() { return json!({ "ok": false, "reason": "missing" }); }
    if let Some(i) = &inst { if i.kind == "dev" && op != "install" { return json!({ "ok": false, "reason": "dev" }); } }
    if op == "install" && inst.as_ref().map_or(false, |i| i.kind != "dev") { return json!({ "ok": false, "reason": "installed" }); }
    // only the copy being replaced counts — never another copy of the app (the user may be using it)
    let pids = match (&inst, op) { (Some(i), o) if o != "install" => apps::pids_of_copy(a, &sys::processes(), Path::new(&i.exe)), _ => vec![] };
    if !pids.is_empty() && opts["close"] != true { return json!({ "ok": false, "reason": "running" }); }
    let ctl = Ctl { cancel: Arc::new(AtomicBool::new(false)), pid: Arc::new(AtomicU32::new(0)) };
    let (cancel, pid) = (ctl.cancel.clone(), ctl.pid.clone());
    // check + register in one step: two quick clicks must not start two jobs on the same app
    if !jobs(|j| { if j.contains_key(key) { false } else { j.insert(key.to_string(), ctl); true } }) { return json!({ "ok": false, "reason": "busy" }); }
    let (key, op) = (key.to_string(), op.to_string());
    std::thread::spawn(move || {
        let say = |step: &str, f: f64| emit(json!({ "key": key, "op": op, "step": step, "f": f }));
        let job = Job { a, inst: if op == "install" { None } else { inst }, cancel, pid, say: &say };
        // a panic inside a job must not leave the app "busy" for ever with a spinner that never stops
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match op.as_str() { "uninstall" => job.uninstall(opts["data"] == true), _ => job.install(&op) }))
            .unwrap_or_else(|_| no("crash"));
        jobs(|j| { j.remove(&key); });
        crate::log(&format!("JOB {op} {key} → {r}"));
        let mut done = r.clone();
        done["key"] = json!(key); done["op"] = json!(op); done["step"] = json!("done"); done["done"] = json!(true);
        emit(done);
    });
    json!({ "ok": true })
}

struct Job<'a> { a: &'static App, inst: Option<Install>, cancel: Arc<AtomicBool>, pid: Arc<AtomicU32>, say: &'a dyn Fn(&str, f64) }
fn no(reason: &str) -> Value { json!({ "ok": false, "reason": reason }) }
fn safe(s: &str) -> String { s.chars().filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).take(90).collect() }

impl Job<'_> {
    fn cancelled(&self) -> bool { self.cancel.load(Ordering::SeqCst) }

    fn close_app(&self) -> bool {
        // a fresh install replaces nothing: close nothing. Otherwise only the copy whose files are replaced.
        let Some(i) = &self.inst else { return true };
        let pids = apps::pids_of_copy(self.a, &sys::processes(), Path::new(&i.exe));
        if pids.is_empty() { return true; }
        (self.say)("close", -1.0);
        sys::close_pids(&pids, Duration::from_secs(4))
    }

    /// Download with progress. → file path, or reason.
    fn download(&self, url: &str, size: u64, name: &str) -> Result<PathBuf, &'static str> {
        if !update::allowed(url) { return Err("network"); }
        if sys::flag("PRISM_HUB_OFFLINE") { return Err("network"); }
        let dir = sys::hub_local().join("downloads");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join(safe(name));
        let _ = std::fs::remove_file(&file);
        // a full disk makes curl stop half-way, which looked like "no internet": check first
        // (download + unpacked copy + the program folder ≈ 3× the file)
        if size > 0 {
            let free_dl = sys::disk_space(&dir).0;
            let free_dst = sys::disk_space(&self.target_dir()).0;
            if (free_dl > 0 && free_dl < size.saturating_mul(2) + 100_000_000) || (free_dst > 0 && free_dst < size.saturating_mul(3) + 100_000_000) { return Err("disk"); }
        }
        (self.say)("download", 0.0);
        let mut c = sys::hidden_cmd(&sys::sys32("curl.exe"));
        c.args(["-sL", "--fail", "--proto", "=https", "--proto-redir", "=https", "--max-time", "1800", "--retry", "2", "-A", "prism-hub", "-o"]).arg(&file).arg(url);
        let Ok(mut child) = c.spawn() else { return Err("network") };
        self.pid.store(child.id(), Ordering::SeqCst);
        let mut last = Instant::now();
        let status = loop {
            if let Ok(Some(s)) = child.try_wait() { break Some(s); }
            if self.cancelled() { let _ = child.kill(); let _ = child.wait(); break None; }
            if last.elapsed() > Duration::from_millis(250) {
                last = Instant::now();
                let got = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
                (self.say)("download", if size > 0 { (got as f64 / size as f64).min(0.999) } else { -1.0 });
            }
            std::thread::sleep(Duration::from_millis(60));
        };
        self.pid.store(0, Ordering::SeqCst);
        if status.is_none() { let _ = std::fs::remove_file(&file); return Err("cancel"); }
        let ok = status.map_or(false, |s| s.success());
        let len = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        if !ok || len < 50_000 || (size > 0 && len != size) {
            let _ = std::fs::remove_file(&file);
            // curl exit 23 = could not write the file (disk full)
            return Err(if status.and_then(|s| s.code()) == Some(23) { "disk" } else { "network" });
        }
        // the file must really be what it says: a Windows program ("MZ") or a zip ("PK")
        let mut head = [0u8; 2];
        let _ = std::fs::File::open(&file).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head));
        let want: &[u8; 2] = if name.to_lowercase().ends_with(".zip") { b"PK" } else { b"MZ" };
        if &head != want { let _ = std::fs::remove_file(&file); return Err("notprism"); }
        (self.say)("download", 1.0);
        Ok(file)
    }

    fn install(&self, op: &str) -> Value {
        let a = self.a;
        if a.repo.is_empty() { return no("norepo"); }
        (self.say)("check", -1.0);
        let r = gh::releases(&a.repo, true);
        if r["ok"] != true { return no(r["reason"].as_str().unwrap_or("network")); }
        let latest = &r["latest"];
        let version = latest["version"].as_str().unwrap_or("").to_string();
        if version.is_empty() { return no("noversion"); }
        if op == "update" { if let Some(i) = &self.inst { if !update::newer(&version, &i.version) { return no("uptodate"); } } }
        let assets = latest["assets"].as_array().cloned().unwrap_or_default();
        let find = |kind: &str| assets.iter().find(|x| {
            let n = x["name"].as_str().unwrap_or("").to_lowercase();
            if kind == "setup" { n.contains("setup") && n.ends_with(".exe") } else { n.contains("portable") && (n.ends_with(".zip") || n.ends_with(".exe")) }
        }).cloned();
        // keep the kind that is installed; a new install prefers the Setup (Start menu, uninstall entry) — not in a test sandbox
        let want = match &self.inst { Some(i) => i.kind.clone(), None => if sys::sandbox().is_some() { "portable".into() } else { "setup".into() } };
        let pick = find(&want).map(|x| (want.clone(), x)).or_else(|| if self.inst.is_none() { let o = if want == "setup" { "portable" } else { "setup" }; if o == "setup" && sys::sandbox().is_some() { None } else { find(o).map(|x| (o.to_string(), x)) } } else { None });
        let Some((kind, asset)) = pick else { return no("noasset") };
        let name = asset["name"].as_str().unwrap_or("").to_string();
        let file = match self.download(asset["url"].as_str().unwrap_or(""), asset["size"].as_u64().unwrap_or(0), &name) { Ok(f) => f, Err(e) => return no(e) };
        let cleanup = || { let _ = std::fs::remove_file(&file); };
        if self.cancelled() { cleanup(); return no("cancel"); }
        if !self.close_app() { cleanup(); return no("close"); }
        (self.say)("install", -1.0);
        let res = if kind == "setup" { self.run_setup(&file) } else if name.to_lowercase().ends_with(".zip") { self.unpack(&file) } else { self.place_exe(&file) };
        cleanup();
        let exe = match res { Ok(e) => e, Err(e) => return no(e) };
        // a fresh install gets its shortcuts (a silent Setup skips the Desktop one)
        if self.inst.is_none() {
            (self.say)("shortcut", -1.0);
            let desk = sys::desktop().join(format!("{}.lnk", a.name));
            if !desk.exists() { sys::make_lnk(&desk, &exe, "", &a.en); }
            if kind != "setup" {
                sys::make_lnk(&sys::start_menu().join(format!("{}.lnk", a.name)), &exe, "", &a.en);
                sys::reg_set_str(HKEY_CURRENT_USER, apps::hub_reg(), &a.key, &exe.display().to_string());
            }
        }
        let now = sys::file_version(&exe).unwrap_or(version.clone());
        json!({ "ok": true, "version": now, "exe": exe.display().to_string(), "kind": kind })
    }

    fn run_setup(&self, file: &Path) -> Result<PathBuf, &'static str> {
        let Ok(mut child) = std::process::Command::new(file).arg("/S").spawn() else { return Err("setup") };
        self.pid.store(child.id(), Ordering::SeqCst);
        let t0 = Instant::now();
        let st = loop {
            if let Ok(Some(s)) = child.try_wait() { break Some(s); }
            if t0.elapsed() > Duration::from_secs(900) { let _ = child.kill(); break None; }
            std::thread::sleep(Duration::from_millis(200));
        };
        self.pid.store(0, Ordering::SeqCst);
        if !st.map_or(false, |s| s.success()) { return Err("setup"); }
        // the installer has written its uninstall entry: find the exe again
        std::thread::sleep(Duration::from_millis(400));
        apps::detect(self.a).into_iter().find(|i| i.kind == "setup").map(|i| PathBuf::from(i.exe)).ok_or("setup")
    }

    fn target_dir(&self) -> PathBuf {
        match &self.inst { Some(i) => PathBuf::from(&i.dir), None => sys::install_base().join(&self.a.name) }
    }
    fn unpack(&self, zip: &Path) -> Result<PathBuf, &'static str> {
        let stage = sys::hub_local().join("staging").join(&self.a.key);
        let _ = std::fs::remove_dir_all(&stage);
        if std::fs::create_dir_all(&stage).is_err() { return Err("extract"); }
        (self.say)("extract", -1.0);
        let ok = sys::hidden_cmd(&sys::sys32("tar.exe")).arg("-xf").arg(zip).arg("-C").arg(&stage).status().map_or(false, |s| s.success());
        let found = if ok { find_exe(&stage, &self.a.exe, 3) } else { None };
        let Some(src) = found else { let _ = std::fs::remove_dir_all(&stage); return Err(if ok { "notprism" } else { "extract" }) };
        let dst = self.target_dir();
        (self.say)("copy", -1.0);
        let ok = std::fs::create_dir_all(&dst).is_ok() && update::copy_over(&src, &dst);
        let _ = std::fs::remove_dir_all(&stage);
        update::clean_old(&dst);
        if !ok { return Err("layout"); }
        Ok(dst.join(&self.a.exe))
    }
    fn place_exe(&self, file: &Path) -> Result<PathBuf, &'static str> {
        let exe = match &self.inst { Some(i) => PathBuf::from(&i.exe), None => self.target_dir().join(&self.a.exe) };
        if let Some(d) = exe.parent() { let _ = std::fs::create_dir_all(d); }
        (self.say)("copy", -1.0);
        if update::replace_file(file, &exe) { Ok(exe) } else { Err("layout") }
    }

    fn uninstall(&self, data: bool) -> Value {
        let a = self.a;
        let Some(i) = &self.inst else { return no("missing") };
        let exe = PathBuf::from(&i.exe);
        if !self.close_app() { return no("close"); }
        (self.say)("uninstall", -1.0);
        if i.kind == "setup" {
            let cmd = if !i.uninstall.is_empty() { i.uninstall.clone() } else if Path::new(&i.dir).join("uninstall.exe").is_file() { format!("\"{}\" /S", Path::new(&i.dir).join("uninstall.exe").display()) } else { return no("nouninstaller") };
            let (prog, args) = split_cmd(&cmd);
            let ok = std::process::Command::new(&prog).raw_arg(&args).status().map_or(false, |s| s.success());
            // NSIS uninstallers copy themselves to %TEMP% and return at once: wait for the program to disappear
            let t0 = Instant::now();
            while exe.exists() && t0.elapsed() < Duration::from_secs(90) { std::thread::sleep(Duration::from_millis(300)); }
            if !ok && exe.exists() { return no("uninstall"); }
        } else {
            let dir = PathBuf::from(&i.dir);
            let name_ok = dir.file_name().map_or(false, |n| n.to_string_lossy().to_lowercase().starts_with("prism"));
            // only a folder that belongs to the app goes to the Recycle Bin — never e.g. the whole Downloads folder
            if !(i.by_hub || name_ok) { return no("folder"); }
            if !sys::recycle(&[dir]) { return no("recycle"); }
        }
        // shortcuts that pointed at it, Hub's record, the startup entry
        let mut gone = vec![];
        for l in [sys::desktop().join(format!("{}.lnk", a.name)), sys::start_menu().join(format!("{}.lnk", a.name))] {
            if sys::lnk_target(&l).map_or(false, |t| sys::same_path(&t, &exe)) { gone.push(l); }
        }
        sys::recycle(&gone);
        sys::reg_del(HKEY_CURRENT_USER, apps::hub_reg(), &a.key);
        if crate::startup::state(a, Some(i))["pointsHere"] == true { crate::startup::set(a, None, false); }
        if data { sys::recycle(&apps::data_dirs(a)); }
        json!({ "ok": true })
    }
}

fn find_exe(root: &Path, exe: &str, depth: u32) -> Option<PathBuf> {
    if root.join(exe).is_file() { return Some(root.to_path_buf()); }
    if depth == 0 { return None; }
    std::fs::read_dir(root).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|e| find_exe(&e.path(), exe, depth - 1))
}
/// "\"C:\\x\\uninstall.exe\" /S" → (program, rest)
fn split_cmd(cmd: &str) -> (String, String) {
    let c = cmd.trim();
    if let Some(r) = c.strip_prefix('"') { let (p, rest) = r.split_once('"').unwrap_or((r, "")); return (p.to_string(), rest.trim().to_string()); }
    match c.to_lowercase().find(".exe") { Some(i) => (c[..i + 4].to_string(), c[i + 4..].trim().to_string()), None => (c.to_string(), String::new()) }
}
use std::os::windows::process::CommandExt;
