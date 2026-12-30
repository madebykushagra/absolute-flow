// Made by Kushagra
//! Microphone capture, resampling to 16 kHz mono, and WAV reading for tests.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const RATE: u32 = 16_000;

/// Streaming windowed-sinc resampler.
pub struct Resampler {
    step: f64,
    cutoff: f64,
    buf: Vec<f32>,
    pos: f64,
}
const HALF: usize = 24;

impl Resampler {
    pub fn new(from: u32) -> Self {
        let step = from as f64 / RATE as f64;
        Resampler { step, cutoff: (1.0 / step).min(1.0) * 0.92, buf: vec![0.0; HALF], pos: HALF as f64 }
    }

    pub fn push(&mut self, x: &[f32], out: &mut Vec<f32>) {
        if self.step == 1.0 {
            out.extend_from_slice(x);
            return;
        }
        self.buf.extend_from_slice(x);
        while (self.pos as usize) + HALF < self.buf.len() {
            let c = self.pos as usize;
            let (mut sum, mut weight) = (0.0f64, 0.0f64);
            for i in c + 1 - HALF..=c + HALF {
                let d = i as f64 - self.pos;
                let a = std::f64::consts::PI * d * self.cutoff;
                let sinc = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                let w = 0.5 + 0.5 * (std::f64::consts::PI * d / HALF as f64).cos();
                sum += self.buf[i] as f64 * sinc * w;
                weight += sinc * w;
            }
            out.push((sum / weight) as f32);
            self.pos += self.step;
        }
        let drop = (self.pos as usize).saturating_sub(HALF).min(self.buf.len());
        self.buf.drain(..drop);
        self.pos -= drop as f64;
    }
}

pub fn device_names() -> Vec<String> {
    cpal::default_host().input_devices().map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

/// The Windows default mic's name. Much cheaper than listing every device.
pub fn default_name() -> Option<String> {
    cpal::default_host().default_input_device().and_then(|d| d.name().ok())
}

/// A mic that is set up and ready. Setting it up is the slow part; `play` and `pause` are quick.
pub struct Mic {
    stream: cpal::Stream,
    name: Option<String>,
    broken: Arc<AtomicBool>,
}

impl Mic {
    pub fn play(&self) -> Result<(), String> {
        self.stream.play().map_err(|e| format!("Microphone: {e}"))
    }

    pub fn pause(&self) -> Result<(), String> {
        self.stream.pause().map_err(|e| format!("Microphone: {e}"))
    }

    /// Unplugged, failed, or (when following the Windows default) no longer the default.
    pub fn stale(&self, device: &str) -> bool {
        self.broken.load(Ordering::Relaxed) || (device.is_empty() && default_name() != self.name)
    }
}

/// Set up the mic without starting it; `sink` receives 16 kHz mono chunks while it plays.
pub fn open(device: &str, mut sink: impl FnMut(Vec<f32>) + Send + 'static) -> Result<Mic, String> {
    let host = cpal::default_host();
    // Listing devices is slow and this runs on every key press, so only do it to find a chosen mic.
    let chosen = if device.is_empty() { None } else { host.input_devices().ok().and_then(|mut d| d.find(|d| d.name().is_ok_and(|n| n == device))) };
    let dev = chosen
        .or_else(|| host.default_input_device())
        .ok_or("No microphone found")?;
    let cfg = dev.default_input_config().map_err(|e| format!("Microphone: {e}"))?;
    let channels = cfg.channels() as usize;
    let mut rs = Resampler::new(cfg.sample_rate().0);
    let mut feed = move |samples: &mut dyn Iterator<Item = f32>| {
        let all: Vec<f32> = samples.collect();
        let mono: Vec<f32> = all.chunks_exact(channels).map(|f| f.iter().sum::<f32>() / channels as f32).collect();
        let mut out = Vec::new();
        rs.push(&mono, &mut out);
        if !out.is_empty() {
            sink(out);
        }
    };
    let name = dev.name().ok();
    let broken = Arc::new(AtomicBool::new(false));
    let flag = broken.clone();
    let err = move |e| {
        eprintln!("audio stream: {e}");
        flag.store(true, Ordering::Relaxed);
    };
    let sc = cfg.config();
    use cpal::SampleFormat as F;
    let stream = match cfg.sample_format() {
        F::F32 => dev.build_input_stream(&sc, move |d: &[f32], _: &_| feed(&mut d.iter().copied()), err.clone(), None),
        F::I16 => dev.build_input_stream(&sc, move |d: &[i16], _: &_| feed(&mut d.iter().map(|&s| s as f32 / 32768.0)), err.clone(), None),
        F::U16 => dev.build_input_stream(&sc, move |d: &[u16], _: &_| feed(&mut d.iter().map(|&s| (s as f32 - 32768.0) / 32768.0)), err.clone(), None),
        F::I32 => dev.build_input_stream(&sc, move |d: &[i32], _: &_| feed(&mut d.iter().map(|&s| s as f32 / 2147483648.0)), err.clone(), None),
        f => return Err(format!("Unsupported microphone format {f:?}")),
    }
    .map_err(|e| format!("Microphone: {e}"))?;
    Ok(Mic { stream, name, broken })
}

/// 16-bit PCM WAV at any rate / channel count -> 16 kHz mono.
pub fn read_wav(path: &str) -> Result<Vec<f32>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let le16 = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let le32 = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut i, mut ch, mut rate, mut bits) = (12, 0usize, 0u32, 0u16);
    while i + 8 <= b.len() {
        let len = le32(i + 4) as usize;
        let body = i + 8;
        if &b[i..i + 4] == b"fmt " && body + 16 <= b.len() {
            (ch, rate, bits) = (le16(body + 2) as usize, le32(body + 4), le16(body + 14));
        } else if &b[i..i + 4] == b"data" {
            if bits != 16 || ch == 0 || rate == 0 {
                return Err("need 16-bit PCM".into());
            }
            let data = &b[body..body.saturating_add(len).min(b.len())];
            let mono: Vec<f32> = data.chunks_exact(2 * ch).map(|f| f.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).sum::<f32>() / ch as f32).collect();
            let mut out = Vec::new();
            let mut rs = Resampler::new(rate);
            rs.push(&mono, &mut out);
            rs.push(&[0.0; 48], &mut out);
            return Ok(out);
        }
        i = body.saturating_add(len + (len & 1));
    }
    Err("no audio data".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resample_keeps_tone_and_length() {
        for from in [44_100u32, 48_000] {
            let x: Vec<f32> = (0..from).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 440.0 / from as f32).sin()).collect();
            let (mut r, mut out) = (Resampler::new(from), Vec::new());
            x.chunks(441).for_each(|c| r.push(c, &mut out));
            assert!((out.len() as i64 - 16_000).abs() < 40, "{}", out.len());
            let rms = (out[100..15_000].iter().map(|v| v * v).sum::<f32>() / 14_900.0).sqrt();
            assert!((rms - 0.707).abs() < 0.02, "{rms}");
        }
    }
}
