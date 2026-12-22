//! What only a real system shows (22/12/2026), run by hand on a PC:
//! `cargo run -p cleis-webview --example check`. A window out of sight, a page in it: the
//! picture of a page has its colours, a part covered by Cleis is cut out of the page's window,
//! and the keyboard comes back to Cleis.

#[cfg(not(windows))]
fn main() {
    println!("Windows only");
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn main() {
    use cleis_webview::{Page, Parent, Place, Shot};
    use raw_window_handle::{RawWindowHandle, Win32WindowHandle, WindowHandle};
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, GetWindowRgn, PtInRegion};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    fn pump(ms: u64, until: impl Fn() -> bool) -> bool {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            if until() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        until()
    }

    let (hwnd, parent) = unsafe {
        let inst = GetModuleHandleW(None).unwrap();
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: w!("CleisWebCheck"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("CleisWebCheck"),
            w!("Cleis web check"),
            WS_POPUP | WS_VISIBLE,
            -4000,
            0,
            900,
            700,
            None,
            None,
            Some(inst.into()),
            None,
        )
        .unwrap();
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(
            std::num::NonZeroIsize::new(hwnd.0 as isize).unwrap(),
        ));
        let parent = Parent::of(&WindowHandle::borrow_raw(raw)).unwrap();
        (hwnd, parent)
    };

    // The picture of a page: its styles and its scripts.
    let html = "<html><body style='margin:0;background:#102030'><div id=a></div><script>\
        document.getElementById('a').style.cssText='width:640px;height:720px;background:#e04020'\
        </script></body></html>";
    let shot = Shot::new(&parent, html, true, (1280., 720.)).expect("a web view");
    println!("loaded: {}", pump(10_000, || shot.loaded()));
    pump(700, || false);
    shot.take();
    println!("answered: {}", pump(5_000, || shot.picture().is_some()));
    let png = shot.picture().flatten().expect("a picture");
    std::fs::write("shot.png", &png).unwrap();
    println!("picture: {} bytes (shot.png)", png.len());

    // A page with a menu over its corner: the menu's place is not the page's any more.
    let place = Place {
        x: 100.,
        y: 100.,
        w: 600.,
        h: 400.,
    };
    let page = Page::new(&parent, "<input autofocus>", place, true, |_| {}).expect("a page");
    println!("a page beside a picture being taken: true");
    drop(shot);
    pump(1_500, || false);
    let inside = |x: i32, y: i32| unsafe {
        let child = GetWindow(hwnd, GW_CHILD).unwrap();
        let r = CreateRectRgn(0, 0, 0, 0);
        GetWindowRgn(child, r);
        PtInRegion(r, x, y).as_bool()
    };
    page.clip(
        None,
        &[Place {
            x: -50.,
            y: -50.,
            w: 200.,
            h: 200.,
        }],
    );
    println!(
        "menu cut out: {}, the rest kept: {}",
        !inside(60, 60),
        inside(400, 300)
    );
    // The keyboard: Cleis has it, the page made did not take it, and gives it back.
    unsafe {
        let _ = SetFocus(Some(hwnd));
        println!("Cleis has the keyboard: {}", GetFocus() == hwnd);
        let child = GetWindow(hwnd, GW_CHILD).unwrap();
        let _ = SetFocus(Some(child));
        println!("taken by the page: {}", GetFocus() != hwnd);
        page.leave_keyboard();
        println!("given back: {}", GetFocus() == hwnd);
    }
}
