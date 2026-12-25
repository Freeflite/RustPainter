// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! What goes on a neon sign, turned into one picture per frame at the sign's shape: one
//! picture (animated with a preset on an animated sign), one picture per frame, or text
//! drawn with a Windows font (also animated with a preset).

use super::text_fit;
use anyhow::{bail, Result};
use image::{Rgba, RgbaImage};
use rustpainter_core::anim::{self, Preset};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Frames are built at this width (and the sign's shape) before planning shrinks them.
const WORK_W: u32 = 1080;
/// Text is drawn this tall per line before it's fitted to the sign.
const TEXT_PX: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NeonSource {
    /// One picture (animated with the preset on an animated sign).
    #[default]
    Picture,
    /// A picture per frame, in order.
    Pictures,
    /// Text in a Windows font.
    Text,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextSpec {
    pub text: String,
    pub font: String,
    pub bold: bool,
    pub color: [u8; 3],
}

impl Default for TextSpec {
    fn default() -> Self {
        TextSpec { text: "OPEN LATE".into(), font: "Arial Black".into(), bold: false, color: [255, 60, 170] }
    }
}

pub struct FrameInput<'a> {
    pub source: NeonSource,
    pub pictures: &'a [Arc<RgbaImage>],
    pub text: &'a TextSpec,
    pub preset: Preset,
    /// Frames on the sign (1 for a static sign).
    pub frames: usize,
    /// The sign's shape on screen (width / height).
    pub aspect: f32,
}

/// One picture per frame, each `WORK_W` wide at the sign's shape, transparent where
/// nothing is.
pub fn build(inp: &FrameInput) -> Result<Vec<RgbaImage>> {
    let (w, h) = (WORK_W, ((WORK_W as f32 / inp.aspect.max(0.1)).round() as u32).max(1));
    let n = inp.frames.max(1);
    // A static sign shows one frame, so motion presets don't apply.
    let preset = if n == 1 { Preset::Still } else { inp.preset };
    match inp.source {
        NeonSource::Picture => {
            let Some(pic) = inp.pictures.first() else { bail!("open a picture first") };
            let p = if preset.text_only() { Preset::Still } else { preset };
            Ok(anim::frames(pic, p, n, w, h))
        }
        NeonSource::Pictures => {
            if inp.pictures.is_empty() {
                bail!("open the pictures for the frames first");
            }
            // One per frame; fewer pictures than frames repeat from the start.
            Ok((0..n).map(|k| anim::frames(&inp.pictures[k % inp.pictures.len()], Preset::Still, 1, w, h).remove(0)).collect())
        }
        NeonSource::Text => {
            let t = &inp.text;
            if t.text.trim().is_empty() {
                bail!("type some text first");
            }
            let tint = |img: RgbaImage| tinted(img, t.color);
            let draw = |s: &str| rustpainter_winio::text::render(s, &t.font, TEXT_PX, t.bold);
            // Lettering right up to the sign's edge looks cramped (and the mesh is torn
            // there), so it gets a margin.
            let (iw, ih) = (inner(w), inner(h));
            // Typewriter types along one line as written; everything else gets the line
            // breaks that make the letters biggest.
            let layout = if preset == Preset::Typewriter { t.text.clone() } else { text_fit::best(&t.text, iw, ih, draw)? };
            let full = tint(draw(&layout)?);
            let words = phrases(&t.text, n).iter().map(|p| draw(p).map(tint)).collect::<Result<Vec<_>>>()?;
            Ok(anim::text_frames(&full, &words, preset, n, iw, ih).into_iter().map(|f| padded(&f, w, h)).collect())
        }
    }
}

/// Text keeps this share of the sign clear on each side.
const TEXT_MARGIN: f32 = 0.07;

fn inner(n: u32) -> u32 {
    ((n as f32 * (1.0 - 2.0 * TEXT_MARGIN)).round() as u32).max(1)
}

/// `img` centred on a transparent `w` x `h` picture.
fn padded(img: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let mut out = RgbaImage::new(w, h);
    let (x, y) = ((w.saturating_sub(img.width())) / 2, (h.saturating_sub(img.height())) / 2);
    image::imageops::replace(&mut out, img, x as i64, y as i64);
    out
}

/// The words grouped into at most `n` phrases, in order and as even as they go, so word
/// by word shows all of them in `n` frames.
fn phrases(text: &str, n: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let groups = n.max(1).min(words.len().max(1));
    (0..groups)
        .map(|g| words[g * words.len() / groups..(g + 1) * words.len() / groups].join(" "))
        .filter(|p| !p.is_empty())
        .collect()
}

/// White-on-transparent text in `color`.
fn tinted(mut img: RgbaImage, color: [u8; 3]) -> RgbaImage {
    for p in img.pixels_mut() {
        let a = p.0[3];
        *p = Rgba([color[0], color[1], color[2], a]);
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_group_into_one_phrase_per_frame() {
        assert_eq!(phrases("OPEN LATE", 3), vec!["OPEN", "LATE"]);
        assert_eq!(phrases("WE ARE OPEN ALL NIGHT LONG", 3), vec!["WE ARE", "OPEN ALL", "NIGHT LONG"]);
        assert_eq!(phrases("ONE TWO THREE FOUR FIVE SIX SEVEN", 5).len(), 5);
        assert!(phrases("   ", 5).is_empty());
    }
}
