//! Eight accent families × four tones, in sRGB bytes. Backends convert as they need
//! (Rune wants linear light, SVG wants hex).

use crate::Tone;

/// Base (`Hi`) colour per palette slot for dark and light themes.
const BASE_DARK: [[u8; 3]; 8] = [
    [0x8f, 0xb4, 0xff], // 0 blue
    [0x6f, 0xd6, 0xc8], // 1 teal
    [0x9b, 0xdb, 0x7d], // 2 green
    [0xf2, 0xc9, 0x6b], // 3 amber
    [0xf5, 0x9e, 0x6b], // 4 orange
    [0xf2, 0x86, 0x8c], // 5 red
    [0xc1, 0x9b, 0xf5], // 6 violet
    [0xc4, 0xc9, 0xd4], // 7 slate
];
const BASE_LIGHT: [[u8; 3]; 8] = [
    [0x9c, 0xbc, 0xff],
    [0x86, 0xdb, 0xcf],
    [0xae, 0xe0, 0x96],
    [0xf6, 0xd4, 0x86],
    [0xf8, 0xb0, 0x86],
    [0xf5, 0x9c, 0xa1],
    [0xcd, 0xb0, 0xf7],
    [0xdc, 0xe0, 0xe8],
];

/// Brightness per tone (multiplies the base in sRGB).
const TONE: [f32; 4] = [1.0, 0.8, 0.62, 0.48];

pub fn rgb(slot: u8, tone: Tone, dark: bool) -> [u8; 3] {
    let base = if dark { BASE_DARK } else { BASE_LIGHT }[(slot as usize).min(7)];
    let k = TONE[tone as usize];
    base.map(|c| (c as f32 * k).round().clamp(0.0, 255.0) as u8)
}

/// Edge stroke between faces: a darker version of the face, or the accent when highlighted.
pub fn edge(slot: u8, highlighted: bool, dark: bool) -> [u8; 3] {
    if highlighted {
        if dark { [0xff, 0xff, 0xff] } else { [0x1a, 0x1d, 0x24] }
    } else {
        rgb(slot, Tone::Faint, dark).map(|c| (c as f32 * 0.7) as u8)
    }
}

/// App background behind figures (matches the SVG backend and the Rune theme closely).
pub fn background(dark: bool) -> [u8; 3] {
    if dark { [0x17, 0x18, 0x1c] } else { [0xf6, 0xf7, 0xf9] }
}

/// A face colour pushed most of the way toward the background: context, not focus.
pub fn dimmed(c: [u8; 3], dark: bool) -> [u8; 3] {
    let bg = background(dark);
    let k = 0.68;
    [0, 1, 2].map(|i| (c[i] as f32 * (1.0 - k) + bg[i] as f32 * k).round() as u8)
}

/// Face fill and edge for a draw-list polygon, dimming applied.
pub fn face(p: &crate::DrawPoly, dark: bool) -> ([u8; 3], [u8; 3]) {
    let (f, e) = (rgb(p.color, p.tone, dark), edge(p.color, p.highlighted, dark));
    if p.dimmed { (dimmed(f, dark), dimmed(e, dark)) } else { (f, e) }
}

pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// sRGB byte → linear light, for GPU backends.
pub fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// The line style's palette: plate (fill), bright stroke, silhouette stroke, mid (dots) and
/// dim stroke (creases). The same values the notes page uses.
pub fn line_palette(dark: bool) -> ([u8; 3], [u8; 3], [u8; 3], [u8; 3], [u8; 3]) {
    if dark {
        ([8, 9, 10], [208, 214, 224], [91, 93, 100], [62, 62, 68], [41, 41, 45])
    } else {
        ([255, 255, 255], [35, 35, 39], [164, 164, 172], [195, 195, 201], [224, 224, 228])
    }
}
