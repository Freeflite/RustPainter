// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The deep-calibration folder: the program (written once, so a resumed run paints the
//! same sheets), and per sheet its screenshots and log. A sheet counts as done once its
//! log is written; a sheet stopped part way is painted again from a clean canvas.
//!
//! ```text
//! deepcal/program.json         every sheet and test
//! deepcal/program.txt          the same, readable
//! deepcal/02-big-spots/ground.png  the cleared canvas
//!                      bases.png   after the base colours (sheets that have them)
//!                      after.png   after the tests
//!                      log.json    how long each change and stroke took
//!                      layout.png  the dry run's drawing of the sheet
//! deepcal/analysis/report.txt  what the sheets show (`--analyze`)
//!                  model.json  the same as numbers, for the planner
//!                  footprints.png  every brush's mark as read
//! ```

use super::spec::Sheet;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Store {
    pub dir: PathBuf,
}

/// The saved program and the canvas size it was laid out for.
#[derive(Serialize, Deserialize)]
struct Program {
    canvas: [i32; 2],
    sheets: Vec<Sheet>,
}

/// What painting one sheet took.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SheetLog {
    pub seconds: f32,
    /// Each timed action: "brush", "size", "spacing", "opacity", "color", "stroke:<points>".
    pub actions: Vec<(String, f32)>,
}

impl Store {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf() }
    }

    /// The saved program for a `canvas` (w, h) px canvas, or `make()`'s, saved for next
    /// time. A program laid out for another canvas is made again if no sheet of it is
    /// painted yet; otherwise this refuses, as its marks would miss the canvas.
    pub fn program(&self, canvas: [i32; 2], make: impl FnOnce() -> Vec<Sheet>) -> Result<Vec<Sheet>> {
        let path = self.dir.join("program.json");
        if let Ok(text) = fs::read_to_string(&path) {
            let saved: Program = serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))?;
            if saved.canvas == canvas {
                return Ok(saved.sheets);
            }
            if saved.sheets.iter().enumerate().any(|(i, s)| self.is_done(i, s)) {
                bail!(
                    "the sheets in {} were laid out for a {}x{} canvas, but this sign's is {}x{}: \
                     finish them on that sign, or delete the folder (or use --out) to start over",
                    self.dir.display(),
                    saved.canvas[0],
                    saved.canvas[1],
                    canvas[0],
                    canvas[1]
                );
            }
        }
        let program = Program { canvas, sheets: make() };
        fs::create_dir_all(&self.dir)?;
        fs::write(&path, serde_json::to_string(&program)?)?;
        fs::write(self.dir.join("program.txt"), describe(&program.sheets))?;
        Ok(program.sheets)
    }

    /// The program saved by an earlier run.
    pub fn saved(&self) -> Result<Vec<Sheet>> {
        let path = self.dir.join("program.json");
        let text = fs::read_to_string(&path).with_context(|| format!("no deep calibration in {} yet", self.dir.display()))?;
        let saved: Program = serde_json::from_str(&text).with_context(|| format!("reading {}", path.display()))?;
        Ok(saved.sheets)
    }

    pub fn sheet_dir(&self, i: usize, sheet: &Sheet) -> PathBuf {
        self.dir.join(format!("{:02}-{}", i + 1, sheet.name))
    }

    pub fn is_done(&self, i: usize, sheet: &Sheet) -> bool {
        self.sheet_dir(i, sheet).join("log.json").exists()
    }

    pub fn save_log(&self, i: usize, sheet: &Sheet, log: &SheetLog) -> Result<()> {
        fs::write(self.sheet_dir(i, sheet).join("log.json"), serde_json::to_string_pretty(log)?)?;
        Ok(())
    }
}

/// One line per sheet, then one per test.
fn describe(program: &[Sheet]) -> String {
    let mut out = String::new();
    for (i, s) in program.iter().enumerate() {
        out += &format!("Sheet {} ({}): {} tests, {} strokes. {}\n", i + 1, s.name, s.tests.len(), s.strokes(), s.about);
        for t in &s.tests {
            let under = t.under.map_or(String::new(), |c| format!(" over #{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
            let c = t.set.color;
            out += &format!(
                "  {:4} cell {:?} {:?} size {:.2} (r {:.0}px) opacity {:.2} spacing {:.2} #{:02X}{:02X}{:02X}{under} {:?}\n",
                t.id, t.cell, t.set.brush, t.set.size, t.radius_px, t.set.opacity, t.set.spacing, c[0], c[1], c[2], t.shape
            );
        }
    }
    out
}
