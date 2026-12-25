// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Simulates a plan on a virtual canvas so we can see the result before touching the game.
//!
//! `brush` models the dabs (hard or soft, building up or capped), `render` composites
//! each stroke once with its per-pixel alpha, `compare` measures the result.

mod brush;
mod compare;
mod flecks;
#[cfg(test)]
mod tests;

pub use brush::{dab_alpha, dab_centres, DabModel, StrokeMask};
pub use compare::{diff_image, mean_error, mismatches};

use crate::color::Rgb;
use crate::planner::Plan;
use image::RgbImage;

pub type Px = [f32; 3];

/// A fresh canvas: the blank color if known, otherwise a gray checkerboard so missed
/// pixels stand out.
pub fn base_canvas(w: usize, h: usize, blank: Option<Rgb>) -> Vec<Px> {
    (0..w * h)
        .map(|i| match blank {
            Some(c) => [c[0] as f32, c[1] as f32, c[2] as f32],
            None => {
                let (x, y) = (i % w, i / w);
                let v = if (x / 8 + y / 8) % 2 == 0 { 200.0 } else { 235.0 };
                [v, v, v]
            }
        })
        .collect()
}

/// Paints the plan onto `base`. Calls `on_layer(layer_number, color, canvas)` after
/// each color layer. Each stroke is composited once with its per-pixel alpha.
pub fn render(plan: &Plan, palette: &[Rgb], base: &[Px], dabs: &DabModel, mut on_layer: impl FnMut(usize, usize, &[Px])) -> Vec<Px> {
    let mut img = base.to_vec();
    let mut mask = StrokeMask::new(plan.width, plan.height);
    let mut layer = 0;
    for (si, step) in plan.steps.iter().enumerate() {
        let c = palette[step.color];
        let col = [c[0] as f32, c[1] as f32, c[2] as f32];
        for s in &step.strokes {
            mask.paint(step, s, dabs);
            for &i in &mask.touched {
                let (p, a) = (&mut img[i], mask.alpha[i]);
                for ch in 0..3 {
                    p[ch] += (col[ch] - p[ch]) * a;
                }
            }
            mask.clear();
        }
        let layer_done = plan.steps.get(si + 1).is_none_or(|nx| nx.color != step.color);
        if layer_done {
            on_layer(layer, step.color, &img);
            layer += 1;
        }
    }
    img
}

fn to_u8(p: Px) -> Rgb {
    [p[0].round().clamp(0.0, 255.0) as u8, p[1].round().clamp(0.0, 255.0) as u8, p[2].round().clamp(0.0, 255.0) as u8]
}

pub fn to_image(w: usize, h: usize, px: &[Px]) -> RgbImage {
    let mut img = RgbImage::new(w as u32, h as u32);
    for (i, &p) in px.iter().enumerate() {
        img.put_pixel((i % w) as u32, (i / w) as u32, image::Rgb(to_u8(p)));
    }
    img
}

pub fn index_image(w: usize, h: usize, idx: &[u16], palette: &[Rgb]) -> RgbImage {
    let mut img = RgbImage::new(w as u32, h as u32);
    for (i, &c) in idx.iter().enumerate() {
        img.put_pixel((i % w) as u32, (i / w) as u32, image::Rgb(palette[c as usize]));
    }
    img
}
