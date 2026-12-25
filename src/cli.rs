// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Command-line arguments.

use clap::{Args, Parser, Subcommand};
use rustpainter_core::quantize::Fit;
use rustpainter_core::tone::Tone;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "rustpainter", version, about = "Plans and paints fast, big-brush-first strokes onto Rust signs")]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
    /// Leave the mouse and keyboard working while it paints, measures or calibrates
    /// (normally only F9 gets through, so a bump can't spoil a stroke).
    #[arg(long, global = true)]
    pub no_lock: bool,
    /// Don't show the status panel over the game while it works.
    #[arg(long, global = true)]
    pub no_overlay: bool,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Turn an image into a stroke plan, a preview of the result and a time estimate.
    Plan(PlanArgs),
    /// Mark where the canvas and the controls are on screen (do this once per resolution).
    Setup(SetupArgs),
    /// Paint test marks on a throwaway sign to measure brush sizes and input timing.
    Calibrate(CalibrateArgs),
    /// Plan an image and paint it in the game.
    Paint(PaintArgs),
    /// Paint sheets of test marks with every brush, opacity, pass count and colour mix,
    /// and screenshot them, to learn exactly how each move looks (about an hour, resumable).
    Deepcal(DeepcalArgs),
    /// Open the RustPainter window (same as running with no arguments).
    Ui,
    /// Install this copy for your Windows user: your programs folder, the Start menu and
    /// Settings → Apps (no administrator needed).
    Install,
    /// Remove the installed copy, its shortcut and its Apps entry. Asks whether to delete
    /// your sign setups, calibration and settings too.
    Uninstall {
        /// No questions or messages; keeps your setups, calibration and settings.
        #[arg(long)]
        quiet: bool,
    },
}

/// Options shared by `plan` and `paint`.
#[derive(Args, Clone)]
pub struct PlanOpts {
    /// Paint-UI profile (TOML). Default: profiles/calibrated.toml if it exists, else the
    /// built-in uncalibrated profile.
    #[arg(long)]
    pub profile: Option<PathBuf>,
    /// Maximum number of colors.
    #[arg(long)]
    pub colors: Option<usize>,
    /// Canvas size in canvas pixels, e.g. 512x512.
    #[arg(long, value_parser = parse_size)]
    pub canvas: Option<(u32, u32)>,
    /// Merge color specks smaller than this many pixels into their surroundings.
    #[arg(long)]
    pub min_area: Option<usize>,
    /// Paint only this part of the image, in image pixels: X,Y,W,H (e.g. 200,0,1500,1500).
    #[arg(long, value_parser = parse_crop)]
    pub crop: Option<(u32, u32, u32, u32)>,
    /// How to fit the image onto the canvas.
    #[arg(long, value_enum, default_value_t = FitArg::Contain)]
    pub fit: FitArg,
    /// Grid fineness: 1 = one cell per canvas pixel (the finest the brush can place);
    /// 0.5 = two canvas pixels per cell, much faster and fine for chunky pixel art.
    #[arg(long, default_value_t = 1.0)]
    pub detail: f32,
    /// Pixel art: scale with nearest neighbour so every art pixel stays a crisp square
    /// (pair with --canvas set to the art's size, e.g. 300x300). Uses the square brush
    /// unless --brush says otherwise.
    #[arg(long)]
    pub pixel_art: bool,
    /// Blur the source by this many of its own pixels first (Gaussian sigma), e.g. to melt
    /// checkerboard dithering into the shades it imitates: the game can paint those directly.
    #[arg(long)]
    pub smooth: Option<f32>,
    /// Brush tip for flat colour: round (default) or square (crisp squares and rectangles).
    #[arg(long, value_enum)]
    pub brush: Option<BrushArg>,
    /// Paint in shades of one colour, keeping each pixel's lightness: grey, or green or
    /// amber like an old terminal monitor.
    #[arg(long, value_enum)]
    pub tone: Option<ToneArg>,
    /// Pick the style that suits the image (flat, blend, or glow for bright lines on a
    /// dark background) by how it looks and how long it paints; --trim prices the time.
    #[arg(long)]
    pub auto: bool,
    /// Blend mode: flat colours plus translucent glazes that build smooth shades and
    /// gradients, and texture flecks where detail was trimmed. Best for photos and
    /// detailed art; flat is crisper for pixel art.
    #[arg(long)]
    pub blend: bool,

    /// With --blend: how hard to trim fine detail that barely shows from a step back.
    /// 0 paints every speck, 5 is the default, 10 is lean and fast.
    #[arg(long)]
    pub trim: Option<f32>,
    /// With --blend: splatter and rough-brush flecks where the image is busier than the
    /// painting (foliage, gravel, fur). How much looking as busy counts next to colour:
    /// 0 = no texture, 1 is the default.
    #[arg(long)]
    pub texture: Option<f32>,
    /// Neon mode: paint dim halo colours as soft, low-opacity glows around the bright
    /// lines (medium brush) instead of flat patches.
    #[arg(long)]
    pub glow: bool,
    /// Remove single-pixel noise (3x3 median) before picking colors.
    #[arg(long)]
    pub denoise: bool,
    /// Color of a fresh canvas, e.g. "#FFFFFF" (overrides the profile).
    #[arg(long)]
    pub blank: Option<String>,
    /// Let the brush cross finished pixels of a similar color (Oklab distance, e.g. 0.16)
    /// when linking strokes into one drag. Faster on noisy art, small low-contrast errors.
    #[arg(long, default_value_t = 0.0)]
    pub spill: f32,
}

/// Options for neon signs (used when the sign set up is a neon sign).
#[derive(Args, Clone)]
pub struct NeonOpts {
    /// Neon: how the picture or text moves on an animated sign, e.g. spin, flicker,
    /// scroll-left, typewriter.
    #[arg(long)]
    pub preset: Option<String>,
    /// Neon: paint this text instead of the picture.
    #[arg(long)]
    pub text: Option<String>,
    /// Neon: font for --text (an installed Windows font).
    #[arg(long, default_value = "Arial Black")]
    pub font: String,
    /// Neon: filled shapes, outlines (a line drawing), or auto.
    #[arg(long, value_enum, default_value_t = NeonStyleArg::Auto)]
    pub neon_style: NeonStyleArg,
    /// Neon: more pictures, one for each later frame (the image is frame 1).
    #[arg(long, num_args = 1..)]
    pub frames: Vec<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum NeonStyleArg {
    Auto,
    Filled,
    Outline,
}

impl From<NeonStyleArg> for rustpainter_core::neon::NeonStyle {
    fn from(a: NeonStyleArg) -> Self {
        match a {
            NeonStyleArg::Auto => Self::Auto,
            NeonStyleArg::Filled => Self::Filled,
            NeonStyleArg::Outline => Self::Outline,
        }
    }
}

#[derive(Args)]
pub struct PlanArgs {
    /// Image to paint (PNG or JPEG).
    pub image: PathBuf,
    #[command(flatten)]
    pub opts: PlanOpts,
    #[command(flatten)]
    pub neon: NeonOpts,
    /// Output folder.
    #[arg(long, default_value = "out")]
    pub out: PathBuf,
    /// Folder with setup.json; if present, the canvas grid follows its canvas box.
    #[arg(long, default_value = "setup")]
    pub setup: PathBuf,
}

#[derive(Args)]
pub struct SetupArgs {
    /// Folder for setup.json and its screenshots.
    #[arg(long, default_value = "setup")]
    pub dir: PathBuf,
    /// Find the canvas automatically and keep the controls box from the existing setup
    /// (use this after switching to another kind of sign).
    #[arg(long, conflicts_with = "canvas")]
    pub auto: bool,
    /// Canvas box in screen pixels, e.g. 445,125,1090,1090 (a little of the frame is
    /// fine; it's snapped to the canvas edge).
    #[arg(long, value_parser = parse_rect)]
    pub canvas: Option<(i32, i32, i32, i32)>,
    /// Controls box in screen pixels, e.g. 2000,148,554,944, or "keep" for the existing one.
    #[arg(long)]
    pub controls: Option<String>,
    /// Take the screenshot right away instead of waiting for F9.
    #[arg(long)]
    pub now: bool,
    /// Use this screenshot instead of capturing the screen (for testing).
    #[arg(long)]
    pub image: Option<PathBuf>,
}

#[derive(Args)]
pub struct DeepcalArgs {
    /// Folder with setup.json: the sign to paint the test sheets on.
    #[arg(long, default_value = "setup")]
    pub setup: PathBuf,
    /// Calibrated profile (brush size mapping, timing, hex field format).
    #[arg(long, default_value = "profiles/calibrated.toml")]
    pub profile: PathBuf,
    /// Where the sheets go (default: deepcal inside the setup folder).
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Only these sheets (numbers from 1, comma separated), e.g. --sheets 1,2,5.
    #[arg(long, value_delimiter = ',')]
    pub sheets: Vec<usize>,
    /// Paint sheets again even if they're already done.
    #[arg(long)]
    pub again: bool,
    /// Don't touch the game: write the program, a drawing of each sheet, and the time.
    #[arg(long)]
    pub dry_run: bool,
    /// Don't touch the game: work out what the painted sheets show (written to
    /// analysis/ in the deep-calibration folder).
    #[arg(long)]
    pub analyze: bool,
    /// Keep painting even if Rust isn't the window in front.
    #[arg(long)]
    pub any_window: bool,
}

#[derive(Args)]
pub struct CalibrateArgs {
    /// Folder with setup.json.
    #[arg(long, default_value = "setup")]
    pub setup: PathBuf,
    /// Profile to start from (default: the built-in one).
    #[arg(long)]
    pub profile: Option<PathBuf>,
    /// Where to write the calibrated profile.
    #[arg(long, default_value = "profiles/calibrated.toml")]
    pub out: PathBuf,
    /// Don't stop when another window is in front (for testing outside Rust).
    #[arg(long)]
    pub any_window: bool,
}

#[derive(Args)]
pub struct PaintArgs {
    /// Image to paint (PNG or JPEG).
    pub image: PathBuf,
    #[command(flatten)]
    pub opts: PlanOpts,
    #[command(flatten)]
    pub neon: NeonOpts,
    /// Folder with setup.json.
    #[arg(long, default_value = "setup")]
    pub setup: PathBuf,
    /// Output folder for the preview and plan.
    #[arg(long, default_value = "out")]
    pub out: PathBuf,
    /// Resume from STEP:STROKE (printed when painting stops).
    #[arg(long, value_parser = parse_position)]
    pub from: Option<(usize, usize)>,
    /// Don't stop when another window is in front (for testing outside Rust).
    #[arg(long)]
    pub any_window: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum BrushArg {
    Round,
    Square,
}

impl PlanOpts {
    /// Square brush if asked for, or by default for pixel art.
    pub fn square_brush(&self) -> bool {
        self.brush.map_or(self.pixel_art, |b| b == BrushArg::Square)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ToneArg {
    Color,
    Grey,
    Green,
    Amber,
}

impl From<ToneArg> for Tone {
    fn from(t: ToneArg) -> Self {
        match t {
            ToneArg::Color => Tone::Color,
            ToneArg::Grey => Tone::Grey,
            ToneArg::Green => Tone::Green,
            ToneArg::Amber => Tone::Amber,
        }
    }
}

impl From<Tone> for ToneArg {
    fn from(t: Tone) -> Self {
        match t {
            Tone::Color => ToneArg::Color,
            Tone::Grey => ToneArg::Grey,
            Tone::Green => ToneArg::Green,
            Tone::Amber => ToneArg::Amber,
        }
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum FitArg {
    /// Fit the whole image inside the canvas; pad with the image's border color.
    Contain,
    /// Fill the canvas, cropping what doesn't fit.
    Cover,
    /// Stretch to the canvas size.
    Stretch,
}

impl From<FitArg> for Fit {
    fn from(f: FitArg) -> Self {
        match f {
            FitArg::Contain => Fit::Contain,
            FitArg::Cover => Fit::Cover,
            FitArg::Stretch => Fit::Stretch,
        }
    }
}

fn parse_size(s: &str) -> Result<(u32, u32), String> {
    let (a, b) = s.split_once(['x', 'X']).ok_or("expected WIDTHxHEIGHT, e.g. 512x512")?;
    let w = a.trim().parse().map_err(|_| format!("bad width '{a}'"))?;
    let h = b.trim().parse().map_err(|_| format!("bad height '{b}'"))?;
    Ok((w, h))
}

pub fn parse_rect(s: &str) -> Result<(i32, i32, i32, i32), String> {
    let v: Vec<i32> = s.split(',').map(|p| p.trim().parse::<i32>()).collect::<Result<_, _>>().map_err(|_| "expected X,Y,W,H")?;
    match v[..] {
        [x, y, w, h] if w > 0 && h > 0 => Ok((x, y, w, h)),
        _ => Err("expected X,Y,W,H with positive width and height".into()),
    }
}

fn parse_crop(s: &str) -> Result<(u32, u32, u32, u32), String> {
    let (x, y, w, h) = parse_rect(s)?;
    if x < 0 || y < 0 {
        return Err("crop X and Y can't be negative".into());
    }
    Ok((x as u32, y as u32, w as u32, h as u32))
}

fn parse_position(s: &str) -> Result<(usize, usize), String> {
    let (a, b) = s.split_once(':').ok_or("expected STEP:STROKE, e.g. 3:120")?;
    Ok((a.trim().parse().map_err(|_| "bad step")?, b.trim().parse().map_err(|_| "bad stroke")?))
}
