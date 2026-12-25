// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Turns one picture, or rendered text, into the frames of an animated sign: letterbox
//! it onto the sign's canvas, then draw it once per frame as the preset's keys say.

use super::canvas::Canvas;
use super::fit::shrink_to_fit;
use super::keys::{keys, Key};
use super::render::render;
use super::reveal::Cut;
use super::Preset;
use image::RgbaImage;

/// The picture letterboxed (centred, aspect kept) into a `w` x `h` transparent canvas,
/// then animated: one RGBA image per frame, transparent where nothing is.
///
/// If a frame would push lit pixels off the canvas (spin, wobble, bounce, shake), the
/// picture is shrunk just enough, the same in every frame. Scrolls wrap around instead.
/// Word by word has no words to work with here, so it gives still frames.
pub fn frames(img: &RgbaImage, p: Preset, n: usize, w: u32, h: u32) -> Vec<RgbaImage> {
    let base = letterbox(img, w, h);
    let ks = keys(p, n);
    let shrink = shrink_to_fit(&base, &ks);
    let cut = if p == Preset::Typewriter { Cut::Gaps } else { Cut::Loose };
    ks.iter().map(|k| render(&base, k, shrink, cut, n).to_rgba()).collect()
}

/// Frames from hand-made keys (for a frame editor): the picture letterboxed as in
/// [`frames`], then drawn once per key exactly as given, with no shrinking to fit.
pub fn render_keys(img: &RgbaImage, keys: &[Key], w: u32, h: u32) -> Vec<RgbaImage> {
    let base = letterbox(img, w, h);
    keys.iter().map(|k| render(&base, k, 1.0, Cut::Loose, keys.len()).to_rgba()).collect()
}

/// Text presets: `full` is the whole text rendered, `words` each word rendered alone
/// (same font and size).
///
/// Word by word shows `words[k % len]` in frame k, every word at the same scale (the
/// one that fits the widest word), centred. Typewriter reveals `full` left to right in
/// `n` steps, cutting only at empty columns (gaps between letters). Any other preset is
/// [`frames`] of `full`.
pub fn text_frames(full: &RgbaImage, words: &[RgbaImage], p: Preset, n: usize, w: u32, h: u32) -> Vec<RgbaImage> {
    if p != Preset::WordByWord || words.is_empty() {
        return frames(full, p, n, w, h);
    }
    let scale = words
        .iter()
        .filter(|wd| wd.width() > 0 && wd.height() > 0)
        .map(|wd| Canvas::fit_scale(wd.width(), wd.height(), w, h))
        .fold(f32::INFINITY, f32::min);
    let scale = if scale.is_finite() { scale } else { 1.0 };
    (0..n).map(|k| Canvas::place(&words[k % words.len()], scale, w, h).to_rgba()).collect()
}

fn letterbox(img: &RgbaImage, w: u32, h: u32) -> Canvas {
    Canvas::place(img, Canvas::fit_scale(img.width(), img.height(), w, h), w, h)
}
