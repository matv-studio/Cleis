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
                // 22/12/2026: made while someone types in Cleis: the keyboard stays there.
                .with_focused(false)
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

    /// The keyboard given back to Cleis' window (22/12/2026): a web view clicked keeps it, a
    /// click elsewhere in the window does not take it back by itself, and nothing could be
    /// written in Cleis any more, even once the page was gone.
    pub fn leave_keyboard(&self) {
        #[cfg(any(windows, target_os = "macos"))]
        let _ = self.view.focus_parent();
    }

    /// Only `part` of the page shows (logical pixels from the page's own top-left; `None`: all
    /// of it), 17/12/2026: a page partly scrolled out of its list keeps running, the part out
    /// of sight cut away instead of drawn over Cleis. `holes`, cut out of it too: the menus and
    /// other things of Cleis over the page (22/12/2026: a web view is always above the
    /// window's own drawing). Windows only ([`clips`]).
    #[allow(unused_variables)]
    pub fn clip(&self, part: Option<Place>, holes: &[Place]) {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::HWND;
            use windows::Win32::Graphics::Gdi::{
                CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, HRGN, RGN_DIFF,
                SetWindowRgn,
            };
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
                let rect = |p: Place| -> HRGN {
                    CreateRectRgn(
                        (p.x * k).floor() as i32,
                        (p.y * k).floor() as i32,
                        ((p.x + p.w) * k).ceil() as i32,
                        ((p.y + p.h) * k).ceil() as i32,
                    )
                };
                // With holes, a region is needed even for the whole page: larger than any.
                const WHOLE: Place = Place {
                    x: 0.,
                    y: 0.,
                    w: 30_000.,
                    h: 30_000.,
                };
                let region = match part {
                    None if holes.is_empty() => None,
                    p => Some(rect(p.unwrap_or(WHOLE))),
                };
                if let Some(r) = region {
                    for h in holes {
                        // The corners of Cleis' menus.
                        let round = (18. * k) as i32;
                        let hole = CreateRoundRectRgn(
                            (h.x * k).floor() as i32,
                            (h.y * k).floor() as i32,
                            ((h.x + h.w) * k).ceil() as i32 + 1,
                            ((h.y + h.h) * k).ceil() as i32 + 1,
                            round,
                            round,
                        );
                        CombineRgn(Some(r), Some(r), Some(hole), RGN_DIFF);
                        let _ = DeleteObject(hole.into());
                    }
                }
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

/// A picture of a page as the system draws it, styles and scripts included (22/12/2026: the
/// thumbnails): a web view of its own, out of the window's sight, gone when dropped. Made and
/// used from a task, as [`Page::new`].
pub struct Shot {
    #[cfg(any(windows, target_os = "macos"))]
    view: wry::WebView,
    loaded: std::rc::Rc<std::cell::Cell<bool>>,
    /// `None` until answered; then the PNG, or nothing when it could not be taken.
    picture: std::rc::Rc<std::cell::RefCell<Option<Option<Vec<u8>>>>>,
}

impl Shot {
    #[allow(unused_variables)]
    pub fn new(
        window: &impl HasWindowHandle,
        html: &str,
        dark: bool,
        (w, h): (f32, f32),
    ) -> Result<Shot, String> {
        if html.len() > MAX_HTML {
            return Err("too large".into());
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            let loaded = std::rc::Rc::new(std::cell::Cell::new(false));
            let first = std::cell::Cell::new(false);
            let done = loaded.clone();
            let bg = if dark {
                (25, 25, 25, 255)
            } else {
                (255, 255, 255, 255)
            };
            let view = wry::WebViewBuilder::new()
                .with_html(html)
                // Left of the window's content: drawn by the system, never seen.
                .with_bounds(rect(Place {
                    x: -w - 200.,
                    y: 0.,
                    w,
                    h,
                }))
                .with_devtools(false)
                .with_focused(false)
                // On Windows every web view of Cleis shares one browser, which refuses a view
                // with other settings (0x8007139F): the same as `Page`, muted below instead.
                .with_autoplay(cfg!(windows))
                .with_background_color(bg)
                // The page itself, and nowhere else.
                .with_navigation_handler(move |_| !first.replace(true))
                .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
                .with_on_page_load_handler(move |e, _| {
                    if matches!(e, wry::PageLoadEvent::Finished) {
                        done.set(true);
                    }
                })
                .build_as_child(window)
                .map_err(|e| e.to_string())?;
            #[cfg(windows)]
            {
                use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
                use windows::core::Interface;
                use wry::WebViewExtWindows;
                if let Ok(v) = view.webview().cast::<ICoreWebView2_8>() {
                    #[allow(unsafe_code)]
                    let _ = unsafe { v.SetIsMuted(true) };
                }
            }
            Ok(Shot {
                view,
                loaded,
                picture: Default::default(),
            })
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        Err("no web view here".into())
    }

    pub fn loaded(&self) -> bool {
        self.loaded.get()
    }

    /// Asks for the picture; [`Shot::picture`] has it once the system answered.
    pub fn take(&self) {
        #[cfg(windows)]
        self.take_windows();
        #[cfg(target_os = "macos")]
        self.take_mac();
    }

    pub fn picture(&self) -> Option<Option<Vec<u8>>> {
        self.picture.borrow().clone()
    }

    #[cfg(windows)]
    fn take_windows(&self) {
        use webview2_com::CapturePreviewCompletedHandler;
        use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
        use windows::Win32::System::Com::{STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
        use windows::Win32::UI::Shell::SHCreateMemStream;
        use wry::WebViewExtWindows;
        let out = self.picture.clone();
        // A stream in memory the web view writes to, read once it says it is done; both live
        // as long as the handler that holds them.
        #[allow(unsafe_code)]
        let asked = unsafe {
            SHCreateMemStream(None).is_some_and(|stream| {
                let read = stream.clone();
                let handler = CapturePreviewCompletedHandler::create(Box::new(move |r| {
                    let mut png = None;
                    let mut st = STATSTG::default();
                    if r.is_ok()
                        && read.Stat(&mut st, STATFLAG_NONAME).is_ok()
                        && st.cbSize > 0
                        && read.Seek(0, STREAM_SEEK_SET, None).is_ok()
                    {
                        let mut buf = vec![0u8; st.cbSize as usize];
                        let mut n = 0u32;
                        let ok = read
                            .Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n))
                            .is_ok();
                        if ok && n as usize == buf.len() {
                            png = Some(buf);
                        }
                    }
                    *out.borrow_mut() = Some(png);
                    Ok(())
                }));
                self.view
                    .webview()
                    .CapturePreview(
                        COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                        &stream,
                        &handler,
                    )
                    .is_ok()
            })
        };
        if !asked {
            *self.picture.borrow_mut() = Some(None);
        }
    }

    #[cfg(target_os = "macos")]
    fn take_mac(&self) {
        use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
        use objc2_foundation::{NSDictionary, NSError};
        use wry::WebViewExtMacOS;
        let out = self.picture.clone();
        let done = block2::RcBlock::new(move |img: *mut NSImage, _: *mut NSError| {
            // The picture is the system's, or null when it failed; read here, on the main
            // thread, before it goes.
            #[allow(unsafe_code)]
            let png = unsafe { img.as_ref() }
                .and_then(|i| i.TIFFRepresentation())
                .and_then(|t| NSBitmapImageRep::imageRepWithData(&t))
                .and_then(|r| {
                    #[allow(unsafe_code)]
                    unsafe {
                        r.representationUsingType_properties(
                            NSBitmapImageFileType::PNG,
                            &NSDictionary::new(),
                        )
                    }
                })
                .map(|d| d.to_vec());
            *out.borrow_mut() = Some(png);
        });
        #[allow(unsafe_code)]
        unsafe {
            self.view
                .webview()
                .takeSnapshotWithConfiguration_completionHandler(None, &done);
        }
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
