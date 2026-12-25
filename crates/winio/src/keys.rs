// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Virtual-key constants and physical key polling.
use crate::timing::sleep_ms;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub const ENTER: u16 = VK_RETURN;
pub const ESCAPE: u16 = VK_ESCAPE;
pub const END: u16 = VK_END;
pub const HOME: u16 = VK_HOME;
pub const BACKSPACE: u16 = VK_BACK;
pub const DELETE: u16 = VK_DELETE;
pub const CONTROL: u16 = VK_CONTROL;
pub const SHIFT: u16 = VK_SHIFT;
/// Starts, stops and resumes painting (F8 isn't used: Steam's overlay takes it).
pub const F9: u16 = VK_F9;
pub const F10: u16 = VK_F10;

/// True while the key is physically down (high bit of GetAsyncKeyState).
pub fn is_down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

fn wait_release(vk: u16) {
    while is_down(vk) {
        sleep_ms(15.0);
    }
}

/// Blocks until `vk` is pressed and released; returns true. Returns false if `cancel` is
/// pressed first (after waiting for its release). A key already held on entry is waited out.
pub fn wait_for_press(vk: u16, cancel: Option<u16>) -> bool {
    wait_release(vk);
    if let Some(c) = cancel {
        wait_release(c);
    }
    loop {
        if is_down(vk) {
            wait_release(vk);
            return true;
        }
        if let Some(c) = cancel {
            if is_down(c) {
                wait_release(c);
                return false;
            }
        }
        sleep_ms(15.0);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn is_down_reads_without_panic() {
        let _ = super::is_down(super::F10);
    }
}
