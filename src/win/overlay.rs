// Made by Kushagra
//! The little pill: a per-pixel-alpha window that never takes focus. Also draws the tray icons.
use super::{State, wide};
use crate::config::{Config, Rgb};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static LEVEL: AtomicU32 = AtomicU32::new(0);
pub fn set_level(v: f32) {
    LEVEL.store(v.to_bits(), Ordering::Relaxed);
}

#[derive(Clone)]
struct Look {
    cfg: Config,
    state: State,
    history: Vec<f32>,
    drag: Option<(POINT, RECT, bool)>,
    tick: u32,
}

thread_local! {
    static LOOK: RefCell<Look> = RefCell::new(Look { cfg: Config::default(), state: State::Loading, history: Vec::new(), drag: None, tick: 0 });
}

pub struct Overlay {
    hwnd: HWND,
}

impl Overlay {
    pub fn new(instance: HINSTANCE) -> Overlay {
        unsafe {
            let class = wide("AbsoluteFlowOverlay");
            let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_SIZEALL), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            let ex = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
            let hwnd = CreateWindowExW(ex, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 1, 1, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
            Overlay { hwnd }
        }
    }

    /// Show, hide, move and repaint according to the settings and state.
    pub fn refresh(&self, cfg: &Config, state: State) {
        let o = &cfg.overlay;
        let dragging = LOOK.with(|l| {
            let mut l = l.borrow_mut();
            l.cfg = cfg.clone();
            l.state = state;
            if state != State::Recording {
                l.history.clear();
            }
            l.drag.is_some()
        });
        let visible = o.unlocked || (o.enabled && matches!(state, State::Recording | State::Working));
        unsafe {
            let ex = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let ex = if o.unlocked { ex & !WS_EX_TRANSPARENT } else { ex | WS_EX_TRANSPARENT };
            SetWindowLongW(self.hwnd, GWL_EXSTYLE, ex as i32);
            if !visible {
                KillTimer(self.hwnd, 1);
                ShowWindow(self.hwnd, SW_HIDE);
                return;
            }
            if !dragging {
                let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                let x = (o.x * sw as f32) as i32 - o.width as i32 / 2;
                let y = (o.y * sh as f32) as i32 - o.height as i32 / 2;
                SetWindowPos(self.hwnd, HWND_TOPMOST, x.clamp(0, (sw - o.width as i32).max(0)), y.clamp(0, (sh - o.height as i32).max(0)), o.width as i32, o.height as i32, SWP_NOACTIVATE);
            }
            paint(self.hwnd);
            ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetTimer(self.hwnd, 1, 40, None);
        }
    }
}

/// Signed distance to a rounded rectangle of size w x h, at pixel (x, y).
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0);
    let (dx, dy) = ((x - w / 2.0).abs() - (w / 2.0 - r), (y - h / 2.0).abs() - (h / 2.0 - r));
    (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8)
}

fn pixels(look: &mut Look, w: usize, h: usize) -> Vec<u32> {
    let c = &look.cfg;
    let (t, o) = (&c.theme, &c.overlay);
    let n = o.bars as usize;
    look.tick += 1;
    if look.state == State::Recording {
        let level = f32::from_bits(LEVEL.load(Ordering::Relaxed));
        look.history.push((level * 9.0).sqrt().min(1.0));
    }
    let extra = look.history.len().saturating_sub(n);
    look.history.drain(..extra);
    let pad = (h as f32 * 0.5).min(w as f32 * 0.2);
    let slot = (w as f32 - 2.0 * pad) / n as f32;
    let color = if look.state == State::Recording { t.recording } else { t.accent };
    let bars: Vec<f32> = (0..n)
        .map(|i| {
            let v = match look.state {
                State::Recording => (i + look.history.len()).checked_sub(n).map_or(0.0, |j| look.history[j]),
                State::Working => 0.3 + 0.3 * ((look.tick as f32 * 0.35) - i as f32 * 0.6).sin(),
                _ => 0.25,
            };
            (h as f32 * 0.62 * v).max(slot.min(4.0) * 0.6)
        })
        .collect();
    let mut out = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = rounded(px, py, w as f32, h as f32, o.radius);
            let alpha = (0.5 - d).clamp(0.0, 1.0) * o.opacity;
            if alpha <= 0.0 {
                continue;
            }
            let mut rgb = if o.border > 0.0 { mix(t.panel, t.border, (d + o.border + 0.5).clamp(0.0, 1.0)) } else { t.panel };
            let i = ((px - pad) / slot).floor();
            if i >= 0.0 && (i as usize) < n {
                let bw = (slot * 0.55).max(1.0);
                let bh = bars[i as usize];
                let bd = rounded(px - (pad + i * slot + (slot - bw) / 2.0), py - (h as f32 - bh) / 2.0, bw, bh, bw / 2.0);
                rgb = mix(rgb, color, (0.5 - bd).clamp(0.0, 1.0));
            }
            // premultiplied BGRA
            let p = |v: u8| (v as f32 * alpha) as u32;
            out[y * w + x] = ((alpha * 255.0) as u32) << 24 | p(rgb[0]) << 16 | p(rgb[1]) << 8 | p(rgb[2]);
        }
    }
    out
}

/// A 32-bit top-down bitmap holding `px`.
unsafe fn bitmap(dc: HDC, w: i32, h: i32, px: &[u32]) -> HBITMAP {
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !bmp.is_null() {
            std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
        }
        bmp
    }
}

unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w <= 0 || h <= 0 {
            return;
        }
        let Some(px) = LOOK.with(|l| l.try_borrow_mut().ok().map(|mut l| pixels(&mut l, w as usize, h as usize))) else { return };
        let screen = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(screen);
        let bmp = bitmap(mem, w, h, &px);
        let old = SelectObject(mem, bmp);
        let (size, src) = (SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        UpdateLayeredWindow(hwnd, screen, std::ptr::null(), &size, mem, &src, 0, &blend, ULW_ALPHA);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TIMER => paint(hwnd),
            // Unlocked: drag to move; drag the bottom-right corner to resize.
            WM_LBUTTONDOWN => {
                let mut p = POINT { x: 0, y: 0 };
                let mut r: RECT = std::mem::zeroed();
                GetCursorPos(&mut p);
                GetWindowRect(hwnd, &mut r);
                let resize = p.x > r.right - 16 && p.y > r.bottom - 16;
                LOOK.with(|l| l.borrow_mut().drag = Some((p, r, resize)));
                SetCapture(hwnd);
            }
            WM_MOUSEMOVE => {
                if let Some((start, r, resize)) = LOOK.with(|l| l.borrow().drag) {
                    let mut p = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut p);
                    let (dx, dy) = (p.x - start.x, p.y - start.y);
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    let (x, y, w, h) = if resize {
                        (r.left, r.top, (w + dx).clamp(24, 900), (h + dy).clamp(12, 300))
                    } else {
                        (r.left + dx, r.top + dy, w, h)
                    };
                    SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
                    paint(hwnd);
                }
            }
            WM_LBUTTONUP => {
                if LOOK.with(|l| l.borrow_mut().drag.take()).is_some() {
                    ReleaseCapture();
                    let mut r: RECT = std::mem::zeroed();
                    GetWindowRect(hwnd, &mut r);
                    let mut c = Config::load();
                    c.overlay.width = (r.right - r.left) as u32;
                    c.overlay.height = (r.bottom - r.top) as u32;
                    c.overlay.x = (r.left + r.right) as f32 / 2.0 / GetSystemMetrics(SM_CXSCREEN) as f32;
                    c.overlay.y = (r.top + r.bottom) as f32 / 2.0 / GetSystemMetrics(SM_CYSCREEN) as f32;
                    let _ = c.sanitize().save();
                }
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}

pub fn icon(bg: Rgb, fg: Rgb) -> HICON {
    const S: i32 = 32;
    let px: Vec<u32> = crate::logo::rgba(S as usize, bg, fg)
        .chunks_exact(4)
        .map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]]))
        .collect();
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        let colour = bitmap(dc, S, S, &px);
        let mask = CreateBitmap(S, S, 1, 1, [0u8; 128].as_ptr().cast());
        let info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colour };
        let h = CreateIconIndirect(&info);
        DeleteObject(colour);
        DeleteObject(mask);
        ReleaseDC(std::ptr::null_mut(), dc);
        h
    }
}
