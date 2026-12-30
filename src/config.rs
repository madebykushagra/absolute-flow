// Made by Kushagra
//! Every setting, in one human-readable file (config.toml, next to the exe).
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub type Rgb = [u8; 3];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub app_name: String,
    pub hotkey: Hotkey,
    pub theme: Theme,
    pub overlay: Overlay,
    pub text: Text,
    pub audio: Audio,
    pub engine: EngineCfg,
    pub window: Window,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Hotkey {
    /// Windows virtual-key codes; all must be down together.
    pub keys: Vec<u32>,
    pub cancel_key: u32,
    pub toggle: bool,
    /// Hold to talk, or double-tap to record hands-free. Takes priority over `toggle`.
    pub double_tap: bool,
    /// Keep the hotkey from reaching the focused app.
    pub swallow: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Theme {
    pub background: Rgb,
    pub panel: Rgb,
    pub field: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub recording: Rgb,
    pub radius: f32,
    pub spacing: f32,
    pub font_size: f32,
    pub scale: f32,
    /// Path to a .ttf / .otf; empty = Segoe UI.
    pub font_path: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Overlay {
    pub enabled: bool,
    pub width: u32,
    pub height: u32,
    pub radius: f32,
    pub opacity: f32,
    /// Centre of the pill as a fraction of the screen.
    pub x: f32,
    pub y: f32,
    pub bars: u32,
    pub border: f32,
    /// While true the pill stays on screen and can be dragged / resized.
    pub unlocked: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Text {
    pub capitals: bool,
    pub punctuation: bool,
    /// Keep the "..." the model adds when a sentence sounds unfinished.
    pub ellipsis: bool,
    pub trailing_space: bool,
    /// "auto" | "type" | "paste"
    pub insert: String,
    pub paste_above: usize,
    pub paste_with_shift: bool,
    pub restore_clipboard: bool,
    pub type_delay_ms: u64,
    pub replacements: Vec<Replacement>,
    pub history: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Audio {
    /// Device name; empty = Windows default.
    pub device: String,
    /// Keep the mic open so the first syllable is never clipped.
    pub keep_open: bool,
    pub pre_roll_ms: u32,
    pub tail_ms: u32,
    pub min_ms: u32,
    pub max_seconds: u32,
    pub gain: f32,
    pub sounds: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct EngineCfg {
    pub threads: usize,
    pub beam: usize,
    /// Words to favour (names, jargon).
    pub hotwords: Vec<String>,
    pub hotword_score: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Window {
    pub width: f32,
    pub height: f32,
    pub sidebar: f32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            app_name: "Absolute Flow".into(),
            hotkey: Default::default(),
            theme: Default::default(),
            overlay: Default::default(),
            text: Default::default(),
            audio: Default::default(),
            engine: Default::default(),
            window: Default::default(),
        }
    }
}
impl Default for Hotkey {
    fn default() -> Self {
        Hotkey { keys: vec![0xA3], cancel_key: 0x1B, toggle: false, double_tap: false, swallow: true } // Right Ctrl, Esc
    }
}
impl Default for Theme {
    fn default() -> Self {
        PRESETS[0].1()
    }
}

fn theme(background: Rgb, panel: Rgb, field: Rgb, border: Rgb, text: Rgb, muted: Rgb, accent: Rgb) -> Theme {
    Theme { background, panel, field, border, text, muted, accent, recording: [255, 82, 82], radius: 8.0, spacing: 10.0, font_size: 14.0, scale: 1.0, font_path: String::new() }
}

pub const PRESETS: [(&str, fn() -> Theme); 4] = [
    ("Graphite", || theme([14, 15, 17], [20, 21, 24], [30, 32, 36], [42, 44, 50], [232, 233, 236], [134, 138, 148], [124, 140, 255])),
    ("Obsidian", || theme([0, 0, 0], [10, 10, 10], [22, 22, 22], [36, 36, 36], [240, 240, 240], [128, 128, 128], [255, 255, 255])),
    ("Forest", || theme([11, 16, 14], [16, 23, 20], [24, 35, 30], [36, 52, 44], [224, 236, 230], [126, 148, 138], [72, 201, 142])),
    ("Ember", || theme([18, 14, 12], [26, 20, 17], [38, 30, 25], [56, 44, 36], [240, 231, 224], [160, 143, 130], [255, 145, 77])),
];

impl Default for Overlay {
    fn default() -> Self {
        Overlay { enabled: true, width: 132, height: 36, radius: 18.0, opacity: 0.95, x: 0.5, y: 0.9, bars: 11, border: 1.0, unlocked: false }
    }
}
impl Default for Text {
    fn default() -> Self {
        Text { capitals: true, punctuation: true, ellipsis: false, trailing_space: true, insert: "auto".into(), paste_above: 200, paste_with_shift: false, restore_clipboard: true, type_delay_ms: 0, replacements: Vec::new(), history: false }
    }
}
impl Default for Audio {
    fn default() -> Self {
        Audio { device: String::new(), keep_open: false, pre_roll_ms: 300, tail_ms: 250, min_ms: 250, max_seconds: 120, gain: 1.0, sounds: false }
    }
}
impl Default for EngineCfg {
    fn default() -> Self {
        EngineCfg { threads: 2, beam: 4, hotwords: Vec::new(), hotword_score: 1.5 }
    }
}
impl Default for Window {
    fn default() -> Self {
        Window { width: 820.0, height: 580.0, sidebar: 170.0 }
    }
}

/// The folder the exe lives in (portable install).
pub fn app_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Into::into)).unwrap_or_else(|| ".".into())
}
pub fn path() -> PathBuf {
    app_dir().join("config.toml")
}

impl Config {
    /// Keep hand-edited values inside ranges that cannot break the app.
    pub fn sanitize(mut self) -> Self {
        let t = &mut self.theme;
        t.radius = t.radius.clamp(0.0, 30.0);
        t.spacing = t.spacing.clamp(2.0, 30.0);
        t.font_size = t.font_size.clamp(9.0, 32.0);
        t.scale = t.scale.clamp(0.6, 2.5);
        let o = &mut self.overlay;
        o.width = o.width.clamp(24, 900);
        o.height = o.height.clamp(12, 300);
        o.opacity = o.opacity.clamp(0.1, 1.0);
        o.x = o.x.clamp(0.0, 1.0);
        o.y = o.y.clamp(0.0, 1.0);
        o.bars = o.bars.clamp(1, 60);
        self.engine.threads = self.engine.threads.clamp(1, 16);
        self.engine.beam = self.engine.beam.clamp(1, 8);
        self.audio.max_seconds = self.audio.max_seconds.clamp(5, 900);
        self.window.width = self.window.width.clamp(520.0, 4000.0);
        self.window.height = self.window.height.clamp(360.0, 3000.0);
        self.window.sidebar = self.window.sidebar.clamp(110.0, 400.0);
        if self.hotkey.keys.is_empty() {
            self.hotkey.keys = Hotkey::default().keys;
        }
        self
    }

    /// Missing file: defaults. Broken file: keep a copy as config.bad.toml, then defaults.
    pub fn load() -> Config {
        let Ok(s) = std::fs::read_to_string(path()) else { return Config::default() };
        match toml::from_str::<Config>(&s) {
            Ok(c) => c.sanitize(),
            Err(_) => {
                let _ = std::fs::write(app_dir().join("config.bad.toml"), s);
                Config::default()
            }
        }
    }

    /// Write via a temp file so the other process never reads half a config.
    pub fn save(&self) -> std::io::Result<()> {
        let tmp = path().with_extension("tmp");
        std::fs::write(&tmp, toml::to_string_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(tmp, path())
    }
}

pub fn modified() -> Option<std::time::SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_partial_file() {
        let c = Config::default();
        assert_eq!(toml::from_str::<Config>(&toml::to_string_pretty(&c).unwrap()).unwrap(), c);
        let p: Config = toml::from_str("[overlay]\nwidth = 5000\n").unwrap();
        assert_eq!(p.sanitize().overlay.width, 900);
    }
}
