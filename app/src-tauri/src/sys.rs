// Small Windows helpers used everywhere in Prism Hub: folders, registry, file versions, processes, windows,
// shortcuts, Recycle Bin, disk space, folder sizes. Nothing here talks to the network.
#![allow(clippy::missing_safety_doc)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;

pub const NO_WINDOW: u32 = 0x0800_0000;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
pub fn wpath(p: &Path) -> Vec<u16> { wide(&p.to_string_lossy()) }
fn from_wide(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]) }

/* ------------------------------------------------------------ sandbox (tests) */
/// PRISM_HUB_SANDBOX=<dir>: every place Hub WRITES to (install folder, Desktop / Start menu shortcuts, the Run key,
/// AppData of the apps) moves inside that folder, so a test never touches the user's real programs or settings.
pub fn sandbox() -> Option<PathBuf> { std::env::var_os("PRISM_HUB_SANDBOX").map(PathBuf::from).filter(|p| !p.as_os_str().is_empty()) }
pub fn flag(name: &str) -> bool { std::env::var(name).map(|v| !v.is_empty() && v != "0").unwrap_or(false) }

fn env_dir(var: &str) -> PathBuf { PathBuf::from(std::env::var_os(var).unwrap_or_default()) }
/// %APPDATA% of the apps (Roaming)
pub fn roaming() -> PathBuf { match sandbox() { Some(s) => s.join("AppData").join("Roaming"), None => env_dir("APPDATA") } }
/// %LOCALAPPDATA% of the apps
pub fn local() -> PathBuf { match sandbox() { Some(s) => s.join("AppData").join("Local"), None => env_dir("LOCALAPPDATA") } }
/// Prism Hub's own data (settings, GitHub cache, usage) — real AppData even in a sandbox run, but a separate folder.
pub fn hub_data() -> PathBuf {
    let base = match sandbox() { Some(s) => s.join("HubData"), None => env_dir("APPDATA").join("com.prism.hub") };
    let _ = std::fs::create_dir_all(&base);
    base
}
pub fn hub_local() -> PathBuf {
    let base = match sandbox() { Some(s) => s.join("HubLocal"), None => env_dir("LOCALAPPDATA").join("com.prism.hub") };
    let _ = std::fs::create_dir_all(&base);
    base
}
/// Where Hub installs an app that has no installer of its own (Portable zip): same place the Prism Setup uses.
pub fn install_base() -> PathBuf { match sandbox() { Some(s) => s.join("Programs"), None => env_dir("LOCALAPPDATA").join("Programs") } }

fn known(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::*;
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}
/// The real Desktop (follows OneDrive folder moves) — or the sandbox one.
pub fn desktop() -> PathBuf {
    if let Some(s) = sandbox() { let d = s.join("Desktop"); let _ = std::fs::create_dir_all(&d); return d; }
    known(&windows::Win32::UI::Shell::FOLDERID_Desktop).unwrap_or_else(|| env_dir("USERPROFILE").join("Desktop"))
}
pub fn start_menu() -> PathBuf {
    if let Some(s) = sandbox() { let d = s.join("StartMenu"); let _ = std::fs::create_dir_all(&d); return d; }
    known(&windows::Win32::UI::Shell::FOLDERID_Programs).unwrap_or_else(|| env_dir("APPDATA").join("Microsoft\\Windows\\Start Menu\\Programs"))
}
pub fn documents() -> PathBuf { known(&windows::Win32::UI::Shell::FOLDERID_Documents).unwrap_or_else(|| env_dir("USERPROFILE").join("Documents")) }

/* ------------------------------------------------------------ registry */
pub fn reg_str(root: HKEY, path: &str, name: &str) -> Option<String> {
    let (p, n) = (wide(path), wide(name));
    let mut size = 0u32;
    unsafe {
        if RegGetValueW(root, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND, None, None, Some(&mut size)) != ERROR_SUCCESS { return None; }
        let mut buf = vec![0u16; (size as usize / 2) + 1];
        let mut sz = (buf.len() * 2) as u32;
        if RegGetValueW(root, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND, None, Some(buf.as_mut_ptr() as _), Some(&mut sz)) != ERROR_SUCCESS { return None; }
        Some(from_wide(&buf))
    }
}
pub fn reg_bin(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (p, n) = (wide(path), wide(name));
    let mut size = 0u32;
    unsafe {
        if RegGetValueW(root, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_ANY, None, None, Some(&mut size)) != ERROR_SUCCESS { return None; }
        let mut buf = vec![0u8; size as usize];
        if RegGetValueW(root, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_ANY, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) != ERROR_SUCCESS { return None; }
        buf.truncate(size as usize);
        Some(buf)
    }
}
fn open_key(root: HKEY, path: &str, access: REG_SAM_FLAGS, create: bool) -> Option<HKEY> {
    let p = wide(path);
    let mut h = HKEY::default();
    unsafe {
        let r = if create { RegCreateKeyExW(root, PCWSTR(p.as_ptr()), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, access, None, &mut h, None) }
                else { RegOpenKeyExW(root, PCWSTR(p.as_ptr()), None, access, &mut h) };
        if r == ERROR_SUCCESS { Some(h) } else { None }
    }
}
pub fn reg_subkeys(root: HKEY, path: &str) -> Vec<String> {
    let mut out = vec![];
    let Some(h) = open_key(root, path, KEY_READ, false) else { return out };
    let mut i = 0u32;
    loop {
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let r = unsafe { RegEnumKeyExW(h, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
        if r != ERROR_SUCCESS { break; }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        i += 1;
    }
    unsafe { let _ = RegCloseKey(h); }
    out
}
/// All string values of a key: (name, value)
pub fn reg_values(root: HKEY, path: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let Some(h) = open_key(root, path, KEY_READ, false) else { return out };
    let mut i = 0u32;
    loop {
        let mut name = [0u16; 512];
        let mut nlen = name.len() as u32;
        let mut data = vec![0u8; 4096];
        let mut dlen = data.len() as u32;
        let mut ty = REG_VALUE_TYPE::default();
        let r = unsafe { RegEnumValueW(h, i, Some(PWSTR(name.as_mut_ptr())), &mut nlen, None, Some(&mut ty.0), Some(data.as_mut_ptr()), Some(&mut dlen)) };
        if r == ERROR_NO_MORE_ITEMS { break; }
        i += 1;
        if r != ERROR_SUCCESS { continue; }
        if ty == REG_SZ || ty == REG_EXPAND_SZ {
            let w: Vec<u16> = data[..dlen as usize].chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
            out.push((String::from_utf16_lossy(&name[..nlen as usize]), from_wide(&w)));
        }
    }
    unsafe { let _ = RegCloseKey(h); }
    out
}
pub fn reg_set_str(root: HKEY, path: &str, name: &str, value: &str) -> bool {
    let Some(h) = open_key(root, path, KEY_SET_VALUE, true) else { return false };
    let (n, v) = (wide(name), wide(value));
    let ok = unsafe { RegSetValueExW(h, PCWSTR(n.as_ptr()), None, REG_SZ, Some(std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2))) == ERROR_SUCCESS };
    unsafe { let _ = RegCloseKey(h); }
    ok
}
pub fn reg_del(root: HKEY, path: &str, name: &str) {
    if let Some(h) = open_key(root, path, KEY_SET_VALUE, false) { let n = wide(name); unsafe { let _ = RegDeleteValueW(h, PCWSTR(n.as_ptr())); let _ = RegCloseKey(h); } }
}

/* ------------------------------------------------------------ file version */
/// "1.2.0" from the exe's version resource (every Prism exe has one).
pub fn file_version(p: &Path) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    let w = wpath(p);
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(w.as_ptr()), None);
        if size == 0 { return None; }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(w.as_ptr()), None, size, buf.as_mut_ptr() as _).ok()?;
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let root = wide("\\");
        if !VerQueryValueW(buf.as_ptr() as _, PCWSTR(root.as_ptr()), &mut ptr, &mut len).as_bool() || ptr.is_null() { return None; }
        let fi = &*(ptr as *const VS_FIXEDFILEINFO);
        let (a, b, c) = (fi.dwProductVersionMS >> 16, fi.dwProductVersionMS & 0xffff, fi.dwProductVersionLS >> 16);
        Some(format!("{a}.{b}.{c}"))
    }
}

/* ------------------------------------------------------------ processes */
#[derive(Clone, Debug)]
pub struct Proc { pub pid: u32, pub name: String }
pub fn processes() -> Vec<Proc> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = vec![];
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                out.push(Proc { pid: e.th32ProcessID, name: from_wide(&e.szExeFile) });
                if Process32NextW(snap, &mut e).is_err() { break; }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}
pub fn process_path(pid: u32) -> Option<PathBuf> {
    use windows::Win32::System::Threading::*;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}
pub fn foreground_pid() -> u32 {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() { return 0; }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        pid
    }
}
/// Seconds since the last mouse / keyboard input anywhere on the PC.
pub fn idle_secs() -> u64 {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if !GetLastInputInfo(&mut li).as_bool() { return 0; }
        let now = windows::Win32::System::SystemInformation::GetTickCount() as u64;
        now.saturating_sub(li.dwTime as u64) / 1000
    }
}

/* ------------------------------------------------------------ windows of another app */
fn top_windows(pids: &[u32]) -> Vec<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    struct Ctx<'a> { pids: &'a [u32], out: Vec<(HWND, bool)> }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let ctx = &mut *(l.0 as *mut Ctx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if ctx.pids.contains(&pid) && GetWindow(h, GW_OWNER).map(|o| o.0.is_null()).unwrap_or(true) {
            let mut t = [0u16; 8];
            let has_title = GetWindowTextW(h, &mut t) > 0;
            if has_title { ctx.out.push((h, IsWindowVisible(h).as_bool())); }
        }
        true.into()
    }
    let mut ctx = Ctx { pids, out: vec![] };
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize)); }
    // visible windows first
    ctx.out.sort_by_key(|(_, v)| !*v);
    ctx.out.into_iter().map(|(h, _)| h).collect()
}
/// Bring a running app to the front (restores it when minimised). false = it has no window to show (tray only).
pub fn focus_pids(pids: &[u32]) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let wins = top_windows(pids);
    let Some(h) = wins.into_iter().find(|h| unsafe { IsWindowVisible(*h).as_bool() }) else { return false };
    unsafe {
        if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
        // the foreground lock lets us move focus only while we own it: our window was just clicked, so that holds
        let _ = SetForegroundWindow(h);
        let _ = BringWindowToTop(h);
    }
    true
}
pub fn allow_foreground() { unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX); } }

/// Close an app: ask its windows to close, wait up to `grace`, then end the process. Returns true when it is gone.
pub fn close_pids(pids: &[u32], grace: std::time::Duration) -> bool {
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    for h in top_windows(pids) { unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
    let t0 = std::time::Instant::now();
    let alive = |pid: u32| processes().iter().any(|p| p.pid == pid);
    while t0.elapsed() < grace && pids.iter().any(|&p| alive(p)) { std::thread::sleep(std::time::Duration::from_millis(150)); }
    for &pid in pids {
        if !alive(pid) { continue; }
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                let _ = TerminateProcess(h, 0);
                let _ = WaitForSingleObject(h, 3000);
                let _ = CloseHandle(h);
            }
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    !pids.iter().any(|&p| alive(p))
}

/* ------------------------------------------------------------ launching */
/// Start a program without passing on Prism Hub's own test switches.
pub fn launch(exe: &Path, args: &[String]) -> Result<u32, String> {
    allow_foreground();
    let mut c = std::process::Command::new(exe);
    c.args(args);
    if let Some(d) = exe.parent() { c.current_dir(d); }
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_uppercase().starts_with("PRISM_") { c.env_remove(k); }
    }
    c.spawn().map(|ch| ch.id()).map_err(|e| e.to_string())
}
/// Open a web page / folder in Explorer or the default browser.
pub fn shell_open(target: &str) {
    let _ = std::process::Command::new("explorer").arg(target).spawn();
}
pub fn reveal(p: &Path) {
    let _ = std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
}

/* ------------------------------------------------------------ shortcuts (.lnk) */
fn com() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } }
/// Target exe of a .lnk file.
pub fn lnk_target(lnk: &Path) -> Option<PathBuf> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    com();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = link.cast().ok()?;
        let w = wpath(lnk);
        pf.Load(PCWSTR(w.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let s = from_wide(&buf);
        if s.is_empty() { None } else { Some(PathBuf::from(s)) }
    }
}
pub fn make_lnk(lnk: &Path, target: &Path, args: &str, desc: &str) -> bool {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    com();
    unsafe {
        let Ok(link): windows::core::Result<IShellLinkW> = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return false };
        let t = wpath(target);
        let dir = wpath(target.parent().unwrap_or(Path::new("")));
        let a = wide(args);
        let d = wide(desc);
        if link.SetPath(PCWSTR(t.as_ptr())).is_err() { return false; }
        let _ = link.SetWorkingDirectory(PCWSTR(dir.as_ptr()));
        let _ = link.SetArguments(PCWSTR(a.as_ptr()));
        let _ = link.SetDescription(PCWSTR(d.as_ptr()));
        let _ = link.SetIconLocation(PCWSTR(t.as_ptr()), 0);
        let Ok(pf) = link.cast::<IPersistFile>() else { return false };
        if let Some(p) = lnk.parent() { let _ = std::fs::create_dir_all(p); }
        let l = wpath(lnk);
        pf.Save(PCWSTR(l.as_ptr()), true).is_ok()
    }
}

/* ------------------------------------------------------------ Recycle Bin */
/// Move files / folders to the Recycle Bin (never a hard delete). true = all gone from their place.
pub fn recycle(paths: &[PathBuf]) -> bool {
    use windows::Win32::UI::Shell::*;
    let list: Vec<&PathBuf> = paths.iter().filter(|p| p.exists()).collect();
    if list.is_empty() { return true; }
    // test sandbox: its files must not end up in the user's Recycle Bin (only paths inside the sandbox)
    if let Some(sb) = sandbox() {
        if list.iter().all(|p| p.starts_with(&sb)) {
            for p in &list { let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) }; }
            return !list.iter().any(|p| p.exists());
        }
    }
    let mut from: Vec<u16> = vec![];
    for p in &list { from.extend(p.to_string_lossy().encode_utf16()); from.push(0); }
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    r == 0 && !list.iter().any(|p| p.exists())
}

/* ------------------------------------------------------------ sizes */
pub fn disk_space(p: &Path) -> (u64, u64) {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let root: PathBuf = p.components().take(1).collect::<PathBuf>().join("\\");
    let w = wpath(&root);
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { let _ = GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), Some(&mut total), None); }
    (free, total)
}
/// Total bytes under a folder (does not follow junctions / links, so it never counts something twice).
pub fn dir_size(p: &Path) -> (u64, u64) {
    let (mut bytes, mut files) = (0u64, 0u64);
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
            if m.file_type().is_symlink() { continue; }
            if m.is_dir() { stack.push(e.path()); } else { bytes += m.len(); files += 1; }
        }
    }
    (bytes, files)
}

/* ------------------------------------------------------------ misc */
pub fn hidden_cmd(exe: &Path) -> std::process::Command { let mut c = std::process::Command::new(exe); c.creation_flags(NO_WINDOW); c }
pub fn sys32(exe: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let p = PathBuf::from(root).join("System32").join(exe);
    if p.exists() { p } else { PathBuf::from(exe) }
}
pub fn webview2_version() -> Option<String> {
    const ID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    for (root, path) in [
        (HKEY_LOCAL_MACHINE, format!("SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{ID}")),
        (HKEY_LOCAL_MACHINE, format!("SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{ID}")),
        (HKEY_CURRENT_USER, format!("Software\\Microsoft\\EdgeUpdate\\Clients\\{ID}")),
    ] {
        if let Some(v) = reg_str(root, &path, "pv") { if !v.is_empty() && v != "0.0.0.0" { return Some(v); } }
    }
    None
}
pub fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    n(a) == n(b)
}
