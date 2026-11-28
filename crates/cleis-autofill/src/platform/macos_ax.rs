//! macOS Accessibility (AXUIElement), as UI Automation on Windows (28/11/2026): the title of
//! the window in front, the address of a browser's page, what kind of field has the keyboard,
//! and giving the keyboard to a page's password field. Everything here needs the Accessibility
//! permission; without it each function answers "unknown" and filling types as before.
//!
//! The functions are bounded (messaging timeout, number of elements visited, time) so a slow or
//! hung app never blocks a fill for long.
#![allow(unsafe_code)]

use cleis_core::autofill::Focus;
use core_foundation::array::CFArray;
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation::url::CFURL;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::time::{Duration, Instant};

type AXUIElementRef = *const c_void;
type AXError = i32;

const AX_SUCCESS: AXError = 0;
/// `kAXErrorNoValue`: the attribute exists but has no value now.
const AX_NO_VALUE: AXError = -25212;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateSystemWide() -> AXUIElementRef;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> AXError;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, seconds: f32) -> AXError;
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
}

/// A retained accessibility element.
struct Elem(CFType);

impl Elem {
    /// Takes ownership of an element returned by a `Create` / `Copy` function.
    fn created(r: AXUIElementRef) -> Option<Self> {
        // SAFETY: `r` comes from a Create/Copy call: we own one reference.
        (!r.is_null()).then(|| Self(unsafe { CFType::wrap_under_create_rule(r as CFTypeRef) }))
    }

    fn system_wide() -> Option<Self> {
        // SAFETY: no arguments; returns a new reference.
        let e = Self::created(unsafe { AXUIElementCreateSystemWide() })?;
        e.timeout(0.25);
        Some(e)
    }

    fn app(pid: i32) -> Option<Self> {
        // SAFETY: any pid is accepted; returns a new reference.
        let e = Self::created(unsafe { AXUIElementCreateApplication(pid) })?;
        e.timeout(0.25);
        Some(e)
    }

    fn ptr(&self) -> AXUIElementRef {
        self.0.as_CFTypeRef() as AXUIElementRef
    }

    fn timeout(&self, seconds: f32) {
        // SAFETY: a valid element.
        unsafe { AXUIElementSetMessagingTimeout(self.ptr(), seconds) };
    }

    /// The attribute's value and the error code.
    fn raw(&self, name: &str) -> (AXError, Option<CFType>) {
        let key = CFString::new(name);
        let mut out: CFTypeRef = std::ptr::null();
        // SAFETY: valid element and key; `out` receives a Copy'd reference we then own.
        let err = unsafe {
            AXUIElementCopyAttributeValue(self.ptr(), key.as_concrete_TypeRef(), &mut out)
        };
        let v = (err == AX_SUCCESS && !out.is_null())
            // SAFETY: Copy rule, one reference is ours.
            .then(|| unsafe { CFType::wrap_under_create_rule(out) });
        (err, v)
    }

    fn attr(&self, name: &str) -> Option<CFType> {
        self.raw(name).1
    }

    fn string(&self, name: &str) -> Option<String> {
        self.attr(name)?
            .downcast::<CFString>()
            .map(|s| s.to_string())
    }

    fn element(&self, name: &str) -> Option<Elem> {
        let v = self.attr(name)?;
        // An element is not one of Core Foundation's own types: kept as is.
        Some(Elem(v))
    }

    fn children(&self) -> Vec<Elem> {
        let Some(v) = self.attr("AXChildren") else {
            return vec![];
        };
        let Some(arr) = v.downcast::<CFArray>() else {
            return vec![];
        };
        arr.iter()
            .filter(|p| !p.is_null())
            // SAFETY: the array keeps its items alive; each one is retained for us here.
            .map(|p| Elem(unsafe { CFType::wrap_under_get_rule(*p as CFTypeRef) }))
            .collect()
    }

    fn set_bool(&self, name: &str, on: bool) -> bool {
        let key = CFString::new(name);
        let v = if on {
            CFBoolean::true_value()
        } else {
            CFBoolean::false_value()
        };
        // SAFETY: valid element, key and value.
        unsafe {
            AXUIElementSetAttributeValue(self.ptr(), key.as_concrete_TypeRef(), v.as_CFTypeRef())
                == AX_SUCCESS
        }
    }

    fn role(&self) -> String {
        self.string("AXRole").unwrap_or_default()
    }

    fn subrole(&self) -> String {
        self.string("AXSubrole").unwrap_or_default()
    }
}

/// Whether the permission is given and really works: a stale grant (an update of an ad hoc
/// signed app keeps the switch on in System Settings but no longer works) says no.
pub fn working() -> bool {
    // SAFETY: no arguments.
    if !unsafe { AXIsProcessTrusted() } {
        return false;
    }
    let Some(sys) = Elem::system_wide() else {
        return false;
    };
    let (err, _) = sys.raw("AXFocusedApplication");
    // A missing or stale grant answers `kAXErrorAPIDisabled` (or nothing at all).
    matches!(err, AX_SUCCESS | AX_NO_VALUE)
}

/// The system's prompt that adds Cleis to Privacy & Security › Accessibility.
pub fn prompt() -> bool {
    // SAFETY: the key is a constant of the framework.
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
    // SAFETY: a valid dictionary.
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef() as *const c_void) }
}

/// The title of `pid`'s window in front.
pub fn window_title(pid: i32) -> Option<String> {
    Elem::app(pid)?
        .element("AXFocusedWindow")?
        .string("AXTitle")
        .filter(|t| !t.is_empty())
}

/// Chromium browsers build their web pages' tree only when asked (their own flag).
const CHROMIUM: [&str; 6] = [
    "com.google.chrome",
    "com.microsoft.edgemac",
    "com.brave.browser",
    "com.vivaldi.vivaldi",
    "company.thebrowser.browser",
    "com.operasoftware.opera",
];

/// Makes a Chromium browser's web pages readable (their fields, links, buttons) before a fill:
/// without it the focused element is only "the page" and a link cannot be told from a field.
/// Returns whether `program` is a browser.
pub fn prepare_browser(pid: i32, program: &str) -> bool {
    if CHROMIUM.contains(&program) {
        if let Some(app) = Elem::app(pid) {
            app.set_bool("AXManualAccessibility", true);
        }
        // The tree is built a moment after (first fill in that browser).
        std::thread::sleep(Duration::from_millis(150));
        return true;
    }
    matches!(
        program,
        "com.apple.safari" | "org.mozilla.firefox" | "com.apple.safaritechnologypreview"
    )
}

/// The address of the page shown by browser `pid` (bundle id `program`): the web area's own
/// address, or else the address bar's text.
pub fn browser_url(pid: i32, program: &str) -> Option<String> {
    let app = Elem::app(pid)?;
    let chromium = CHROMIUM.contains(&program);
    if chromium {
        app.set_bool("AXManualAccessibility", true);
    }
    // A Chromium browser builds its page's tree a moment after being asked (first time).
    let tries = if chromium { 3 } else { 1 };
    for i in 0..tries {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
        if let Some(u) = page_url(&app) {
            return Some(u);
        }
    }
    None
}

fn page_url(app: &Elem) -> Option<String> {
    let win = app.element("AXFocusedWindow")?;
    let mut bar: Option<String> = None;
    let found = walk(&win, 4000, Duration::from_millis(600), |e| {
        let role = e.role();
        if role == "AXWebArea" {
            if let Some(u) = e.attr("AXURL").and_then(|v| v.downcast::<CFURL>()) {
                let s = u.get_string().to_string();
                if !s.is_empty() && !s.starts_with("about:") {
                    return Some(s);
                }
            }
        } else if bar.is_none() && matches!(role.as_str(), "AXTextField" | "AXComboBox") {
            let id = format!(
                "{} {}",
                e.string("AXIdentifier").unwrap_or_default(),
                e.string("AXDescription").unwrap_or_default()
            )
            .to_lowercase();
            if id.contains("address") || id.contains("adresse") || id.contains("url") {
                bar = e.string("AXValue").filter(|v| !v.trim().is_empty());
            }
        }
        None
    });
    found.or(bar)
}

/// Breadth first through `root`'s tree, at most `max` elements and `time`; stops at the first
/// element `f` answers for.
fn walk<T>(
    root: &Elem,
    max: usize,
    time: Duration,
    mut f: impl FnMut(&Elem) -> Option<T>,
) -> Option<T> {
    let start = Instant::now();
    let mut queue: VecDeque<Elem> = root.children().into();
    let mut seen = 0;
    while let Some(e) = queue.pop_front() {
        if let Some(v) = f(&e) {
            return Some(v);
        }
        seen += 1;
        if seen >= max || start.elapsed() > time {
            break;
        }
        queue.extend(e.children());
    }
    None
}

/// What kind of field has the keyboard (in `pid` when given, else wherever it is).
pub fn focus_in(pid: Option<i32>) -> Focus {
    let e = pid
        .and_then(Elem::app)
        .and_then(|a| a.element("AXFocusedUIElement"))
        .or_else(|| Elem::system_wide().and_then(|s| s.element("AXFocusedUIElement")));
    let Some(e) = e else {
        return Focus::Unknown;
    };
    let (role, sub) = (e.role(), e.subrole());
    if sub == "AXSecureTextField" || role == "AXSecureTextField" {
        return Focus::Password;
    }
    match role.as_str() {
        "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField" => {
            match e.string("AXValue") {
                Some(v) if v.is_empty() => Focus::EmptyText,
                Some(_) => Focus::Text,
                // A field whose text cannot be read: still a field.
                None => Focus::EmptyText,
            }
        }
        "AXButton" | "AXLink" | "AXMenuItem" | "AXMenu" | "AXMenuBar" | "AXCheckBox"
        | "AXRadioButton" | "AXPopUpButton" | "AXTab" | "AXList" | "AXOutline" | "AXRow"
        | "AXSlider" | "AXScrollBar" | "AXToolbar" => Focus::Other,
        _ => Focus::Unknown,
    }
}

/// Gives the keyboard to the visible password field of `pid`'s window in front: `Some(true)`
/// done, `Some(false)` it shows none, `None` the window cannot be searched.
pub fn focus_password_field(pid: i32) -> Option<bool> {
    let win = Elem::app(pid)?.element("AXFocusedWindow")?;
    let field = walk(&win, 4000, Duration::from_millis(600), |e| {
        let secure = e.subrole() == "AXSecureTextField" || e.role() == "AXSecureTextField";
        let enabled = e
            .attr("AXEnabled")
            .and_then(|v| v.downcast::<CFBoolean>())
            .is_none_or(bool::from);
        (secure && enabled).then(|| Elem(e.0.clone()))
    });
    let Some(field) = field else {
        return Some(false);
    };
    if !field.set_bool("AXFocused", true) {
        return Some(false);
    }
    for _ in 0..10 {
        if focus_in(Some(pid)) == Focus::Password {
            return Some(true);
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Some(false)
}
