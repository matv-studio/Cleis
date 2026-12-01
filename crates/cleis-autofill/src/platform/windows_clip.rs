//! D-177: text given to the first paste only (Windows). The clipboard is set with delayed
//! rendering: Windows asks this window for the text when an app pastes it (`WM_RENDERFORMAT`);
//! the text is handed over, then the clipboard is emptied a moment later. Formats are added so
//! that the clipboard history and the cloud clipboard leave it out.
//!
//! References: Microsoft, "Clipboard Operations › Delayed Rendering"; Raymond Chen, "What is
//! the proper handling of WM_RENDERFORMAT and WM_RENDERALLFORMATS?" (The Old New Thing).

use std::cell::RefCell;
use std::sync::mpsc;
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardOwner, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE,
    KillTimer, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SetTimer, TranslateMessage,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_DESTROY, WM_DESTROYCLIPBOARD, WM_RENDERALLFORMATS,
    WM_RENDERFORMAT, WM_TIMER, WNDCLASSW,
};
use windows::core::w;

/// After the paste, the text stays this long (the app finishes reading it), then goes.
const AFTER_PASTE: Duration = Duration::from_millis(800);
const TIMER_PASTED: usize = 1;
const TIMER_LIFE: usize = 2;

thread_local! {
    /// The text waiting for its paste (UTF-16, ending with 0), on the window's own thread.
    static TEXT: RefCell<Option<Vec<u16>>> = const { RefCell::new(None) };
}

pub fn copy_once(text: &str, keep: Option<Duration>) -> Result<(), String> {
    let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("cleis-clipboard-once".into())
        .spawn(move || run(text, keep, tx))
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|_| "the clipboard did not answer".to_string())?
}

/// The window's thread: sets the clipboard, then answers Windows until the text is gone.
fn run(text: Vec<u16>, keep: Option<Duration>, tx: mpsc::Sender<Result<(), String>>) {
    // SAFETY: plain Win32 calls on this thread's own message-only window; the handles used are
    // the ones these calls return.
    unsafe {
        let module = match GetModuleHandleW(None) {
            Ok(m) => m,
            Err(e) => {
                let _ = tx.send(Err(e.to_string()));
                return;
            }
        };
        let class = w!("CleisClipboardOnce");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module.into(),
            lpszClassName: class,
            ..Default::default()
        };
        // Registered again by a later copy: that one fails harmlessly, the class stays.
        RegisterClassW(&wc);
        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!(""),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(module.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                let _ = tx.send(Err(e.to_string()));
                return;
            }
        };
        TEXT.with(|t| *t.borrow_mut() = Some(text));
        if let Err(e) = offer(hwnd) {
            wipe();
            let _ = DestroyWindow(hwnd);
            let _ = tx.send(Err(e));
            return;
        }
        if let Some(k) = keep {
            SetTimer(
                Some(hwnd),
                TIMER_LIFE,
                k.as_millis().min(u32::MAX as u128) as u32,
                None,
            );
        }
        let _ = tx.send(Ok(()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        wipe();
    }
}

/// The clipboard opened by `hwnd` (another app may hold it a moment).
unsafe fn open(hwnd: HWND) -> bool {
    for _ in 0..20 {
        // SAFETY: OpenClipboard with this thread's window.
        if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    false
}

/// A small block of memory for the clipboard holding `bytes`.
unsafe fn global(bytes: &[u8]) -> Option<HANDLE> {
    // SAFETY: a moveable block of the right size, locked while written, then given to the
    // clipboard (which owns it from SetClipboardData on).
    unsafe {
        let h: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).ok()?;
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(h);
        Some(HANDLE(h.0))
    }
}

/// The clipboard emptied, the text promised (no data yet), the history formats set.
unsafe fn offer(hwnd: HWND) -> Result<(), String> {
    // SAFETY: the clipboard is opened by this window and closed before returning.
    unsafe {
        if !open(hwnd) {
            return Err("the clipboard is busy".into());
        }
        let r = (|| {
            EmptyClipboard().map_err(|e| e.to_string())?;
            // Delayed rendering: no data, Windows asks at the paste. SetClipboardData returns
            // no handle then, whatever happens.
            let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), None);
            for (name, data) in [
                (
                    w!("ExcludeClipboardContentFromMonitorProcessing"),
                    &[0u8][..],
                ),
                (w!("CanIncludeInClipboardHistory"), &0u32.to_le_bytes()[..]),
                (w!("CanUploadToCloudClipboard"), &0u32.to_le_bytes()[..]),
            ] {
                let f = RegisterClipboardFormatW(name);
                if f != 0
                    && let Some(h) = global(data)
                {
                    let _ = SetClipboardData(f, Some(h));
                }
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        r
    }
}

fn wipe() {
    TEXT.with(|t| {
        if let Some(v) = t.borrow_mut().as_mut() {
            v.iter_mut().for_each(|c| *c = 0);
        }
        *t.borrow_mut() = None;
    });
}

/// The clipboard emptied if it is still this window's text, then the window closed.
unsafe fn clear_and_close(hwnd: HWND) {
    // SAFETY: the clipboard opened by this window, emptied only while it owns it.
    unsafe {
        if open(hwnd) {
            if GetClipboardOwner().is_ok_and(|o| o == hwnd) {
                let _ = EmptyClipboard();
            }
            let _ = CloseClipboard();
        }
        wipe();
        let _ = DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: the window procedure of this thread's window; the calls are those Windows allows
    // while rendering (no OpenClipboard in WM_RENDERFORMAT).
    unsafe {
        match msg {
            WM_RENDERFORMAT if wparam.0 == usize::from(CF_UNICODETEXT.0) => {
                let bytes: Option<Vec<u8>> = TEXT.with(|t| {
                    t.borrow()
                        .as_ref()
                        .map(|v| v.iter().flat_map(|c| c.to_le_bytes()).collect())
                });
                if let Some(mut bytes) = bytes {
                    if let Some(h) = global(&bytes) {
                        let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(h));
                    }
                    bytes.iter_mut().for_each(|b| *b = 0);
                    wipe();
                    SetTimer(
                        Some(hwnd),
                        TIMER_PASTED,
                        AFTER_PASTE.as_millis() as u32,
                        None,
                    );
                }
                LRESULT(0)
            }
            // Cleis closes: the text goes with it rather than staying behind.
            WM_RENDERALLFORMATS => LRESULT(0),
            WM_TIMER if wparam.0 == TIMER_PASTED || wparam.0 == TIMER_LIFE => {
                let _ = KillTimer(Some(hwnd), wparam.0);
                clear_and_close(hwnd);
                LRESULT(0)
            }
            // Something else was copied: nothing left to give or to clear.
            WM_DESTROYCLIPBOARD => {
                wipe();
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
