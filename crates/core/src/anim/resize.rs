// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Resizes a picture to premultiplied floating-point pixels. Shrinking averages exactly
//! the source area under each new pixel, straight from the 8-bit picture, so even a huge
//! photo needs little memory; growing (small pictures only) blends smoothly.

use image::{imageops, Rgba, Rgba32FImage, RgbaImage};

/// `img` resized to `tw` x `th`, premultiplied, each channel 0..1, row by row.
pub(crate) fn premultiplied(img: &RgbaImage, tw: u32, th: u32) -> Vec<[f32; 4]> {
    let (iw, ih) = img.dimensions();
    if tw <= iw && th <= ih {
        return shrink(img, tw, th);
    }
    let pre = Rgba32FImage::from_fn(iw, ih, |x, y| Rgba(premul(img.get_pixel(x, y).0)));
    imageops::resize(&pre, tw, th, imageops::FilterType::Triangle).pixels().map(|p| p.0).collect()
}

fn premul(p: [u8; 4]) -> [f32; 4] {
    let a = p[3] as f32 / 255.0;
    [p[0] as f32 / 255.0 * a, p[1] as f32 / 255.0 * a, p[2] as f32 / 255.0 * a, a]
}

/// For each new pixel along one axis: the first source pixel it covers and how much of
/// each covered source pixel counts (the weights add up to 1).
fn spans(src: u32, dst: u32) -> Vec<(usize, Vec<f32>)> {
    let r = src as f64 / dst as f64;
    (0..dst)
        .map(|i| {
            let (a, b) = (i as f64 * r, (i + 1) as f64 * r);
            let first = a.floor() as usize;
            let last = (b.ceil() as usize).min(src as usize);
            let weights = (first..last).map(|s| ((b.min(s as f64 + 1.0) - a.max(s as f64)) / r) as f32).collect();
            (first, weights)
        })
        .collect()
}

/// Area-average shrink: each new pixel is the mean of the source area it covers.
fn shrink(img: &RgbaImage, tw: u32, th: u32) -> Vec<[f32; 4]> {
    let (iw, ih) = img.dimensions();
    let (cols, rows) = (spans(iw, tw), spans(ih, th));
    let tw = tw as usize;
    // Rows first: every source row squeezed to the new width.
    let mut narrow = vec![[0.0f32; 4]; tw * ih as usize];
    for y in 0..ih {
        let out = &mut narrow[y as usize * tw..(y as usize + 1) * tw];
        for (cell, (first, weights)) in out.iter_mut().zip(&cols) {
            for (k, wgt) in weights.iter().enumerate() {
                let p = premul(img.get_pixel((first + k) as u32, y).0);
                for (c, v) in cell.iter_mut().zip(p) {
                    *c += wgt * v;
                }
            }
        }
    }
    // Then columns: the narrowed rows squeezed to the new height.
    let mut out = vec![[0.0f32; 4]; tw * th as usize];
    for (j, (first, weights)) in rows.iter().enumerate() {
        for (k, wgt) in weights.iter().enumerate() {
            let src = &narrow[(first + k) * tw..(first + k + 1) * tw];
            for (cell, p) in out[j * tw..(j + 1) * tw].iter_mut().zip(src) {
                for (c, v) in cell.iter_mut().zip(p) {
                    *c += wgt * v;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_averages_area_and_keeps_colour() {
        let mut img = RgbaImage::new(4, 2);
        for x in 0..2 {
            for y in 0..2 {
                img.put_pixel(x, y, Rgba([255, 0, 0, 255]));
            }
        }
        let out = premultiplied(&img, 2, 1);
        assert_eq!(out.len(), 2);
        assert!((out[0][0] - 1.0).abs() < 1e-6 && (out[0][3] - 1.0).abs() < 1e-6);
        assert_eq!(out[1], [0.0; 4]);
        // Three source pixels into two: the middle one is split half and half.
        let out = premultiplied(&RgbaImage::from_pixel(3, 1, Rgba([0, 255, 0, 255])), 2, 1);
        assert!(out.iter().all(|p| (p[1] - 1.0).abs() < 1e-5 && (p[3] - 1.0).abs() < 1e-5));
    }
}
