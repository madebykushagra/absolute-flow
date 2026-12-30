// Made by Kushagra
//! The background agent.
mod inject;
mod overlay;
mod worker;

use crate::logo::{BLACK, GREY, WHITE};
use crate::config::{self, Config};
use crate::keys::{Action, Combo, DOUBLE_TAP_MS, Edge, Hybrid};
use std::cell::RefCell;
use std::sync::mpsc::Sender;
use std::time::Instant;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, OpenMutexW};
const SYNCHRONIZATION_SYNCHRONIZE: u32 = 0x0010_0000;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const WM_STATE: u32 = WM_APP + 1; // wparam: State
pub const WM_ERROR: u32 = WM_APP + 2; // lparam: Box<String>
const WM_TRAY: u32 = WM_APP + 3;
const WM_EDGE: u32 = WM_APP + 4; // wparam: 1 pressed, 0 released, 2 cancel
const TAP_TIMER: usize = 2; // timer 1 watches the config

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Loading,
    Idle,
    Recording,
    Working,
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn attach_console() {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

struct App {
    hwnd: HWND,
    cfg: Config,
    stamp: Option<std::time::SystemTime>,
    tx: Sender<worker::Msg>,
    state: State,
    combo: Combo,
    hybrid: Hybrid,
    paused: bool,
    overlay: overlay::Overlay,
    icons: [HICON; 3],
    settings: Option<std::process::Child>,
    taskbar_created: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Run `f` on the app unless it is already borrowed (re-entrant window messages).
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn run() {
    unsafe {
        let name = wide("Local\\AbsoluteFlowDictationAgent");
        CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // already running: just open its settings
            spawn_settings();
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(std::ptr::null());
        let class = wide("AbsoluteFlowAgent");
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: instance, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        // A hidden top-level window (not message-only) so TaskbarCreated broadcasts arrive.
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());

        let cfg = Config::load();
        let first_run = config::modified().is_none();
        if first_run {
            let _ = cfg.save();
        }
        let tx = worker::spawn(hwnd as isize, cfg.clone());
        let t = &cfg.theme;
        let icons = [overlay::icon(BLACK, GREY), overlay::icon(BLACK, WHITE), overlay::icon(WHITE, BLACK)];
        let app = App {
            hwnd,
            overlay: overlay::Overlay::new(instance),
            stamp: config::modified(),
            tx,
            state: State::Loading,
            combo: Combo::default(),
            hybrid: Hybrid::default(),
            paused: false,
            icons,
            settings: None,
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            cfg,
        };
        app.tray(NIM_ADD);
        APP.with(|a| *a.borrow_mut() = Some(app));
        with(|a| a.overlay.refresh(&a.cfg, a.state));
        if first_run {
            with(|a| a.open_settings());
        }

        SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), instance, 0);
        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), instance, 0);
        SetTimer(hwnd, 1, 500, None); // config watcher

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with(|a| a.tray(NIM_DELETE));
    }
}

/// Returns true if the key must not reach other apps. Must stay fast: Windows drops slow hooks.
fn on_key(vk: u32, down: bool) -> bool {
    with(|a| {
        // While Settings is recording a new hotkey, every key must pass through untouched.
        if a.paused || capturing() {
            a.combo.reset();
            return false;
        }
        if down && vk == a.cfg.hotkey.cancel_key && a.state == State::Recording {
            a.hybrid.reset();
            unsafe { PostMessageW(a.hwnd, WM_EDGE, 2, 0) };
            return true;
        }
        let (edge, hide) = a.combo.event(&a.cfg.hotkey.keys, vk, down, a.cfg.hotkey.swallow);
        if edge != Edge::None {
            unsafe { PostMessageW(a.hwnd, WM_EDGE, (edge == Edge::Pressed) as usize, 0) };
            // Stop a lone Win / Alt release from opening the Start menu or a menu bar.
            if edge == Edge::Pressed && a.cfg.hotkey.keys.iter().any(|k| matches!(k, 0x5B | 0x5C | 0xA4 | 0xA5)) {
                inject::tap_dummy();
            }
        }
        hide
    })
    .unwrap_or(false)
}

unsafe extern "system" fn key_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let k = &*(lp as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != inject::MARK {
                let down = matches!(wp as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
                if on_key(k.vkCode, down) {
                    return 1;
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
    }
}

unsafe extern "system" fn mouse_hook(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 {
            let m = &*(lp as *const MSLLHOOKSTRUCT);
            let x = if (m.mouseData >> 16) == 1 { VK_XBUTTON1 } else { VK_XBUTTON2 } as u32;
            let ev = match wp as u32 {
                WM_MBUTTONDOWN => Some((VK_MBUTTON as u32, true)),
                WM_MBUTTONUP => Some((VK_MBUTTON as u32, false)),
                WM_XBUTTONDOWN => Some((x, true)),
                WM_XBUTTONUP => Some((x, false)),
                _ => None,
            };
            if ev.is_some_and(|(vk, down)| on_key(vk, down)) {
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
    }
}

impl App {
    fn edge(&mut self, what: usize) {
        use worker::Msg;
        let recording = self.state == State::Recording;
        if self.cfg.hotkey.double_tap && what != 2 {
            let now = Instant::now();
            let action = if what == 1 { self.hybrid.press(now) } else { self.hybrid.release(now) };
            unsafe { KillTimer(self.hwnd, TAP_TIMER) };
            self.act(action);
            return;
        }
        match (what, self.cfg.hotkey.toggle) {
            (2, _) if recording => {
                let _ = self.tx.send(Msg::Cancel);
            }
            (1, false) => {
                let _ = self.tx.send(Msg::Start);
            }
            (1, true) => {
                let _ = self.tx.send(if recording { Msg::Stop } else { Msg::Start });
            }
            (0, false) => {
                let _ = self.tx.send(Msg::Stop);
            }
            _ => {}
        }
    }

    fn act(&mut self, action: Action) {
        use worker::Msg;
        let msg = match action {
            Action::Start => Msg::Start,
            Action::Stop => Msg::Stop,
            Action::Cancel => Msg::Cancel,
            Action::Wait => {
                unsafe { SetTimer(self.hwnd, TAP_TIMER, DOUBLE_TAP_MS, None) };
                return;
            }
            Action::None => return,
        };
        let _ = self.tx.send(msg);
    }

    /// The double-tap window closed without a second press.
    fn tap_timeout(&mut self) {
        unsafe { KillTimer(self.hwnd, TAP_TIMER) };
        let action = self.hybrid.timeout();
        self.act(action);
    }

    fn set_state(&mut self, s: State) {
        if matches!(self.state, State::Recording | State::Loading) && s != State::Recording {
            self.hybrid.ended();
        }
        self.state = s;
        self.tray(NIM_MODIFY);
        self.overlay.refresh(&self.cfg, s);
    }

    fn tray_data(&self) -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = self.hwnd;
        d.uID = 1;
        d
    }

    fn tray(&self, action: NOTIFY_ICON_MESSAGE) {
        let mut d = self.tray_data();
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = self.icons[match self.state {
            State::Recording => 2,
            State::Idle if !self.paused => 1,
            _ => 0,
        }];
        let status = match self.state {
            _ if self.paused => "paused".into(),
            State::Loading => "loading".into(),
            State::Recording => "listening".into(),
            State::Working => "transcribing".into(),
            State::Idle => {
                let how = if self.cfg.hotkey.double_tap { "hold or double-tap" } else { "hold" };
                format!("{how} {}", crate::keys::combo(&self.cfg.hotkey.keys))
            }
        };
        let tip = wide(&format!("{} - {status}", self.cfg.app_name));
        let n = tip.len().min(127);
        d.szTip[..n].copy_from_slice(&tip[..n]);
        unsafe { Shell_NotifyIconW(action, &d) };
    }

    fn balloon(&self, text: &str) {
        let mut d = self.tray_data();
        d.uFlags = NIF_INFO;
        for (dst, src) in [(&mut d.szInfo[..], wide(text)), (&mut d.szInfoTitle[..], wide(&self.cfg.app_name))] {
            let n = src.len().min(dst.len() - 1);
            dst[..n].copy_from_slice(&src[..n]);
        }
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
    }

    fn reload(&mut self) {
        let stamp = config::modified();
        if stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        let old_mode = (self.cfg.hotkey.toggle, self.cfg.hotkey.double_tap);
        self.cfg = Config::load();
        if old_mode != (self.cfg.hotkey.toggle, self.cfg.hotkey.double_tap) {
            // a recording started under the old mode cannot be stopped by the new one
            self.hybrid.reset();
            let _ = self.tx.send(worker::Msg::Cancel);
        }
        self.combo.reset();
        let _ = self.tx.send(worker::Msg::Reload(Box::new(self.cfg.clone())));
        let t = &self.cfg.theme;
        let icons = [overlay::icon(BLACK, GREY), overlay::icon(BLACK, WHITE), overlay::icon(WHITE, BLACK)];
        let old = std::mem::replace(&mut self.icons, icons);
        self.tray(NIM_MODIFY);
        old.iter().for_each(|&i| unsafe {
            DestroyIcon(i);
        });
        self.overlay.refresh(&self.cfg, self.state);
    }

    fn open_settings(&mut self) {
        if let Some(c) = &mut self.settings {
            if matches!(c.try_wait(), Ok(None)) {
                unsafe {
                    let title = wide(&self.cfg.app_name);
                    let w = FindWindowW(std::ptr::null(), title.as_ptr());
                    if !w.is_null() {
                        ShowWindow(w, SW_RESTORE);
                        SetForegroundWindow(w);
                    }
                }
                return;
            }
        }
        self.settings = spawn_settings();
    }
}

pub const CAPTURE_MUTEX: &str = "Local\\AbsoluteFlowCapturingHotkey";

fn capturing() -> bool {
    unsafe {
        let h = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(CAPTURE_MUTEX).as_ptr());
        if !h.is_null() {
            CloseHandle(h);
        }
        !h.is_null()
    }
}

fn spawn_settings() -> Option<std::process::Child> {
    std::process::Command::new(std::env::current_exe().ok()?).arg("--settings").spawn().ok()
}

/// The menu runs its own message loop, so the app must not be borrowed while it is open.
fn menu(hwnd: HWND) {
    let Some(paused) = with(|a| a.paused) else { return };
    let id = unsafe {
        let m = CreatePopupMenu();
        for (id, label) in [(1, "Settings"), (2, "Copy last transcript"), (3, if paused { "Resume" } else { "Pause" }), (0, ""), (4, "Quit")] {
            AppendMenuW(m, if id == 0 { MF_SEPARATOR } else { MF_STRING }, id, wide(label).as_ptr());
        }
        AppendMenuW(m, MF_STRING | MF_GRAYED, 0, wide("Made by Kushagra").as_ptr());
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, std::ptr::null());
        DestroyMenu(m);
        id
    };
    with(|a| match id {
        1 => a.open_settings(),
        2 => {
            let _ = a.tx.send(worker::Msg::CopyLast);
        }
        3 => {
            a.paused = !a.paused;
            a.combo.reset();
            a.hybrid.reset();
            let _ = a.tx.send(worker::Msg::Cancel);
            a.tray(NIM_MODIFY);
        }
        4 => unsafe {
            PostQuitMessage(0);
        },
        _ => {}
    });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_EDGE => {
                with(|a| a.edge(wp));
            }
            WM_STATE => {
                let s = [State::Loading, State::Idle, State::Recording, State::Working][wp.min(3)];
                with(|a| a.set_state(s));
            }
            WM_ERROR => {
                let text = Box::from_raw(lp as *mut String);
                with(|a| a.balloon(&text));
            }
            WM_TRAY => match lp as u32 {
                WM_LBUTTONUP => {
                    with(|a| a.open_settings());
                }
                WM_RBUTTONUP => menu(hwnd),
                _ => {}
            },
            WM_TIMER => {
                with(|a| if wp == TAP_TIMER { a.tap_timeout() } else { a.reload() });
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => {
                if with(|a| msg == a.taskbar_created) == Some(true) {
                    with(|a| a.tray(NIM_ADD));
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
        }
        0
    }
}
