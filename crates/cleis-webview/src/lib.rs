//! A web page shown as it is, styles and scripts included, by the system's own web view
//! (WebView2 on Windows, WKWebView on macOS) placed over a part of a window of Cleis
//! (07/12/2026: the Library's HTML preview; the user's choice over Cleis' own rendering).
//!
//! The page is given as text (never a file path): it has no access to the computer's files,
//! no bridge to Cleis, no developer tools. A link followed, or a new window asked for, is handed
//! to `open_out` (the system's browser) and stays out of the web view.
//! Elsewhere (Linux: the tests and the CI) [`supported`] is false and nothing is made.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// A window's handle kept as plain data, to make a page outside the window's drawing (see
/// [`Page::new`]). Read from the window by [`Parent::of`].
#[derive(Clone, Copy, Debug)]
pub struct Parent(RawWindowHandle);

impl Parent {
    /// The handle of `window`, or `None` when it has none.
    pub fn of(window: &impl HasWindowHandle) -> Option<Parent> {
        window.window_handle().ok().map(|h| Parent(h.as_raw()))
    }
}

impl HasWindowHandle for Parent {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        // The one unsafe line of this crate (D-219): the handle was read from a live window
        // of Cleis by `Parent::of` and is used at once, on the same thread, while that
        // window is open (the viewer that asks for the page is in it).
        #[allow(unsafe_code)]
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(self.0) })
    }
}

/// Where the page sits in its window, in logical pixels from the top-left of the window's
/// content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Whether a page can show only a part of itself ([`Page::clip`]); elsewhere a page partly out
/// of sight is hidden.
pub fn clips() -> bool {
    cfg!(windows)
}

/// Whether this system has a web view Cleis can use.
pub fn supported() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

/// A web page over a part of a window; dropped, it goes away.
pub struct Page {
    #[cfg(any(windows, target_os = "macos"))]
    view: wry::WebView,
}

/// Page text larger than this is not given to the web view (WebView2 refuses a string page over
/// about 2 MB); the caller keeps its own rendering.
pub const MAX_HTML: usize = 1_500_000;

impl Page {
    /// The page made over `window` at `place`; `open_out` receives the links it follows.
    ///
    /// Never from inside the window's drawing: on Windows, WebView2 waits for its controller
    /// by pumping the thread's messages, so the window would be drawn again from inside its own
    /// drawing (Cleis stopped at once, 07/12/2026). Call it from a task, with a [`Parent`].
    #[allow(unused_variables)]
    pub fn new(
        window: &impl HasWindowHandle,
        html: &str,
        place: Place,
        dark: bool,
        open_out: impl Fn(String) + Clone + 'static,
    ) -> Result<Page, String> {
        if html.len() > MAX_HTML {
            return Err("too large".into());
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            use std::cell::Cell;
            use std::rc::Rc;
            // The page itself is the first navigation; any later one leaves for the browser.
            let loaded = Rc::new(Cell::new(false));
            let out = open_out.clone();
            let bg = if dark {
                (25, 25, 25, 255)
            } else {
                (255, 255, 255, 255)
            };
            let view = wry::WebViewBuilder::new()
                .with_html(html)
                .with_bounds(rect(place))
                .with_devtools(false)
                .with_background_color(bg)
                .with_navigation_handler(move |url: String| {
                    if !loaded.get() {
                        loaded.set(true);
                        return true;
                    }
                    let web = url.starts_with("http://") || url.starts_with("https://");
                    if web || url.starts_with("mailto:") {
                        out(url);
                    }
                    false
                })
                .with_new_window_req_handler(move |url: String, _| {
                    if url.starts_with("http://") || url.starts_with("https://") {
                        open_out(url);
                    }
                    wry::NewWindowResponse::Deny
                })
                .build_as_child(window)
                .map_err(|e| e.to_string())?;
            Ok(Page { view })
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        Err("no web view here".into())
    }

    /// Moved or resized with the part of the window it covers.
    #[allow(unused_variables)]
    pub fn place(&self, place: Place) {
        #[cfg(any(windows, target_os = "macos"))]
        let _ = self.view.set_bounds(rect(place));
    }

    /// Only `part` of the page shows (logical pixels from the page's own top-left; `None`: all
    /// of it), 17/12/2026: a page partly scrolled out of its list keeps running, the part out
    /// of sight cut away instead of drawn over Cleis. Windows only ([`clips`]).
    #[allow(unused_variables)]
    pub fn clip(&self, part: Option<Place>) {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::HWND;
            use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
            use windows::Win32::UI::HiDpi::GetDpiForWindow;
            use wry::WebViewExtWindows;
            let controller = self.view.controller();
            let mut hwnd = HWND::default();
            // The web view's own window (wry makes one per page, a child of Cleis' window):
            // given a region, Windows draws and clicks only inside it. The region belongs to
            // the window once set (never freed here).
            #[allow(unsafe_code)]
            unsafe {
                if controller.ParentWindow(&mut hwnd).is_err() || hwnd.is_invalid() {
                    return;
                }
                let k = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
                let region = part.map(|p| {
                    CreateRectRgn(
                        (p.x * k).floor() as i32,
                        (p.y * k).floor() as i32,
                        ((p.x + p.w) * k).ceil() as i32,
                        ((p.y + p.h) * k).ceil() as i32,
                    )
                });
                SetWindowRgn(hwnd, region, true);
            }
        }
    }

    /// Hidden while something of Cleis is drawn over it (a menu, a dialog): a web view is
    /// always above the window's own drawing.
    #[allow(unused_variables)]
    pub fn show(&self, on: bool) {
        #[cfg(any(windows, target_os = "macos"))]
        let _ = self.view.set_visible(on);
    }
}

/// A link of a page opened in the system's browser (http, https, mailto only).
pub fn open_in_browser(url: String) {
    let ok =
        url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:");
    if ok {
        #[cfg(windows)]
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn();
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(&url).spawn();
    }
}

#[cfg(any(windows, target_os = "macos"))]
fn rect(p: Place) -> wry::Rect {
    use wry::dpi::{LogicalPosition, LogicalSize};
    wry::Rect {
        position: LogicalPosition::new(p.x as f64, p.y as f64).into(),
        size: LogicalSize::new(p.w.max(1.) as f64, p.h.max(1.) as f64).into(),
    }
}
