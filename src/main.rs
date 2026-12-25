// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! RustPainter: plans and paints images onto signs in the game Rust, big brush first.

mod auto;
mod calib;
mod cli;
mod commands;
mod deepcal;
mod game;
mod imgdraw;
mod install;
mod neon;
mod paint;
mod pipeline;
mod out;
mod report;
mod sign;
mod ui;

use clap::Parser;
use cli::{Cli, Cmd};

fn main() -> anyhow::Result<()> {
    // No arguments (e.g. double-clicked): open the window.
    if std::env::args_os().len() <= 1 {
        return ui::run();
    }
    let cli = Cli::parse();
    game::guard::configure(game::guard::Options { lock_input: !cli.no_lock, overlay: !cli.no_overlay });
    match cli.cmd {
        Cmd::Ui => ui::run(),
        Cmd::Plan(a) => commands::plan::run(a),
        Cmd::Setup(a) => commands::setup::run(a),
        Cmd::Calibrate(a) => commands::calibrate::run(a),
        Cmd::Deepcal(a) => commands::deepcal::run(a),
        Cmd::Paint(a) => commands::paint::run(a),
        Cmd::Install => install::run_install(),
        Cmd::Uninstall { quiet } => install::run_uninstall(quiet),
    }
}
