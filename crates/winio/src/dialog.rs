// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Plain Windows message boxes, for when there's no window or console to talk through (the
//! uninstaller started from Settings → Apps).

use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDOK, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OKCANCEL, MB_SETFOREGROUND,
    MB_YESNO,
};

fn show(title: &str, text: &str, style: u32) -> i32 {
    let (t, m): (Vec<u16>, Vec<u16>) = (title.encode_utf16().chain(Some(0)).collect(), text.encode_utf16().chain(Some(0)).collect());
    // SAFETY: both strings are NUL-terminated; a null owner window is allowed.
    unsafe { MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), style | MB_SETFOREGROUND) }
}

/// OK / Cancel; true for OK.
pub fn confirm(title: &str, text: &str) -> bool {
    show(title, text, MB_OKCANCEL | MB_ICONQUESTION) == IDOK
}

/// Yes / No with No as the default; true for Yes.
pub fn yes_no(title: &str, text: &str) -> bool {
    show(title, text, MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES
}

/// Yes / No with Yes as the default; true for Yes.
pub fn offer(title: &str, text: &str) -> bool {
    show(title, text, MB_YESNO | MB_ICONQUESTION) == IDYES
}

pub fn info(title: &str, text: &str) {
    show(title, text, MB_ICONINFORMATION);
}

pub fn error(title: &str, text: &str) {
    show(title, text, MB_ICONERROR);
}
