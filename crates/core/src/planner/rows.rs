// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Row fill: long back-and-forth strokes across the wide parts of a region.

use super::layer::Layer;
use crate::edt::dist_sq;
use crate::geom::{Pt, EPS};

impl Layer<'_> {
    /// Long back-and-forth rows across the wide parts of the region.
    pub(super) fn rows(&mut self, r: f32, valid: &[bool], reach: &[bool], min_gain: usize, strokes: &mut Vec<Vec<Pt>>) {
        let (w, h) = (self.w, self.h);
        let goal: Vec<bool> = (0..w * h).map(|i| self.remaining[i] && reach[i]).collect();
        let to_goal = dist_sq(&goal, w, h, self.tip);
        let r2 = r * r + EPS;
        let useful: Vec<bool> = (0..w * h).map(|i| valid[i] && to_goal[i] <= r2).collect();
        let used_rows: Vec<usize> = (0..h).filter(|&y| useful[y * w..(y + 1) * w].iter().any(|&b| b)).collect();
        let (Some(&ymin), Some(&ymax)) = (used_rows.first(), used_rows.last()) else {
            return;
        };
        let spacing = (2.0 * r * (1.0 - self.cfg.row_overlap)).floor().max(1.0);
        let nrows = ((ymax - ymin) as f32 / spacing).ceil() as usize + 1;
        let gap_max = (2.0 * r).ceil() as usize;
        let min_run = (self.cfg.raster_min_run * r).max(4.0) as usize;
        let mut log = Vec::new();
        let mut flip = false;
        let mut last_y = usize::MAX;
        for k in 0..nrows {
            let y = if nrows == 1 {
                ymin
            } else {
                ymin + ((ymax - ymin) as f32 * k as f32 / (nrows - 1) as f32).round() as usize
            };
            if y == last_y {
                continue;
            }
            last_y = y;
            let row = &useful[y * w..(y + 1) * w];
            let vrow = &valid[y * w..(y + 1) * w];
            let mut runs: Vec<(usize, usize)> = Vec::new();
            let mut x = 0;
            while x < w {
                if !row[x] {
                    x += 1;
                    continue;
                }
                let s = x;
                while x < w && row[x] {
                    x += 1;
                }
                let e = x - 1;
                // Bridge short gaps the brush may legally cross instead of lifting.
                if let Some(last) = runs.last_mut() {
                    if s - last.1 - 1 <= gap_max && vrow[last.1 + 1..s].iter().all(|&b| b) {
                        last.1 = e;
                        continue;
                    }
                }
                runs.push((s, e));
            }
            runs.retain(|&(s, e)| e - s + 1 >= min_run);
            if flip {
                runs.reverse();
            }
            for (s, e) in runs {
                let (a, b) = if flip { (e, s) } else { (s, e) };
                let (a, b) = ([a as f32, y as f32], [b as f32, y as f32]);
                log.clear();
                if self.mark(a, b, r, &mut log) < min_gain {
                    self.unmark(&log);
                    continue;
                }
                strokes.push(vec![a, b]);
            }
            flip = !flip;
        }
    }
}
