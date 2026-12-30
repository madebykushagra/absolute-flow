// Made by Kushagra
//! Owns the microphone and the model, off the UI thread.
use super::{State, WM_ERROR, WM_STATE, inject, overlay};
use crate::config::{Config, app_dir};
use crate::engine::Engine;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Diagnostics::Debug::Beep;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

pub enum Msg {
    Start,
    Stop,
    Cancel,
    CopyLast,
    Reload(Box<Config>),
    Audio(Vec<f32>),
}

struct Worker {
    hwnd: isize,
    cfg: Config,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    mic: Option<crate::audio::Mic>,
    pre: VecDeque<f32>,
    last: String,
}

pub fn spawn(hwnd: isize, cfg: Config) -> Sender<Msg> {
    let (tx, rx) = channel();
    let own = tx.clone();
    // built on its own thread: an audio stream cannot move between threads
    std::thread::spawn(move || Worker { hwnd, cfg, tx: own, rx, mic: None, pre: VecDeque::new(), last: String::new() }.run());
    tx
}

impl Worker {
    fn state(&self, s: State) {
        unsafe { PostMessageW(self.hwnd as _, WM_STATE, s as usize, 0) };
    }

    fn error(&self, text: String) {
        let _ = std::fs::write(app_dir().join("last-error.txt"), &text);
        let p = Box::into_raw(Box::new(text));
        unsafe {
            if PostMessageW(self.hwnd as _, WM_ERROR, 0, p as isize) == 0 {
                drop(Box::from_raw(p));
            }
        }
    }

    /// Set the mic up ahead of time, so a key press only has to start it.
    fn prepare_mic(&mut self) -> Result<(), String> {
        if self.mic.is_none() {
            let tx = self.tx.clone();
            self.mic = Some(crate::audio::open(&self.cfg.audio.device, move |c| {
                let _ = tx.send(Msg::Audio(c));
            })?);
        }
        Ok(())
    }

    fn open_mic(&mut self) -> bool {
        if self.mic.as_ref().is_some_and(|m| m.stale(&self.cfg.audio.device)) {
            self.mic = None;
        }
        // if the prepared mic will not start, set it up afresh once
        let mut result = self.start_mic();
        if result.is_err() {
            self.mic = None;
            result = self.start_mic();
        }
        match result {
            Ok(()) => true,
            Err(e) => {
                self.mic = None;
                self.error(e);
                false
            }
        }
    }

    fn start_mic(&mut self) -> Result<(), String> {
        self.prepare_mic()?;
        self.mic.as_ref().map_or(Ok(()), |m| m.play())
    }

    /// Stop listening but stay set up.
    fn mic_idle(&mut self) {
        if !self.cfg.audio.keep_open {
            if self.mic.as_ref().is_some_and(|m| m.pause().is_err()) {
                self.mic = None;
            }
            self.pre.clear();
        }
    }

    /// Ready the mic while idle; errors are reported when you actually dictate.
    fn warm_mic(&mut self) {
        if self.cfg.audio.keep_open {
            self.open_mic();
        } else {
            let _ = self.prepare_mic();
        }
    }

    fn reload(&mut self, engine: &mut Engine, cfg: Config) {
        if cfg.engine.threads != self.cfg.engine.threads {
            engine.set_threads(cfg.engine.threads);
        }
        if cfg.audio.device != self.cfg.audio.device || cfg.audio.keep_open != self.cfg.audio.keep_open {
            self.mic = None;
            self.pre.clear();
        }
        self.cfg = cfg;
        self.warm_mic();
    }

    fn run(mut self) {
        let mut engine = match Engine::load(self.cfg.engine.threads) {
            Ok(e) => e,
            Err(e) => return self.error(e),
        };
        self.warm_mic();
        // Keys pressed while the model was loading are stale.
        while self.rx.try_recv().is_ok() {}
        self.state(State::Idle);
        while let Ok(msg) = self.rx.recv() {
            match msg {
                Msg::Start => {
                    let mut pending = self.dictate(&engine);
                    self.mic_idle();
                    self.state(State::Idle);
                    if let Some(c) = pending.take() {
                        self.reload(&mut engine, c);
                    }
                }
                Msg::Audio(c) if self.cfg.audio.keep_open => {
                    // only arrives when idle with the mic kept open: remember the last moment
                    self.pre.extend(c);
                    let keep = self.cfg.audio.pre_roll_ms as usize * 16;
                    while self.pre.len() > keep {
                        self.pre.pop_front();
                    }
                }
                Msg::CopyLast => {
                    if !inject::set_clipboard(self.hwnd, &self.last) {
                        self.error("Could not open the clipboard".into());
                    }
                }
                Msg::Reload(c) => self.reload(&mut engine, *c),
                Msg::Stop | Msg::Cancel | Msg::Audio(_) => {}
            }
        }
    }

    /// Record until Stop, then transcribe and insert. Returns a config that arrived meanwhile.
    fn dictate(&mut self, engine: &Engine) -> Option<Config> {
        let cfg = self.cfg.clone();
        let mut take = match engine.start(&cfg) {
            Ok(t) => t,
            Err(e) => {
                self.error(e);
                return None;
            }
        };
        let pre: Vec<f32> = self.pre.drain(..).collect();
        if !self.open_mic() {
            return None;
        }
        self.state(State::Recording);
        if cfg.audio.sounds {
            std::thread::spawn(|| unsafe { Beep(880, 60) });
        }
        take.push(&pre);
        let mut newer = None;
        let started = Instant::now();
        let limit = started + Duration::from_secs(cfg.audio.max_seconds as u64);
        let mut end: Option<Instant> = None;
        let mut held = Duration::ZERO;
        let mut buf = Vec::new();
        loop {
            let now = Instant::now();
            let deadline = end.unwrap_or(limit);
            if now >= deadline {
                if end.is_some() {
                    break;
                }
                end = Some(now);
                held = now - started;
                continue;
            }
            match self.rx.recv_timeout(deadline - now) {
                Ok(Msg::Audio(c)) => {
                    let start = buf.len();
                    buf.extend(c.iter().map(|s| (s * cfg.audio.gain).clamp(-1.0, 1.0)));
                    let new = &buf[start..];
                    overlay::set_level((new.iter().map(|v| v * v).sum::<f32>() / new.len().max(1) as f32).sqrt());
                }
                Ok(Msg::Stop) if end.is_none() => {
                    held = started.elapsed();
                    end = Some(Instant::now() + Duration::from_millis(cfg.audio.tail_ms as u64));
                }
                Ok(Msg::Cancel) => return newer,
                Ok(Msg::Reload(c)) => newer = Some(*c),
                Ok(_) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return newer,
            }
            // decode in 100 ms steps, during pauses, while the key is still held
            if buf.len() >= 1600 {
                take.push(&buf);
                buf.clear();
            }
        }
        self.mic_idle();
        if cfg.audio.sounds {
            std::thread::spawn(|| unsafe { Beep(587, 60) });
        }
        if held < Duration::from_millis(cfg.audio.min_ms as u64) {
            return newer; // an accidental tap
        }
        self.state(State::Working);
        take.push(&buf);
        let out = crate::text::process(&take.finish(), &cfg.text);
        if out.is_empty() {
            return newer;
        }
        self.last = out.clone();
        if cfg.text.history {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(app_dir().join("history.txt")) {
                let _ = writeln!(f, "{}", out.trim_end().replace('\n', " "));
            }
        }
        if let Err(e) = inject::insert(self.hwnd, &out, &cfg.text) {
            self.error(e);
        }
        newer
    }
}
