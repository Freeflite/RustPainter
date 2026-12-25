// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Draws the status panel: a dark box with a coloured bar on the left, a title and up to
//! two lines. Drawn off screen first, so updates don't flicker.

use anyhow::{bail, Result};
use image::RgbImage;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;

/// What the panel says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub title: String,
    pub lines: Vec<String>,
    /// Colour of the bar on the left.
    pub accent: [u8; 3],
}

// Sizes at 100% Windows scaling.
const WIDTH: f32 = 700.0;
const HEIGHT: f32 = 116.0;
const BAR: f32 = 7.0;
const PAD_X: f32 = 24.0;
const PAD_Y: f32 = 12.0;
const TITLE_PX: f32 = 28.0;
const TITLE_ROW: f32 = 38.0;
const LINE_PX: f32 = 21.0;
const LINE_ROW: f32 = 27.0;

const BACKGROUND: [u8; 3] = [18, 20, 24];
const TITLE_INK: [u8; 3] = [242, 242, 242];
const LINE_INK: [u8; 3] = [196, 201, 208];

/// Windows scaling of the main monitor (1.0 at 100%).
pub fn scale() -> f32 {
    // SAFETY: no arguments, no state.
    (unsafe { GetDpiForSystem() } as f32 / 96.0).max(1.0)
}

/// The panel's size in screen pixels.
pub fn size() -> (u32, u32) {
    let s = scale();
    ((WIDTH * s).round() as u32, (HEIGHT * s).round() as u32)
}

fn colorref(c: [u8; 3]) -> u32 {
    c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Draws `look` onto `dc`, a `w` x `h` surface.
///
/// # Safety
/// `dc` must be a valid device context of at least `w` x `h` pixels.
unsafe fn draw_on(dc: HDC, w: i32, h: i32, look: &Look, s: f32) {
    let px = |v: f32| (v * s).round() as i32;
    let fill = |r: RECT, c: [u8; 3]| {
        let brush = CreateSolidBrush(colorref(c));
        FillRect(dc, &r, brush);
        DeleteObject(brush);
    };
    fill(RECT { left: 0, top: 0, right: w, bottom: h }, BACKGROUND);
    fill(RECT { left: 0, top: 0, right: px(BAR), bottom: h }, look.accent);
    SetBkMode(dc, TRANSPARENT as i32);
    let face = wide("Segoe UI\0");
    let text = |t: &str, top: i32, row: i32, size: f32, weight: u32, ink: [u8; 3]| {
        let font = CreateFontW(-px(size), 0, 0, 0, weight as i32, 0, 0, 0, DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32, CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH | FF_SWISS) as u32, face.as_ptr());
        let old = SelectObject(dc, font);
        SetTextColor(dc, colorref(ink));
        let mut r = RECT { left: px(PAD_X), top, right: w - px(PAD_X / 2.0), bottom: top + row };
        let t = wide(t);
        DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut r, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        SelectObject(dc, old);
        DeleteObject(font);
    };
    let mut top = px(PAD_Y);
    text(&look.title, top, px(TITLE_ROW), TITLE_PX, FW_SEMIBOLD, TITLE_INK);
    top += px(TITLE_ROW);
    for line in look.lines.iter().take(2) {
        text(line, top, px(LINE_ROW), LINE_PX, FW_NORMAL, LINE_INK);
        top += px(LINE_ROW);
    }
}

/// Draws `look` onto the window's `dc` through an off-screen copy.
///
/// # Safety
/// `dc` must be a valid device context of at least `w` x `h` pixels.
pub(crate) unsafe fn paint(dc: HDC, w: i32, h: i32, look: &Look) {
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, w, h);
    if mem.is_null() || bmp.is_null() {
        draw_on(dc, w, h, look, scale());
    } else {
        let old = SelectObject(mem, bmp);
        draw_on(mem, w, h, look, scale());
        BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
    }
    if !bmp.is_null() {
        DeleteObject(bmp);
    }
    if !mem.is_null() {
        DeleteDC(mem);
    }
}

/// The panel as a picture at 100% scaling, without showing anything on screen.
pub fn render(look: &Look) -> Result<RgbImage> {
    let (w, h) = (WIDTH as i32, HEIGHT as i32);
    let mut buf = vec![0u8; (w * h * 4) as usize];
    // SAFETY: a memory DC and bitmap made, used and freed here; the buffer holds w*h*4 bytes.
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        ReleaseDC(std::ptr::null_mut(), screen);
        if mem.is_null() || bmp.is_null() {
            bail!("couldn't make a drawing surface");
        }
        let old = SelectObject(mem, bmp);
        draw_on(mem, w, h, look, 1.0);
        SelectObject(mem, old);
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w;
        bi.bmiHeader.biHeight = -h;
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let lines = GetDIBits(mem, bmp, 0, h as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
        DeleteObject(bmp);
        DeleteDC(mem);
        if lines != h {
            bail!("couldn't read the drawing back");
        }
    }
    let rgb = buf.chunks(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    RgbImage::from_raw(w as u32, h as u32, rgb).ok_or_else(|| anyhow::anyhow!("image buffer size mismatch"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        Look {
            title: "RustPainter is painting".into(),
            lines: vec!["Step 12 of 219  ·  43% done  ·  about 14m 05s left".into(), "Mouse and keyboard are locked  ·  F9 stops".into()],
            accent: [232, 163, 61],
        }
    }

    #[test]
    fn draws_the_bar_the_box_and_the_words() {
        let img = render(&look()).unwrap();
        assert_eq!(img.get_pixel(2, 50).0, [232, 163, 61]);
        assert_eq!(img.get_pixel(690, 4).0, BACKGROUND);
        // Some of the title row is bright ink.
        let bright = (30..400).flat_map(|x| (12..50).map(move |y| (x, y))).filter(|&(x, y)| img.get_pixel(x, y).0[0] > 150).count();
        assert!(bright > 300, "{bright} bright pixels in the title row");
    }

    #[test]
    #[ignore = "writes a picture of the panel to look at"]
    fn save_a_picture() {
        render(&look()).unwrap().save(std::env::temp_dir().join("rustpainter-overlay.png")).unwrap();
    }
}
