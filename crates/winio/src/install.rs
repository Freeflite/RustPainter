// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Installing a program for the current user from its own exe: a copy in the user's programs
//! folder, a Start menu shortcut, and an entry in Settings → Apps whose Uninstall button runs
//! the copy with `uninstall`. Needs no administrator rights.

use crate::shortcut;
use anyhow::{bail, Context, Result};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Registry::{RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_UserProgramFiles, SHGetKnownFolderPath, KF_FLAG_CREATE};

/// What gets installed, and what Settings → Apps says about it.
pub struct Product<'a> {
    /// Folder, shortcut and Apps entry name.
    pub name: &'a str,
    /// The exe's file name.
    pub exe: &'a str,
    pub version: &'a str,
    pub publisher: &'a str,
    pub url: &'a str,
    /// The shortcut's tooltip.
    pub description: &'a str,
}

impl Product<'_> {
    fn key(&self) -> String {
        format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", self.name)
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn known_folder(id: &GUID) -> Result<PathBuf> {
    let mut path: *mut u16 = std::ptr::null_mut();
    // A fresh Windows account has no …\AppData\Local\Programs until something installs there,
    // and the lookup fails for a folder that doesn't exist: create it.
    // SAFETY: `id` is a valid folder GUID and `path` a valid out pointer; a null token means the
    // current user.
    let result = unsafe { SHGetKnownFolderPath(id, KF_FLAG_CREATE as _, std::ptr::null_mut(), &mut path) };
    let folder = if result >= 0 && !path.is_null() {
        // SAFETY: on success the shell returns a NUL-terminated path.
        let len = (0..).take_while(|&i| unsafe { *path.add(i) } != 0).count();
        // SAFETY: `len` units before the terminator are readable.
        Ok(PathBuf::from(OsString::from_wide(unsafe { std::slice::from_raw_parts(path, len) })))
    } else {
        Err(anyhow::anyhow!("couldn't find a known folder (0x{:08X})", result as u32))
    };
    // SAFETY: frees the string the shell allocated (freeing null is allowed).
    unsafe { CoTaskMemFree(path.cast_const().cast()) };
    folder
}

/// Where the program goes: the user's own programs folder (…\AppData\Local\Programs\<name>).
pub fn program_dir(p: &Product) -> Result<PathBuf> {
    Ok(known_folder(&FOLDERID_UserProgramFiles)?.join(p.name))
}

/// The user's data folder for `name` (…\AppData\Local\<name>).
pub fn data_dir(name: &str) -> Result<PathBuf> {
    Ok(known_folder(&FOLDERID_LocalAppData)?.join(name))
}

fn shortcut_path(p: &Product) -> Result<PathBuf> {
    Ok(known_folder(&FOLDERID_Programs)?.join(format!("{}.lnk", p.name)))
}

fn set_value(key: &str, name: &str, kind: u32, data: &[u8]) -> Result<()> {
    let (key_w, name_w) = (wide(key), wide(name));
    // SAFETY: the key and value names are NUL-terminated and `data` holds `data.len()` bytes of
    // the given type. The key is created if it isn't there.
    let status = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key_w.as_ptr(), name_w.as_ptr(), kind, data.as_ptr().cast(), data.len() as u32) };
    if status != ERROR_SUCCESS {
        bail!("couldn't write {name} to the Apps entry (error {status})");
    }
    Ok(())
}

fn set_string(key: &str, name: &str, value: &str) -> Result<()> {
    let bytes: Vec<u8> = wide(value).iter().flat_map(|u| u.to_le_bytes()).collect();
    set_value(key, name, REG_SZ, &bytes)
}

fn set_dword(key: &str, name: &str, value: u32) -> Result<()> {
    set_value(key, name, REG_DWORD, &value.to_le_bytes())
}

fn get_string(key: &str, name: &str) -> Option<String> {
    let (key_w, name_w) = (wide(key), wide(name));
    let mut buf = vec![0u16; 1024];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: names are NUL-terminated; `buf` holds `bytes` bytes and the call writes at most that.
    let status = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key_w.as_ptr(), name_w.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let units = (bytes as usize / 2).min(buf.len());
    let end = buf[..units].iter().position(|&u| u == 0).unwrap_or(units);
    Some(String::from_utf16_lossy(&buf[..end]))
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// The installed exe, if the program is installed (registered, with its file in place).
pub fn installed(p: &Product) -> Option<PathBuf> {
    get_string(&p.key(), "DisplayName")?;
    let exe = program_dir(p).ok()?.join(p.exe);
    exe.exists().then_some(exe)
}

/// The version the Apps entry records, if installed.
pub fn installed_version(p: &Product) -> Option<String> {
    installed(p)?;
    get_string(&p.key(), "DisplayVersion")
}

/// Whether `exe` is the installed copy.
pub fn is_installed_copy(exe: &Path, p: &Product) -> bool {
    installed(p).is_some_and(|i| same_file(&i, exe))
}

/// Moves a file that may be running out of the way: into the temp folder (which Windows
/// clears), or beside itself if that fails.
fn set_aside(file: &Path) -> Result<()> {
    let away = std::env::temp_dir().join(format!("{}-{}.old", file.file_name().and_then(|n| n.to_str()).unwrap_or("program"), std::process::id()));
    if std::fs::rename(file, &away).is_ok() {
        return Ok(());
    }
    std::fs::rename(file, file.with_extension("old")).with_context(|| format!("couldn't move {} aside", file.display()))
}

/// Installs (or updates to) `exe`, with `files` (name, contents) beside it: copies them into
/// the user's programs folder and adds the Start menu shortcut and the Apps entry. Returns
/// the installed exe. `work_dir` is where the shortcut starts it.
pub fn install(exe: &Path, files: &[(&str, &[u8])], work_dir: &Path, p: &Product) -> Result<PathBuf> {
    let dir = program_dir(p)?;
    std::fs::create_dir_all(&dir).with_context(|| format!("couldn't create {}", dir.display()))?;
    let copy = dir.join(p.exe);
    if !same_file(exe, &copy) {
        // An older copy that's running can't be overwritten, but it can be moved.
        if copy.exists() && std::fs::remove_file(&copy).is_err() {
            set_aside(&copy)?;
        }
        std::fs::copy(exe, &copy).with_context(|| format!("couldn't copy the program to {}", copy.display()))?;
    }
    for (name, data) in files {
        std::fs::write(dir.join(name), data).with_context(|| format!("couldn't write {name}"))?;
    }
    shortcut::create(&shortcut_path(p)?, &copy, work_dir, p.description)?;

    let key = p.key();
    let shown = copy.display();
    let size_kb = std::fs::metadata(&copy).map_or(0, |m| m.len() / 1024);
    set_string(&key, "DisplayName", p.name)?;
    set_string(&key, "DisplayVersion", p.version)?;
    set_string(&key, "Publisher", p.publisher)?;
    set_string(&key, "DisplayIcon", &format!("{shown},0"))?;
    set_string(&key, "InstallLocation", &dir.to_string_lossy())?;
    set_string(&key, "UninstallString", &format!("\"{shown}\" uninstall"))?;
    set_string(&key, "QuietUninstallString", &format!("\"{shown}\" uninstall --quiet"))?;
    set_string(&key, "URLInfoAbout", p.url)?;
    set_dword(&key, "EstimatedSize", u32::try_from(size_kb).unwrap_or(u32::MAX))?;
    set_dword(&key, "NoModify", 1)?;
    set_dword(&key, "NoRepair", 1)?;
    Ok(copy)
}

/// Removes what `install` set up: the shortcut, the Apps entry and the program folder. The
/// copy that's running (usually the one uninstalling) is moved to the temp folder.
pub fn uninstall(p: &Product) -> Result<()> {
    if let Ok(link) = shortcut_path(p) {
        let _ = std::fs::remove_file(link);
    }
    let key = wide(&p.key());
    // SAFETY: the key name is NUL-terminated.
    let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) };
    if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
        bail!("couldn't remove the Apps entry (error {status})");
    }
    let dir = program_dir(p)?;
    if dir.exists() {
        let exe = dir.join(p.exe);
        if exe.exists() && std::fs::remove_file(&exe).is_err() {
            set_aside(&exe)?;
        }
        std::fs::remove_dir_all(&dir).with_context(|| format!("couldn't remove {}", dir.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_product(name: &str) -> Product<'_> {
        Product { name, exe: "test.exe", version: "0.0.1", publisher: "Test", url: "https://example.com", description: "Test" }
    }

    #[test]
    fn folders_are_the_users_own() {
        let p = test_product("RustPainterFolderTest");
        let programs = program_dir(&p).unwrap();
        assert!(programs.ends_with(r"Programs\RustPainterFolderTest"), "{}", programs.display());
        assert!(data_dir("X").unwrap().ends_with(r"AppData\Local\X"));
    }

    #[test]
    #[ignore = "adds and removes a test entry in the real Start menu and Settings → Apps; run by hand"]
    fn installs_and_uninstalls_completely() {
        let name = format!("RustPainterInstallTest{}", std::process::id());
        let p = test_product(&name);
        let me = std::env::current_exe().unwrap();
        let copy = install(&me, &[("NOTE.txt", b"hello")], &std::env::temp_dir(), &p).unwrap();
        assert!(copy.exists() && program_dir(&p).unwrap().join("NOTE.txt").exists());
        assert!(shortcut_path(&p).unwrap().exists());
        assert_eq!(installed(&p).as_deref(), Some(copy.as_path()));
        assert_eq!(installed_version(&p).as_deref(), Some("0.0.1"));
        uninstall(&p).unwrap();
        assert!(installed(&p).is_none() && !program_dir(&p).unwrap().exists() && !shortcut_path(&p).unwrap().exists());
        assert!(get_string(&p.key(), "DisplayName").is_none());
    }
}
