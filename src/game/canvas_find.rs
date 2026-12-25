// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Finds the canvas on a screenshot without a hand-drawn box.
//!
//! The sign's surface is the largest evenly colored patch in the view that its frame
//! encloses, so it doesn't reach the screen edges (unlike the world behind the sign).
//! A picture already on the canvas is fine: the blank (or background) color around it
//! still spans the whole canvas. Returns a rough box with a small margin; the caller
//! snaps it to the exact edge with `canvas_detect::refine`.

use super::rect::ScreenRect;
use image::RgbImage;
use std::collections::HashMap;

const SCALE: u32 = 4;
const TOLERANCE: i32 = 28;
const CANDIDATES: usize = 4;
/// A patch must fill this much of its bounding box (rules out frames and other rings).
const MIN_FILL: f32 = 0.35;
/// And cover this much of the search area.
const MIN_SHARE: f32 = 0.04;

pub fn find(shot: &RgbImage, controls: ScreenRect) -> Option<ScreenRect> {
    // Search left of the control panel, below the top toolbar.
    let top = shot.height() as i32 / 20;
    let area = ScreenRect { x: 0, y: top, w: controls.x.clamp(1, shot.width() as i32), h: shot.height() as i32 - top };
    let crop = area.crop(shot);
    let small = image::imageops::resize(&crop, crop.width() / SCALE, crop.height() / SCALE, image::imageops::FilterType::Triangle);
    let (w, h) = (small.width() as usize, small.height() as usize);
    let px: Vec<[u8; 3]> = small.pixels().map(|p| p.0).collect();

    let mut best: Option<(usize, Patch)> = None;
    for color in common_colors(&px, w, h) {
        let mask: Vec<bool> = px.iter().map(|p| (0..3).all(|k| (p[k] as i32 - color[k] as i32).abs() <= TOLERANCE)).collect();
        for patch in patches(&mask, w, h) {
            let bbox = (patch.x1 - patch.x0 + 1) * (patch.y1 - patch.y0 + 1);
            let enclosed = patch.x0 > 0 && patch.y0 > 0 && patch.x1 < w - 1 && patch.y1 < h - 1;
            let ok = enclosed && patch.area as f32 >= MIN_FILL * bbox as f32 && patch.area as f32 >= MIN_SHARE * (w * h) as f32;
            if ok && best.as_ref().is_none_or(|(b, _)| bbox > *b) {
                best = Some((bbox, patch));
            }
        }
    }
    let (_, p) = best?;
    let s = SCALE as i32;
    let margin = 2 * s;
    Some(ScreenRect {
        x: area.x + p.x0 as i32 * s - margin,
        y: area.y + p.y0 as i32 * s - margin,
        w: (p.x1 - p.x0 + 1) as i32 * s + 2 * margin,
        h: (p.y1 - p.y0 + 1) as i32 * s + 2 * margin,
    })
}

/// The most common colors (4 bits per channel) in the middle half of the image, as
/// the mean color of each bin.
fn common_colors(px: &[[u8; 3]], w: usize, h: usize) -> Vec<[u8; 3]> {
    let mut bins: HashMap<u16, (u32, [u32; 3])> = HashMap::new();
    for y in h / 4..h * 3 / 4 {
        for x in w / 4..w * 3 / 4 {
            let p = px[y * w + x];
            let key = ((p[0] as u16 >> 4) << 8) | ((p[1] as u16 >> 4) << 4) | (p[2] as u16 >> 4);
            let e = bins.entry(key).or_insert((0, [0; 3]));
            e.0 += 1;
            for (sum, &v) in e.1.iter_mut().zip(p.iter()) {
                *sum += v as u32;
            }
        }
    }
    let mut v: Vec<(u32, [u32; 3])> = bins.into_values().collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.0));
    v.iter().take(CANDIDATES).map(|(n, s)| [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]).collect()
}

struct Patch {
    area: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

/// 4-connected patches of the mask.
fn patches(mask: &[bool], w: usize, h: usize) -> Vec<Patch> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for s in 0..w * h {
        if !mask[s] || seen[s] {
            continue;
        }
        seen[s] = true;
        stack.push(s);
        let mut p = Patch { area: 0, x0: s % w, y0: s / w, x1: s % w, y1: s / w };
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            p.area += 1;
            p.x0 = p.x0.min(x);
            p.y0 = p.y0.min(y);
            p.x1 = p.x1.max(x);
            p.y1 = p.y1.max(y);
            let mut visit = |j: usize| {
                if mask[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < w {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - w);
            }
            if y + 1 < h {
                visit(i + w);
            }
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    /// Grey world, light frame at (400..1300, 150..1050), dark canvas inside it.
    fn scene() -> RgbImage {
        let mut img = RgbImage::from_pixel(2000, 1200, Rgb([120, 121, 118]));
        fill(&mut img, (400, 150, 1300, 1050), [215, 190, 150]);
        fill(&mut img, (430, 180, 1270, 1020), [74, 78, 82]);
        img
    }

    fn fill(img: &mut RgbImage, r: (u32, u32, u32, u32), c: [u8; 3]) {
        for y in r.1..r.3 {
            for x in r.0..r.2 {
                img.put_pixel(x, y, Rgb(c));
            }
        }
    }

    fn controls() -> ScreenRect {
        ScreenRect { x: 1600, y: 100, w: 400, h: 800 }
    }

    fn assert_near(r: ScreenRect, x: i32, y: i32, w: i32, h: i32) {
        let tol = 3 * SCALE as i32;
        assert!((r.x - x).abs() <= tol && (r.y - y).abs() <= tol, "{r:?}");
        assert!((r.w - w).abs() <= 2 * tol && (r.h - h).abs() <= 2 * tol, "{r:?}");
    }

    #[test]
    fn finds_blank_canvas() {
        let r = find(&scene(), controls()).expect("found");
        assert_near(r, 430 - 8, 180 - 8, 840 + 16, 840 + 16);
    }

    #[test]
    fn finds_canvas_with_picture_on_it() {
        let mut img = scene();
        fill(&mut img, (600, 350, 1100, 850), [255, 0, 255]);
        let r = find(&img, controls()).expect("found");
        assert_near(r, 430 - 8, 180 - 8, 840 + 16, 840 + 16);
    }
}
