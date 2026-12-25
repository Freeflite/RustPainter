// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Locks the user's mouse and keyboard while RustPainter drives the game, so a bump (or a
//! stray touch over remote desktop) can't spoil a stroke. Only RustPainter's own input
//! (tagged `input::OURS`) and F9 get through. Pressing F9 frees everything at once, and
//! so does the run going quiet for `WATCHDOG_MS` (if it ever hung, the PC isn't stuck).
//! Ctrl+Alt+Del can't be blocked at all.

use crate::input::OURS;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, OnceLock};
use std::thread::JoinHandle;
use std::time::Instant;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F9;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Input gets through again if the run hasn't checked in for this long.
pub const WATCHDOG_MS: u64 = 15_000;

static ENGAGED: AtomicBool = AtomicBool::new(false);
static FREED: AtomicBool = AtomicBool::new(false);
static BEAT: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// Keys whose press was blocked (the hooks only run on the lock's own thread).
    static HELD: RefCell<Keys> = const { RefCell::new(Keys([0; 4])) };
}

/// A set of virtual-key codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Keys([u64; 4]);

impl Keys {
    fn put(&mut self, vk: u32) {
        self.0[(vk as usize / 64) & 3] |= 1 << (vk % 64);
    }

    /// Removes `vk`; true if it was there.
    fn take(&mut self, vk: u32) -> bool {
        let (word, bit) = ((vk as usize / 64) & 3, 1u64 << (vk % 64));
        let had = self.0[word] & bit != 0;
        self.0[word] &= !bit;
        had
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Pass,
    Block,
    /// F9: let it through and unlock everything.
    Free,
}

/// What to do with a key from the user while locked. A key pressed during the lock stays
/// blocked until it's let go; one held since before the lock can still be let go.
fn key_verdict(vk: u32, up: bool, held: &mut Keys) -> Verdict {
    if vk == VK_F9 as u32 {
        return if up { Verdict::Pass } else { Verdict::Free };
    }
    if up {
        return if held.take(vk) { Verdict::Block } else { Verdict::Pass };
    }
    held.put(vk);
    Verdict::Block
}

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The run is still going: keeps the lock on (see `WATCHDOG_MS`).
pub fn beat() {
    BEAT.store(now_ms(), Ordering::Relaxed);
}

fn blocking() -> bool {
    ENGAGED.load(Ordering::Relaxed)
        && !FREED.load(Ordering::Relaxed)
        && now_ms().saturating_sub(BEAT.load(Ordering::Relaxed)) < WATCHDOG_MS
}

unsafe extern "system" fn on_key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && blocking() {
        // SAFETY (whole fn): for HC_ACTION, lParam points at a KBDLLHOOKSTRUCT.
        let k = &*(l as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != OURS {
            let up = k.flags & LLKHF_UP != 0;
            match HELD.with(|h| key_verdict(k.vkCode, up, &mut h.borrow_mut())) {
                Verdict::Block => return 1,
                Verdict::Free => FREED.store(true, Ordering::Relaxed),
                Verdict::Pass => {}
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}

unsafe extern "system" fn on_mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && blocking() {
        // SAFETY (whole fn): for HC_ACTION, lParam points at an MSLLHOOKSTRUCT.
        let m = &*(l as *const MSLLHOOKSTRUCT);
        if m.dwExtraInfo != OURS {
            return 1;
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}

/// Held while the lock is on; dropping it lets everything through again.
pub struct Lock {
    thread: u32,
    join: Option<JoinHandle<()>>,
}

/// Locks the mouse and keyboard (F9 and RustPainter's own input still get through).
/// None if they're locked already or Windows refused the hooks.
pub fn engage() -> Option<Lock> {
    if ENGAGED.swap(true, Ordering::SeqCst) {
        return None;
    }
    FREED.store(false, Ordering::SeqCst);
    beat();
    let (tx, rx) = mpsc::channel();
    let join = match std::thread::Builder::new().name("input-lock".into()).spawn(move || hook_thread(tx)) {
        Ok(j) => j,
        Err(_) => {
            ENGAGED.store(false, Ordering::SeqCst);
            return None;
        }
    };
    match rx.recv() {
        Ok(Some(thread)) => Some(Lock { thread, join: Some(join) }),
        _ => {
            ENGAGED.store(false, Ordering::SeqCst);
            let _ = join.join();
            None
        }
    }
}

/// True once F9 has unlocked the input (the run is about to stop).
pub fn freed() -> bool {
    FREED.load(Ordering::SeqCst)
}

/// Sets both hooks and serves them until told to quit. Sends its thread id once they're
/// set, or None if they couldn't be.
fn hook_thread(ready: mpsc::Sender<Option<u32>>) {
    // SAFETY: plain Win32 calls on this thread's own message queue and hooks; both hooks
    // are removed before the thread ends.
    unsafe {
        // Every input event waits for these hooks: answer them before anything else.
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let mut msg: MSG = std::mem::zeroed();
        // Makes this thread's message queue, so the quit message can reach it.
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        let module = GetModuleHandleW(std::ptr::null());
        let keys = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), module, 0);
        if keys.is_null() || mouse.is_null() {
            for h in [keys, mouse].into_iter().filter(|h| !h.is_null()) {
                UnhookWindowsHookEx(h);
            }
            let _ = ready.send(None);
            return;
        }
        let _ = ready.send(Some(GetCurrentThreadId()));
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(keys);
        UnhookWindowsHookEx(mouse);
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        ENGAGED.store(false, Ordering::SeqCst);
        // SAFETY: posts to the lock's own thread, which made its queue before sending its id.
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) };
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

#[cfg(test)]
mod tests {
    // Never engage the real lock in a test: it would lock the PC's mouse and keyboard.
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_LWIN, VK_SPACE};

    #[test]
    fn only_f9_gets_through_and_it_unlocks() {
        let mut held = Keys([0; 4]);
        assert_eq!(key_verdict(VK_SPACE as u32, false, &mut held), Verdict::Block);
        assert_eq!(key_verdict(VK_ESCAPE as u32, false, &mut held), Verdict::Block);
        assert_eq!(key_verdict(VK_LWIN as u32, false, &mut held), Verdict::Block);
        assert_eq!(key_verdict(VK_F9 as u32, false, &mut held), Verdict::Free);
        assert_eq!(key_verdict(VK_F9 as u32, true, &mut held), Verdict::Pass);
    }

    #[test]
    fn a_key_held_from_before_the_lock_can_be_let_go() {
        let mut held = Keys([0; 4]);
        // Pressed during the lock: its release is blocked too, once.
        assert_eq!(key_verdict(VK_SPACE as u32, false, &mut held), Verdict::Block);
        assert_eq!(key_verdict(VK_SPACE as u32, true, &mut held), Verdict::Block);
        // Pressed before the lock (never seen going down): its release gets through.
        assert_eq!(key_verdict(VK_SPACE as u32, true, &mut held), Verdict::Pass);
        assert_eq!(key_verdict(0xA5, true, &mut held), Verdict::Pass);
    }

    #[test]
    fn keys_set_holds_every_code() {
        let mut k = Keys([0; 4]);
        for vk in [0u32, 63, 64, 200, 255] {
            k.put(vk);
            assert!(k.take(vk));
            assert!(!k.take(vk));
        }
        assert_eq!(k, Keys([0; 4]));
    }
}
