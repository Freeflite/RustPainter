// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! One-at-a-time lock: a named Windows mutex shared by every RustPainter process, so two
//! terminals can't both wait for the start key and then fight over the mouse.

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// Held while this process owns the lock; released when dropped (or when the process ends).
pub struct InstanceLock(HANDLE);

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateMutexW and is closed exactly once.
        unsafe { CloseHandle(self.0) };
    }
}

/// Takes the lock named `name`, or None if another process holds it.
pub fn claim(name: &str) -> Option<InstanceLock> {
    let wide: Vec<u16> = format!("Local\\{name}").encode_utf16().chain(Some(0)).collect();
    // SAFETY: plain Win32 calls with a valid NUL-terminated name; the error code is read
    // straight after the call that set it.
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, wide.as_ptr());
        if h.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return None;
        }
        Some(InstanceLock(h))
    }
}

#[cfg(test)]
mod tests {
    use super::claim;

    #[test]
    fn second_claim_fails_until_the_first_is_dropped() {
        let name = format!("RustPainterTest{}", std::process::id());
        let first = claim(&name).expect("first claim");
        assert!(claim(&name).is_none());
        drop(first);
        assert!(claim(&name).is_some());
    }
}
