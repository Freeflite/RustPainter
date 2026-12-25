// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! `rustpainter plan`: image -> stroke plan, preview images and a time estimate.

use crate::auto;
use crate::cli::PlanArgs;
use crate::out::say;
use crate::game::setup_file::Setup;
use crate::pipeline;
use crate::report::{self, SummaryInput};
use anyhow::Result;
use std::fs;

pub fn run(a: PlanArgs) -> Result<()> {
    if let Some(setup) = Setup::load(&a.setup).ok().filter(|s| s.neon.is_some()) {
        let (prof, _) = pipeline::load_profile(a.opts.profile.as_deref())?;
        return super::neon_cmd::plan(&a.image, &a.opts, &a.neon, &setup, &prof, &a.out).map(|_| ());
    }
    let (mut prof, source) = pipeline::load_profile(a.opts.profile.as_deref())?;
    if let Ok(setup) = Setup::load(&a.setup) {
        pipeline::fit_to_setup(&mut prof, &setup);
    }
    pipeline::apply_detail(&mut prof, a.opts.detail);
    let outcome = auto::plan(&pipeline::open_image(&a.image)?, &prof, &a.opts)?;
    if let Some(note) = outcome.note() {
        say!("{note}");
    }
    let (planned, prof) = (outcome.planned, outcome.prof);
    let fidelity = report::write_outputs(&planned, &a.out, &prof.brush)?;
    let (text, _) = report::summary(&SummaryInput {
        image: &a.image,
        prof: &prof,
        source: &source,
        planned: &planned,
        fidelity: &fidelity,
        spill: a.opts.spill,
        out: &a.out,
    });
    print!("{text}");
    fs::write(a.out.join("summary.txt"), &text)?;
    Ok(())
}
