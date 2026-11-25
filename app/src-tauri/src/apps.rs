// The app list (apps.json) and finding each app on this PC: installed by its Setup, unpacked Portable copy,
// installed by Prism Hub, picked by hand, or built from source in the Prism folder (a "dev" copy, never overwritten).
use crate::sys::{self, same_path};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

#[derive(Deserialize, Serialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Startup { pub name: String, pub args: String }

#[derive(Deserialize, Serialize, Clone, Default, Debug)]
#[serde(default)]
pub struct App {
    pub key: String,
    pub name: String,
    pub repo: String,
    pub th: String,
    pub en: String,
    pub exe: String,
    pub dev: String,
    pub electron: String,
    pub tauri: String,
    pub data: Vec<String>,
    pub portable: String,
    pub guide: String,
    pub requires: Vec<String>,
    pub models: Vec<String>,
    pub needs: Vec<String>,
    pub startup: Option<Startup>,
    pub actions: Vec<Value>,
    pub kw: String,
}
impl App {
    pub fn startup_name(&self) -> String { self.startup.as_ref().map(|s| s.name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| self.name.clone()) }
    pub fn startup_args(&self) -> String { self.startup.as_ref().map(|s| s.args.clone()).unwrap_or_default() }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Manifest { #[serde(rename = "guideBase")] guide_base: String, apps: Vec<App> }

static MANIFEST: OnceLock<(String, Vec<App>, String)> = OnceLock::new();
const EMBEDDED: &str = include_str!("../../apps.json");

/// Folder that holds apps.json / prism.config.json (next to the exe, its parent, or the source folder in dev).
pub fn app_dir() -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    for d in [exe_dir.clone(), exe_dir.parent().map(|p| p.to_path_buf()).unwrap_or_default()] {
        if d.join("prism.config.json").exists() || d.join("apps.json").exists() { return d; }
    }
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    if src.join("apps.json").exists() { src } else { exe_dir }
}
fn load() -> &'static (String, Vec<App>, String) {
    MANIFEST.get_or_init(|| {
        let file = app_dir().join("apps.json");
        let (text, from) = match std::fs::read_to_string(&file) { Ok(t) => (t, file.display().to_string()), Err(_) => (EMBEDDED.to_string(), "embedded".to_string()) };
        let m: Manifest = serde_json::from_str(&text).or_else(|e| { crate::log(&format!("apps.json broken ({e}) — using the embedded list")); serde_json::from_str(EMBEDDED) }).unwrap_or_default();
        crate::log(&format!("apps: {} from {from}", m.apps.len()));
        (m.guide_base, m.apps.into_iter().filter(|a| !a.key.is_empty() && !a.exe.is_empty()).collect(), from)
    })
}
pub fn all() -> &'static [App] { &load().1 }
pub fn find(key: &str) -> Option<&'static App> { all().iter().find(|a| a.key == key) }
pub fn guide_base() -> &'static str { &load().0 }

/// Prism folder that holds the source of every app (dev copies). From the exe: prism-hub\app\bin\prism-hub.exe → 3 up.
pub fn suite_root() -> Option<PathBuf> {
    static R: OnceLock<Option<PathBuf>> = OnceLock::new();
    R.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let mut cands: Vec<PathBuf> = exe.ancestors().skip(1).take(6).map(|p| p.to_path_buf()).collect();
        cands.extend(PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().take(5).map(|p| p.to_path_buf()));
        cands.into_iter().find(|d| d.join("prism-hub").is_dir() && d.join("CLAUDE.md").is_file())
    }).clone()
}

pub fn expand(s: &str) -> PathBuf {
    let r = sys::roaming().to_string_lossy().to_string();
    let l = sys::local().to_string_lossy().to_string();
    PathBuf::from(s.replace("%APPDATA%", &r).replace("%LOCALAPPDATA%", &l))
}

/* ------------------------------------------------------------ data folders */
/// The app's own data folders (settings, WebView2 profile, logs, caches).
pub fn data_dirs(a: &App) -> Vec<PathBuf> {
    let mut v = vec![];
    if !a.tauri.is_empty() { v.push(sys::roaming().join(&a.tauri)); v.push(sys::local().join(&a.tauri)); }
    if !a.electron.is_empty() { v.push(sys::roaming().join(&a.electron)); }
    for d in &a.data { v.push(expand(d)); }
    v.dedup();
    v
}
/// Browser caches inside those folders: safe to empty, the app rebuilds them.
pub fn cache_dirs(a: &App) -> Vec<PathBuf> {
    let mut v = vec![];
    let web = |base: PathBuf, v: &mut Vec<PathBuf>| {
        for c in ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache", "Service Worker\\CacheStorage"] { v.push(base.join("Default").join(c)); }
        for c in ["GrShaderCache", "ShaderCache", "GraphiteDawnCache", "Crashpad\\reports"] { v.push(base.join(c)); }
    };
    if !a.tauri.is_empty() { web(sys::local().join(&a.tauri).join("EBWebView"), &mut v); }
    if !a.electron.is_empty() {
        let b = sys::roaming().join(&a.electron);
        for c in ["Cache", "Code Cache", "GPUCache", "DawnGraphiteCache", "DawnWebGPUCache", "GrShaderCache", "ShaderCache", "Crashpad\\reports"] { v.push(b.join(c)); }
    }
    v.into_iter().filter(|p| p.exists()).collect()
}
/// What a settings backup takes: (root letter R=Roaming / L=Local, path below it, whole folder?)
pub fn settings_parts(a: &App) -> Vec<(char, String, bool)> {
    let mut v = vec![];
    if !a.tauri.is_empty() {
        v.push(('R', a.tauri.clone(), true));
        for p in ["Local Storage", "IndexedDB"] { v.push(('L', format!("{}\\EBWebView\\Default\\{p}", a.tauri), true)); }
    }
    if !a.electron.is_empty() {
        for p in ["Local Storage", "IndexedDB"] { v.push(('R', format!("{}\\{p}", a.electron), true)); }
        if let Ok(rd) = std::fs::read_dir(sys::roaming().join(&a.electron)) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.to_lowercase().ends_with(".json") && e.path().is_file() { v.push(('R', format!("{}\\{n}", a.electron), false)); }
            }
        }
    }
    for d in &a.data {
        let (root, rest) = if let Some(r) = d.strip_prefix("%APPDATA%\\") { ('R', r) } else if let Some(r) = d.strip_prefix("%LOCALAPPDATA%\\") { ('L', r) } else { continue };
        v.push((root, rest.to_string(), true));
    }
    v
}
pub fn root_dir(c: char) -> PathBuf { if c == 'L' { sys::local() } else { sys::roaming() } }

/* ------------------------------------------------------------ installs */
#[derive(Serialize, Clone, Debug, Default)]
pub struct Install {
    pub exe: String,
    pub dir: String,
    pub kind: String,     // setup | portable | dev
    pub version: String,
    pub source: String,   // registry | hub | manual | dev | shortcut | default
    pub uninstall: String,
    #[serde(rename = "byHub")]
    pub by_hub: bool,
    pub exists: bool,
}

const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
const UNINSTALL32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
pub fn hub_reg() -> &'static str { if sys::sandbox().is_some() { "Software\\Prism\\HubSandbox\\Installs" } else { "Software\\Prism\\Hub\\Installs" } }

fn name_matches(display: &str, name: &str) -> bool {
    let d = display.trim();
    if d.eq_ignore_ascii_case(name) { return true; }
    // electron-builder writes "Prism Size 1.1.0"
    // get(): DisplayNames may be Thai — never slice inside a character
    d.len() > name.len() && d.get(..name.len()).map_or(false, |p| p.eq_ignore_ascii_case(name)) && d.get(name.len()..).unwrap_or("").trim_start().chars().next().map_or(false, |c| c.is_ascii_digit())
}
fn strip_icon(s: &str) -> String { let s = s.trim(); let s = s.split(',').next().unwrap_or(s); s.trim_matches('"').to_string() }

fn from_registry(a: &App) -> Vec<Install> {
    let mut out = vec![];
    if sys::sandbox().is_some() { return out; } // tests never see (or run) real installers
    let roots: [(HKEY, &str); 3] = [(HKEY_CURRENT_USER, UNINSTALL), (HKEY_LOCAL_MACHINE, UNINSTALL), (HKEY_LOCAL_MACHINE, UNINSTALL32)];
    for (root, base) in roots {
        for sub in sys::reg_subkeys(root, base) {
            let path = format!("{base}\\{sub}");
            let Some(dn) = sys::reg_str(root, &path, "DisplayName") else { continue };
            if !name_matches(&dn, &a.name) { continue; }
            let loc = sys::reg_str(root, &path, "InstallLocation").filter(|s| !s.trim().is_empty()).map(|s| s.trim_matches('"').to_string())
                .or_else(|| sys::reg_str(root, &path, "DisplayIcon").map(|s| strip_icon(&s)).and_then(|p| Path::new(&p).parent().map(|d| d.display().to_string())))
                .unwrap_or_default();
            if loc.is_empty() { continue; }
            let exe = Path::new(&loc).join(&a.exe);
            let un = sys::reg_str(root, &path, "QuietUninstallString").filter(|s| !s.is_empty())
                .or_else(|| sys::reg_str(root, &path, "UninstallString").map(|s| format!("{s} /S"))).unwrap_or_default();
            out.push(Install { exe: exe.display().to_string(), dir: loc, kind: "setup".into(), version: sys::reg_str(root, &path, "DisplayVersion").unwrap_or_default(), source: "registry".into(), uninstall: un, by_hub: false, exists: exe.is_file() });
        }
    }
    out
}

fn plain(exe: PathBuf, source: &str) -> Install {
    Install { dir: exe.parent().map(|d| d.display().to_string()).unwrap_or_default(), exists: exe.is_file(), exe: exe.display().to_string(), kind: String::new(), version: String::new(), source: source.into(), uninstall: String::new(), by_hub: source == "hub" }
}
fn is_dev(exe: &Path) -> bool {
    // inside the Prism source folder, or next to a Cargo / node project
    if let Some(r) = suite_root() { if exe.starts_with(&r) { return true; } }
    exe.ancestors().skip(1).take(4).any(|d| d.join("Cargo.toml").is_file() || d.join("src-tauri").is_dir() || d.join("node_modules").is_dir())
}

/// Every copy of the app found on this PC, best first: the one picked by hand, the one the Desktop shortcut opens,
/// then Setup, Portable, and the dev copy.
pub fn detect(a: &App) -> Vec<Install> {
    let st = crate::settings::get();
    let mut c: Vec<Install> = vec![];
    if let Some(m) = st["manual"][&a.key].as_str() { if !m.is_empty() { c.push(plain(PathBuf::from(m), "manual")); } }
    let desk = sys::desktop().join(format!("{}.lnk", a.name));
    let desk_target = sys::lnk_target(&desk);
    c.extend(from_registry(a));
    if let Some(p) = sys::reg_str(HKEY_CURRENT_USER, hub_reg(), &a.key) { c.push(plain(PathBuf::from(p), "hub")); }
    for lnk in [desk.clone(), sys::start_menu().join(format!("{}.lnk", a.name)), sys::start_menu().join(&a.name).join(format!("{}.lnk", a.name))] {
        let t = if lnk == desk { desk_target.clone() } else { sys::lnk_target(&lnk) };
        if let Some(t) = t { if t.file_name().map_or(false, |n| n.to_string_lossy().eq_ignore_ascii_case(&a.exe)) { c.push(plain(t, "shortcut")); } }
    }
    c.push(plain(sys::install_base().join(&a.name).join(&a.exe), "default"));
    let dev_ok = st["showDev"].as_bool().unwrap_or(true) && !sys::flag("PRISM_HUB_NODEV");
    if dev_ok && !a.dev.is_empty() { if let Some(r) = suite_root() { c.push(plain(r.join(a.dev.replace('/', "\\")), "dev")); } }

    // one entry per exe, keep the most informative source
    let mut out: Vec<Install> = vec![];
    for i in c {
        if !i.exists { continue; }
        if let Some(o) = out.iter_mut().find(|o| same_path(Path::new(&o.exe), Path::new(&i.exe))) {
            if i.source == "registry" { o.kind = "setup".into(); o.uninstall = i.uninstall.clone(); if o.version.is_empty() { o.version = i.version.clone(); } }
            if i.source == "hub" { o.by_hub = true; }
            continue;
        }
        out.push(i);
    }
    if !dev_ok { out.retain(|i| !is_dev(Path::new(&i.exe))); }
    for i in out.iter_mut() {
        let exe = PathBuf::from(&i.exe);
        if i.kind.is_empty() {
            let dir = exe.parent().unwrap_or(Path::new(""));
            i.kind = if is_dev(&exe) { "dev" } else if dir.join("uninstall.exe").is_file() || dir.join(format!("Uninstall {}.exe", a.name)).is_file() { "setup" } else { "portable" }.into();
        }
        if let Some(v) = sys::file_version(&exe) { i.version = v; }
    }
    let rank = |i: &Install| -> u8 {
        if i.source == "manual" { 0 }
        else if desk_target.as_ref().map_or(false, |t| same_path(t, Path::new(&i.exe))) { 1 }
        else { match i.kind.as_str() { "setup" => 2, "portable" => 3, _ => 4 } }
    };
    out.sort_by_key(rank);
    out
}

/* ------------------------------------------------------------ running */
pub fn running_pids(a: &App, procs: &[sys::Proc]) -> Vec<u32> {
    procs.iter().filter(|p| p.name.eq_ignore_ascii_case(&a.exe)).map(|p| p.pid).collect()
}

/// Only the processes started from this exact copy (another copy of the same app, e.g. the dev build, is left alone).
pub fn pids_of_copy(a: &App, procs: &[sys::Proc], exe: &Path) -> Vec<u32> {
    running_pids(a, procs).into_iter().filter(|&p| sys::process_path(p).map_or(false, |x| same_path(&x, exe))).collect()
}

/// Everything the page shows about one app.
pub fn state_of(a: &App, procs: &[sys::Proc]) -> Value {
    let found = detect(a);
    let pids = running_pids(a, procs);
    let running_path = pids.first().and_then(|&p| sys::process_path(p)).map(|p| p.display().to_string()).unwrap_or_default();
    let mut v = serde_json::to_value(a).unwrap_or(Value::Null);
    v["install"] = found.first().map(|i| serde_json::to_value(i).unwrap_or(Value::Null)).unwrap_or(Value::Null);
    v["others"] = json!(found.iter().skip(1).collect::<Vec<_>>());
    v["running"] = json!(!pids.is_empty());
    v["runningPath"] = json!(running_path);
    v["startupState"] = crate::startup::state(a, found.first());
    v["shortcut"] = json!(sys::lnk_target(&sys::desktop().join(format!("{}.lnk", a.name))).map(|p| p.display().to_string()));
    v
}
pub fn state_all() -> Value {
    let procs = sys::processes();
    // detection reads the registry + shortcuts for each app; do them side by side
    let hs: Vec<_> = all().iter().map(|a| { let p = procs.clone(); std::thread::spawn(move || state_of(a, &p)) }).collect();
    // one app failing to be read must never hide the others: show it as "not found" instead
    Value::Array(hs.into_iter().zip(all()).map(|(h, a)| h.join().unwrap_or_else(|_| { crate::log(&format!("detect {} failed", a.key)); let mut v = serde_json::to_value(a).unwrap_or(Value::Null); v["install"] = Value::Null; v["others"] = json!([]); v["running"] = json!(false); v["startupState"] = json!({}); v })).collect())
}
