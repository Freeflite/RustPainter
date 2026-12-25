// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! One palette for every frame, so copied frames match: the lit cells of all frames are
//! reduced together to at most `max_colors` colours by the regular quantizer (Oklab
//! k-means). With `boost`, each cell is pushed to neon brightness first (full value,
//! strong saturation; greys and whites become white) so light and shade of one hue share
//! a colour. Colours that end up (nearly) equal are merged; without boost, palette
//! colours too dark to show are dropped (off).

use super::lit::{LitFrame, DARK_L};
use super::NeonCfg;
use crate::color::{dist2, hsv, oklab, Lab, Rgb};
use crate::profile::ColorMode;
use crate::quantize::quantize;
use image::RgbImage;

/// Below this HSV saturation a colour is a grey (boosted to white).
const GREY_SAT: f32 = 0.2;
/// Boosted colours get at least this HSV saturation.
const MIN_SAT: f32 = 0.85;
/// Palette colours this close (Oklab) are merged.
const MERGE_TOL: f32 = 0.06;

/// A palette and each frame's palette index per cell; `palette.len()` means off.
pub(super) struct Indexed {
    pub palette: Vec<Rgb>,
    pub frames: Vec<Vec<u16>>,
}

/// Quantizes the lit cells of every frame together (boosted first when `cfg.boost`).
pub(super) fn quantize_lit(lits: &[LitFrame], cfg: &NeonCfg) -> Indexed {
    let work = |c: Rgb| if cfg.boost { boost(c) } else { c };
    let bytes: Vec<u8> = lits.iter().flat_map(|f| f.cells.iter().flatten()).flat_map(|&c| work(c)).collect();
    let n = bytes.len() / 3;
    let (mut palette, index) = if n == 0 {
        (Vec::new(), Vec::new())
    } else {
        let img = RgbImage::from_raw(n as u32, 1, bytes).expect("one row of lit colours");
        let q = quantize(&img, ColorMode::Free, &[], cfg.max_colors.max(1), 0).expect("free colours always quantize");
        (q.palette, q.index)
    };
    if cfg.boost {
        // Cluster means lose a little saturation; push them back.
        palette = palette.into_iter().map(boost).collect();
    }
    let off = palette.len() as u16;
    let mut next = index.into_iter();
    let frames = lits
        .iter()
        .map(|f| f.cells.iter().map(|c| if c.is_some() { next.next().unwrap_or(off) } else { off }).collect())
        .collect();
    Indexed { palette, frames }
}

/// Merges near-equal colours, drops colours too dark to show (unless boosted, when none
/// are) and unused ones, and renumbers the frames.
pub(super) fn finish(q: &mut Indexed, boosted: bool) {
    let n = q.palette.len();
    let labs: Vec<Lab> = q.palette.iter().map(|&c| oklab(c)).collect();
    let mut to: Vec<usize> = (0..=n).collect();
    for i in 0..n {
        if !boosted && labs[i][0] < DARK_L {
            to[i] = n;
        } else if let Some(j) = (0..i).find(|&j| to[j] == j && dist2(labs[i], labs[j]) <= MERGE_TOL * MERGE_TOL) {
            to[i] = j;
        }
    }
    let mut used = vec![false; n + 1];
    for f in &q.frames {
        for &v in f {
            used[to[v as usize]] = true;
        }
    }
    let kept: Vec<usize> = (0..n).filter(|&i| used[i]).collect();
    let mut renum = vec![kept.len() as u16; n + 1];
    for (k, &i) in kept.iter().enumerate() {
        renum[i] = k as u16;
    }
    for f in &mut q.frames {
        for v in f.iter_mut() {
            *v = renum[to[*v as usize]];
        }
    }
    q.palette = kept.iter().map(|&i| q.palette[i]).collect();
}

/// Neon look: full brightness and strong saturation, same hue; greys become white.
pub(super) fn boost(c: Rgb) -> Rgb {
    let (hue, s, v) = hsv(c);
    if s < GREY_SAT || v <= 0.0 {
        return [255, 255, 255];
    }
    from_hsv(hue, s.max(MIN_SAT), 1.0)
}

fn from_hsv(hue: f32, s: f32, v: f32) -> Rgb {
    let c = v * s;
    let hp = (hue / 60.0).rem_euclid(6.0);
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r, g, b].map(|u| ((u + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}
