// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! A small always-on-top status panel over the game. It never takes the focus and clicks
//! go straight through it, so it can't get in the way of the strokes. One at a time.

pub use crate::overlay_draw::{render, size, Look};
use std::sync::{mpsc, Mutex};
use std::thread::JoinHandle;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How see-through the panel is (255 = solid).
const ALPHA: u8 = 232;
/// How often it puts itself back on top, in ms.
const RAISE_MS: u32 = 1000;

static LOOK: Mutex<Option<Look>> = Mutex::new(None);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// The panel on screen; dropping it closes it.
pub struct Overlay {
    hwnd: usize,
    join: Option<JoinHandle<()>>,
}

impl Overlay {
    /// Shows the panel with its top-left corner at (x, y). None if Windows refused.
    pub fn open(x: i32, y: i32, look: Look) -> Option<Overlay> {
        *LOOK.lock().unwrap() = Some(look);
        let (w, h) = size();
        let (tx, rx) = mpsc::channel();
        let join = std::thread::Builder::new().name("overlay".into()).spawn(move || window_thread(x, y, w as i32, h as i32, tx)).ok()?;
        match rx.recv() {
            Ok(Some(hwnd)) => Some(Overlay { hwnd, join: Some(join) }),
            _ => {
                let _ = join.join();
                None
            }
        }
    }

    /// Changes what it says (redrawn only if it changed).
    pub fn set(&self, look: Look) {
        let mut shown = LOOK.lock().unwrap();
        if shown.as_ref() != Some(&look) {
            *shown = Some(look);
            // SAFETY: the window lives until this Overlay is dropped.
            unsafe { InvalidateRect(self.hwnd as HWND, std::ptr::null(), 0) };
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: the window lives until its thread ends, which this waits for.
        unsafe { PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0) };
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Makes the window and runs it until it's closed. Sends its handle, or None.
fn window_thread(x: i32, y: i32, w: i32, h: i32, ready: mpsc::Sender<Option<usize>>) {
    let class = wide("RustPainterOverlay");
    let title = wide("RustPainter status");
    // SAFETY: plain Win32 calls; the strings outlive the calls that use them.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: module,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class.as_ptr(),
        };
        // Fails harmlessly when an earlier panel registered it.
        RegisterClassW(&wc);
        // On top, no taskbar button, never activated, see-through and click-through.
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let hwnd = CreateWindowExW(ex, class.as_ptr(), title.as_ptr(), WS_POPUP, x, y, w, h, std::ptr::null_mut(), std::ptr::null_mut(), module, std::ptr::null());
        if hwnd.is_null() {
            let _ = ready.send(None);
            return;
        }
        SetLayeredWindowAttributes(hwnd, 0, ALPHA, LWA_ALPHA);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, 1, RAISE_MS, None);
        let _ = ready.send(Some(hwnd as usize));
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY (whole fn): called by Windows on the window's own thread with its handle.
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut r);
            let look = LOOK.lock().map(|l| l.clone()).unwrap_or(None);
            if let (false, Some(look)) = (dc.is_null(), look) {
                crate::overlay_draw::paint(dc, r.right, r.bottom, &look);
            }
            EndPaint(hwnd, &ps);
            0
        }
        // Painting covers it all.
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_TIMER => {
            // Stay above the game if it raised itself.
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
