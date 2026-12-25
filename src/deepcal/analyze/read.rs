// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Reading marks: how far each pixel of a test's cell moved from what was under it
//! toward the ink, in the colour space the game mixes in. 0 is untouched, 1 covered.

use super::load::Captured;
use super::screen::Response;
use crate::deepcal::spec::Test;
use serde::Serialize;

/// Too little difference between ink and what's under it to read a mark.
const MIN_CONTRAST: f32 = 0.12;

/// Where colours are mixed: on the typed (sRGB) numbers, or in linear light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Space {
    Typed,
    Linear,
}

impl Space {
    pub fn encode(self, t: f32) -> f32 {
        match self {
            Space::Typed => t,
            Space::Linear if t <= 0.04045 => t / 12.92,
            Space::Linear => ((t + 0.055) / 1.055).powf(2.4),
        }
    }

    pub fn decode(self, v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        match self {
            Space::Typed => v,
            Space::Linear if v <= 0.003_130_8 => v * 12.92,
            Space::Linear => 1.055 * v.powf(1.0 / 2.4) - 0.055,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Space::Typed => "on the typed values (sRGB)",
            Space::Linear => "in linear light",
        }
    }
}

pub struct Reader<'a> {
    pub resp: &'a Response,
    pub space: Space,
}

impl Reader<'_> {
    /// A screen colour as the typed colour it shows, in the mixing space.
    pub fn value(&self, screen: [f32; 3]) -> [f32; 3] {
        self.resp.typed3(screen).map(|t| self.space.encode(t))
    }

    pub fn hex(&self, h: [u8; 3]) -> [f32; 3] {
        h.map(|v| self.space.encode(v as f32 / 255.0))
    }

    /// The colour `hex` mixed with `ink` at `alpha`, as typed values 0..1.
    pub fn mix(&self, under: [u8; 3], ink: [u8; 3], alpha: f32) -> [f32; 3] {
        let (u, c) = (self.hex(under), self.hex(ink));
        std::array::from_fn(|k| self.space.decode(u[k] + alpha * (c[k] - u[k])))
    }
}

/// How far `now` moved from `before` toward `ink`, if they differ enough to tell.
pub fn alpha(before: [f32; 3], now: [f32; 3], ink: [f32; 3]) -> Option<f32> {
    let d: [f32; 3] = std::array::from_fn(|k| ink[k] - before[k]);
    let n: f32 = d.iter().map(|v| v * v).sum();
    (n >= MIN_CONTRAST * MIN_CONTRAST).then(|| (0..3).map(|k| (now[k] - before[k]) * d[k]).sum::<f32>() / n)
}

/// One test's coverage, per pixel of its cell.
pub struct Cover {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
    pub a: Vec<f32>,
}

impl Cover {
    /// None when the ink is too close to what it was painted on.
    pub fn read(cap: &Captured, t: &Test, r: &Reader) -> Option<Self> {
        let under = r.hex(t.under.unwrap_or(cap.sheet.ground));
        let ink = r.hex(t.set.color);
        alpha(under, under, ink)?;
        let [x0, y0, w, h] = t.cell;
        let (before, after) = (cap.before(), &cap.after);
        let mut a = Vec::with_capacity((w * h) as usize);
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let (b, n) = (r.value(before.at(x, y)), r.value(after.at(x, y)));
                a.push(alpha(b, n, ink).unwrap_or(0.0));
            }
        }
        Some(Self { x0, y0, w, h, a })
    }

    /// Coverage at canvas pixel (x, y); 0 outside the cell.
    pub fn at(&self, x: i32, y: i32) -> f32 {
        let (u, v) = (x - self.x0, y - self.y0);
        if u < 0 || v < 0 || u >= self.w || v >= self.h {
            return 0.0;
        }
        self.a[(v * self.w + u) as usize]
    }

    /// Mean coverage over the cell's pixels at offsets (dx, dy) from `c` where `keep` holds.
    pub fn mean_where(&self, c: [f32; 2], keep: impl Fn(f32, f32) -> bool) -> f32 {
        let (mut s, mut n) = (0.0, 0.0);
        for v in 0..self.h {
            for u in 0..self.w {
                let (dx, dy) = ((self.x0 + u) as f32 - c[0], (self.y0 + v) as f32 - c[1]);
                if keep(dx, dy) {
                    s += self.a[(v * self.w + u) as usize];
                    n += 1.0;
                }
            }
        }
        if n > 0.0 {
            s / n
        } else {
            0.0
        }
    }

    /// Mean coverage in rings `step` px wide around `c`: ring k holds distances k*step..(k+1)*step.
    pub fn profile(&self, c: [f32; 2], step: f32, rings: usize) -> Vec<f32> {
        let mut s = vec![(0.0f32, 0.0f32); rings];
        for v in 0..self.h {
            for u in 0..self.w {
                let (dx, dy) = ((self.x0 + u) as f32 - c[0], (self.y0 + v) as f32 - c[1]);
                let k = ((dx * dx + dy * dy).sqrt() / step) as usize;
                if k < rings {
                    s[k].0 += self.a[(v * self.w + u) as usize];
                    s[k].1 += 1.0;
                }
            }
        }
        s.iter().map(|&(a, n)| if n > 0.0 { a / n } else { 0.0 }).collect()
    }

    /// The coverage-weighted centre of the marks (pixels over half covered).
    pub fn centroid(&self) -> Option<[f32; 2]> {
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
        for v in 0..self.h {
            for u in 0..self.w {
                let a = self.a[(v * self.w + u) as usize];
                if a > 0.5 {
                    sx += a * (self.x0 + u) as f32;
                    sy += a * (self.y0 + v) as f32;
                    n += a;
                }
            }
        }
        (n > 4.0).then(|| [sx / n, sy / n])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_round_trip_and_alpha_reads_a_mix() {
        for s in [Space::Typed, Space::Linear] {
            for t in [0.0, 0.02, 0.3, 0.7, 1.0] {
                assert!((s.decode(s.encode(t)) - t).abs() < 1e-4);
            }
        }
        let (b, ink) = ([0.0, 0.0, 0.0], [1.0, 0.5, 0.0]);
        let a = alpha(b, [0.3, 0.15, 0.0], ink).unwrap();
        assert!((a - 0.3).abs() < 1e-5);
        assert!(alpha([0.5; 3], [0.5; 3], [0.52; 3]).is_none());
    }
}
