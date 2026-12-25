// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Working out what the deep-calibration sheets show, from their screenshots alone (no
//! painting): how typed colours show on this screen, how the game mixes colours, each
//! brush's footprint, what opacity and repeated passes really leave, how textured drags
//! come out, how well all that predicts random marks, and what each move costs. The
//! results are the numbers the planner's actions library is built from.
//!
//! - `load`: the painted sheets' screenshots and logs.
//! - `screen`: typed colour to screen colour, learnt from the solid colours.
//! - `read`: a test's coverage per pixel, in the colour space the game mixes in.
//! - `blends`, `spots`, `passes`, `strokes`, `check`, `timing`: one family each.
//! - `report` and `picture`: what gets written.

mod blends;
mod check;
mod load;
mod passes;
mod picture;
mod read;
mod report;
pub(crate) mod screen;
mod spots;
mod strokes;
mod timing;
#[cfg(test)]
mod tests;

use super::spec::Sheet;
use super::store::Store;
use anyhow::{bail, Result};
use read::{Reader, Space};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Everything the analysis found (saved as model.json).
#[derive(Debug, Serialize)]
pub struct Model {
    /// The sheets that were read: number and name.
    pub sheets: Vec<(usize, String)>,
    pub screen: Screen,
    /// Where marks land relative to the clicked point, px.
    pub mark_offset: [f32; 2],
    pub blends: blends::Blends,
    pub footprints: Vec<spots::Footprint>,
    pub passes: Vec<passes::Passes>,
    pub strokes: Vec<strokes::Stroke>,
    pub check: Option<check::Check>,
    pub timing: Vec<timing::Cost>,
}

/// How typed colours show on screen.
#[derive(Debug, Serialize)]
pub struct Screen {
    pub samples: usize,
    /// How far the fitted curves miss the solid colours: mean and 95th percentile, 0..255.
    pub fit_miss: [f32; 2],
    /// Typed value from which each channel shows no brighter.
    pub clips_from: [Option<u8>; 3],
    /// Typed colour and the colour it showed as on screen (the median seen).
    pub shows: Vec<([u8; 3], [u8; 3])>,
    /// How much black and white vary across the canvas, 0..255.
    pub black_spread: Option<f32>,
    pub white_spread: Option<f32>,
}

const SHOWN: [[u8; 3]; 9] = [[0, 0, 0], [128, 128, 128], [255, 255, 255], [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0], [46, 94, 46], [224, 176, 144]];

/// Reads every painted sheet in `store` and writes report.txt, model.json and
/// footprints.png to `out`.
pub fn run(store: &Store, program: &[Sheet], out: &Path) -> Result<Model> {
    let caps = load::load(store, program);
    if caps.is_empty() {
        bail!("no sheets in {} have been painted yet", store.dir.display());
    }
    let samples = screen::samples(&caps);
    let resp = screen::Response::fit(&samples);
    let off = spots::offset(&caps, &Reader { resp: &resp, space: Space::Typed });
    let blends = blends::analyze(&caps, &resp, off);
    let r = Reader { resp: &resp, space: blends.space };
    let (footprints, examples) = spots::analyze(&caps, &r, off);
    let passes = passes::analyze(&caps, &r, off);
    let model = Model {
        sheets: caps.iter().map(|c| (c.index + 1, c.sheet.name.clone())).collect(),
        screen: Screen {
            samples: samples.len(),
            fit_miss: screen::fit_error(&resp, &samples).into(),
            clips_from: std::array::from_fn(|c| resp.clips_from(c)),
            shows: SHOWN.iter().filter_map(|&h| shows(&samples, h).map(|s| (h, s))).collect(),
            black_spread: screen::spread(&samples, [0; 3]),
            white_spread: screen::spread(&samples, [255; 3]),
        },
        mark_offset: off,
        strokes: strokes::analyze(&caps, &r, off),
        check: check::analyze(&caps, &r, off, &passes),
        timing: timing::analyze(&caps),
        blends,
        footprints,
        passes,
    };
    fs::create_dir_all(out)?;
    fs::write(out.join("model.json"), serde_json::to_string_pretty(&model)?)?;
    fs::write(out.join("report.txt"), report::text(&model))?;
    if !examples.is_empty() {
        picture::footprints(&examples).save(out.join("footprints.png"))?;
    }
    Ok(model)
}

/// The median screen colour `hex` showed as, if it was painted solid somewhere.
fn shows(samples: &[screen::Sample], hex: [u8; 3]) -> Option<[u8; 3]> {
    let mut v: Vec<[f32; 3]> = samples.iter().filter(|s| s.hex == hex).map(|s| s.screen).collect();
    if v.is_empty() {
        return None;
    }
    Some(std::array::from_fn(|c| {
        v.sort_by(|a, b| a[c].total_cmp(&b[c]));
        (v[v.len() / 2][c] * 255.0).round() as u8
    }))
}
