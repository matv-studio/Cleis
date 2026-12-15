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
/// `kAXErrorAPIDisabled`: Accessibility is not allowed for this process (or the grant is stale).
const AX_API_DISABLED: AXError = -25211;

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
    fn AXUIElementCopyParameterizedAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        parameter: CFTypeRef,
        value: *mut CFTypeRef,
    ) -> AXError;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, seconds: f32) -> AXError;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> bool;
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
        match self.attr("AXChildren") {
            Some(v) => elements(v),
            None => vec![],
        }
    }

    /// A parameterized attribute (a search predicate), its value.
    fn param(&self, name: &str, arg: &CFType) -> Option<CFType> {
        let key = CFString::new(name);
        let mut out: CFTypeRef = std::ptr::null();
        // SAFETY: valid element, key and parameter; `out` receives a Copy'd reference.
        let err = unsafe {
            AXUIElementCopyParameterizedAttributeValue(
                self.ptr(),
                key.as_concrete_TypeRef(),
                arg.as_CFTypeRef(),
                &mut out,
            )
        };
        // SAFETY: Copy rule, one reference is ours.
        (err == AX_SUCCESS && !out.is_null())
            .then(|| unsafe { CFType::wrap_under_create_rule(out) })
    }

    /// Shown with a size (a field kept off the page for the browser's own filling is not).
    fn has_size(&self) -> bool {
        let Some(v) = self.attr("AXSize") else {
            return true;
        };
        let mut size = [0f64; 2];
        // SAFETY: `kAXValueCGSizeType` (2) writes a CGSize (two doubles) into `size`.
        let ok = unsafe { AXValueGetValue(v.as_CFTypeRef(), 2, size.as_mut_ptr() as *mut c_void) };
        !ok || (size[0] > 2.0 && size[1] > 2.0)
    }

    fn parent(&self) -> Option<Elem> {
        self.element("AXParent")
    }
}

/// The elements of an AX array value.
fn elements(v: CFType) -> Vec<Elem> {
    let Some(arr) = v.downcast::<CFArray>() else {
        return vec![];
    };
    arr.iter()
        .filter(|p| !p.is_null())
        // SAFETY: the array keeps its items alive; each one is retained for us here.
        .map(|p| Elem(unsafe { CFType::wrap_under_get_rule(*p as CFTypeRef) }))
        .collect()
}

impl Elem {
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
    // A missing or stale grant answers `kAXErrorAPIDisabled`. Any other answer (03/12/2026:
    // `kAXErrorCannotComplete` comes now and then while the app in front is busy) is a grant
    // that works: refusing it made a fresh grant look missing.
    err != AX_API_DISABLED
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

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGGetDisplaysWithPoint(
        point: CGPoint,
        max_displays: u32,
        displays: *mut u32,
        matching: *mut u32,
    ) -> i32;
}

/// The screen (`CGDirectDisplayID`, GPUI's display id on a Mac) under the middle of `pid`'s
/// window in front (15/12/2026): Quick Access opens there, as on Windows, not where Cleis is.
/// Accessibility gives the window's place in the same global coordinates as Core Graphics.
pub fn window_display(pid: i32) -> Option<u32> {
    let win = Elem::app(pid)?.element("AXFocusedWindow")?;
    let mut at = [0f64; 2];
    let mut size = [0f64; 2];
    let pos = win.attr("AXPosition")?;
    let len = win.attr("AXSize")?;
    // SAFETY: `kAXValueCGPointType` (1) and `kAXValueCGSizeType` (2) write two doubles each.
    let ok = unsafe {
        AXValueGetValue(pos.as_CFTypeRef(), 1, at.as_mut_ptr() as *mut c_void)
            && AXValueGetValue(len.as_CFTypeRef(), 2, size.as_mut_ptr() as *mut c_void)
    };
    if !ok {
        return None;
    }
    let middle = CGPoint {
        x: at[0] + size[0] / 2.0,
        y: at[1] + size[1] / 2.0,
    };
    let mut id = 0u32;
    let mut count = 0u32;
    // SAFETY: room for one display id and its count.
    let err = unsafe { CGGetDisplaysWithPoint(middle, 1, &mut id, &mut count) };
    (err == 0 && count == 1).then_some(id)
}

/// Chromium browsers build their web pages' tree only when asked.
const CHROMIUM: [&str; 6] = [
    "com.google.chrome",
    "com.microsoft.edgemac",
    "com.brave.browser",
    "com.vivaldi.vivaldi",
    "company.thebrowser.browser",
    "com.operasoftware.opera",
];

/// Kept for the fill (the tree stays on afterwards: see [`open_tree`]).
pub struct OpenedTree;

/// D-127: asks a Chromium browser for its accessibility tree. Chromium (Chrome, Brave,
/// Edge…) builds it when a screen reader sets `AXEnhancedUserInterface` on the application;
/// `AXManualAccessibility` is Electron's own flag, which Brave ignored (D-117 used it alone: no
/// focused element, no page). Both are set. Not waited for here (the page shows its focused
/// element only once the keyboard moves; the password step waits for the page, see
/// `settled_focus`), and left on: put back after each fill, Brave dropped its tree and the next
/// fill waited about two seconds for it again (log of 29/11/2026).
pub fn open_tree(pid: i32) -> Option<OpenedTree> {
    let app = Elem::app(pid)?;
    let before = app
        .attr("AXEnhancedUserInterface")
        .and_then(|v| v.downcast::<CFBoolean>())
        .map(bool::from);
    if before == Some(true) {
        return Some(OpenedTree);
    }
    let manual = app.set_bool("AXManualAccessibility", true);
    let enhanced = app.set_bool("AXEnhancedUserInterface", true);
    // The set calls report a failure even when Brave builds its tree.
    crate::log(&format!(
        "mac: tree asked (manual {manual}, enhanced {enhanced}, was {before:?})"
    ));
    Some(OpenedTree)
}

/// Makes a browser's web pages readable before a fill. Returns whether `program` is a browser,
/// and for a Chromium one what to put back afterwards.
pub fn prepare_browser(pid: i32, program: &str) -> (bool, Option<OpenedTree>) {
    if CHROMIUM.contains(&program) {
        return (true, open_tree(pid));
    }
    let browser = matches!(
        program,
        "com.apple.safari" | "org.mozilla.firefox" | "com.apple.safaritechnologypreview"
    );
    (browser, None)
}

/// The address of the page shown by browser `pid` (bundle id `program`): the web area's own
/// address, or else the address bar's text.
pub fn browser_url(pid: i32, program: &str) -> Option<String> {
    let app = Elem::app(pid)?;
    let _tree = CHROMIUM
        .contains(&program)
        .then(|| open_tree(pid))
        .flatten();
    page_url(&app)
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

/// The focused element of `pid` as the log shows it (D-126): role, subrole, whether its value
/// reads, never the value.
pub fn describe_focus(pid: i32) -> String {
    let Some(app) = Elem::app(pid) else {
        return "no app element".into();
    };
    let (err, v) = app.raw("AXFocusedUIElement");
    let Some(e) = v.map(Elem) else {
        return format!("no focused element (AX error {err})");
    };
    format!(
        "role={} subrole={} value={}",
        e.role(),
        e.subrole(),
        if e.attr("AXValue").is_some() {
            "readable"
        } else {
            "none"
        }
    )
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

/// The web page shown in `win`: up from the focused element when it is inside the page (one
/// call per level), else searched from the window (the browser's own bars come first).
fn web_area(app: &Elem, win: &Elem) -> Option<Elem> {
    let mut e = app.element("AXFocusedUIElement");
    for _ in 0..64 {
        let Some(cur) = e else { break };
        if cur.role() == "AXWebArea" {
            return Some(cur);
        }
        e = cur.parent();
    }
    walk(win, 3000, Duration::from_millis(900), |e| {
        (e.role() == "AXWebArea").then(|| Elem(e.0.clone()))
    })
}

/// A password field one can type in: secure, enabled, shown with a size.
fn usable_password(e: &Elem) -> bool {
    let secure = e.subrole() == "AXSecureTextField" || e.role() == "AXSecureTextField";
    secure
        && e.attr("AXEnabled")
            .and_then(|v| v.downcast::<CFBoolean>())
            .is_none_or(bool::from)
        && e.has_size()
}

/// The page's text fields in one call (the search VoiceOver uses; Chromium, Safari and Firefox
/// answer it), or `None` when the browser does not.
fn text_fields(area: &Elem) -> Option<Vec<Elem>> {
    use core_foundation::number::CFNumber;
    let key = |k: &str| CFString::new(k).as_CFType();
    let pred = CFDictionary::from_CFType_pairs(&[
        (key("AXSearchKey"), key("AXTextFieldSearchKey")),
        (key("AXDirection"), key("AXDirectionNext")),
        (key("AXResultsLimit"), CFNumber::from(-1i32).as_CFType()),
        (
            key("AXImmediateDescendantsOnly"),
            CFBoolean::false_value().as_CFType(),
        ),
    ]);
    area.param("AXUIElementsForSearchPredicate", &pred.as_CFType())
        .map(elements)
}

/// Gives the keyboard to the visible password field of `pid`'s window in front: `Some(true)`
/// done, `Some(false)` it shows none, `None` the window cannot be searched.
///
/// 28/11/2026: in a browser the page's fields are found with one search call, else walked from
/// the page itself (the whole window was walked before, and a large page ran out of time
/// before reaching its form: the password was then left for a second press).
pub fn focus_password_field(pid: i32) -> Option<bool> {
    let app = Elem::app(pid)?;
    let win = app.element("AXFocusedWindow")?;
    let area = web_area(&app, &win);
    crate::log(&format!(
        "mac: password search, web area {}",
        area.is_some()
    ));
    let field = match area.as_ref() {
        Some(a) => match text_fields(a) {
            Some(all) => {
                crate::log(&format!("mac: {} text fields in the page", all.len()));
                all.into_iter().find(usable_password)
            }
            None => walk(a, 20_000, Duration::from_millis(2500), |e| {
                usable_password(e).then(|| Elem(e.0.clone()))
            }),
        },
        None => walk(&win, 6000, Duration::from_millis(1500), |e| {
            usable_password(e).then(|| Elem(e.0.clone()))
        }),
    };
    let Some(field) = field else {
        crate::log("mac: no usable password field");
        return Some(false);
    };
    if !field.set_bool("AXFocused", true) {
        crate::log("mac: the password field refused the focus");
        return Some(false);
    }
    for _ in 0..15 {
        if focus_in(Some(pid)) == Focus::Password {
            return Some(true);
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    crate::log(&format!(
        "mac: focus set, but reads {}",
        describe_focus(pid)
    ));
    Some(false)
}
