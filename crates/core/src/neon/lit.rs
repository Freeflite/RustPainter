// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Which cells light up. Off: transparent cells (alpha under half), the picture's
//! background colour (for a picture without transparency of its own: the colour covering
//! a clear majority of its border) and very dark colours, which barely show on a neon
//! sign. Lit cells keep their colour for the palette.

use crate::color::{dist2, oklab, oklab_to_rgb, Lab, Rgb};
use image::RgbaImage;

/// Darker than this (Oklab lightness) is off: `#202020` paint is nearly invisible.
pub(super) const DARK_L: f32 = 0.28;
/// Cells this close (Oklab) to the background colour are background.
const BG_TOL: f32 = 0.07;
/// Share of the border one colour must cover to be the background.
const BG_SHARE: f32 = 0.6;
/// Border depth in cells.
const RING: usize = 2;
/// A picture whose box is at most this transparent counts as opaque.
const OPAQUE_BOX: f32 = 0.02;

pub(super) struct LitFrame {
    /// Colour of each lit cell, None where off.
    pub cells: Vec<Option<Rgb>>,
    /// The background colour found around the border, if any.
    pub background: Option<Rgb>,
    /// Share of the picture's own box (around its opaque cells) that is off.
    pub clear: f32,
}

pub(super) fn lit_cells(img: &RgbaImage) -> LitFrame {
    let w = img.width() as usize;
    let px: Vec<[u8; 4]> = img.pixels().map(|p| p.0).collect();
    let Some(b) = content_box(&px, w) else {
        return LitFrame { cells: vec![None; px.len()], background: None, clear: 1.0 };
    };
    let inside: Vec<usize> = b.cells(w).collect();
    let holes = inside.iter().filter(|&&i| px[i][3] < 128).count();
    // A photo (letterboxed or not) reaches across the picture one way or the other; a
    // solid shape on a clear background doesn't, and mustn't count as its own background.
    let h = px.len() / w.max(1);
    let spans = (b.x0 == 0 && b.x1 + 1 == w) || (b.y0 == 0 && b.y1 + 1 == h);
    let photo = spans && (holes as f32) <= OPAQUE_BOX * inside.len() as f32;
    let background = if photo { border_colour(&px, w, &b) } else { None };
    let bg = background.map(oklab);
    let cells: Vec<Option<Rgb>> = px
        .iter()
        .map(|p| {
            let c = [p[0], p[1], p[2]];
            let l = oklab(c);
            let is_bg = bg.is_some_and(|b| dist2(b, l) <= BG_TOL * BG_TOL);
            (p[3] >= 128 && l[0] >= DARK_L && !is_bg).then_some(c)
        })
        .collect();
    let off = inside.iter().filter(|&&i| cells[i].is_none()).count();
    LitFrame { cells, background, clear: off as f32 / inside.len() as f32 }
}

/// Bounding box of the opaque cells, inclusive.
struct BBox {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl BBox {
    fn cells(&self, w: usize) -> impl Iterator<Item = usize> + '_ {
        (self.y0..=self.y1).flat_map(move |y| (self.x0..=self.x1).map(move |x| y * w + x))
    }

    fn on_ring(&self, x: usize, y: usize) -> bool {
        x - self.x0 < RING || self.x1 - x < RING || y - self.y0 < RING || self.y1 - y < RING
    }
}

fn content_box(px: &[[u8; 4]], w: usize) -> Option<BBox> {
    let mut b: Option<BBox> = None;
    for (i, p) in px.iter().enumerate() {
        if p[3] < 128 {
            continue;
        }
        let (x, y) = (i % w, i / w);
        b = Some(match b {
            None => BBox { x0: x, y0: y, x1: x, y1: y },
            Some(b) => BBox { x0: b.x0.min(x), y0: b.y0.min(y), x1: b.x1.max(x), y1: b.y1.max(y) },
        });
    }
    b
}

/// The colour covering a clear majority of the box's border, if one does.
fn border_colour(px: &[[u8; 4]], w: usize, b: &BBox) -> Option<Rgb> {
    let ring: Vec<Lab> = b
        .cells(w)
        .filter(|&i| px[i][3] >= 128 && b.on_ring(i % w, i / w))
        .map(|i| oklab([px[i][0], px[i][1], px[i][2]]))
        .collect();
    let tol2 = BG_TOL * BG_TOL;
    let near = |c: Lab| ring.iter().filter(|&&l| dist2(l, c) <= tol2).count();
    let step = (ring.len() / 48).max(1);
    let best = ring.iter().step_by(step).copied().max_by_key(|&c| near(c))?;
    let members: Vec<Lab> = ring.iter().copied().filter(|&l| dist2(l, best) <= tol2).collect();
    let n = members.len() as f32;
    let mean: Lab = std::array::from_fn(|k| members.iter().map(|l| l[k]).sum::<f32>() / n);
    (near(mean) as f32 >= BG_SHARE * ring.len() as f32).then(|| oklab_to_rgb(mean))
}
