//! macOS: the app in front through AppKit (`NSWorkspace`), typing through `enigo`, which
//! requires the Accessibility permission (System Settings › Privacy & Security).
//!
//! Window titles, browser addresses and field kinds are read through Accessibility (`ax`), as
//! UI Automation does on Windows (28/11/2026).
#![allow(unsafe_code)]

#[path = "macos_ax.rs"]
mod ax;
#[path = "macos_clip.rs"]
mod clip;
pub use clip::copy_once;

use super::keyboard::Keyboard;
use crate::{Driver, FillError, Foreground, WindowRef};
use cleis_core::autofill::{Context, Focus, Key};
use cleis_core::settings::TypingSpeed;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
use std::time::{Duration, Instant};

fn front_pid() -> Option<i32> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.processIdentifier())
}

/// The bundle id of the app in front, without reading its window (cheap: polled).
pub fn front_program() -> Option<String> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.bundleIdentifier()?.to_string().to_ascii_lowercase())
}

pub fn foreground() -> Option<Foreground> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = app.processIdentifier();
    let program = app
        .bundleIdentifier()
        .map(|s| s.to_string())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let app_name = app
        .localizedName()
        .map(|s| s.to_string())
        .unwrap_or_default();
    // The window's own title, as on Windows (the app's name without the permission).
    let title = ax::window_title(pid).unwrap_or_else(|| app_name.clone());
    Some(Foreground {
        window: WindowRef(pid as u64),
        monitor: ax::window_display(pid).map(u64::from),
        context: Context {
            program,
            title,
            app_name,
            url: None,
        },
    })
}

pub fn browser_url(w: WindowRef) -> Option<String> {
    let pid = w.0 as i32;
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
    let program = app
        .bundleIdentifier()
        .map(|s| s.to_string())
        .unwrap_or_default()
        .to_ascii_lowercase();
    ax::browser_url(pid, &program)
}

pub fn activate(w: WindowRef) -> Result<(), FillError> {
    let pid = w.0 as i32;
    let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) else {
        return Err(FillError::WindowGone);
    };
    app.activateWithOptions(NSApplicationActivationOptions::empty());
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(800) {
        if front_pid() == Some(pid) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if front_pid() == Some(pid) {
        Ok(())
    } else {
        Err(FillError::CannotActivate)
    }
}

/// Whether the Accessibility permission is given and works (a stale grant after an update
/// says no, 28/11/2026).
pub fn accessibility_allowed() -> bool {
    ax::working()
}

/// The system's prompt that adds Cleis to Privacy & Security › Accessibility.
pub fn request_accessibility() -> bool {
    accessibility_allowed() || ax::prompt()
}

/// enigo types independently of the keys held on the physical keyboard on macOS.
pub fn wait_modifiers_released(_: Duration) {}

pub struct SystemDriver {
    pid: i32,
    kb: Keyboard,
    browser: bool,
    /// The last focus logged (D-126: each change, not each poll).
    seen: String,
    /// A Chromium browser's accessibility switched on for the fill, put back when dropped.
    _tree: Option<ax::OpenedTree>,
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}

/// Whether macOS's Secure Input is on (a password field somewhere has the keyboard).
fn secure_input() -> bool {
    // SAFETY: no arguments, reads a system flag.
    unsafe { IsSecureEventInputEnabled() }
}

impl SystemDriver {
    pub fn new(w: WindowRef) -> Result<Self, FillError> {
        let pid = w.0 as i32;
        let program = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .and_then(|a| a.bundleIdentifier())
            .map(|s| s.to_string().to_ascii_lowercase())
            .unwrap_or_default();
        let (browser, tree) = ax::prepare_browser(pid, &program);
        crate::log(&format!("mac: fill in {program} (browser {browser})"));
        Ok(Self {
            pid,
            kb: Keyboard::new()?,
            browser,
            seen: String::new(),
            _tree: tree,
        })
    }
}

impl Driver for SystemDriver {
    fn still_target(&mut self) -> Result<bool, FillError> {
        Ok(front_pid() == Some(self.pid))
    }
    fn focus(&mut self) -> Focus {
        let f = ax::focus_in(Some(self.pid));
        let d = format!("{f:?} ({})", ax::describe_focus(self.pid));
        if d != self.seen {
            crate::log(&format!("mac: focus {d}, secure input {}", secure_input()));
            self.seen = d;
        }
        f
    }
    fn in_browser(&self) -> bool {
        self.browser
    }
    fn focus_password_field(&mut self) -> Option<bool> {
        ax::focus_password_field(self.pid)
    }
    fn set_value(&mut self, _: &str) -> bool {
        false
    }
    fn type_text(&mut self, v: &str, s: TypingSpeed) -> Result<(), FillError> {
        // D-127: typed, password fields included (the log of 29/11 shows a password typed into
        // Brave's field with Secure Input on, and the user saw it arrive): D-125's paste is gone.
        crate::log(&format!(
            "mac: {} characters typed, secure input {}",
            v.chars().count(),
            secure_input()
        ));
        self.kb.type_text(v, s)
    }
    fn press(&mut self, k: Key) -> Result<(), FillError> {
        crate::log(&format!("mac: press {k:?}"));
        self.kb.press(k)
    }
    fn paste(&mut self, v: &str) -> Result<(), FillError> {
        self.kb.paste(v)
    }
    fn pause(&mut self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// Before a window is closed (28/11/2026): its keyboard focus is let go and it is hidden, so the
/// Touch Bar stops watching its views. Closed at once, the Touch Bar's watcher was removed from
/// a view already gone and AppKit ended the app (`_NSTouchBarFinderObservation`, MacBook Pro
/// with a Touch Bar). `view`: the window's `NSView`, from its raw handle.
pub fn retire_view(view: usize) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    let view = view as *mut AnyObject;
    if view.is_null() {
        return;
    }
    // SAFETY: `view` is the live NSView of a window still open (called before it closes), on
    // the main thread; `window`, `makeFirstResponder:` and `orderOut:` are plain NSWindow calls.
    unsafe {
        let window: *mut AnyObject = msg_send![view, window];
        if window.is_null() {
            return;
        }
        let none: *mut AnyObject = std::ptr::null_mut();
        let _: bool = msg_send![window, makeFirstResponder: none];
        let _: () = msg_send![window, orderOut: none];
    }
}

/// Nothing to mask: releasing a modifier opens no menu here.
pub fn mask_menu_key() {}

/// The app is hidden as a whole (`cx.hide()` in GPUI).
pub fn set_window_visible(_: WindowRef, _: bool) {}

const AGENT: &str = "studio.matv.cleis";

pub fn set_open_at_login(on: bool, exe: &std::path::Path, args: &[&str]) -> Result<(), String> {
    let home = std::env::var_os("HOME").ok_or("no home folder")?;
    let dir = std::path::Path::new(&home).join("Library/LaunchAgents");
    let file = dir.join(format!("{AGENT}.plist"));
    if !on {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let mut program = format!("<string>{}</string>", esc(&exe.to_string_lossy()));
    for a in args {
        program.push_str(&format!("<string>{}</string>", esc(a)));
    }
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\"><dict>\
<key>Label</key><string>{AGENT}</string>\
<key>ProgramArguments</key><array>{program}</array>\
<key>RunAtLoad</key><true/>\
</dict></plist>\n"
    );
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(&file, plist).map_err(|e| e.to_string())
}

// ---------- Touch ID (D-98) ----------
// As Windows Hello on Windows: LocalAuthentication asks the fingerprint (or this Mac's password),
// then a secret kept for `name` in the login Keychain gives, with the challenge, a key that is the
// same for the same challenge (HKDF in cleis-crypto). The Keychain is the safe here, as for
// "Nothing" (D-83); Touch ID decides when it is read.

/// Whether macOS can check who is there: Touch ID, or else this Mac's password (03/12/2026: a
/// Mac without Touch ID, or with it turned off, still opens through its keychain secret).
pub fn hello_available() -> bool {
    use objc2_local_authentication::{LAContext, LAPolicy};
    // SAFETY: a new context, asked a preflight check; nothing is shown.
    unsafe {
        let ctx = LAContext::new();
        ctx.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthentication)
            .is_ok()
    }
}

/// Whether Touch ID itself is set up (else macOS asks this Mac's password).
pub fn hello_biometric() -> bool {
    use objc2_local_authentication::{LAContext, LAPolicy};
    // SAFETY: as above.
    unsafe {
        let ctx = LAContext::new();
        ctx.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthenticationWithBiometrics)
            .is_ok()
    }
}

/// Touch ID's prompt; the Mac's password if the finger is not read. Blocks until it closes.
fn touch_id(reason: &str) -> Result<(), String> {
    use objc2_foundation::{NSError, NSString};
    use objc2_local_authentication::{LAContext, LAPolicy};
    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    let reply = block2::RcBlock::new(move |ok: objc2::runtime::Bool, _err: *mut NSError| {
        let _ = tx.send(ok.as_bool());
    });
    // SAFETY: the context lives until the reply came (we wait for it below); the block is
    // copied by LocalAuthentication and called once, on its own queue.
    let ctx = unsafe { LAContext::new() };
    unsafe {
        ctx.evaluatePolicy_localizedReason_reply(
            LAPolicy::DeviceOwnerAuthentication,
            &NSString::from_str(reason),
            &reply,
        );
    }
    match rx.recv() {
        Ok(true) => Ok(()),
        _ => Err("Canceled".into()),
    }
}

/// The key of `name` for `challenge`, after Touch ID (the secret made the first time).
/// macOS asks the Mac's password itself when Touch ID is off (`touch_id`).
pub fn account_password_check(_caption: &str, message: &str) -> Result<(), String> {
    touch_id(message)
}

pub fn hello_sign(name: &str, challenge: &[u8]) -> Result<Vec<u8>, String> {
    use security_framework::passwords::{
        PasswordOptions, generic_password, set_generic_password_options,
    };
    touch_id("open Cleis")?;
    let account = format!("touch-id:{name}");
    let secret: zeroize::Zeroizing<Vec<u8>> = match generic_password(
        PasswordOptions::new_generic_password(KEYCHAIN_SERVICE, &account),
    ) {
        Ok(v) => zeroize::Zeroizing::new(v),
        Err(e) if e.code() == ITEM_NOT_FOUND => {
            let fresh: [u8; 32] = seamline_crypto::random_bytes().map_err(|e| e.to_string())?;
            let mut o = PasswordOptions::new_generic_password(KEYCHAIN_SERVICE, &account);
            o.set_label("Cleis");
            o.set_description("Opens Cleis on this Mac with Touch ID");
            set_generic_password_options(&fresh, o).map_err(keychain_error)?;
            zeroize::Zeroizing::new(fresh.to_vec())
        }
        Err(e) => return Err(keychain_error(e)),
    };
    let secret: [u8; 32] = secret
        .as_slice()
        .try_into()
        .map_err(|_| "Keychain secret unreadable".to_string())?;
    let key = seamline_crypto::derive_device_key(&secret, challenge).map_err(|e| e.to_string())?;
    Ok(key.to_vec())
}

/// D-83: the login Keychain keeps one random key for this user; the secrets of "Nothing" and of
/// the PIN are sealed with it (as DPAPI does on Windows). The Keychain asks the user once if
/// another build of Cleis reads it; refused or locked, nothing opens and the master password is
/// asked.
const KEYCHAIN_SERVICE: &str = "studio.matv.cleis";
const KEYCHAIN_ACCOUNT: &str = "device-key";
/// `errSecItemNotFound`.
const ITEM_NOT_FOUND: i32 = -25300;

fn keychain_error(e: security_framework::base::Error) -> String {
    e.message()
        .unwrap_or_else(|| format!("Keychain error {}", e.code()))
}

/// The Keychain's key; made and kept the first time when `create`.
fn device_key(create: bool) -> Result<seamline_crypto::SymmetricKey, String> {
    use security_framework::passwords::{
        PasswordOptions, generic_password, set_generic_password_options,
    };
    // One at a time: two asking at once the first time would each make a key, the second one
    // replacing the first, and what the first had sealed would never open again (30/12/2026).
    static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    match generic_password(PasswordOptions::new_generic_password(
        KEYCHAIN_SERVICE,
        KEYCHAIN_ACCOUNT,
    )) {
        Ok(v) => {
            let v = zeroize::Zeroizing::new(v);
            seamline_crypto::SymmetricKey::from_slice(&v).map_err(|e| e.to_string())
        }
        Err(e) if e.code() == ITEM_NOT_FOUND && create => {
            let key = seamline_crypto::SymmetricKey::generate().map_err(|e| e.to_string())?;
            let mut o = PasswordOptions::new_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT);
            o.set_label("Cleis");
            o.set_description("Opens Cleis on this Mac without the master password");
            set_generic_password_options(key.as_bytes(), o).map_err(keychain_error)?;
            Ok(key)
        }
        Err(e) => Err(keychain_error(e)),
    }
}

pub fn protect(secret: &[u8]) -> Result<Vec<u8>, String> {
    crate::unlock::keychain_seal(&device_key(true)?, secret)
}

pub fn unprotect(stored: &[u8]) -> Result<Vec<u8>, String> {
    if !stored.starts_with(crate::unlock::KEYCHAIN_MAGIC) {
        // Written unsealed by an earlier version: read as is (sealed when next written).
        return Ok(stored.to_vec());
    }
    let key = device_key(false)?;
    crate::unlock::keychain_open(&key, stored).unwrap_or_else(|| Err("not sealed".into()))
}

/// Whether the system wants animations (macOS "Reduce motion": to read when the Mac app is built).
/// The program email links open with (Windows only for now: the Mac's Mail is the usual one).
/// The bundle of the app that opens email links (D-161): asked of Launch Services as Chromium
/// does (`URLForApplicationToOpenURL:`, then the bundle's identifier); `None` when no app does.
pub fn mail_handler() -> Option<String> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSBundle, NSString, NSURL};
    let url = NSURL::URLWithString(&NSString::from_str("mailto:someone@example.com"))?;
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&url)?;
    let bundle = NSBundle::bundleWithURL(&app)?;
    Some(bundle.bundleIdentifier()?.to_string())
}

pub fn animations_enabled() -> bool {
    true
}

/// D-300: to the Trash (`NSFileManager trashItemAtURL`).
pub fn recycle(path: &std::path::Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let p = NSString::from_str(&path.to_string_lossy());
    let url = NSURL::fileURLWithPath(&p);
    let fm = NSFileManager::defaultManager();
    fm.trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|e| e.localizedDescription().to_string())
}
