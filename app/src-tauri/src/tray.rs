// Tray icon (next to the clock), its right-click menu, Windows notifications from the icon, and the global hotkey
// for the quick launcher. All of it lives on one small hidden window with its own thread and message loop.
use crate::sys::wide;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum Event { Click, Menu(String), BalloonClick, Hotkey }
type Handler = Arc<dyn Fn(Event) + Send + Sync>;

static HWND_: AtomicIsize = AtomicIsize::new(0);
static HANDLER: OnceLock<Handler> = OnceLock::new();
static MENU: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new()); // (id, label); id "-" = separator
static BALLOON: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static HOTKEY: Mutex<String> = Mutex::new(String::new());
static TIP: Mutex<String> = Mutex::new(String::new());
static ICON: AtomicIsize = AtomicIsize::new(0);

const WM_TRAY: u32 = WM_APP + 10;
const WM_DO_BALLOON: u32 = WM_APP + 11;
const WM_DO_HOTKEY: u32 = WM_APP + 12;
const WM_DO_TIP: u32 = WM_APP + 13;
const HOTKEY_ID: i32 = 7;

fn hwnd() -> Option<HWND> { let h = HWND_.load(Ordering::SeqCst); if h == 0 { None } else { Some(HWND(h as _)) } }
fn fill<const N: usize>(dst: &mut [u16; N], s: &str) { let w: Vec<u16> = s.encode_utf16().take(N - 1).collect(); dst[..w.len()].copy_from_slice(&w); dst[w.len()] = 0; }

fn icon_data(h: HWND) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() };
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = HICON(ICON.load(Ordering::SeqCst) as _);
    fill(&mut d.szTip, &TIP.lock().unwrap());
    d
}
fn add_icon(h: HWND) { unsafe { let d = icon_data(h); if !Shell_NotifyIconW(NIM_ADD, &d).as_bool() { let _ = Shell_NotifyIconW(NIM_MODIFY, &d); } } }

fn load_icon() -> HICON {
    unsafe {
        let inst = windows::Win32::System::LibraryLoader::GetModuleHandleW(PCWSTR::null()).ok().map(|m| HINSTANCE(m.0));
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        for id in [32512usize, 1, 2] {
            if let Ok(h) = LoadImageW(inst, PCWSTR(id as *const u16), IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR) { return HICON(h.0); }
        }
        LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
    }
}

fn parse_hotkey(spec: &str) -> Option<(windows::Win32::UI::Input::KeyboardAndMouse::HOT_KEY_MODIFIERS, u32)> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let mut m = MOD_NOREPEAT;
    let mut vk = 0u32;
    for p in spec.to_lowercase().split('+').map(|s| s.trim()) {
        match p {
            "ctrl" | "control" => m |= MOD_CONTROL,
            "alt" => m |= MOD_ALT,
            "shift" => m |= MOD_SHIFT,
            "win" => m |= MOD_WIN,
            "space" => vk = 0x20,
            k if k.len() == 1 && k.chars().all(|c| c.is_ascii_alphanumeric()) => vk = k.to_ascii_uppercase().as_bytes()[0] as u32,
            k if k.starts_with('f') && k[1..].parse::<u32>().map_or(false, |n| (1..=12).contains(&n)) => vk = 0x6F + k[1..].parse::<u32>().unwrap(),
            _ => return None,
        }
    }
    if vk == 0 || m == MOD_NOREPEAT { None } else { Some((m, vk)) }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    static TASKBAR: OnceLock<u32> = OnceLock::new();
    let taskbar = *TASKBAR.get_or_init(|| { let w = wide("TaskbarCreated"); RegisterWindowMessageW(PCWSTR(w.as_ptr())) });
    let fire = |e: Event| { if let Some(f) = HANDLER.get() { let f = f.clone(); std::thread::spawn(move || f(e)); } };
    match msg {
        WM_TRAY => {
            match lp.0 as u32 {
                WM_LBUTTONUP => fire(Event::Click),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(h),
                NIN_BALLOONUSERCLICK => fire(Event::BalloonClick),
                _ => {}
            }
            LRESULT(0)
        }
        WM_HOTKEY => { if wp.0 as i32 == HOTKEY_ID { fire(Event::Hotkey); } LRESULT(0) }
        WM_DO_BALLOON => {
            let (t, b) = BALLOON.lock().unwrap().clone();
            let mut d = icon_data(h);
            d.uFlags = NIF_INFO;
            fill(&mut d.szInfoTitle, &t);
            fill(&mut d.szInfo, &b);
            d.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
            d.hBalloonIcon = HICON(ICON.load(Ordering::SeqCst) as _);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
            LRESULT(0)
        }
        WM_DO_TIP => { let d = icon_data(h); let _ = Shell_NotifyIconW(NIM_MODIFY, &d); LRESULT(0) }
        WM_DO_HOTKEY => {
            use windows::Win32::UI::Input::KeyboardAndMouse::*;
            let _ = UnregisterHotKey(Some(h), HOTKEY_ID);
            let spec = HOTKEY.lock().unwrap().clone();
            let ok = match parse_hotkey(&spec) { Some((m, vk)) => RegisterHotKey(Some(h), HOTKEY_ID, m, vk).is_ok(), None => spec.is_empty() };
            LRESULT(ok as isize)
        }
        WM_DESTROY => { let d = icon_data(h); let _ = Shell_NotifyIconW(NIM_DELETE, &d); PostQuitMessage(0); LRESULT(0) }
        m if m == taskbar && m != 0 => { add_icon(h); LRESULT(0) } // Explorer restarted: put the icon back
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

unsafe fn show_menu(h: HWND) {
    let Ok(menu) = CreatePopupMenu() else { return };
    let items = MENU.lock().unwrap().clone();
    for (i, (id, label)) in items.iter().enumerate() {
        if id == "-" { let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()); continue; }
        let w = wide(label);
        let flags = if id.starts_with('!') { MF_STRING | MF_GRAYED } else { MF_STRING };
        let _ = AppendMenuW(menu, flags, i + 1, PCWSTR(w.as_ptr()));
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(h); // otherwise the menu does not close when you click elsewhere
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN, pt.x, pt.y, None, h, None).0 as usize;
    let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    if cmd > 0 {
        if let Some((id, _)) = items.get(cmd - 1) {
            if let Some(f) = HANDLER.get() { let (f, id) = (f.clone(), id.clone()); std::thread::spawn(move || f(Event::Menu(id))); }
        }
    }
}

pub fn start(tip: &str, handler: Handler) {
    let _ = HANDLER.set(handler);
    *TIP.lock().unwrap() = tip.to_string();
    std::thread::spawn(|| unsafe {
        let inst = windows::Win32::System::LibraryLoader::GetModuleHandleW(PCWSTR::null()).ok().map(|m| HINSTANCE(m.0)).unwrap_or_default();
        let cls = wide("PrismHubTray");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: PCWSTR(cls.as_ptr()), ..Default::default() };
        RegisterClassW(&wc);
        let title = wide("Prism Hub tray");
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr()), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(inst), None) else { crate::log("tray: no window"); return };
        HWND_.store(h.0 as isize, Ordering::SeqCst);
        ICON.store(load_icon().0 as isize, Ordering::SeqCst);
        add_icon(h);
        crate::log("tray ready");
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    });
    // wait (briefly) until the window exists, so a hotkey set right after start works
    for _ in 0..100 { if hwnd().is_some() { break; } std::thread::sleep(std::time::Duration::from_millis(10)); }
}
pub fn set_menu(items: Vec<(String, String)>) { *MENU.lock().unwrap() = items; }
pub fn tip(s: &str) { *TIP.lock().unwrap() = s.chars().take(120).collect(); if let Some(h) = hwnd() { unsafe { let _ = PostMessageW(Some(h), WM_DO_TIP, WPARAM(0), LPARAM(0)); } } }
pub fn balloon(title: &str, text: &str) {
    *BALLOON.lock().unwrap() = (title.to_string(), text.to_string());
    if let Some(h) = hwnd() { unsafe { let _ = PostMessageW(Some(h), WM_DO_BALLOON, WPARAM(0), LPARAM(0)); } }
}
/// Register the quick-launcher hotkey ("ctrl+alt+p"; "" = none). false = another program already uses it.
pub fn set_hotkey(spec: &str) -> bool {
    *HOTKEY.lock().unwrap() = spec.to_string();
    match hwnd() { Some(h) => unsafe { SendMessageW(h, WM_DO_HOTKEY, None, None).0 != 0 }, None => false }
}
pub fn valid_hotkey(spec: &str) -> bool { parse_hotkey(spec).is_some() }
pub fn quit() { if let Some(h) = hwnd() { unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }
