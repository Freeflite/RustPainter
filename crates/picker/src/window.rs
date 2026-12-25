// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! The fullscreen window: class registration, creation, message loop and window procedure.
//!
//! The window procedure only translates messages into [`Event`]s for the session; all Win32
//! calls that can send messages back to us run outside the session borrow.

use std::io;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::{bail, Result};
use image::RgbImage;
use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, VK_BACK, VK_ESCAPE, VK_R, VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::draw::wide;
use crate::session::{self, Damage, Session};
use crate::state::{Event, Key};
use crate::{Marker, Outcome, Rect, Step};

/// `wParam` flag of mouse messages: the left button is down.
const MK_LBUTTON: WPARAM = 0x0001;

/// Runs the whole picker on the calling thread; see [`crate::pick_regions`].
pub fn run(shot: &RgbImage, steps: &[Step], review: &dyn Fn(&[Rect]) -> Vec<Marker>) -> Result<Outcome> {
    // SAFETY: plain call; failure (awareness already set) is deliberately ignored.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    // Drop order matters: the window goes before the session's GDI objects.
    let _session = session::install(Session::new(shot, steps)?)?;
    let window = Window::open(i32::try_from(shot.width())?, i32::try_from(shot.height())?)?;
    message_loop(window.hwnd, review)
}

/// A registered class plus its window; destroys and unregisters both on drop.
struct Window {
    hinst: HINSTANCE,
    class: Vec<u16>,
    registered: bool,
    hwnd: HWND,
}

impl Window {
    fn open(w: i32, h: i32) -> Result<Window> {
        // A fresh class name per call keeps repeated or concurrent calls independent.
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("RustPainterPicker{}", NEXT.fetch_add(1, Ordering::Relaxed));
        // SAFETY: null asks for the current module, which always exists.
        let hinst = unsafe { GetModuleHandleW(null()) };
        let mut win = Window { hinst, class: wide(&name), registered: false, hwnd: null_mut() };
        // SAFETY: the class name and title outlive the calls that read them; failures are
        // checked, and `win` undoes whatever succeeded when dropped.
        unsafe {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(wndproc),
                hInstance: hinst,
                hCursor: LoadCursorW(null_mut(), IDC_CROSS),
                lpszClassName: win.class.as_ptr(),
                ..Default::default()
            };
            if RegisterClassExW(&class) == 0 {
                bail!("RegisterClassExW failed: {}", io::Error::last_os_error());
            }
            win.registered = true;
            let title = wide("RustPainter setup");
            let style = WS_POPUP | WS_VISIBLE;
            win.hwnd = CreateWindowExW(
                WS_EX_TOPMOST,
                win.class.as_ptr(),
                title.as_ptr(),
                style,
                0,
                0,
                w,
                h,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if win.hwnd.is_null() {
                bail!("CreateWindowExW failed: {}", io::Error::last_os_error());
            }
            // May be refused by focus-stealing rules; a first click then activates us.
            SetForegroundWindow(win.hwnd);
        }
        Ok(win)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: handles came from `open` and are released once.
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
            }
            if self.registered {
                UnregisterClassW(self.class.as_ptr(), self.hinst);
            }
        }
    }
}

/// Pumps messages until the session has an outcome, fetching markers when review starts.
fn message_loop(hwnd: HWND, review: &dyn Fn(&[Rect]) -> Vec<Marker>) -> Result<Outcome> {
    let mut msg = MSG::default();
    loop {
        if let Some(outcome) = session::with(Session::take_outcome).flatten() {
            return Ok(outcome);
        }
        // Call back into user code without holding the session borrow.
        if let Some(boxes) = session::with(|s| s.wants_markers()).flatten() {
            let markers = review(&boxes);
            session::with(|s| s.set_markers(markers));
            // SAFETY: `hwnd` is alive until `Window` drops after this loop.
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        // SAFETY: `msg` is a valid out-pointer.
        match unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) } {
            0 => {
                // Someone asked the thread to quit: pass it on to the caller's loop.
                // SAFETY: plain call.
                unsafe { PostQuitMessage(msg.wParam as i32) };
                return Ok(Outcome::Cancelled);
            }
            -1 => bail!("GetMessageW failed: {}", io::Error::last_os_error()),
            // SAFETY: `msg` was just filled in by GetMessageW.
            _ => unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            },
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32);
    match msg {
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            send(hwnd, Event::Down(x, y));
        }
        WM_LBUTTONDBLCLK => {
            SetCapture(hwnd);
            send(hwnd, Event::DoubleClick(x, y));
        }
        // A move with the button up ends a drag whose release we missed (e.g. lost capture).
        WM_MOUSEMOVE if wp & MK_LBUTTON != 0 => send(hwnd, Event::Move(x, y)),
        WM_MOUSEMOVE => send(hwnd, Event::Up(x, y)),
        WM_LBUTTONUP => {
            ReleaseCapture();
            send(hwnd, Event::Up(x, y));
        }
        // Bit 30 set = auto-repeat of a held key; act on the first press only.
        WM_KEYDOWN if lp & (1 << 30) == 0 => {
            if let Some(key) = key(wp) {
                send(hwnd, Event::Key(key));
            }
        }
        WM_CLOSE => send(hwnd, Event::Key(Key::Escape)),
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
            return 1;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(hwnd),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

fn key(vk: WPARAM) -> Option<Key> {
    match vk as u16 {
        VK_RETURN => Some(Key::Enter),
        VK_ESCAPE => Some(Key::Escape),
        VK_BACK => Some(Key::Backspace),
        VK_R => Some(Key::R),
        _ => None,
    }
}

/// Feeds one event to the session, then invalidates and wakes the loop as needed.
fn send(hwnd: HWND, event: Event) {
    let Some((damage, done)) = session::with(|s| (s.handle(event), s.finished())) else {
        return;
    };
    // SAFETY: `hwnd` is our live window (we are inside its window procedure).
    unsafe {
        match damage {
            Damage::None => {}
            Damage::Full => _ = InvalidateRect(hwnd, null(), 0),
            Damage::Area(r) => _ = InvalidateRect(hwnd, &r, 0),
        }
        if done {
            // The outcome may come from a sent message (e.g. WM_CLOSE): make GetMessageW return.
            PostMessageW(hwnd, WM_NULL, 0, 0);
        }
    }
}

/// Repaints the invalid area; BeginPaint runs before the session borrow (it may send messages).
fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: `hwnd` is our live window; `ps` is a valid out-pointer.
    unsafe {
        let hdc = BeginPaint(hwnd, &mut ps);
        if !hdc.is_null() {
            session::with(|s| s.paint(hdc, &ps.rcPaint));
        }
        EndPaint(hwnd, &ps);
    }
}
