// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Memory DCs backed by 32bpp top-down DIB sections.

use std::ptr::null_mut;

use anyhow::{bail, Result};
use image::RgbImage;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};

/// A memory DC with its own 32bpp DIB selected into it. Frees both on drop.
pub struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

impl Surface {
    /// A black `w`×`h` surface.
    pub fn new(w: i32, h: i32) -> Result<Surface> {
        if w <= 0 || h <= 0 {
            bail!("surface size must be positive, got {w}x{h}");
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // negative = top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        // SAFETY: plain GDI calls; every handle is checked and released on failure.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                bail!("CreateCompatibleDC failed");
            }
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                DeleteDC(dc);
                bail!("CreateDIBSection failed for {w}x{h}");
            }
            let old = SelectObject(dc, bmp);
            Ok(Surface { dc, bmp, old, bits: bits.cast(), w, h })
        }
    }

    /// A surface holding a copy of `img`.
    pub fn from_rgb(img: &RgbImage) -> Result<Surface> {
        let (w, h) = (i32::try_from(img.width())?, i32::try_from(img.height())?);
        let mut s = Surface::new(w, h)?;
        for (dst, src) in s.pixels().as_chunks_mut::<4>().0.iter_mut().zip(img.pixels()) {
            let [r, g, b] = src.0;
            *dst = [b, g, r, 255];
        }
        Ok(s)
    }

    /// A 1×1 surface of one color, for stretching with alpha blending.
    pub fn solid(r: u8, g: u8, b: u8) -> Result<Surface> {
        let mut s = Surface::new(1, 1)?;
        s.pixels().copy_from_slice(&[b, g, r, 255]);
        Ok(s)
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    /// The BGRX pixel bytes. Only valid to touch before GDI has drawn into the surface.
    fn pixels(&mut self) -> &mut [u8] {
        let len = self.w as usize * self.h as usize * 4;
        // SAFETY: a 32bpp DIB has no row padding, so it is exactly w*h*4 bytes, owned by
        // `self.bmp` for as long as `self` lives.
        unsafe { std::slice::from_raw_parts_mut(self.bits, len) }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: handles were created in `new` and are released exactly once here.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
