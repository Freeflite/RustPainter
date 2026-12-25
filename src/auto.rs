// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Auto style: plans the image every way that suits it and keeps the plan with the best
//! trade-off between how it looks and how long it paints.
//!
//! Candidates: flat always; blend unless it's pixel art (glazes and flecks would blur
//! its crisp pixels); glow when the picture has bright lines on a dark background with
//! dim halo colours around them. Each is scored as its step-back difference from the
//! image (`seen`) plus its paint time priced the way blend prices time: the trim
//! setting's error per minute (the Quality slider sets trim, so Faster weighs time more).

use crate::cli::PlanOpts;
use crate::pipeline::{self, Planned};
use crate::report::{self, Simulated};
use anyhow::Result;
use image::RgbImage;
use rustpainter_core::blend::{DEFAULT_TRIM, TRIM_UNIT};
use rustpainter_core::color::oklab;
use rustpainter_core::estimate;
use rustpainter_core::glow;
use rustpainter_core::profile::Profile;

/// A dark background: Oklab L below this.
const DARK: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Flat,
    Blend,
    Glow,
}

impl Style {
    pub fn name(self) -> &'static str {
        match self {
            Style::Flat => "Flat",
            Style::Blend => "Blend",
            Style::Glow => "Glow",
        }
    }
}

/// One style tried: its paint time, step-back difference and score (lower is better).
#[derive(Debug, Clone, Copy)]
pub struct Tried {
    pub style: Style,
    pub secs: f64,
    pub error: f32,
    pub score: f64,
}

/// A finished plan, the profile it was planned with, and its simulation.
pub struct Outcome {
    pub planned: Planned,
    pub prof: Profile,
    pub sim: Simulated,
    /// With auto: the styles tried, the chosen one first.
    pub tried: Vec<Tried>,
}

impl Outcome {
    /// "Auto picked Blend (11m 34s); Flat 21m 33s, looks 0.0252", or None without auto.
    pub fn note(&self) -> Option<String> {
        let (best, rest) = self.tried.split_first()?;
        let others: Vec<String> = rest.iter().map(|t| format!("{} {} (looks {:.4})", t.style.name(), report::fmt_dur(t.secs), t.error)).collect();
        let tail = if others.is_empty() { String::new() } else { format!("; tried {}", others.join(", ")) };
        Some(format!("Auto picked {} ({}, looks {:.4}){tail}", best.style.name(), report::fmt_dur(best.secs), best.error))
    }
}

/// Plans `image` with `opts`: the given style, or with `opts.auto` the best of those that
/// suit it. `prof` is fitted to the sign with detail applied; style options are applied
/// here.
pub fn plan(image: &RgbImage, prof: &Profile, opts: &PlanOpts) -> Result<Outcome> {
    if !opts.auto {
        let mut p = prof.clone();
        pipeline::apply_opts(&mut p, opts);
        return run(image, p, opts, None);
    }
    let per_min = TRIM_UNIT as f64 * opts.trim.unwrap_or(DEFAULT_TRIM).max(1.0) as f64;
    let variant = |style: Style| {
        let o = PlanOpts { auto: false, blend: style == Style::Blend, glow: style == Style::Glow, ..opts.clone() };
        let mut p = prof.clone();
        pipeline::apply_opts(&mut p, &o);
        (p, o)
    };
    // Flat first: its colours say whether glow could suit.
    let (p, o) = variant(Style::Flat);
    let flat = run(image, p, &o, Some((Style::Flat, per_min)))?;
    let mut styles = Vec::new();
    if !opts.pixel_art {
        styles.push(Style::Blend);
        if glow_suits(&flat.planned, prof) {
            styles.push(Style::Glow);
        }
    }
    let others: Vec<Result<Outcome>> = std::thread::scope(|s| {
        let jobs: Vec<_> = styles
            .iter()
            .map(|&st| {
                let (p, o) = variant(st);
                s.spawn(move || run(image, p, &o, Some((st, per_min))))
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err(anyhow::anyhow!("planning failed")))).collect()
    });
    let mut all = vec![flat];
    for o in others {
        all.push(o?);
    }
    let tried: Vec<Tried> = all.iter().map(|o| o.tried[0]).collect();
    let best = (0..all.len()).min_by(|&a, &b| tried[a].score.total_cmp(&tried[b].score)).unwrap_or(0);
    let mut out = all.swap_remove(best);
    out.tried = std::iter::once(tried[best]).chain(tried.iter().enumerate().filter(|&(i, _)| i != best).map(|(_, t)| *t)).collect();
    Ok(out)
}

/// Plans and simulates one style; with `scored`, records its score at that price.
fn run(image: &RgbImage, prof: Profile, opts: &PlanOpts, scored: Option<(Style, f64)>) -> Result<Outcome> {
    let planned = pipeline::make_plan_from(image.clone(), &prof, opts)?;
    let sim = report::simulate(&planned, &prof.brush);
    let tried = scored
        .map(|(style, per_min)| {
            let secs = estimate::estimate(&planned.plan, &prof.timing).0.seconds;
            let error = sim.fidelity.error;
            vec![Tried { style, secs, error, score: error as f64 + per_min * secs / 60.0 }]
        })
        .unwrap_or_default();
    Ok(Outcome { planned, prof, sim, tried })
}

/// Bright lines on a dark background with dim halo colours: what glow is for.
fn glow_suits(flat: &Planned, prof: &Profile) -> bool {
    let k = glow::classify(&flat.q.palette, &flat.q.index, prof.glow.dim_lightness);
    let dark = oklab(flat.q.palette[k.background])[0] < DARK;
    dark && !k.lines.is_empty() && !k.glow.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// The built-in profile on a small canvas, and the options `args` give.
    fn setup(args: &[&str]) -> (Profile, PlanOpts) {
        let mut prof = pipeline::builtin_profile().unwrap();
        (prof.canvas.width, prof.canvas.height) = (64, 48);
        let cli = crate::cli::Cli::parse_from(["rustpainter", "plan", "x.png"].iter().chain(args));
        let crate::cli::Cmd::Plan(a) = cli.cmd else { panic!("plan args") };
        (prof, a.opts)
    }

    /// A bright green line with a dim glow around it on black.
    fn neon() -> RgbImage {
        RgbImage::from_fn(64, 48, |_, y| {
            let d = (y as f32 - 24.0).abs();
            let v = if d < 1.5 { 1.0 } else { (0.35 - d / 30.0).max(0.0) };
            image::Rgb([(40.0 * v) as u8, (230.0 * v) as u8, (60.0 * v) as u8])
        })
    }

    #[test]
    fn picks_among_the_styles_that_suit() {
        let (prof, opts) = setup(&["--auto", "--colors", "8"]);
        let out = plan(&neon(), &prof, &opts).unwrap();
        let styles: Vec<Style> = out.tried.iter().map(|t| t.style).collect();
        assert!(styles.contains(&Style::Glow) && styles.contains(&Style::Blend) && styles.contains(&Style::Flat), "{styles:?}");
        // The pick is the lowest score, and it is the plan handed back.
        assert!(out.tried.iter().all(|t| t.score >= out.tried[0].score));
        assert_eq!(out.prof.glow.enabled, out.tried[0].style == Style::Glow);
        assert_eq!(out.prof.blend.enabled, out.tried[0].style == Style::Blend);
        assert!(out.note().unwrap().starts_with("Auto picked"));

        // Pixel art stays crisp: flat only.
        let (prof, opts) = setup(&["--auto", "--colors", "8", "--pixel-art"]);
        let out = plan(&neon(), &prof, &opts).unwrap();
        assert_eq!(out.tried.iter().map(|t| t.style).collect::<Vec<_>>(), vec![Style::Flat]);

        // Without --auto: the style asked for, no note.
        let (prof, opts) = setup(&["--blend"]);
        let out = plan(&neon(), &prof, &opts).unwrap();
        assert!(out.prof.blend.enabled && out.note().is_none());
    }
}
