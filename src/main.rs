// Made by Kushagra
//! Absolute Flow: offline push-to-talk dictation. One exe, two roles:
//!   (no args)   background agent: hotkey, microphone, overlay, tray. Pure Win32.
//!   --settings  the settings window. A separate process, so it costs nothing when closed.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod audio;
mod config;
mod engine;
mod keys;
mod logo;
mod text;
mod ui;
#[cfg(windows)]
mod win;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--settings") => ui::run(),
        Some("--transcribe") => {
            #[cfg(windows)]
            win::attach_console();
            match args.get(1).ok_or_else(|| "usage: \"Absolute Flow.exe\" --transcribe file.wav".to_string()).and_then(|p| transcribe(p)) {
                Ok(t) => println!("{t}"),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        _ => {
            #[cfg(windows)]
            win::run();
            #[cfg(not(windows))]
            eprintln!("The background agent is Windows-only. Try --settings or --transcribe file.wav");
        }
    }
}

fn transcribe(path: &str) -> Result<String, String> {
    let cfg = config::Config::load();
    let pcm = audio::read_wav(path)?;
    let engine = engine::Engine::load(cfg.engine.threads)?;
    let t = std::time::Instant::now();
    let mut s = engine.start(&cfg)?;
    s.push(&pcm);
    let raw = s.finish();
    eprintln!("audio {:.2}s, decoded in {:.2}s", pcm.len() as f32 / 16000.0, t.elapsed().as_secs_f32());
    Ok(text::process(&raw, &cfg.text))
}
