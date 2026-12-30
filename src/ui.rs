// Made by Kushagra
//! The settings window. Every change is saved at once and picked up live by the agent.
use crate::config::{self, Config, PRESETS, Replacement, Rgb, Theme};
use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Stroke, TextStyle};

#[derive(PartialEq, Clone, Copy)]
enum Page {
    General,
    Appearance,
    Overlay,
    Text,
    Audio,
    Engine,
}
const PAGES: [(Page, &str); 6] = [(Page::General, "General"), (Page::Appearance, "Appearance"), (Page::Overlay, "Overlay"), (Page::Text, "Text"), (Page::Audio, "Audio"), (Page::Engine, "Engine")];

struct Ui {
    cfg: Config,
    saved: Config,
    page: Page,
    stamp: Option<std::time::SystemTime>,
    devices: Vec<String>,
    capture: Option<Vec<u32>>,
    font_loaded: Option<String>,
    hotwords: String,
    autostart: bool,
    scratch: String,
    status: String,
    logo: Option<egui::TextureHandle>,
    /// Held while recording a hotkey, so the agent stands aside.
    #[cfg(windows)]
    mutex: Option<isize>,
}

pub fn run() {
    let cfg = Config::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&cfg.app_name)
            .with_icon(egui::IconData { rgba: crate::logo::rgba(256, crate::logo::BLACK, crate::logo::WHITE), width: 256, height: 256 })
            .with_inner_size([cfg.window.width, cfg.window.height])
            .with_min_inner_size([520.0, 360.0]),
        ..Default::default()
    };
    let title = cfg.app_name.clone();
    let page = std::env::var("VERBATIM_PAGE").ok().and_then(|n| PAGES.iter().find(|p| p.1 == n)).map_or(Page::General, |p| p.0);
    let result = eframe::run_native(&title, options, Box::new(move |_| {
        Ok(Box::new(Ui {
            hotwords: cfg.engine.hotwords.join("\n"),
            saved: cfg.clone(),
            cfg,
            page,
            stamp: config::modified(),
            devices: crate::audio::device_names(),
            capture: None,
            font_loaded: None,
            autostart: autostart::get(),
            scratch: String::new(),
            status: String::new(),
            logo: None,
            #[cfg(windows)]
            mutex: None,
        }))
    }));
    if let Err(e) = result {
        let _ = std::fs::write(config::app_dir().join("last-error.txt"), format!("Settings window: {e}"));
    }
}

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn style(ctx: &egui::Context, t: &Theme) {
    ctx.set_zoom_factor(t.scale);
    let mut s = egui::Style::default();
    s.spacing.item_spacing = egui::vec2(t.spacing, t.spacing);
    s.spacing.button_padding = egui::vec2(t.spacing, t.spacing * 0.5);
    s.spacing.slider_width = 220.0;
    s.spacing.interact_size.y = t.font_size * 1.7;
    for (ts, k) in [(TextStyle::Heading, 1.55), (TextStyle::Body, 1.0), (TextStyle::Button, 1.0), (TextStyle::Monospace, 0.95), (TextStyle::Small, 0.85)] {
        let family = if ts == TextStyle::Monospace { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional };
        s.text_styles.insert(ts, FontId::new(t.font_size * k, family));
    }
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(col(t.text));
    v.panel_fill = col(t.background);
    v.window_fill = col(t.panel);
    v.extreme_bg_color = col(t.field);
    v.faint_bg_color = col(t.panel);
    v.selection.bg_fill = col(t.accent).gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, col(t.text));
    v.hyperlink_color = col(t.accent);
    v.slider_trailing_fill = true;
    let r = CornerRadius::same(t.radius as u8);
    v.window_corner_radius = r;
    v.menu_corner_radius = r;
    for (w, fill, line) in [
        (&mut v.widgets.noninteractive, t.panel, t.border),
        (&mut v.widgets.inactive, t.field, t.border),
        (&mut v.widgets.hovered, t.field, t.accent),
        (&mut v.widgets.active, t.border, t.accent),
        (&mut v.widgets.open, t.field, t.accent),
    ] {
        w.bg_fill = col(fill);
        w.weak_bg_fill = col(fill);
        w.bg_stroke = Stroke::new(1.0_f32, col(line));
        w.corner_radius = CornerRadius::same(t.radius.min(4.0) as u8);
    }
    s.visuals = v;
    ctx.set_style(s);
}

fn load_font(ctx: &egui::Context, path: &str) -> bool {
    let p = if path.is_empty() { "C:\\Windows\\Fonts\\segoeui.ttf" } else { path };
    let mut fonts = egui::FontDefinitions::default();
    let mut ok = path.is_empty();
    // parse first: egui panics on a file that is not a font
    if let Some(data) = std::fs::read(p).ok().filter(|d| d.len() > 4 && matches!(&d[..4], [0, 1, 0, 0] | b"OTTO" | b"true")) {
        fonts.font_data.insert("user".into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
        fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "user".into());
        ok = true;
    }
    ctx.set_fonts(fonts);
    ok
}

/// A titled card.
fn card(ui: &mut egui::Ui, t: &Theme, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(col(t.panel))
        .stroke(Stroke::new(1.0_f32, col(t.border)))
        .corner_radius(CornerRadius::same(t.radius as u8))
        .inner_margin(t.spacing * 1.6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title.to_uppercase()).small().color(col(t.muted)));
            body(ui);
        });
    ui.add_space(t.spacing * 0.4);
}

fn hint(ui: &mut egui::Ui, t: &Theme, s: &str) {
    ui.label(RichText::new(s).small().color(col(t.muted)));
}

impl Ui {
    fn general(&mut self, ui: &mut egui::Ui, t: &Theme) {
        card(ui, t, "Push to talk", |ui| {
            ui.horizontal_wrapped(|ui| {
                let label = match &self.capture {
                    Some(k) if k.is_empty() => "Press your keys...".to_string(),
                    Some(k) => crate::keys::combo(k),
                    None => crate::keys::combo(&self.cfg.hotkey.keys),
                };
                ui.label(RichText::new(label).monospace().color(col(t.accent)));
                if ui.button(if self.capture.is_some() { "Cancel" } else { "Change" }).clicked() {
                    self.capture = if self.capture.is_some() { None } else { Some(Vec::new()) };
                }
            });
            hint(ui, t, "Any key, combination, or middle / side mouse button. Press, then release.");
            ui.horizontal_wrapped(|ui| {
                let h = &mut self.cfg.hotkey;
                let mut mode = if h.double_tap { 2 } else { h.toggle as u8 };
                ui.radio_value(&mut mode, 0, "Hold to talk");
                ui.radio_value(&mut mode, 1, "Press to start, press to stop");
                ui.radio_value(&mut mode, 2, "Hold or double-tap");
                h.toggle = mode == 1;
                h.double_tap = mode == 2;
            });
            if self.cfg.hotkey.double_tap {
                hint(ui, t, "Hold to talk and release to stop. Or double-tap to start, then tap once to stop.");
            }
            ui.checkbox(&mut self.cfg.hotkey.swallow, "Hide the hotkey from other apps");
            hint(ui, t, "Esc cancels a recording.");
        });
        card(ui, t, "Application", |ui| {
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut self.cfg.app_name);
            });
            if ui.checkbox(&mut self.autostart, "Start with Windows").changed() {
                if let Err(e) = autostart::set(self.autostart) {
                    self.status = e;
                    self.autostart = autostart::get();
                }
            }
        });
        card(ui, t, "Try it", |ui| {
            hint(ui, t, "Click in the box, hold your hotkey and speak.");
            ui.add(egui::TextEdit::multiline(&mut self.scratch).desired_width(f32::INFINITY).hint_text("Scratch pad"));
        });
    }

    fn appearance(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let c = &mut self.cfg.theme;
        card(ui, t, "Theme", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (name, make) in PRESETS {
                    if ui.button(name).clicked() {
                        let p = make();
                        *c = Theme { radius: c.radius, spacing: c.spacing, font_size: c.font_size, scale: c.scale, font_path: c.font_path.clone(), ..p };
                    }
                }
            });
            egui::Grid::new("colors").num_columns(4).show(ui, |ui| {
                let all = [("Background", &mut c.background), ("Panels", &mut c.panel), ("Fields", &mut c.field), ("Borders", &mut c.border), ("Text", &mut c.text), ("Muted text", &mut c.muted), ("Accent", &mut c.accent), ("Recording", &mut c.recording)];
                for (i, (name, v)) in all.into_iter().enumerate() {
                    ui.label(name);
                    ui.color_edit_button_srgb(v);
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        });
        card(ui, t, "Shape and type", |ui| {
            ui.add(egui::Slider::new(&mut c.radius, 0.0..=24.0).text("Corner radius"));
            ui.add(egui::Slider::new(&mut c.spacing, 4.0..=20.0).text("Spacing"));
            ui.add(egui::Slider::new(&mut c.font_size, 10.0..=24.0).text("Text size"));
            // applied on release, so the slider doesn't move under the mouse
            let id = ui.id().with("scale");
            let mut scale = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(c.scale);
            let r = ui.add(egui::Slider::new(&mut scale, 0.6..=2.0).text("Interface scale"));
            if r.dragged() {
                ui.data_mut(|d| d.insert_temp(id, scale));
            } else {
                if r.changed() || r.drag_stopped() {
                    c.scale = scale;
                }
                ui.data_mut(|d| d.remove_temp::<f32>(id));
            }
            ui.horizontal(|ui| {
                ui.label("Font file");
                ui.add(egui::TextEdit::singleline(&mut c.font_path).hint_text("blank = Segoe UI, or a .ttf / .otf path"));
            });
        });
    }

    fn overlay(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let o = &mut self.cfg.overlay;
        card(ui, t, "Recording pill", |ui| {
            ui.checkbox(&mut o.enabled, "Show while dictating");
            ui.checkbox(&mut o.unlocked, "Unlock: drag it on screen, resize from its bottom-right corner");
        });
        card(ui, t, "Size and position", |ui| {
            ui.add(egui::Slider::new(&mut o.width, 24..=900).text("Width"));
            ui.add(egui::Slider::new(&mut o.height, 12..=300).text("Height"));
            ui.add(egui::Slider::new(&mut o.x, 0.0..=1.0).text("Horizontal"));
            ui.add(egui::Slider::new(&mut o.y, 0.0..=1.0).text("Vertical"));
            ui.add(egui::Slider::new(&mut o.radius, 0.0..=150.0).text("Roundness"));
            ui.add(egui::Slider::new(&mut o.border, 0.0..=6.0).text("Border"));
            ui.add(egui::Slider::new(&mut o.opacity, 0.1..=1.0).text("Opacity"));
            ui.add(egui::Slider::new(&mut o.bars, 1..=60).text("Level bars"));
            hint(ui, t, "Colours follow the theme: Panels, Borders, Accent, Recording.");
        });
    }

    fn text(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let c = &mut self.cfg.text;
        card(ui, t, "Output", |ui| {
            hint(ui, t, "Nothing is rewritten after recognition. The speech model itself tends to skip 'um' and 'uh'.");
            ui.checkbox(&mut c.capitals, "Capital letters");
            ui.checkbox(&mut c.punctuation, "Punctuation");
            ui.checkbox(&mut c.ellipsis, "Keep \"...\" when a sentence sounds unfinished");
            ui.checkbox(&mut c.trailing_space, "Add a space after each dictation");
            ui.checkbox(&mut c.history, "Keep a history in history.txt");
        });
        card(ui, t, "Insertion", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (v, label) in [("auto", "Automatic"), ("type", "Type"), ("paste", "Paste")] {
                    ui.radio_value(&mut c.insert, v.to_string(), label);
                }
            });
            if c.insert == "auto" {
                ui.add(egui::Slider::new(&mut c.paste_above, 0..=2000).text("Paste when longer than (characters)"));
            }
            ui.checkbox(&mut c.paste_with_shift, "Paste with Ctrl+Shift+V (some terminals)");
            ui.checkbox(&mut c.restore_clipboard, "Put my clipboard text back afterwards");
            ui.add(egui::Slider::new(&mut c.type_delay_ms, 0..=30).text("Delay per typed character (ms)"));
        });
        card(ui, t, "Replacements", |ui| {
            hint(ui, t, "Whole words, any case. Use \\n for a new line.");
            let mut remove = None;
            for (i, r) in c.replacements.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut r.from).desired_width(150.0).hint_text("heard"));
                    ui.label("->");
                    ui.add(egui::TextEdit::singleline(&mut r.to).desired_width(150.0).hint_text("write"));
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                c.replacements.remove(i);
            }
            if ui.button("Add replacement").clicked() {
                c.replacements.push(Replacement::default());
            }
        });
    }

    fn audio(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let a = &mut self.cfg.audio;
        card(ui, t, "Microphone", |ui| {
            let shown = if a.device.is_empty() { "Windows default".to_string() } else { a.device.clone() };
            egui::ComboBox::from_id_salt("mic").width(320.0).selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(&mut a.device, String::new(), "Windows default");
                for d in &self.devices {
                    ui.selectable_value(&mut a.device, d.clone(), d);
                }
            });
            ui.add(egui::Slider::new(&mut a.gain, 0.5..=8.0).text("Gain"));
            ui.checkbox(&mut a.keep_open, "Keep the mic open (no clipped first word)");
            hint(ui, t, "When on, Windows shows the mic as in use the whole time. Idle audio is only held in memory.");
            if a.keep_open {
                ui.add(egui::Slider::new(&mut a.pre_roll_ms, 0..=1000).text("Include before key press (ms)"));
            }
        });
        card(ui, t, "Timing", |ui| {
            ui.add(egui::Slider::new(&mut a.tail_ms, 0..=1000).text("Keep listening after release (ms)"));
            ui.add(egui::Slider::new(&mut a.min_ms, 0..=1000).text("Ignore taps shorter than (ms)"));
            ui.add(egui::Slider::new(&mut a.max_seconds, 5..=900).text("Longest dictation (s)"));
            ui.checkbox(&mut a.sounds, "Beep on start and stop");
        });
    }

    fn engine(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let e = &mut self.cfg.engine;
        card(ui, t, "Recognizer", |ui| {
            hint(ui, t, "tinyasr, English, fully offline.");
            ui.add(egui::Slider::new(&mut e.threads, 1..=8).text("CPU threads"));
            ui.add(egui::Slider::new(&mut e.beam, 1..=8).text("Beam (1 = fastest, higher = more careful)"));
        });
        card(ui, t, "Your vocabulary", |ui| {
            hint(ui, t, "Names and jargon to favour, one per line.");
            if ui.add(egui::TextEdit::multiline(&mut self.hotwords).desired_width(f32::INFINITY).desired_rows(5)).changed() {
                e.hotwords = self.hotwords.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
            }
            ui.add(egui::Slider::new(&mut e.hotword_score, 0.5..=4.0).text("Strength"));
        });
        card(ui, t, "About", |ui| {
            ui.label(format!("{} {}", self.cfg.app_name, env!("CARGO_PKG_VERSION")));
            hint(ui, t, "Speech engine: tinyasr by dkaraush, GPL-3.0-or-later. Source is included with this app.");
            hint(ui, t, &format!("Settings file: {}", config::path().display()));
            if ui.button("Reset every setting").clicked() {
                self.cfg = Config::default();
                self.hotwords.clear();
            }
        });
    }

    fn capture_keys(&mut self, ctx: &egui::Context) {
        let Some(keys) = &mut self.capture else { return };
        let down = pressed_keys(ctx);
        for k in &down {
            if !keys.contains(k) {
                keys.push(*k);
            }
        }
        if down.is_empty() && !keys.is_empty() {
            self.cfg.hotkey.keys = self.capture.take().unwrap_or_default();
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(15));
    }
}

/// Keys and middle / side mouse buttons held right now. Left and right modifiers are distinct.
#[cfg(windows)]
fn pressed_keys(_: &egui::Context) -> Vec<u32> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    (4..=0xFEu32)
        .filter(|&vk| !matches!(vk, 0x10..=0x12) && unsafe { GetAsyncKeyState(vk as i32) } < 0)
        .collect()
}
#[cfg(not(windows))]
fn pressed_keys(_: &egui::Context) -> Vec<u32> {
    Vec::new()
}

#[cfg(windows)]
impl Ui {
    fn hold_capture_mutex(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::CreateMutexW;
        match (self.capture.is_some(), self.mutex) {
            (true, None) => {
                let name = crate::win::wide(crate::win::CAPTURE_MUTEX);
                self.mutex = Some(unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) } as isize);
            }
            (false, Some(h)) => {
                unsafe { CloseHandle(h as _) };
                self.mutex = None;
            }
            _ => {}
        }
    }
}

impl eframe::App for Ui {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // the agent writes the file too (dragging the pill)
        let stamp = config::modified();
        if stamp != self.stamp && self.cfg == self.saved {
            self.stamp = stamp;
            self.cfg = Config::load();
            self.saved = self.cfg.clone();
        }
        let t = self.cfg.theme.clone();
        style(ctx, &t);
        // not while the path is still being typed
        if self.font_loaded.as_ref() != Some(&t.font_path) && !ctx.wants_keyboard_input() {
            if !load_font(ctx, &t.font_path) {
                self.status = "Font file not found or not a .ttf / .otf".into();
            }
            self.font_loaded = Some(t.font_path.clone());
        }
        self.capture_keys(ctx);
        #[cfg(windows)]
        self.hold_capture_mutex();

        let side = egui::SidePanel::left("nav")
            .resizable(true)
            .default_width(self.cfg.window.sidebar)
            .width_range(110.0..=400.0)
            .frame(egui::Frame::new().fill(col(t.panel)).inner_margin(t.spacing * 1.4))
            .show(ctx, |ui| {
                let logo = self.logo.get_or_insert_with(|| {
                    let image = egui::ColorImage::from_rgba_unmultiplied([96, 96], &crate::logo::rgba(96, crate::logo::BLACK, crate::logo::WHITE));
                    ui.ctx().load_texture("logo", image, egui::TextureOptions::LINEAR)
                });
                ui.add(egui::Image::new((logo.id(), egui::Vec2::splat(t.font_size * 3.0))));
                ui.label(RichText::new(&self.cfg.app_name).heading().strong());
                hint(ui, &t, "Offline dictation");
                ui.add_space(t.spacing);
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    for (p, name) in PAGES {
                        ui.selectable_value(&mut self.page, p, name);
                    }
                });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    hint(ui, &t, &self.status);
                    hint(ui, &t, concat!("v", env!("CARGO_PKG_VERSION")));
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(col(t.background)).inner_margin(t.spacing * 1.6))
            .show(ctx, |ui| {
                ui.heading(PAGES.iter().find(|p| p.0 == self.page).map_or("", |p| p.1));
                ui.add_space(t.spacing * 0.5);
                egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink([false, false]).show(ui, |ui| match self.page {
                    Page::General => self.general(ui, &t),
                    Page::Appearance => self.appearance(ui, &t),
                    Page::Overlay => self.overlay(ui, &t),
                    Page::Text => self.text(ui, &t),
                    Page::Audio => self.audio(ui, &t),
                    Page::Engine => self.engine(ui, &t),
                });
            });

        // remember sizes
        if !ctx.input(|i| i.pointer.any_down()) {
            self.cfg.window.sidebar = side.response.rect.width().round();
            if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
                if !ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().minimized.unwrap_or(false)) {
                    let z = ctx.zoom_factor();
                    self.cfg.window.width = (r.width() * z).round();
                    self.cfg.window.height = (r.height() * z).round();
                }
            }
            let cfg = self.cfg.clone().sanitize();
            if cfg != self.saved {
                match cfg.save() {
                    Ok(()) => {
                        self.saved = self.cfg.clone();
                        self.stamp = config::modified();
                    }
                    Err(e) => self.status = format!("Could not save: {e}"),
                }
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        // don't leave the pill stuck on screen
        if self.cfg.overlay.unlocked {
            let mut c = Config::load();
            c.overlay.unlocked = false;
            let _ = c.save();
        }
    }
}

/// HKCU\...\Run entry.
mod autostart {
    #[cfg(windows)]
    fn reg(args: &[&str]) -> Result<bool, String> {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("reg").args(args).creation_flags(NO_WINDOW).output().map(|o| o.status.success()).map_err(|e| e.to_string())
    }
    #[cfg(windows)]
    const KEY: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    pub fn get() -> bool {
        #[cfg(windows)]
        return reg(&["query", KEY, "/v", "AbsoluteFlow"]).unwrap_or(false);
        #[cfg(not(windows))]
        false
    }

    pub fn set(on: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            let exe = format!("\"{}\"", std::env::current_exe().map_err(|e| e.to_string())?.display());
            let ok = if on { reg(&["add", KEY, "/v", "AbsoluteFlow", "/t", "REG_SZ", "/d", &exe, "/f"]) } else { reg(&["delete", KEY, "/v", "AbsoluteFlow", "/f"]) }?;
            if ok { Ok(()) } else { Err("Could not change the startup entry".into()) }
        }
        #[cfg(not(windows))]
        {
            let _ = on;
            Err("Windows only".into())
        }
    }
}
