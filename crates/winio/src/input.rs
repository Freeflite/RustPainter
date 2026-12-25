// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Synthetic mouse/keyboard input via SendInput (primary monitor, physical pixels).
//! Every event carries `OURS`, so the input lock can tell it from the user's.
use std::mem::size_of;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

/// Normalized absolute coordinate for SendInput: ceil(v * 65536 / extent), in i64 math.
/// Windows maps it back as floor(dx * extent / 65536), which then equals `v` exactly
/// (round-to-nearest would sometimes land one pixel low).
pub fn abs_coord(v: i32, extent: u32) -> i32 {
    let e = extent.max(1) as i64;
    ((v as i64 * 65536 + e - 1) / e) as i32
}

/// Tag on every event RustPainter sends ("RPNT"): the input lock lets these through.
pub const OURS: usize = 0x5250_4E54;

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
    }
}

fn mouse(dx: i32, dy: i32, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: 0, dwFlags: flags, time: 0, dwExtraInfo: OURS } },
    }
}

fn kbd(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OURS } },
    }
}

/// Move the cursor to absolute physical-pixel position (x, y).
pub fn mouse_move(x: i32, y: i32) {
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as u32, GetSystemMetrics(SM_CYSCREEN) as u32) };
    send(&[mouse(abs_coord(x, w), abs_coord(y, h), MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE)]);
}

/// Press the left mouse button.
pub fn mouse_down() {
    send(&[mouse(0, 0, MOUSEEVENTF_LEFTDOWN)]);
}

/// Release the left mouse button.
pub fn mouse_up() {
    send(&[mouse(0, 0, MOUSEEVENTF_LEFTUP)]);
}

/// Current cursor position in physical pixels.
pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn scan(vk: u16) -> u16 {
    unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 }
}

/// Press a key (by virtual-key code).
pub fn key_down(vk: u16) {
    send(&[kbd(vk, scan(vk), 0)]);
}

/// Release a key.
pub fn key_up(vk: u16) {
    send(&[kbd(vk, scan(vk), KEYEVENTF_KEYUP)]);
}

/// Press and release a key in a single SendInput call.
pub fn key_tap(vk: u16) {
    let s = scan(vk);
    send(&[kbd(vk, s, 0), kbd(vk, s, KEYEVENTF_KEYUP)]);
}

/// Type one character: digits/letters/'.'/'-' via VK codes, anything else as Unicode.
pub fn type_char(c: char) {
    match c {
        '0'..='9' => key_tap(c as u16),
        'A'..='Z' => key_tap(c as u16),
        'a'..='z' => key_tap(c.to_ascii_uppercase() as u16),
        '.' => key_tap(VK_OEM_PERIOD),
        '-' => key_tap(VK_OEM_MINUS),
        _ => {
            let mut units = [0u16; 2];
            let mut inputs = Vec::with_capacity(4);
            for &u in c.encode_utf16(&mut units).iter() {
                inputs.push(kbd(0, u, KEYEVENTF_UNICODE));
                inputs.push(kbd(0, u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
            send(&inputs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abs_coord_round_trips() {
        for extent in [1920u32, 2560, 3840, 1366] {
            for v in [0, 1, extent as i32 / 2, extent as i32 - 1] {
                let dx = abs_coord(v, extent) as i64;
                assert_eq!(dx * extent as i64 / 65536, v as i64, "v={v} extent={extent}");
            }
        }
    }

    #[test]
    fn cursor_pos_reads() {
        let _ = cursor_pos();
    }
}
