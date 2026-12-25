// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Installing RustPainter for this Windows user, and removing it. The program goes in the
//! user's programs folder; sign setups, calibration, settings and previews live in the user's
//! data folder (…\AppData\Local\RustPainter), which uninstalling keeps unless asked.

use anyhow::{Context, Result};
use rustpainter_winio::{dialog, install as win};
use std::path::{Path, PathBuf};

pub const URL: &str = "https://github.com/Freeflite/RustPainter";
const NAME: &str = "RustPainter";

/// The license and how-to that travel with every installed copy.
const FILES: [(&str, &[u8]); 2] = [("LICENSE.md", include_bytes!("../LICENSE.md")), ("README.md", include_bytes!("../README.md"))];

/// What the user's own data is, relative to the folder RustPainter works in.
const DATA: [&str; 4] = ["profiles", "setup", "rustpainter-ui.json", "rustpainter-neon.json"];

pub fn product() -> win::Product<'static> {
    win::Product {
        name: NAME,
        exe: "rustpainter.exe",
        version: env!("CARGO_PKG_VERSION"),
        publisher: "FreeFlite",
        url: URL,
        description: "Paints pictures, text and neon animations onto signs in Rust",
    }
}

/// The user's data folder.
pub fn data_dir() -> Option<PathBuf> {
    win::data_dir(NAME).ok()
}

/// How this copy stands.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// This is the installed copy.
    ThisCopy,
    /// Another copy is installed, with its version.
    Other(Option<String>),
    NotInstalled,
}

pub fn status() -> Status {
    let p = product();
    match (win::installed(&p), std::env::current_exe()) {
        (None, _) => Status::NotInstalled,
        (Some(_), Ok(me)) if win::is_installed_copy(&me, &p) => Status::ThisCopy,
        _ => Status::Other(win::installed_version(&p)),
    }
}

/// Copies `from` to `to` (a file or a folder tree), skipping deep calibration captures
/// (`deepcal`, `deepcal-hdr-on`, …): their results are built in, so nothing reads them.
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    if from.is_file() {
        std::fs::copy(from, to)?;
    } else if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            if !e.file_name().to_string_lossy().starts_with("deepcal") {
                copy_tree(&e.path(), &to.join(e.file_name()))?;
            }
        }
    }
    Ok(())
}

/// Installs this copy. If the data folder has nothing yet, the setups, calibration and
/// settings in `from` (the folder this copy has been working in) come along. Returns what
/// happened, in a sentence.
pub fn install(from: Option<&Path>) -> Result<String> {
    let exe = std::env::current_exe().context("couldn't find this program's file")?;
    let data = data_dir().context("couldn't find your AppData folder")?;
    std::fs::create_dir_all(&data).with_context(|| format!("couldn't create {}", data.display()))?;
    let fresh = DATA.iter().all(|d| !data.join(d).exists());
    let mut carried = false;
    if let Some(from) = from.filter(|f| fresh && std::fs::canonicalize(f).ok() != std::fs::canonicalize(&data).ok()) {
        for d in DATA {
            carried |= from.join(d).exists();
            copy_tree(&from.join(d), &data.join(d)).with_context(|| format!("couldn't copy {d} to {}", data.display()))?;
        }
    }
    let copy = win::install(&exe, &FILES, &data, &product())?;
    let folder = copy.parent().unwrap_or(&copy).display();
    let came = if carried { " Your sign setup, calibration and settings came along." } else { "" };
    Ok(format!("Installed in {folder}: RustPainter is in the Start menu and in Settings → Apps.{came}"))
}

/// Remembers in the data folder which version the user chose to run without installing.
const KEPT_LOOSE: &str = "not-installed.txt";

/// What a copy started by double-click should do about installing.
#[derive(Debug, Clone, PartialEq)]
pub enum Offer {
    /// Nothing: it's the installed copy, the same version is installed, or the user already
    /// said no to this version.
    None,
    Install,
    /// Replace the installed version (given) with this one.
    Update(Option<String>),
}

pub fn offer_for(status: &Status, ours: &str, declined: Option<&str>) -> Offer {
    if declined == Some(ours) {
        return Offer::None;
    }
    match status {
        Status::ThisCopy => Offer::None,
        Status::Other(Some(v)) if v == ours => Offer::None,
        Status::Other(v) => Offer::Update(v.clone()),
        Status::NotInstalled => Offer::Install,
    }
}

/// A downloaded copy started by double-click, working in the data folder `data`: offers once
/// per version to install (or update) it. True when the installed copy was started in its
/// place, so this one should close.
pub fn offer_on_first_run(data: &Path) -> bool {
    let ours = env!("CARGO_PKG_VERSION");
    let marker = data.join(KEPT_LOOSE);
    let declined = std::fs::read_to_string(&marker).ok();
    let title = "RustPainter";
    let question = match offer_for(&status(), ours, declined.as_deref().map(str::trim)) {
        Offer::None => return false,
        Offer::Install => "Install RustPainter?\n\nIt goes in your own programs folder (no administrator needed), the Start menu and \
             Settings → Apps, where you can uninstall it.\n\nNo runs it from here without installing."
            .to_string(),
        Offer::Update(v) => format!(
            "RustPainter {} is installed. Update it to {ours}?\n\nNo runs this copy from here without installing.",
            v.as_deref().unwrap_or("(another version)")
        ),
    };
    if !dialog::offer(title, &question) {
        let _ = std::fs::write(&marker, ours);
        return false;
    }
    let copy = match install(None) {
        Ok(_) => win::installed(&product()),
        Err(e) => {
            dialog::error(title, &format!("Couldn't install: {e:#}\n\nRunning this copy instead."));
            return false;
        }
    };
    let Some(copy) = copy else { return false };
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new(&copy).current_dir(data).creation_flags(CREATE_NO_WINDOW).spawn().is_ok()
}

/// `rustpainter install`.
pub fn run_install() -> Result<()> {
    let here = std::env::current_dir().ok();
    println!("{}", install(here.as_deref())?);
    println!("Your setups, calibration and settings live in {}.", data_dir().map_or_else(String::new, |d| d.display().to_string()));
    Ok(())
}

/// `rustpainter uninstall`: from Settings → Apps, or a terminal.
pub fn run_uninstall(quiet: bool) -> Result<()> {
    rustpainter_winio::sys::hide_own_console();
    let title = "Uninstall RustPainter";
    if !quiet && !dialog::confirm(title, "Remove RustPainter from this PC (its program folder, Start menu shortcut and Settings → Apps entry)?") {
        return Ok(());
    }
    if let Err(e) = win::uninstall(&product()) {
        if !quiet {
            dialog::error(title, &format!("{e:#}"));
        }
        return Err(e);
    }
    let Some(data) = data_dir().filter(|d| d.exists()) else {
        if !quiet {
            dialog::info(title, "RustPainter is uninstalled.");
        }
        return Ok(());
    };
    if !quiet {
        let ask = format!("RustPainter is uninstalled.\n\nAlso delete your sign setups, calibration and settings in {}?\n\nKeep them (No) if you'll install RustPainter again.", data.display());
        if dialog::yes_no(title, &ask) {
            if let Err(e) = std::fs::remove_dir_all(&data) {
                dialog::error(title, &format!("Couldn't delete {}: {e}", data.display()));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_download_offers_to_install() {
        assert_eq!(offer_for(&Status::NotInstalled, "0.2.0", None), Offer::Install);
    }

    #[test]
    fn a_newer_download_offers_to_update() {
        let installed = Status::Other(Some("0.1.0".into()));
        assert_eq!(offer_for(&installed, "0.2.0", None), Offer::Update(Some("0.1.0".into())));
    }

    #[test]
    fn nothing_is_offered_to_the_installed_copy_or_the_same_version() {
        assert_eq!(offer_for(&Status::ThisCopy, "0.2.0", None), Offer::None);
        assert_eq!(offer_for(&Status::Other(Some("0.2.0".into())), "0.2.0", None), Offer::None);
    }

    #[test]
    fn setups_come_along_without_the_deep_calibration_captures() {
        let root = std::env::temp_dir().join(format!("rp-copy-tree-{}", std::process::id()));
        let (from, to) = (root.join("from"), root.join("to"));
        for d in ["deepcal/01-spots", "deepcal-hdr-on/01-spots"] {
            std::fs::create_dir_all(from.join(d)).unwrap();
        }
        std::fs::write(from.join("setup.json"), "{}").unwrap();
        std::fs::write(from.join("deepcal/01-spots/a.png"), "x").unwrap();
        copy_tree(&from, &to).unwrap();
        let copied = to.join("setup.json").exists();
        let skipped = !to.join("deepcal").exists() && !to.join("deepcal-hdr-on").exists();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(copied && skipped);
    }

    #[test]
    fn no_is_remembered_until_the_next_version() {
        assert_eq!(offer_for(&Status::NotInstalled, "0.2.0", Some("0.2.0")), Offer::None);
        assert_eq!(offer_for(&Status::NotInstalled, "0.3.0", Some("0.2.0")), Offer::Install);
    }
}
