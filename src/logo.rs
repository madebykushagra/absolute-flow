// Made by Kushagra
//! The mark: one flowing wave on a rounded square, black and white.

pub const BLACK: [u8; 3] = [10, 10, 10];
pub const WHITE: [u8; 3] = [245, 245, 245];
pub const GREY: [u8; 3] = [130, 130, 130];

/// RGBA pixels, `size` x `size`.
pub fn rgba(size: usize, bg: [u8; 3], fg: [u8; 3]) -> Vec<u8> {
    // wave centre line in unit coordinates
    let line: Vec<(f32, f32)> = (0..=96)
        .map(|i| {
            let t = i as f32 / 96.0;
            (0.2 + 0.6 * t, 0.5 - 0.15 * (t * std::f32::consts::TAU).sin())
        })
        .collect();
    let s = size as f32;
    let mut out = Vec::with_capacity(size * size * 4);
    for i in 0..size * size {
        let (x, y) = (((i % size) as f32 + 0.5) / s, ((i / size) as f32 + 0.5) / s);
        // signed distance to the rounded square, in pixels
        let (dx, dy) = ((x - 0.5).abs() - 0.26, (y - 0.5).abs() - 0.26);
        let square = ((dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)) - 0.23) * s;
        let near = line.iter().map(|&(px, py)| (x - px).hypot(y - py)).fold(1.0f32, f32::min);
        let wave = (0.5 - (near - 0.058) * s).clamp(0.0, 1.0);
        // thin rim so a black tile still shows on a dark taskbar
        let rim = (square + 0.5 + (s / 32.0).max(1.0)).clamp(0.0, 1.0) * 0.35;
        let ink = wave.max(rim);
        for c in 0..3 {
            out.push((bg[c] as f32 + (fg[c] as f32 - bg[c] as f32) * ink).round() as u8);
        }
        out.push(((0.5 - square).clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    out
}
