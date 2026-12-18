//! Linux and other systems: development builds only. Typing works (X11), but the window in
//! front is unknown, so nothing is matched automatically.

use super::keyboard::Keyboard;
use crate::{Driver, FillError, Foreground, WindowRef};
use cleis_core::autofill::{Focus, Key};
use cleis_core::settings::TypingSpeed;
use std::time::Duration;

pub fn foreground() -> Option<Foreground> {
    None
}

pub fn browser_url(_: WindowRef) -> Option<String> {
    None
}

pub fn activate(_: WindowRef) -> Result<(), FillError> {
    Ok(())
}

pub fn accessibility_allowed() -> bool {
    true
}

pub fn request_accessibility() -> bool {
    true
}

pub fn wait_modifiers_released(_: Duration) {}

pub struct SystemDriver {
    kb: Keyboard,
}

impl SystemDriver {
    pub fn new(_: WindowRef) -> Result<Self, FillError> {
        Ok(Self {
            kb: Keyboard::new()?,
        })
    }
}

impl Driver for SystemDriver {
    fn still_target(&mut self) -> Result<bool, FillError> {
        Ok(true)
    }
    fn focus(&mut self) -> Focus {
        Focus::Unknown
    }
    fn set_value(&mut self, _: &str) -> bool {
        false
    }
    fn type_text(&mut self, v: &str, s: TypingSpeed) -> Result<(), FillError> {
        self.kb.type_text(v, s)
    }
    fn press(&mut self, k: Key) -> Result<(), FillError> {
        self.kb.press(k)
    }
    fn paste(&mut self, v: &str) -> Result<(), FillError> {
        self.kb.paste(v)
    }
    fn pause(&mut self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// Only the Mac needs to let a window go first.
pub fn retire_view(_: usize) {}

/// Nothing to mask: releasing a modifier opens no menu here.
pub fn mask_menu_key() {}

pub fn set_window_visible(_: WindowRef, _: bool) {}

pub fn set_open_at_login(_: bool, _: &std::path::Path, _: &[&str]) -> Result<(), String> {
    Ok(())
}

/// Opening Cleis (D-76): Windows only for now.
pub fn hello_biometric() -> bool {
    false
}

pub fn hello_available() -> bool {
    false
}

pub fn account_password_check(_caption: &str, _message: &str) -> Result<(), String> {
    Err("Not available here".into())
}

pub fn hello_sign(_name: &str, _challenge: &[u8]) -> Result<Vec<u8>, String> {
    Err("Windows Hello is not available on this system".into())
}

/// "Nothing": the key is kept as is; the application writes it to a file only its user reads.
pub fn protect(secret: &[u8]) -> Result<Vec<u8>, String> {
    Ok(secret.to_vec())
}

pub fn unprotect(stored: &[u8]) -> Result<Vec<u8>, String> {
    Ok(stored.to_vec())
}

/// Whether the system wants animations (always, here).
/// The program email links open with (Windows only for now: the Mac's Mail is the usual one).
pub fn mail_handler() -> Option<String> {
    None
}

pub fn animations_enabled() -> bool {
    true
}

/// The program in front (Quick Access's check on a Mac; here from the window in front).
pub fn front_program() -> Option<String> {
    foreground().map(|f| f.context.program)
}

/// D-177: not on this system; the caller copies the usual way.
pub fn copy_once(_: &str, _: Option<Duration>) -> Result<(), String> {
    Err("not on this system".into())
}

/// D-300: no Trash reached from here; the caller leaves the file in place.
pub fn recycle(_: &std::path::Path) -> Result<(), String> {
    Err("not on this system".into())
}
