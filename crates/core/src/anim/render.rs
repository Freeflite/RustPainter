// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Draws one frame: the letterboxed picture moved, turned, scaled, wiped and recoloured
//! as its key says, sampled smoothly (bilinear, several samples per pixel when shrunk).

use super::canvas::Canvas;
use super::hue;
use super::keys::Key;
use super::reveal::{cut_column, wipe, Cut};
use std::borrow::Cow;

/// Most samples per pixel along one axis when the picture is drawn small.
const MAX_SAMPLES: u32 = 8;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

/// Frame `key` of the picture in `base` (already letterboxed onto the sign's canvas).
/// `shrink` scales everything about the centre on top of the key's own scale; `cut`
/// and `n` say how a partial reveal picks its cut.
pub(crate) fn render(base: &Canvas, key: &Key, shrink: f32, cut: Cut, n: usize) -> Canvas {
    let (w, h) = (base.w, base.h);
    if !key.visible || w == 0 || h == 0 {
        return Canvas::blank(w, h);
    }
    let src: Cow<Canvas> = if key.reveal < 1.0 {
        Cow::Owned(wipe(base, cut_column(base, key.reveal, cut, n)))
    } else {
        Cow::Borrowed(base)
    };
    let sx = key.sx * shrink;
    let sy = key.sy * shrink;
    if sx.abs() < 1e-4 || sy.abs() < 1e-4 {
        return Canvas::blank(w, h);
    }
    let plain = near(sx, 1.0) && near(sy, 1.0) && near(key.angle_deg.rem_euclid(360.0), 0.0);
    let mut out = if plain && near(key.dx, 0.0) && near(key.dy, 0.0) {
        src.into_owned()
    } else {
        transform(&src, key, sx, sy, plain)
    };
    if !near(key.hue_deg.rem_euclid(360.0), 0.0) {
        recolour(&mut out, key.hue_deg);
    }
    out
}

/// Inverse-maps every output pixel back into `src` and averages bilinear samples.
fn transform(src: &Canvas, key: &Key, sx: f32, sy: f32, plain: bool) -> Canvas {
    let (w, h) = (src.w, src.h);
    let (wf, hf) = (w as f32, h as f32);
    let (cx, cy) = (wf / 2.0, hf / 2.0);
    let (sin, cos) = key.angle_deg.to_radians().sin_cos();
    let samples = |s: f32| ((1.0 / s.abs()).ceil() as u32).clamp(1, MAX_SAMPLES);
    let (mut nx, mut ny) = (samples(sx), samples(sy));
    if !near(sin, 0.0) {
        nx = nx.max(ny);
        ny = nx;
    }
    // Plain moves wrap by sampling around the edges; anything else wraps its output.
    let wrap_sampling = key.wrap && plain;
    let weight = 1.0 / (nx * ny) as f32;
    let mut out = Canvas::blank(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for j in 0..ny {
                for i in 0..nx {
                    let mut qx = x as f32 + (i as f32 + 0.5) / nx as f32 - key.dx * wf;
                    let mut qy = y as f32 + (j as f32 + 0.5) / ny as f32 - key.dy * hf;
                    if key.wrap && !plain {
                        qx = qx.rem_euclid(wf);
                        qy = qy.rem_euclid(hf);
                    }
                    let (rx, ry) = (qx - cx, qy - cy);
                    let ux = (rx * cos + ry * sin) / sx + cx;
                    let uy = (-rx * sin + ry * cos) / sy + cy;
                    let p = src.sample(ux - 0.5, uy - 0.5, wrap_sampling);
                    for (a, v) in acc.iter_mut().zip(p) {
                        *a += v;
                    }
                }
            }
            out.px[(y * w + x) as usize] = acc.map(|v| v * weight);
        }
    }
    out
}

/// Turns the hue of every lit pixel, keeping its alpha.
fn recolour(c: &mut Canvas, deg: f32) {
    for p in &mut c.px {
        let a = p[3];
        if a <= 0.0 {
            continue;
        }
        let straight = [p[0] / a, p[1] / a, p[2] / a];
        let [r, g, b] = hue::rotate(straight, deg);
        *p = [r * a, g * a, b * a, a];
    }
}
