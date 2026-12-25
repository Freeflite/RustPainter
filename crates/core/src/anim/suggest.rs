// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Picks the presets that suit a picture: text gets typewriter, word by word, flicker
//! and scroll; a round logo gets spin and pulse; a wide one gets flip; thin line art
//! gets draw on and flicker. Cheapest to paint first.

use super::canvas::Canvas;
use super::Preset;
use image::{Rgba, RgbaImage};

/// Size the picture is looked at, in pixels across.
const LOOK: u32 = 128;
/// Alpha (after shrinking to [`LOOK`]) above which a pixel counts as part of the picture.
const PART: f32 = 0.15;

/// 3-4 presets that suit the picture, cheapest to paint first.
pub fn suggest(img: &RgbaImage, is_text: bool) -> Vec<Preset> {
    let mut picks = if is_text {
        vec![Preset::Typewriter, Preset::WordByWord, Preset::Flicker, Preset::ScrollLeft]
    } else {
        let shape = Shape::of(img);
        let mut v = if shape.thin { vec![Preset::DrawOn, Preset::Flicker] } else { vec![Preset::Flicker] };
        if shape.round {
            v.extend([Preset::Spin, Preset::Pulse]);
        } else if shape.wide {
            v.extend([Preset::Flip, Preset::ScrollLeft]);
        } else {
            v.extend([Preset::Pulse, Preset::Wobble]);
        }
        v
    };
    picks.sort_by(|a, b| a.relative_cost(5).total_cmp(&b.relative_cost(5)));
    picks.truncate(4);
    picks
}

/// What the picture's lit part looks like.
#[derive(Debug, Default)]
struct Shape {
    round: bool,
    wide: bool,
    thin: bool,
}

impl Shape {
    fn of(img: &RgbaImage) -> Shape {
        let small = Canvas::place(&foreground(img), Canvas::fit_scale(img.width(), img.height(), LOOK, LOOK), LOOK, LOOK);
        let lit = |x: i64, y: i64| small.get(x, y, false)[3] > PART;
        let pts: Vec<(i64, i64)> = (0..LOOK as i64).flat_map(|y| (0..LOOK as i64).map(move |x| (x, y))).filter(|&(x, y)| lit(x, y)).collect();
        if pts.len() < 4 {
            return Shape::default();
        }
        let (x0, x1) = (pts.iter().map(|p| p.0).min().unwrap_or(0), pts.iter().map(|p| p.0).max().unwrap_or(0) + 1);
        let (y0, y1) = (pts.iter().map(|p| p.1).min().unwrap_or(0), pts.iter().map(|p| p.1).max().unwrap_or(0) + 1);
        let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
        let aspect = bw / bh;
        let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
        let r = bw.max(bh) / 2.0 * 1.02;
        let inside = pts.iter().filter(|&&(x, y)| (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) <= r).count();
        let interior = pts.iter().filter(|&&(x, y)| lit(x - 1, y) && lit(x + 1, y) && lit(x, y - 1) && lit(x, y + 1)).count();
        Shape {
            round: (0.8..=1.25).contains(&aspect) && inside as f32 >= 0.92 * pts.len() as f32,
            wide: aspect > 1.6,
            thin: (interior as f32) < 0.4 * pts.len() as f32,
        }
    }
}

/// The picture with its background made transparent: kept as is if it already has
/// transparency, otherwise the colour around its border (and anything very dark) is
/// cleared, since neither gets painted on a neon sign.
fn foreground(img: &RgbaImage) -> RgbaImage {
    if img.pixels().any(|p| p.0[3] < 250) {
        return img.clone();
    }
    let (w, h) = img.dimensions();
    let border: Vec<[u8; 4]> = img.enumerate_pixels().filter(|(x, y, _)| *x == 0 || *y == 0 || *x + 1 == w || *y + 1 == h).map(|(_, _, p)| p.0).collect();
    let n = border.len().max(1) as f32;
    let bg: [f32; 3] = std::array::from_fn(|c| border.iter().map(|p| p[c] as f32).sum::<f32>() / n);
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let d = (0..3).map(|c| (p.0[c] as f32 - bg[c]).powi(2)).sum::<f32>().sqrt();
        if d < 48.0 || p.0[..3].iter().all(|&v| v < 40) {
            *p = Rgba([0, 0, 0, 0]);
        }
    }
    out
}
