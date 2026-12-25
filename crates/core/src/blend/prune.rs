// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Drops base strokes that don't pay for their time. A speck that barely changes how the
//! painting looks from a step back (`seen`) takes as long to paint as one that matters,
//! so small strokes must each buy `per_second` of error reduction per second they take.
//!
//! Base strokes are opaque, so taking one away shows whatever the strokes before it left
//! on its pixels. The strokes cheapest to lose go first and the rest are re-checked as
//! their neighbours go; glazes can then win an area's overall tone back with long
//! translucent rows. A stroke is never removed if that would leave a pixel unpainted.

use super::scene::Scene;
use super::stacks::{by_pixel, Csr};
use crate::color::Lab;
use crate::estimate::stroke_seconds;
use crate::geom::stroke_tip;
use crate::planner::{Plan, Step};
use crate::profile::TimingCfg;
use crate::seen::{dist, lab, Blur, SHARP};
use crate::sim::Px;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Strokes with a wider brush than this always stay (they lay down the big areas).
pub const MAX_RADIUS: f32 = 3.0;
/// Most times a stroke that stays is checked again after its neighbours change.
const MAX_CHECKS: u8 = 3;

/// The opaque base, stroke by stroke, and how it looks.
pub struct Pruner<'a> {
    w: usize,
    h: usize,
    blur: &'a Blur,
    px: Vec<Px>,
    bpx: Vec<Px>,
    src: &'a [Lab],
    bsrc: &'a [Lab],
    err: Vec<f32>,
    berr: Vec<f32>,
    /// What shows where no stroke is: the start canvas (None = never painted).
    under: Vec<Option<Px>>,
    color: Vec<Px>,
    secs: Vec<f32>,
    /// Which (step, stroke) each stroke id is, and whether it may go.
    at: Vec<(usize, usize)>,
    candidate: Vec<bool>,
    alive: Vec<bool>,
    /// Pixels of each stroke, and the strokes on each pixel in paint order.
    foot: Csr,
    stack: Csr,
    // Scratch for one change: new colours of the pixels it uncovers, and the change
    // to the blurred picture around them.
    delta: Vec<(usize, Px)>,
    bdelta: Vec<Px>,
    btouched: Vec<usize>,
}

/// Strokes removed from `plan` (opaque flat steps over `scene`'s start canvas) because
/// each bought less than `per_second` of seen-error reduction per second.
pub fn prune(plan: &mut Plan, scene: &Scene, timing: &TimingCfg, per_second: f32) -> usize {
    let mut p = Pruner::new(plan, scene, timing);
    let removed = p.run(per_second);
    if removed > 0 {
        plan.steps = p.surviving(&plan.steps);
    }
    removed
}

#[derive(PartialEq)]
struct Key(f32, u32);

impl Eq for Key {}

impl Ord for Key {
    // Smallest value first out of the (max-)heap.
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl<'a> Pruner<'a> {
    fn new(plan: &Plan, scene: &'a Scene, timing: &TimingCfg) -> Self {
        let (w, h) = (plan.width, plan.height);
        let (palette, start, blank, blur) = (&scene.palette, &scene.start, &scene.blank, &scene.blur);
        let (src, bsrc) = (&scene.src[..], &scene.bsrc[..]);
        let n = w * h;
        let (mut at, mut color, mut secs, mut candidate) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut off, mut items) = (vec![0u32], Vec::new());
        let mut last = vec![u32::MAX; n];
        let mut px: Vec<Px> = (0..n).map(|i| start[i].unwrap_or(blank[i])).collect();
        for (si, step) in plan.steps.iter().enumerate() {
            for (ki, pts) in step.strokes.iter().enumerate() {
                let id = at.len() as u32;
                let c = palette[step.color];
                stroke_tip(w, h, pts, step.radius, step.brush.tip(), |i| {
                    if last[i] != id {
                        last[i] = id;
                        items.push(i as u32);
                        px[i] = c;
                    }
                });
                off.push(items.len() as u32);
                at.push((si, ki));
                color.push(c);
                secs.push(stroke_seconds(pts, timing) as f32);
                candidate.push(step.radius <= MAX_RADIUS && step.solid());
            }
        }
        let foot = Csr { off, items };
        let stack = by_pixel(&foot, n);
        let bpx = blur.apply(&px);
        let err = (0..n).map(|i| dist(lab(px[i]), src[i])).collect();
        let berr = (0..n).map(|i| dist(lab(bpx[i]), bsrc[i])).collect();
        let alive = vec![true; at.len()];
        let under = start.to_vec();
        Self { w, h, blur, px, bpx, src, bsrc, err, berr, under, color, secs, at, candidate, alive, foot, stack, delta: Vec::new(), bdelta: vec![[0.0; 3]; n], btouched: Vec::new() }
    }

    /// Removes strokes, cheapest to lose first, while one buys less than `per_second`.
    fn run(&mut self, per_second: f32) -> usize {
        let mut heap = BinaryHeap::new();
        for s in 0..self.at.len() {
            if self.candidate[s] {
                if let Some(harm) = self.change(s, false) {
                    heap.push(Key(harm / self.secs[s], s as u32));
                }
            }
        }
        let mut checks = vec![0u8; self.at.len()];
        let mut removed = 0;
        while let Some(Key(was, id)) = heap.pop() {
            let s = id as usize;
            let Some(harm) = self.change(s, false) else { continue };
            let now = harm / self.secs[s];
            if now < per_second {
                self.change(s, true);
                removed += 1;
            } else if (now - was).abs() > 0.01 * was.abs() && checks[s] < MAX_CHECKS {
                // Its neighbours changed since it was ranked: rank it again.
                checks[s] += 1;
                heap.push(Key(now, id));
            }
        }
        removed
    }

    /// The topmost living stroke on pixel `i` other than `skip`, if any.
    fn top(&self, i: usize, skip: usize) -> Option<usize> {
        self.stack.get(i).iter().rev().map(|&s| s as usize).find(|&s| s != skip && self.alive[s])
    }

    /// How much the seen error would grow (negative: shrink) without stroke `s`, or None
    /// if that would leave a pixel unpainted. With `apply`, removes the stroke.
    fn change(&mut self, s: usize, apply: bool) -> Option<f32> {
        self.delta.clear();
        for &i in self.foot.get(s) {
            let i = i as usize;
            if self.top(i, usize::MAX) != Some(s) {
                continue;
            }
            let shown = match self.top(i, s) {
                Some(below) => self.color[below],
                None => self.under[i]?,
            };
            self.delta.push((i, shown));
        }
        let harm = self.spread();
        if apply {
            self.alive[s] = false;
            for &(i, c) in &self.delta {
                self.px[i] = c;
                self.err[i] = dist(lab(c), self.src[i]);
            }
            for &i in &self.btouched {
                let b = &mut self.bpx[i];
                (0..3).for_each(|k| b[k] += self.bdelta[i][k]);
                self.berr[i] = dist(lab(*b), self.bsrc[i]);
            }
        }
        for &i in &self.btouched {
            self.bdelta[i] = [0.0; 3];
        }
        self.btouched.clear();
        Some(harm)
    }

    /// Blurs the pending pixel changes into `bdelta` and returns the error they add.
    fn spread(&mut self) -> f32 {
        let (w, h, r) = (self.w as i64, self.h as i64, self.blur.r as i64);
        let mut sharp = 0.0;
        for &(j, c) in &self.delta {
            let d = [c[0] - self.px[j][0], c[1] - self.px[j][1], c[2] - self.px[j][2]];
            sharp += dist(lab(c), self.src[j]) - self.err[j];
            let (jx, jy) = ((j % self.w) as i64, (j / self.w) as i64);
            for y in (jy - r).max(0)..=(jy + r).min(h - 1) {
                for x in (jx - r).max(0)..=(jx + r).min(w - 1) {
                    let i = (y * w + x) as usize;
                    let wt = self.blur.weight(x as usize, y as usize, jx - x, jy - y);
                    let b = &mut self.bdelta[i];
                    if b == &[0.0; 3] {
                        self.btouched.push(i);
                    }
                    (0..3).for_each(|k| b[k] += wt * d[k]);
                }
            }
        }
        let blurred: f32 = self
            .btouched
            .iter()
            .map(|&i| {
                let b = self.bpx[i];
                let nb = [b[0] + self.bdelta[i][0], b[1] + self.bdelta[i][1], b[2] + self.bdelta[i][2]];
                dist(lab(nb), self.bsrc[i]) - self.berr[i]
            })
            .sum();
        blurred + SHARP * sharp
    }

    /// `steps` without the removed strokes (and without steps left empty).
    fn surviving(&self, steps: &[Step]) -> Vec<Step> {
        let mut out: Vec<Step> = steps.iter().map(|s| Step { strokes: Vec::new(), ..s.clone() }).collect();
        for (s, &(si, ki)) in self.at.iter().enumerate() {
            if self.alive[s] {
                out[si].strokes.push(steps[si].strokes[ki].clone());
            }
        }
        out.retain(|s| !s.strokes.is_empty());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::BrushKind;
    use crate::seen::SIGMA;

    fn scene(palette: &[Px], src: &[Px], w: usize, h: usize, blank: Px) -> Scene {
        let blur = Blur::new(w, h, SIGMA);
        let lab_of = |v: &[Px]| v.iter().map(|&p| lab(p)).collect::<Vec<_>>();
        let bsrc = lab_of(&blur.apply(src));
        Scene { blur, palette: palette.to_vec(), start: vec![None; w * h], blank: vec![blank; w * h], src: lab_of(src), bsrc }
    }

    fn timing() -> TimingCfg {
        TimingCfg { travel_ms: 12.0, down_ms: 12.0, up_ms: 12.0, vertex_ms: 45.0, max_segment_px: 0.0, color_switch: 0.6, brush_switch: 0.6, kind_switch: 0.15, opacity_switch: 0.6 }
    }

    fn step(color: usize, radius: f32, strokes: Vec<Vec<[f32; 2]>>) -> Step {
        Step { color, radius, opacity: 1.0, brush: BrushKind::Hard, strokes }
    }

    #[test]
    fn faint_specks_go_and_strong_ones_stay() {
        let (w, h) = (24, 24);
        // A grey field with one near-grey speck and one white speck.
        let palette = [[100.0; 3], [104.0; 3], [250.0; 3]];
        let mut src: Vec<Px> = vec![palette[0]; w * h];
        src[6 * w + 6] = palette[1];
        src[17 * w + 17] = palette[2];
        let steps = vec![step(0, 20.0, vec![vec![[12.0, 12.0]]]), step(1, 0.5, vec![vec![[6.0, 6.0]]]), step(2, 0.5, vec![vec![[17.0, 17.0]]])];
        let mut plan = Plan { width: w, height: h, palette: vec![], order: vec![], steps, unpainted_pixels: 0 };
        let removed = prune(&mut plan, &scene(&palette, &src, w, h, [220.0; 3]), &timing(), 1.0);
        assert_eq!(removed, 1);
        let colors: Vec<usize> = plan.steps.iter().map(|s| s.color).collect();
        assert_eq!(colors, vec![0, 2]);
    }

    #[test]
    fn never_uncovers_a_pixel() {
        let (w, h) = (8, 8);
        let palette = [[100.0; 3]];
        let src = vec![[100.0; 3]; w * h];
        let mut plan = Plan { width: w, height: h, palette: vec![], order: vec![], steps: vec![step(0, 0.5, vec![vec![[3.0, 3.0]]])], unpainted_pixels: 0 };
        // Removing the stroke would cost nothing (the blank looks the same) but leaves a hole.
        let removed = prune(&mut plan, &scene(&palette, &src, w, h, [100.0; 3]), &timing(), 1e9);
        assert_eq!(removed, 0);
    }
}
