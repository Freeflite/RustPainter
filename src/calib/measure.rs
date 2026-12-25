// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Pure image measurements for calibration: what changed between two screenshots,
//! how big a dab is, whether a line is unbroken.

use image::RgbImage;

/// Pixels that changed between two same-size images.
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub on: Vec<bool>,
}

/// A connected patch of changed pixels.
#[derive(Debug, Clone, Copy)]
pub struct Blob {
    pub area: usize,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Blob {
    /// Diameter from the bounding box (hard brushes have crisp edges).
    pub fn diameter(&self) -> f32 {
        ((self.x1 - self.x0 + 1) + (self.y1 - self.y0 + 1)) as f32 / 2.0
    }

    pub fn touches_border(&self, w: usize, h: usize) -> bool {
        self.x0 <= 0 || self.y0 <= 0 || self.x1 >= w as i32 - 1 || self.y1 >= h as i32 - 1
    }
}

/// A pixel counts as changed when any channel moved by more than `thresh`.
pub fn diff(a: &RgbImage, b: &RgbImage, thresh: u8) -> Mask {
    let on = a
        .pixels()
        .zip(b.pixels())
        .map(|(p, q)| (0..3).any(|c| p.0[c].abs_diff(q.0[c]) > thresh))
        .collect();
    Mask { w: a.width() as usize, h: a.height() as usize, on }
}

impl Mask {
    pub fn get(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && self.on[y as usize * self.w + x as usize]
    }

    pub fn any_near(&self, p: (f32, f32), tol: f32) -> bool {
        let t = tol.ceil() as i32;
        let (cx, cy) = (p.0.round() as i32, p.1.round() as i32);
        (-t..=t).any(|dy| (-t..=t).any(|dx| (dx * dx + dy * dy) as f32 <= tol * tol && self.get(cx + dx, cy + dy)))
    }

    /// Fraction of points (1 px apart) along a-b with a changed pixel within `tol`.
    pub fn coverage(&self, a: (f32, f32), b: (f32, f32), tol: f32) -> f32 {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let n = len.ceil().max(1.0) as usize;
        let hits = (0..=n)
            .filter(|&i| {
                let t = i as f32 / n as f32;
                self.any_near((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), tol)
            })
            .count();
        hits as f32 / (n + 1) as f32
    }

    /// The 8-connected patch containing the changed pixel nearest to `p` (within `search`).
    pub fn blob_near(&self, p: (f32, f32), search: f32) -> Option<Blob> {
        let s = search.ceil() as i32;
        let (cx, cy) = (p.0.round() as i32, p.1.round() as i32);
        let mut seed = None;
        let mut best = f32::MAX;
        for dy in -s..=s {
            for dx in -s..=s {
                let d = (dx * dx + dy * dy) as f32;
                if d <= search * search && d < best && self.get(cx + dx, cy + dy) {
                    best = d;
                    seed = Some((cx + dx, cy + dy));
                }
            }
        }
        seed.map(|s| self.flood(s))
    }

    fn flood(&self, s: (i32, i32)) -> Blob {
        let mut seen = vec![false; self.w * self.h];
        let mut stack = vec![s];
        seen[s.1 as usize * self.w + s.0 as usize] = true;
        let mut b = Blob { area: 0, x0: s.0, y0: s.1, x1: s.0, y1: s.1 };
        while let Some((x, y)) = stack.pop() {
            b.area += 1;
            b.x0 = b.x0.min(x);
            b.y0 = b.y0.min(y);
            b.x1 = b.x1.max(x);
            b.y1 = b.y1.max(y);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if self.get(nx, ny) && !seen[ny as usize * self.w + nx as usize] {
                    seen[ny as usize * self.w + nx as usize] = true;
                    stack.push((nx, ny));
                }
            }
        }
        b
    }
}

/// Least-squares line y = a·x + b. None with fewer than 2 distinct x values.
pub fn fit_line(pts: &[(f32, f32)]) -> Option<(f32, f32)> {
    let n = pts.len() as f32;
    let (sx, sy) = pts.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    let (mx, my) = (sx / n, sy / n);
    let sxx: f32 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
    if pts.len() < 2 || sxx <= 1e-6 {
        return None;
    }
    let sxy: f32 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let a = sxy / sxx;
    Some((a, my - a * mx))
}

pub fn average(img: &RgbImage) -> [u8; 3] {
    let n = (img.width() * img.height()).max(1) as u64;
    let mut s = [0u64; 3];
    for p in img.pixels() {
        for (acc, &v) in s.iter_mut().zip(p.0.iter()) {
            *acc += v as u64;
        }
    }
    [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]
}

/// 0..1 likeness of two images (mean grey difference on a coarse grid; 1 = identical).
pub fn similarity(a: &RgbImage, b: &RgbImage) -> f32 {
    let (gw, gh) = (32u32, 32u32);
    let small = |img: &RgbImage| image::imageops::resize(img, gw, gh, image::imageops::FilterType::Triangle);
    let (sa, sb) = (small(a), small(b));
    let grey = |p: &image::Rgb<u8>| (p.0[0] as f32 + p.0[1] as f32 + p.0[2] as f32) / 3.0;
    let total: f32 = sa.pixels().zip(sb.pixels()).map(|(p, q)| (grey(p) - grey(q)).abs()).sum();
    1.0 - total / (gw * gh) as f32 / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn canvas() -> RgbImage {
        RgbImage::from_pixel(100, 60, Rgb([70, 70, 70]))
    }

    #[test]
    fn finds_dab_size() {
        let a = canvas();
        let mut b = a.clone();
        for y in 20..31 {
            for x in 40..51 {
                if (x - 45) * (x - 45) + (y - 25) * (y - 25) <= 25 {
                    b.put_pixel(x as u32, y as u32, Rgb([250, 250, 250]));
                }
            }
        }
        let m = diff(&a, &b, 40);
        let blob = m.blob_near((44.0, 26.0), 6.0).unwrap();
        assert_eq!(blob.diameter(), 11.0);
        assert_eq!((blob.x0, blob.y0, blob.x1, blob.y1), (40, 20, 50, 30));
        assert!(m.blob_near((10.0, 10.0), 5.0).is_none());
    }

    #[test]
    fn line_coverage() {
        let a = canvas();
        let mut b = a.clone();
        for x in 10..90 {
            if !(50..60).contains(&x) {
                b.put_pixel(x, 30, Rgb([255, 0, 255]));
            }
        }
        let m = diff(&a, &b, 40);
        let c = m.coverage((10.0, 30.0), (89.0, 30.0), 1.5);
        assert!(c > 0.85 && c < 0.95, "{c}");
        assert_eq!(m.coverage((10.0, 30.0), (49.0, 30.0), 1.5), 1.0);
    }

    #[test]
    fn fits_line() {
        let (a, b) = fit_line(&[(1.0, 5.0), (2.0, 7.0), (4.0, 11.0)]).unwrap();
        assert!((a - 2.0).abs() < 1e-4 && (b - 3.0).abs() < 1e-4);
        assert!(fit_line(&[(1.0, 1.0)]).is_none());
    }

    #[test]
    fn similarity_bounds() {
        let a = canvas();
        assert!((similarity(&a, &a) - 1.0).abs() < 1e-6);
        let b = RgbImage::from_pixel(100, 60, Rgb([255, 255, 255]));
        assert!(similarity(&a, &b) < 0.5);
    }
}
