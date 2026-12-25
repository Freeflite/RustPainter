// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Where glazes go: after a base colour layer, over the pixels no later base stroke
//! touches. Everything else gets painted over later, so a glaze may spill there for
//! free, the way a painter glazes the sky before painting the trees in front of it.

use crate::planner::Plan;
use crate::sim::{DabModel, StrokeMask};

/// A place for glazes: before `plan.steps[at]`, where the pixels in `settled` (and
/// those of earlier stages) are final.
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    pub at: usize,
    pub settled: Vec<usize>,
}

/// Stages after each colour layer that settles at least `min_new` pixels, and after
/// the last step. Pixels no step touches settle at the first stage.
pub fn stages(plan: &Plan, dabs: &DabModel, min_new: usize) -> Vec<Stage> {
    let (w, h) = (plan.width, plan.height);
    // last[i]: one past the last step that touches pixel i (0 = none).
    let mut last = vec![0usize; w * h];
    let mut mask = StrokeMask::new(w, h);
    for (si, step) in plan.steps.iter().enumerate() {
        for s in &step.strokes {
            mask.paint(step, s, dabs);
            for &i in &mask.touched {
                last[i] = si + 1;
            }
            mask.clear();
        }
    }
    let n = plan.steps.len();
    let ends = (1..=n).filter(|&at| at == n || plan.steps[at].color != plan.steps[at - 1].color);
    let mut by_end: Vec<Vec<usize>> = vec![Vec::new(); n + 1];
    for (i, &l) in last.iter().enumerate() {
        by_end[l].push(i);
    }
    let mut out = Vec::new();
    let mut pending = std::mem::take(&mut by_end[0]);
    let mut from = 1;
    for at in ends {
        for v in &mut by_end[from..=at] {
            pending.append(v);
        }
        from = at + 1;
        if pending.len() >= min_new.max(1) || at == n {
            pending.sort_unstable();
            out.push(Stage { at, settled: std::mem::take(&mut pending) });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::{BrushKind, Step};

    #[test]
    fn pixels_settle_after_their_last_layer() {
        let st = |color, pts: Vec<[f32; 2]>| Step { color, radius: 0.5, opacity: 1.0, brush: BrushKind::Hard, strokes: vec![pts] };
        // Colour 0 paints row 0 and pixel (0,1); colour 1 paints (0,1) again, then row 2.
        let steps = vec![st(0, vec![[0.0, 0.0], [3.0, 0.0]]), st(0, vec![[0.0, 1.0]]), st(1, vec![[0.0, 1.0]]), st(1, vec![[0.0, 2.0], [3.0, 2.0]])];
        let plan = Plan { width: 4, height: 3, palette: vec![], order: vec![], steps, unpainted_pixels: 0 };
        let got = stages(&plan, &DabModel::default(), 1);
        // Untouched row 1 pixels settle with colour 0's row 0.
        assert_eq!(got, vec![Stage { at: 2, settled: vec![0, 1, 2, 3, 5, 6, 7] }, Stage { at: 4, settled: vec![4, 8, 9, 10, 11] }]);
        // With a high bar, everything waits for the end.
        assert_eq!(stages(&plan, &DabModel::default(), 100).len(), 1);
    }
}
