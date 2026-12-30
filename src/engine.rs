// Made by Kushagra
//! tinyasr, English only.
use crate::config::{Config, app_dir};
use tinyasr::{Models, Transcription, Word};

pub struct Engine {
    models: Models,
}

impl Engine {
    pub fn load(threads: usize) -> Result<Engine, String> {
        let dir = app_dir().join("models");
        join_parts(&dir.join("en-ru-uk.tzf"))?;
        let mut models = Models::load_file(dir.join("en-ru-uk.tzf"), dir.join("silero_vad.onnx"))
            .map_err(|e| format!("Cannot load the models in {}: {e}", dir.display()))?;
        models.set_threads(threads);
        Ok(Engine { models })
    }

    pub fn set_threads(&mut self, n: usize) {
        self.models.set_threads(n);
    }

    pub fn start(&self, cfg: &Config) -> Result<Take<'_>, String> {
        let mut t = Transcription::new(&self.models, "en", cfg.engine.beam)?;
        let words: Vec<&str> = cfg.engine.hotwords.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).collect();
        t.set_context_phrases(&words, cfg.engine.hotword_score);
        // The model hears speech badly when it starts on the very first sample, as it does right after a key press.
        t.push(&[0.0; 4800]);
        Ok(Take { t, words: Vec::new() })
    }
}

/// The model is shipped in two downloads; put them back together once.
fn join_parts(model: &std::path::Path) -> Result<(), String> {
    if model.exists() {
        return Ok(());
    }
    let read = |ext: &str| std::fs::read(model.with_extension(ext)).map_err(|_| format!("Missing {} in the models folder", model.with_extension(ext).file_name().unwrap_or_default().to_string_lossy()));
    let mut all = read("part1")?;
    all.extend(read("part2")?);
    let tmp = model.with_extension("joining");
    std::fs::write(&tmp, all).and_then(|_| std::fs::rename(&tmp, model)).map_err(|e| format!("Cannot write the model: {e}"))
}

/// One dictation. Audio is decoded at pauses while you are still talking, so release is quick.
pub struct Take<'m> {
    t: Transcription<'m>,
    words: Vec<Word>,
}

impl Take<'_> {
    pub fn push(&mut self, pcm: &[f32]) {
        self.t.push(pcm);
        while let Some(w) = self.t.next() {
            self.words.extend(w);
        }
    }

    pub fn finish(mut self) -> String {
        self.t.push(&[0.0; 16000]); // it writes the last word only after hearing some silence
        self.t.finish();
        while let Some(w) = self.t.next() {
            self.words.extend(w);
        }
        let mut s = String::new();
        for w in &self.words {
            if !s.is_empty() && !w.join {
                s.push(' ');
            }
            s.push_str(&w.text);
        }
        s
    }
}
