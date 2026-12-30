// Made by Kushagra
//! Put text at the cursor of whatever window has focus.
use crate::config::Text;
use std::thread::sleep;
use std::time::Duration;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

/// Tags our own events so the hook ignores them.
pub const MARK: usize = 0x5645_5242;
const CF_UNICODETEXT: u32 = 13;

fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: MARK } } }
}

fn send(ev: &[INPUT]) -> Result<(), String> {
    let n = unsafe { SendInput(ev.len() as u32, ev.as_ptr(), size_of::<INPUT>() as i32) };
    if n as usize == ev.len() {
        Ok(())
    } else {
        Err("Windows blocked the text (is the target running as administrator?). Use 'Copy last transcript' in the tray menu.".into())
    }
}

pub fn tap_dummy() {
    let _ = send(&[key(0xE8, 0, 0), key(0xE8, 0, KEYEVENTF_KEYUP)]);
}

/// Text typed while Ctrl/Alt/Win is down would fire shortcuts: give the user a moment to let go.
fn wait_for_modifiers() {
    for _ in 0..100 {
        if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().all(|&k| unsafe { GetAsyncKeyState(k as i32) } >= 0) {
            return;
        }
        sleep(Duration::from_millis(10));
    }
}

pub fn insert(hwnd: isize, text: &str, c: &Text) -> Result<(), String> {
    wait_for_modifiers();
    let paste = c.insert == "paste" || (c.insert == "auto" && text.chars().count() > c.paste_above);
    if paste { paste_text(hwnd, text, c) } else { type_text(text, c.type_delay_ms) }
}

fn type_text(text: &str, delay: u64) -> Result<(), String> {
    let mut ev = Vec::new();
    for ch in text.chars() {
        if ch == '\n' {
            // Shift+Enter: a new line without sending the message in chat apps
            ev.extend([key(VK_SHIFT, 0, 0), key(VK_RETURN, 0, 0), key(VK_RETURN, 0, KEYEVENTF_KEYUP), key(VK_SHIFT, 0, KEYEVENTF_KEYUP)]);
        } else {
            for u in ch.encode_utf16(&mut [0; 2]) {
                ev.push(key(0, *u, KEYEVENTF_UNICODE));
                ev.push(key(0, *u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
        if delay > 0 {
            send(&ev)?;
            ev.clear();
            sleep(Duration::from_millis(delay));
        }
    }
    if ev.is_empty() { Ok(()) } else { send(&ev) }
}

fn paste_text(hwnd: isize, text: &str, c: &Text) -> Result<(), String> {
    let old = if c.restore_clipboard { get_clipboard(hwnd) } else { None };
    if !set_clipboard(hwnd, text) {
        return type_text(text, c.type_delay_ms);
    }
    let mut ev = vec![key(VK_CONTROL, 0, 0)];
    if c.paste_with_shift {
        ev.push(key(VK_SHIFT, 0, 0));
    }
    ev.extend([key(0x56, 0, 0), key(0x56, 0, KEYEVENTF_KEYUP)]);
    if c.paste_with_shift {
        ev.push(key(VK_SHIFT, 0, KEYEVENTF_KEYUP));
    }
    ev.push(key(VK_CONTROL, 0, KEYEVENTF_KEYUP));
    let r = send(&ev);
    if let (Some(old), Ok(())) = (old, &r) {
        sleep(Duration::from_millis(400)); // let the target read the clipboard first
        set_clipboard(hwnd, &old);
    }
    r
}

fn open(hwnd: isize) -> bool {
    (0..20).any(|_| {
        let ok = unsafe { OpenClipboard(hwnd as _) } != 0;
        if !ok {
            sleep(Duration::from_millis(10));
        }
        ok
    })
}

/// Only plain text is saved and restored; an image or file on the clipboard is replaced.
fn get_clipboard(hwnd: isize) -> Option<String> {
    if !open(hwnd) {
        return None;
    }
    unsafe {
        let h = GetClipboardData(CF_UNICODETEXT);
        let mut out = None;
        if !h.is_null() {
            let p = GlobalLock(h) as *const u16;
            if !p.is_null() {
                let max = GlobalSize(h) / 2;
                let len = (0..max).find(|&i| *p.add(i) == 0).unwrap_or(max);
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out
    }
}

pub fn set_clipboard(hwnd: isize, text: &str) -> bool {
    let w = super::wide(text);
    if !open(hwnd) {
        return false;
    }
    unsafe {
        EmptyClipboard();
        let mut ok = false;
        let h = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if !h.is_null() {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(h);
                ok = !SetClipboardData(CF_UNICODETEXT, h).is_null();
            }
        }
        CloseClipboard();
        ok
    }
}
