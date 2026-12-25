// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Tightens a hand-drawn canvas box to the canvas inside it.
//!
//! A blank canvas is one fairly even color and the frame around it looks different, so
//! walking inward from each side until the color matches the canvas finds the edge. The
//! canvas color is sampled in a band just inside the box edges (not the middle), so a
//! canvas that already has a picture in the middle still works. If no clear edge shows
//! up, the hand-drawn box is kept.
//!
//! A sign standing clear against the editor's plain backdrop (a banner, the town sign
//! post's plate) is snapped to its outline instead (`canvas_backdrop`), unless the
//! colour edge sits a band of frame inside the outline on every side: a picture frame.

use super::canvas_backdrop;
use super::rect::ScreenRect;
use image::RgbImage;

const TOLERANCE: i32 = 30;
const RUN: i32 = 4;
const INSET: i32 = 2;
/// A band of frame is at least this share of the screen width (a bevel is thinner).
const FRAME_PER_MILLE: u32 = 5;

pub fn refine(shot: &RgbImage, rough: ScreenRect) -> Option<ScreenRect> {
    let colour = colour_depths(shot, rough);
    let outline = canvas_backdrop::depths(shot, rough);
    let [left, right, top, bottom] = pick(colour, outline, shot.width())?;
    let r = rough;
    let out = ScreenRect {
        x: r.x + left + INSET,
        y: r.y + top + INSET,
        w: r.w - left - right - 2 * INSET,
        h: r.h - top - bottom - 2 * INSET,
    };
    // Reject anything that throws away much of the box: probably not a blank canvas.
    (out.w * 10 >= r.w * 7 && out.h * 10 >= r.h * 7).then_some(out)
}

/// Per side, how far in the canvas starts. A picture frame's canvas (the colour edge a
/// band inside the outline wherever both were found), or a box drawn across the sign's
/// frame (no outline), keeps the colour edges; otherwise the outline wins where found.
fn pick(colour: [Option<i32>; 4], outline: [Option<i32>; 4], screen_w: u32) -> Option<[i32; 4]> {
    let band = (screen_w * FRAME_PER_MILLE / 1000) as i32;
    let gaps: Vec<i32> = colour.iter().zip(&outline).filter_map(|(c, o)| Some((*c)? - (*o)?)).collect();
    let framed = !gaps.is_empty() && gaps.iter().all(|&g| g >= band);
    let none = outline.iter().all(Option::is_none);
    let side = |k: usize| if framed || none { colour[k] } else { outline[k].or(colour[k]) };
    Some([side(0)?, side(1)?, side(2)?, side(3)?])
}

/// How far in from each side [left, right, top, bottom] the colour matches the canvas.
fn colour_depths(shot: &RgbImage, rough: ScreenRect) -> [Option<i32>; 4] {
    let Some(reference) = border_band_color(shot, rough) else { return [None; 4] };
    let similar = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= shot.width() as i32 || y >= shot.height() as i32 {
            return false;
        }
        let p = shot.get_pixel(x as u32, y as u32).0;
        (0..3).all(|c| (p[c] as i32 - reference[c] as i32).abs() <= TOLERANCE)
    };
    // Walk from `start` in steps of `step` until RUN similar pixels in a row.
    let walk = |start: (i32, i32), step: (i32, i32), max: i32| -> Option<i32> {
        let mut run = 0;
        for i in 0..max {
            if similar(start.0 + step.0 * i, start.1 + step.1 * i) {
                run += 1;
                if run == RUN {
                    return Some(i - RUN + 1);
                }
            } else {
                run = 0;
            }
        }
        None
    };
    let lines = |n: i32| (0..9).map(move |k| n / 4 + k * n / 16);
    let (r, half_w, half_h) = (rough, rough.w / 2, rough.h / 2);
    [
        median(lines(r.h).filter_map(|dy| walk((r.x, r.y + dy), (1, 0), half_w)).collect()),
        median(lines(r.h).filter_map(|dy| walk((r.x + r.w - 1, r.y + dy), (-1, 0), half_w)).collect()),
        median(lines(r.w).filter_map(|dx| walk((r.x + dx, r.y), (0, 1), half_h)).collect()),
        median(lines(r.w).filter_map(|dx| walk((r.x + dx, r.y + r.h - 1), (0, -1), half_h)).collect()),
    ]
}

/// Median color of the band 8-14% inside the box edges: canvas, not frame, and usually
/// outside any picture in the middle.
fn border_band_color(shot: &RgbImage, r: ScreenRect) -> Option<[u8; 3]> {
    let (outer, inner) = (r.sub(0.08, 0.08, 0.92, 0.92), r.sub(0.14, 0.14, 0.86, 0.86));
    if outer.x < 0 || outer.y < 0 || outer.x + outer.w > shot.width() as i32 || outer.y + outer.h > shot.height() as i32 {
        return None;
    }
    let mut ch: [Vec<u8>; 3] = Default::default();
    for y in outer.y..outer.y + outer.h {
        for x in outer.x..outer.x + outer.w {
            if inner.x <= x && x < inner.x + inner.w && inner.y <= y && y < inner.y + inner.h {
                continue;
            }
            let p = shot.get_pixel(x as u32, y as u32).0;
            for k in 0..3 {
                ch[k].push(p[k]);
            }
        }
    }
    let mut out = [0u8; 3];
    for k in 0..3 {
        ch[k].sort_unstable();
        out[k] = ch[k][ch[k].len() / 2];
    }
    Some(out)
}

fn median(mut v: Vec<i32>) -> Option<i32> {
    if v.len() < 5 {
        return None;
    }
    v.sort_unstable();
    Some(v[v.len() / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_canvas_inside_frame() {
        // 300x300 light "frame" with a dark canvas at (40..260, 50..250).
        let mut img = RgbImage::from_pixel(300, 300, image::Rgb([220, 190, 150]));
        for y in 50..250 {
            for x in 40..260 {
                img.put_pixel(x, y, image::Rgb([75, 78, 82]));
            }
        }
        let rough = ScreenRect { x: 20, y: 30, w: 260, h: 240 };
        let r = refine(&img, rough).expect("edge found");
        assert_eq!((r.x, r.y), (40 + INSET, 50 + INSET));
        assert_eq!((r.w, r.h), (220 - 2 * INSET, 200 - 2 * INSET));
    }

    #[test]
    fn works_with_a_picture_in_the_middle() {
        let mut img = RgbImage::from_pixel(300, 300, image::Rgb([220, 190, 150]));
        for y in 50..250 {
            for x in 40..260 {
                img.put_pixel(x, y, image::Rgb([75, 78, 82]));
            }
        }
        for y in 100..200 {
            for x in 90..210 {
                img.put_pixel(x, y, image::Rgb([255, 0, 255]));
            }
        }
        let r = refine(&img, ScreenRect { x: 20, y: 30, w: 260, h: 240 }).expect("edge found");
        assert_eq!((r.x, r.y, r.w, r.h), (40 + INSET, 50 + INSET, 220 - 2 * INSET, 200 - 2 * INSET));
    }

    #[test]
    fn keeps_box_when_no_edge() {
        let img = RgbImage::from_pixel(100, 100, image::Rgb([75, 78, 82]));
        let rough = ScreenRect { x: 10, y: 10, w: 80, h: 80 };
        // Uniform: the edge is found immediately at the box border (no shrink).
        let r = refine(&img, rough).unwrap();
        assert_eq!((r.x, r.y), (10 + INSET, 10 + INSET));
    }
}
