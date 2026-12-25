// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! GDI screen capture of the primary monitor.
use anyhow::{bail, Result};
use image::RgbImage;
use std::ffi::c_void;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// Primary monitor size in physical pixels (call `init()` first).
pub fn screen_size() -> (u32, u32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN) as u32, GetSystemMetrics(SM_CYSCREEN) as u32) }
}

/// Screenshot of the whole primary monitor.
pub fn capture_screen() -> Result<RgbImage> {
    let (w, h) = screen_size();
    capture_rect(0, 0, w, h)
}

/// RAII holder releasing every GDI object it was given.
struct Gdi {
    screen: HDC,
    mem: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

impl Drop for Gdi {
    fn drop(&mut self) {
        unsafe {
            if !self.mem.is_null() {
                if !self.old.is_null() {
                    SelectObject(self.mem, self.old);
                }
                DeleteDC(self.mem);
            }
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            if !self.screen.is_null() {
                ReleaseDC(std::ptr::null_mut(), self.screen);
            }
        }
    }
}

/// Screenshot of a rectangle in primary-monitor physical pixels.
pub fn capture_rect(x: i32, y: i32, w: u32, h: u32) -> Result<RgbImage> {
    if w == 0 || h == 0 || w > i32::MAX as u32 || h > i32::MAX as u32 {
        bail!("invalid capture size {w}x{h}");
    }
    let (wi, hi) = (w as i32, h as i32);
    let mut buf = vec![0u8; w as usize * h as usize * 4];
    unsafe {
        let mut g = Gdi {
            screen: GetDC(std::ptr::null_mut()),
            mem: std::ptr::null_mut(),
            bmp: std::ptr::null_mut(),
            old: std::ptr::null_mut(),
        };
        if g.screen.is_null() {
            bail!("GetDC failed");
        }
        g.mem = CreateCompatibleDC(g.screen);
        if g.mem.is_null() {
            bail!("CreateCompatibleDC failed");
        }
        g.bmp = CreateCompatibleBitmap(g.screen, wi, hi);
        if g.bmp.is_null() {
            bail!("CreateCompatibleBitmap failed");
        }
        g.old = SelectObject(g.mem, g.bmp);
        if g.old.is_null() {
            bail!("SelectObject failed");
        }
        if BitBlt(g.mem, 0, 0, wi, hi, g.screen, x, y, SRCCOPY) == 0 {
            bail!("BitBlt failed");
        }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = wi;
        bi.bmiHeader.biHeight = -hi; // top-down
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        // GetDIBits requires the bitmap not be selected into a DC.
        SelectObject(g.mem, g.old);
        g.old = std::ptr::null_mut();
        let lines = GetDIBits(g.mem, g.bmp, 0, h, buf.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
        if lines != hi {
            bail!("GetDIBits failed");
        }
    }
    let mut rgb = Vec::with_capacity(buf.len() / 4 * 3);
    for p in buf.chunks(4) {
        rgb.extend_from_slice(&[p[2], p[1], p[0]]);
    }
    RgbImage::from_raw(w, h, rgb).ok_or_else(|| anyhow::anyhow!("image buffer size mismatch"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a build server (CI set), a desktop that can't be read is the machine, not the code:
    /// say so and skip. Anywhere else it fails the test.
    fn needs_desktop(what: &str, problem: impl std::fmt::Display) {
        if std::env::var_os("CI").is_some() {
            eprintln!("skipped on this build server: {what}: {problem}");
        } else {
            panic!("{what}: {problem}");
        }
    }

    #[test]
    fn captures_the_screen() {
        crate::init();
        let (w, h) = screen_size();
        if w == 0 || h == 0 {
            return needs_desktop("screen size", format!("{w}x{h}"));
        }
        match capture_rect(0, 0, 64, 32) {
            Ok(img) => assert_eq!((img.width(), img.height()), (64, 32)),
            Err(e) => needs_desktop("capture", e),
        }
    }

    #[test]
    fn zero_size_errors() {
        assert!(capture_rect(0, 0, 0, 10).is_err());
        assert!(capture_rect(0, 0, 10, 0).is_err());
    }
}
