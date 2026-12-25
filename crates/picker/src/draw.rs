// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! GDI drawing primitives for the overlay: outlines, badges, crosshairs, haloed text, banner.
//!
//! Fills use the DC brush, so drawing allocates no GDI objects; only [`Fonts`] owns any.

use anyhow::{bail, Result};
use windows_sys::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, FillRect, GdiAlphaBlend, GetStockObject, GetTextExtentPoint32W, SelectObject,
    SetBkMode, SetDCBrushColor, SetTextColor, TextOutW, AC_SRC_OVER, ANTIALIASED_QUALITY, BLENDFUNCTION,
    CLIP_DEFAULT_PRECIS, DC_BRUSH, DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FW_BOLD, FW_NORMAL,
    FW_SEMIBOLD, HDC, HFONT, OUT_TT_PRECIS, TRANSPARENT,
};

use crate::bitmap::Surface;
use crate::Rect;

/// A GDI color from 8-bit channels.
pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

pub const WHITE: COLORREF = rgb(255, 255, 255);
pub const BLACK: COLORREF = rgb(0, 0, 0);
pub const YELLOW: COLORREF = rgb(255, 230, 0);
pub const MAGENTA: COLORREF = rgb(255, 0, 255);
const DARK: COLORREF = rgb(16, 16, 16);

/// Bright outline color for the box of step `i`.
pub fn step_color(i: usize) -> COLORREF {
    const COLORS: [COLORREF; 4] = [rgb(0, 220, 255), rgb(60, 255, 60), rgb(255, 140, 0), rgb(90, 140, 255)];
    COLORS[i % COLORS.len()]
}

/// The overlay's fonts (Segoe UI), sized for `scale` = display DPI / 96.
pub struct Fonts {
    pub title: HFONT,
    pub hint: HFONT,
    pub footer: HFONT,
    pub label: HFONT,
    pub badge: HFONT,
}

impl Fonts {
    pub fn new(scale: f32) -> Result<Fonts> {
        let fonts = Fonts {
            title: font(30.0 * scale, FW_BOLD),
            hint: font(20.0 * scale, FW_NORMAL),
            footer: font(16.0 * scale, FW_NORMAL),
            label: font(15.0 * scale, FW_SEMIBOLD),
            badge: font(16.0 * scale, FW_BOLD),
        };
        let all = [fonts.title, fonts.hint, fonts.footer, fonts.label, fonts.badge];
        if all.iter().any(|f| f.is_null()) {
            bail!("CreateFontW failed"); // `fonts` drops and frees the ones that worked
        }
        Ok(fonts)
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.title, self.hint, self.footer, self.label, self.badge] {
            if !f.is_null() {
                // SAFETY: each font was created by `font` and is deleted once.
                unsafe { DeleteObject(f) };
            }
        }
    }
}

fn font(px: f32, weight: u32) -> HFONT {
    let face = wide("Segoe UI");
    // SAFETY: `face` is NUL-terminated and outlives the call. Negative height = em size in px.
    unsafe {
        CreateFontW(
            -(px.round() as i32),
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_TT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            face.as_ptr(),
        )
    }
}

/// UTF-16 with a trailing NUL (the NUL is not counted when passing lengths).
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Fills the half-open pixel rectangle `[left, right) × [top, bottom)`.
pub fn fill(dc: HDC, left: i32, top: i32, right: i32, bottom: i32, color: COLORREF) {
    let rc = RECT { left, top, right, bottom };
    // SAFETY: `dc` is a valid DC; the stock DC brush needs no freeing.
    unsafe {
        SetDCBrushColor(dc, color);
        FillRect(dc, &rc, GetStockObject(DC_BRUSH));
    }
}

/// A `t`-pixel outline just outside `r`, so every boxed pixel stays visible.
pub fn outline(dc: HDC, r: Rect, t: i32, color: COLORREF) {
    let (right, bottom) = (r.x + r.w, r.y + r.h);
    fill(dc, r.x - t, r.y - t, right + t, r.y, color);
    fill(dc, r.x - t, bottom, right + t, bottom + t, color);
    fill(dc, r.x - t, r.y, r.x, bottom, color);
    fill(dc, right, r.y, right + t, bottom, color);
}

/// A `size`-pixel square of `color` with `text` in black, just above the top-left corner of
/// an outline `t` pixels thick around `r` (inside the box if there is no room above).
pub fn badge(dc: HDC, r: Rect, t: i32, size: i32, text: &str, color: COLORREF, font: HFONT) {
    let x = (r.x - t).max(0);
    let y = if r.y - t - size >= 0 { r.y - t - size } else { r.y };
    fill(dc, x, y, x + size, y + size, color);
    let (w, h) = measure(dc, text, font);
    plain_text(dc, x + (size - w) / 2, y + (size - h) / 2, text, font, BLACK);
}

/// A crosshair centred on `(x, y)`: 2 px magenta arms over a 4 px dark outline.
pub fn crosshair(dc: HDC, x: i32, y: i32) {
    const ARM: i32 = 10;
    fill(dc, x - ARM - 1, y - 2, x + ARM + 2, y + 2, DARK);
    fill(dc, x - 2, y - ARM - 1, x + 2, y + ARM + 2, DARK);
    fill(dc, x - ARM, y - 1, x + ARM + 1, y + 1, MAGENTA);
    fill(dc, x - 1, y - ARM, x + 1, y + ARM + 1, MAGENTA);
}

/// Width and height of `text` in pixels.
pub fn measure(dc: HDC, text: &str, font: HFONT) -> (i32, i32) {
    let w = wide(text);
    let mut size = SIZE { cx: 0, cy: 0 };
    // SAFETY: `w` holds at least `len - 1` UTF-16 units; the old font is restored.
    unsafe {
        let old = SelectObject(dc, font);
        GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32 - 1, &mut size);
        SelectObject(dc, old);
    }
    (size.cx, size.cy)
}

/// `text` with its top-left at `(x, y)`, ringed by a dark halo and drop shadow so it reads
/// on any background.
pub fn halo_text(dc: HDC, x: i32, y: i32, text: &str, font: HFONT, color: COLORREF) {
    const RING: [(i32, i32); 9] =
        [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (2, 2)];
    for (dx, dy) in RING {
        plain_text(dc, x + dx, y + dy, text, font, BLACK);
    }
    plain_text(dc, x, y, text, font, color);
}

fn plain_text(dc: HDC, x: i32, y: i32, text: &str, font: HFONT, color: COLORREF) {
    let w = wide(text);
    // SAFETY: `w` holds at least `len - 1` UTF-16 units; the old font is restored.
    unsafe {
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        TextOutW(dc, x, y, w.as_ptr(), w.len() as i32 - 1);
        SelectObject(dc, old);
    }
}

/// One line of banner text.
pub struct Line<'a> {
    pub text: &'a str,
    pub font: HFONT,
    pub color: COLORREF,
}

/// A dark, semi-opaque panel at the top centre of a `screen_w`-wide surface with `lines`
/// centred in it. `shade` is a 1×1 surface of the panel color.
pub fn banner(dc: HDC, screen_w: i32, lines: &[Line], shade: &Surface, scale: f32) {
    let px = |v: f32| (v * scale).round() as i32;
    let (pad, gap, top) = (px(16.0), px(4.0), px(24.0));
    let lines: Vec<_> = lines.iter().filter(|l| !l.text.is_empty()).collect();
    let sizes: Vec<_> = lines.iter().map(|l| measure(dc, l.text, l.font)).collect();
    let text_w = sizes.iter().map(|s| s.0).max().unwrap_or(0);
    let text_h: i32 = sizes.iter().map(|s| s.1).sum::<i32>() + gap * (sizes.len() as i32 - 1).max(0);
    let (bw, bh) = ((text_w + 2 * pad).min(screen_w), text_h + 2 * pad);
    let blend =
        BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 215, AlphaFormat: 0 };
    // SAFETY: both DCs are valid; the 1×1 source is stretched over the panel.
    unsafe { GdiAlphaBlend(dc, (screen_w - bw) / 2, top, bw, bh, shade.dc(), 0, 0, 1, 1, blend) };
    let mut y = top + pad;
    for (line, (w, h)) in lines.iter().zip(sizes) {
        halo_text(dc, (screen_w - w) / 2, y, line.text, line.font, line.color);
        y += h + gap;
    }
}
