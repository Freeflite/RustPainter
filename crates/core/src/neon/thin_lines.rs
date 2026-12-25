// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Keeps thin bright lines when a picture shrinks onto the cell grid. Averaging a line a
//! few pixels wide into a cell many pixels wide dims it below what shows on a neon sign,
//! so neon line art (the usual picture for a neon sign) would lose its finer lines. On a
//! dark or clear background, each pixel first takes the brightest colour within half a
//! cell, so every line is at least a cell wide when averaged. On a light background the
//! picture is left alone (spreading the background would eat the lines instead).

use image::RgbaImage;

/// Share of the border that must be dark or clear.
const DARK_BORDER: f32 = 0.6;
/// Border pixels darker than this (0-255 brightness) count as dark.
const DARK: u32 = 64;

/// Brightness weighted by opacity.
fn key(p: &[u8; 4]) -> u32 {
    (p[0] as u32 * 54 + p[1] as u32 * 183 + p[2] as u32 * 19) * p[3] as u32 / 256
}

/// The picture with bright lines spread to half a cell (`shrink` picture pixels per
/// cell), or None when nothing needs doing.
pub(super) fn keep(img: &RgbaImage, shrink: f32) -> Option<RgbaImage> {
    let r = ((shrink - 1.0) / 2.0).floor() as i64;
    if r < 1 || !dark_border(img) {
        return None;
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let px: Vec<[u8; 4]> = img.pixels().map(|p| p.0).collect();
    let rows = brightest(&px, w, h, r, true);
    let both = brightest(&rows, w, h, r, false);
    let mut out = RgbaImage::new(w as u32, h as u32);
    for (p, q) in out.pixels_mut().zip(both) {
        p.0 = q;
    }
    Some(out)
}

fn dark_border(img: &RgbaImage) -> bool {
    let (w, h) = img.dimensions();
    let border = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
    let (mut dark, mut all) = (0usize, 0usize);
    for (x, y) in border {
        let p = img.get_pixel(x, y).0;
        all += 1;
        if p[3] < 128 || key(&p) < DARK * 255 {
            dark += 1;
        }
    }
    dark as f32 >= DARK_BORDER * all as f32
}

/// For each pixel, the brightest pixel within `r` along rows (or columns).
fn brightest(px: &[[u8; 4]], w: usize, h: usize, r: i64, along_rows: bool) -> Vec<[u8; 4]> {
    let (len, lines) = if along_rows { (w, h) } else { (h, w) };
    let at = |line: usize, i: usize| if along_rows { line * w + i } else { i * w + line };
    let mut out = px.to_vec();
    for line in 0..lines {
        for i in 0..len {
            let lo = (i as i64 - r).max(0) as usize;
            let hi = ((i as i64 + r) as usize).min(len - 1);
            let best = (lo..=hi).map(|j| px[at(line, j)]).max_by_key(key).unwrap_or(px[at(line, i)]);
            out[at(line, i)] = best;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn a_thin_line_on_black_survives_shrinking() {
        // A 2 px green line on black, shrunk 10x: plain averaging leaves it at a fifth
        // (about 51), too dim to count as lit.
        let mut img = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 255]));
        for y in 0..100 {
            for x in 50..52 {
                img.put_pixel(x, y, Rgba([0, 255, 0, 255]));
            }
        }
        let small = crate::neon::fit(&img, 10, 10, 1.0);
        let brightest = small.pixels().map(|p| p.0[1]).max().unwrap();
        assert!(brightest > 120, "{brightest}");
    }

    #[test]
    fn a_light_background_is_left_alone() {
        let img = RgbaImage::from_pixel(60, 60, Rgba([250, 250, 250, 255]));
        assert!(keep(&img, 10.0).is_none());
        let dark = RgbaImage::from_pixel(60, 60, Rgba([0, 0, 0, 255]));
        assert!(keep(&dark, 1.5).is_none(), "nothing to do when barely shrinking");
        assert!(keep(&dark, 10.0).is_some());
    }
}
