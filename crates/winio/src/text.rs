// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Text drawn with an installed Windows font (GDI), for neon signs: white letters on a
//! transparent background, with the letters' smooth edges kept as partial alpha.

use anyhow::{bail, Result};
use image::{Rgba, RgbaImage};
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

/// Fonts offered for neon text (installed with Windows).
pub const FONTS: &[&str] = &["Segoe UI", "Arial Black", "Impact", "Segoe Script", "Consolas"];

/// Clear space left around the ink, in pixels.
const MARGIN: usize = 2;
/// Tallest line allowed, in pixels.
const MAX_HEIGHT: u32 = 2000;
/// Largest drawing surface allowed, in pixels.
const MAX_PIXELS: i64 = 64 << 20;

/// `text` drawn white on transparent with font `font`, `height_px` tall per line, bold or
/// not. Several lines (`\n`) are centred. Alpha is the glyph coverage. Trimmed to the ink
/// plus a small margin. An unknown font name falls back to one Windows picks.
pub fn render(text: &str, font: &str, height_px: u32, bold: bool) -> Result<RgbaImage> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.trim().is_empty() {
        bail!("there's no text to draw");
    }
    if height_px == 0 || height_px > MAX_HEIGHT {
        bail!("text height must be 1 to {MAX_HEIGHT} pixels, not {height_px}");
    }
    let wide: Vec<u16> = text.encode_utf16().collect();
    // GDI face names are at most 31 characters plus the terminating zero.
    let mut face: Vec<u16> = font.encode_utf16().take(31).collect();
    face.push(0);
    // SAFETY: both buffers outlive the call; `face` is zero-terminated.
    let (w, h, coverage) = unsafe { draw(&wide, &face, height_px as i32, bold)? };
    trim(w, h, &coverage).ok_or_else(|| anyhow::anyhow!("the font drew nothing for this text"))
}

/// GDI objects made for one drawing, freed (in the right order) when dropped.
struct Surface {
    dc: HDC,
    font: HFONT,
    old_font: HGDIOBJ,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: every handle was made by this module and is freed exactly once here,
        // after being swapped back out of the DC.
        unsafe {
            if !self.old_bitmap.is_null() {
                SelectObject(self.dc, self.old_bitmap);
            }
            if !self.old_font.is_null() {
                SelectObject(self.dc, self.old_font);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

/// Draws the text white on black and returns the surface size and each pixel's
/// brightness (the glyph coverage).
///
/// # Safety
/// `face` must be zero-terminated.
unsafe fn draw(text: &[u16], face: &[u16], height: i32, bold: bool) -> Result<(usize, usize, Vec<u8>)> {
    let mut s = Surface { dc: CreateCompatibleDC(null_mut()), font: null_mut(), old_font: null_mut(), bitmap: null_mut(), old_bitmap: null_mut() };
    if s.dc.is_null() {
        bail!("couldn't make a drawing surface for text");
    }
    let weight = if bold { FW_BOLD } else { FW_NORMAL };
    // Grey antialiasing (not ClearType), so coverage comes out as plain brightness.
    s.font = CreateFontW(height, 0, 0, 0, weight as i32, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_TT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, ANTIALIASED_QUALITY as u32, (DEFAULT_PITCH | FF_DONTCARE) as u32, face.as_ptr());
    if s.font.is_null() {
        bail!("couldn't make the font");
    }
    s.old_font = SelectObject(s.dc, s.font);
    let flags = DT_CENTER | DT_NOPREFIX | DT_NOCLIP | DT_EXPANDTABS;
    let mut fit = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    if DrawTextW(s.dc, text.as_ptr(), text.len() as i32, &mut fit, flags | DT_CALCRECT) == 0 {
        bail!("couldn't measure the text");
    }
    // Room on every side for italic overhangs and script swashes the measure leaves out.
    let pad = height;
    let (tw, th) = (fit.right - fit.left, fit.bottom - fit.top);
    let (w, h) = (tw + 2 * pad, th + 2 * pad);
    if w as i64 * h as i64 > MAX_PIXELS {
        bail!("the text is too big to draw ({w} x {h} pixels)");
    }
    let mut bi = BITMAPINFO::default();
    bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w;
    bi.bmiHeader.biHeight = -h;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut bits: *mut c_void = null_mut();
    s.bitmap = CreateDIBSection(s.dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if s.bitmap.is_null() || bits.is_null() {
        bail!("couldn't make a {w} x {h} bitmap for the text");
    }
    s.old_bitmap = SelectObject(s.dc, s.bitmap);
    PatBlt(s.dc, 0, 0, w, h, BLACKNESS);
    SetTextColor(s.dc, 0x00FF_FFFF);
    SetBkMode(s.dc, TRANSPARENT as i32);
    let mut at = RECT { left: pad, top: pad, right: pad + tw, bottom: pad + th };
    DrawTextW(s.dc, text.as_ptr(), text.len() as i32, &mut at, flags);
    GdiFlush();
    let (w, h) = (w as usize, h as usize);
    // SAFETY: the DIB section holds w*h 32-bit pixels and stays alive until `s` drops.
    let px = std::slice::from_raw_parts(bits as *const u8, w * h * 4);
    let coverage = px.as_chunks::<4>().0.iter().map(|p| p[0].max(p[1]).max(p[2])).collect();
    Ok((w, h, coverage))
}

/// White pixels with alpha = coverage, cut down to the inked area plus [`MARGIN`].
fn trim(w: usize, h: usize, coverage: &[u8]) -> Option<RgbaImage> {
    let inked = |x: usize, y: usize| coverage[y * w + x] > 0;
    let top = (0..h).find(|&y| (0..w).any(|x| inked(x, y)))?;
    let bottom = (0..h).rev().find(|&y| (0..w).any(|x| inked(x, y)))?;
    let left = (0..w).find(|&x| (top..=bottom).any(|y| inked(x, y)))?;
    let right = (0..w).rev().find(|&x| (top..=bottom).any(|y| inked(x, y)))?;
    let (x0, y0) = (left.saturating_sub(MARGIN), top.saturating_sub(MARGIN));
    let (x1, y1) = ((right + 1 + MARGIN).min(w), (bottom + 1 + MARGIN).min(h));
    Some(RgbaImage::from_fn((x1 - x0) as u32, (y1 - y0) as u32, |x, y| {
        Rgba([255, 255, 255, coverage[(y as usize + y0) * w + x as usize + x0]])
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(img: &RgbaImage) -> usize {
        img.pixels().filter(|p| p.0[3] > 200).count()
    }

    #[test]
    fn hi_is_wider_than_tall_and_has_ink() {
        let img = render("HI", "Segoe UI", 64, true).unwrap();
        assert!(img.width() > img.height(), "{:?}", img.dimensions());
        assert!(lit(&img) > 100, "{} opaque pixels", lit(&img));
        assert!(img.pixels().all(|p| p.0[..3] == [255, 255, 255]));
        // Smooth edges: some pixels are only partly covered.
        assert!(img.pixels().any(|p| p.0[3] > 0 && p.0[3] < 255));
    }

    #[test]
    fn trimmed_to_the_ink_plus_a_margin() {
        let img = render("Neon", "Arial Black", 48, false).unwrap();
        let row_ink = |y: u32| (0..img.width()).any(|x| img.get_pixel(x, y).0[3] > 0);
        let col_ink = |x: u32| (0..img.height()).any(|y| img.get_pixel(x, y).0[3] > 0);
        let m = MARGIN as u32;
        assert!((0..m).all(|i| !row_ink(i) && !row_ink(img.height() - 1 - i) && !col_ink(i) && !col_ink(img.width() - 1 - i)));
        assert!(row_ink(m) && row_ink(img.height() - 1 - m) && col_ink(m) && col_ink(img.width() - 1 - m));
    }

    #[test]
    fn two_lines_are_taller_than_one() {
        let one = render("HI", "Segoe UI", 40, false).unwrap();
        let two = render("HI\nTHERE", "Segoe UI", 40, false).unwrap();
        assert!(two.height() as f32 > 1.6 * one.height() as f32, "{} vs {}", two.height(), one.height());
        assert!(two.width() > one.width());
    }

    #[test]
    fn unknown_fonts_and_every_offered_font_render() {
        let img = render("Hello", "No Such Font Anywhere", 40, false).unwrap();
        assert!(lit(&img) > 50);
        for font in FONTS {
            let img = render("Rust 42", font, 40, true).unwrap();
            assert!(lit(&img) > 50, "{font}");
        }
    }

    #[test]
    fn empty_text_or_zero_height_is_an_error() {
        assert!(render("", "Segoe UI", 40, false).is_err());
        assert!(render("  \n\t ", "Segoe UI", 40, false).is_err());
        assert!(render("A", "Segoe UI", 0, false).is_err());
    }

    #[test]
    #[ignore = "writes a picture of some text to look at"]
    fn save_a_picture() {
        let text = render("Rust\nPainter", "Segoe Script", 72, true).unwrap();
        // On a dark backdrop, since white on transparent is hard to see in a viewer.
        let mut look = RgbaImage::from_pixel(text.width(), text.height(), Rgba([20, 20, 24, 255]));
        image::imageops::overlay(&mut look, &text, 0, 0);
        look.save(std::env::temp_dir().join("rustpainter-text.png")).unwrap();
    }
}
