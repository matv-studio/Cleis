//! The app's Java on Android (D-295, `packaging/android/java`): fingerprint, keystore, pictures,
//! the phone's contacts, autofill and caller-names settings, the lists kept for the widget,
//! the caller names and the reminders. Each feature asks `Java::call(method, texts)`; on the
//! computer's window of the app nothing answers (`None`), and the tests give their own
//! (`MobileApp::java`).

use std::sync::Arc;

pub trait Java: Send + Sync {
    /// The activity's method `name` with text arguments; `None`: no answer (or no Android).
    fn call(&self, name: &str, args: &[&str]) -> Option<String>;
}

pub type JavaRef = Arc<dyn Java>;

/// The phone's own Java (nothing on a computer).
pub struct Platform;

impl Java for Platform {
    #[cfg(target_os = "android")]
    fn call(&self, name: &str, args: &[&str]) -> Option<String> {
        cleis_android::android::bridge::call(name, args)
    }
    #[cfg(not(target_os = "android"))]
    fn call(&self, _name: &str, _args: &[&str]) -> Option<String> {
        None
    }
}

pub fn platform() -> JavaRef {
    Arc::new(Platform)
}

pub fn b64(b: &[u8]) -> String {
    data_encoding::BASE64.encode(b)
}

pub fn unb64(s: &str) -> Option<Vec<u8>> {
    data_encoding::BASE64.decode(s.as_bytes()).ok()
}

/// Sealed by the phone's keystore (a key that never leaves it), or `None` where there is none.
pub fn ks_seal(java: &dyn Java, plain: &[u8]) -> Option<String> {
    java.call("ksSeal", &[&b64(plain)])
}

pub fn ks_open(java: &dyn Java, sealed: &str) -> Option<Vec<u8>> {
    java.call("ksOpen", &[sealed]).and_then(|p| unb64(&p))
}
