// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Frames: the first frame is painted on a blank frame. Every later frame gets two
//! candidates: painted fresh on a blank frame, or copied from the frame before (COPY
//! PREVIOUS FRAME) and fixed up by the planner (erase what went dark, paint what's new
//! or changed). The quicker one by the estimate wins, unless it leaves clearly more cells
//! wrong (over 1% of the lit cells plus 10).

use super::estimate::Clock;
use super::sim::{missed, replay, to_index, wrong};
use super::{filled, NeonBrushes, NeonFrame, NeonStep};
use crate::color::Rgb;
use crate::profile::TimingCfg;

/// Everything the frames share.
pub(super) struct Ctx<'a> {
    pub w: usize,
    pub h: usize,
    pub palette: &'a [Rgb],
    pub brushes: &'a NeonBrushes,
    pub t: &'a TimingCfg,
}

/// One way to paint a frame.
pub(super) struct Candidate {
    pub copy: bool,
    pub steps: Vec<NeonStep>,
    pub result: Vec<Option<Rgb>>,
}

/// Plans every frame: `targets` are palette indices per cell (`palette.len()` = off),
/// `fresh` each frame's steps on a blank frame.
pub(super) fn plan_frames(cx: &Ctx, targets: &[Vec<u16>], fresh: Vec<Vec<NeonStep>>) -> Vec<NeonFrame> {
    let blank = vec![None; cx.w * cx.h];
    let mut clock = Clock::new(cx.t);
    let mut out: Vec<NeonFrame> = Vec::new();
    for (k, (target, steps)) in targets.iter().zip(fresh).enumerate() {
        let result = replay(&blank, cx.w, cx.h, &steps, &cx.brushes.radii);
        let mut pick = Candidate { copy: false, steps, result };
        if let Some(prev) = out.last() {
            // Aim the copy at what a fresh paint actually gives (not the ideal target), so
            // a frame that's the same as the one before is a free copy.
            let copy = copy_candidate(cx, &prev.result, &to_index(&pick.result, cx.palette));
            if prefer_copy(cx, &clock, k, target, &pick, &copy) {
                pick = copy;
            }
        }
        clock.frame(k, pick.copy, &pick.steps);
        let missed = missed(target, &pick.result, cx.palette);
        out.push(NeonFrame { copy_previous: pick.copy, steps: pick.steps, result: pick.result, missed });
    }
    out
}

/// Copy the previous frame's `prev` result, then fix it up to `target`.
pub(super) fn copy_candidate(cx: &Ctx, prev: &[Option<Rgb>], target: &[u16]) -> Candidate {
    let start = to_index(prev, cx.palette);
    let steps = filled::plan_steps(target, &start, cx.w, cx.h, cx.palette, cx.brushes);
    let result = replay(prev, cx.w, cx.h, &steps, &cx.brushes.radii);
    Candidate { copy: true, steps, result }
}

/// Whether `copy` beats `fresh` for frame `k`, with the editor in `clock`'s state.
pub(super) fn prefer_copy(cx: &Ctx, clock: &Clock, k: usize, target: &[u16], fresh: &Candidate, copy: &Candidate) -> bool {
    let cost_fresh = clock.clone().frame(k, false, &fresh.steps);
    let cost_copy = clock.clone().frame(k, true, &copy.steps);
    let lit = target.iter().filter(|&&v| (v as usize) < cx.palette.len()).count();
    let slack = lit / 100 + 10;
    let (wrong_fresh, wrong_copy) = (wrong(target, &fresh.result, cx.palette), wrong(target, &copy.result, cx.palette));
    cost_copy < cost_fresh && wrong_copy <= wrong_fresh + slack
}
