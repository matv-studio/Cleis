//! Calls between the Rust library and the app's Java (D-295, `packaging/android/java`).
//!
//! Rust → Java: `call("bioState", &[])` runs a public method of the activity
//! (`app.matv.cleis.CleisActivity`, a `NativeActivity`) that takes and gives text; `None` for a
//! null answer or a failure (the method missing in an older package, an exception).
//!
//! Java → Rust: `Native.call(String)` (`app.matv.cleis.Native`) reaches
//! `Java_app_matv_cleis_Native_call` here, which hands the request to `cleis_native_call`, the
//! function the app defines (`cleis-mobile/src/native_calls.rs`); that path runs without the
//! app's window, from the autofill and the widget. Texts cross as UTF-16 (`GetStringChars`,
//! `NewString`), so no character is changed on the way. Written for Cleis.

use std::ffi::{CString, c_void};

use super::clipboard::{Jni, Obj};
use super::jni_entry::activity_as_ptr;

/// The activity's method `name(String…)` returning a `String`.
pub fn call(name: &str, args: &[&str]) -> Option<String> {
    let j = Jni::get()?;
    let activity = activity_as_ptr();
    if activity.is_null() {
        return None;
    }
    let sig = format!(
        "({})Ljava/lang/String;",
        "Ljava/lang/String;".repeat(args.len())
    );
    let (name_c, sig_c) = (CString::new(name).ok()?, CString::new(sig).ok()?);
    let strings: Vec<Obj> = args.iter().map(|a| new_string(&j, a)).collect();
    if strings.iter().any(|s| s.is_null()) {
        for s in strings {
            j.drop_ref(s);
        }
        return None;
    }
    let values: Vec<i64> = strings.iter().map(|s| *s as i64).collect();
    let out = j.call_obj(activity, &name_c, &sig_c, &values);
    for s in strings {
        j.drop_ref(s);
    }
    let text = read_string(&j, out);
    j.drop_ref(out);
    text
}

fn new_string(j: &Jni, text: &str) -> Obj {
    let units: Vec<u16> = text.encode_utf16().collect();
    let s = unsafe {
        // NewString (JNINativeInterface 163).
        let new: unsafe extern "C" fn(Obj, *const u16, i32) -> Obj = j.f(163);
        new(j.env, units.as_ptr(), units.len() as i32)
    };
    if j.failed() { std::ptr::null_mut() } else { s }
}

fn read_string(j: &Jni, s: Obj) -> Option<String> {
    if s.is_null() {
        return None;
    }
    unsafe {
        // GetStringLength 164, GetStringChars 165, ReleaseStringChars 166.
        let len: unsafe extern "C" fn(Obj, Obj) -> i32 = j.f(164);
        let get: unsafe extern "C" fn(Obj, Obj, *mut u8) -> *const u16 = j.f(165);
        let release: unsafe extern "C" fn(Obj, Obj, *const u16) = j.f(166);
        let n = len(j.env, s).max(0) as usize;
        let chars = get(j.env, s, std::ptr::null_mut());
        if chars.is_null() {
            j.failed();
            return None;
        }
        let out = String::from_utf16_lossy(std::slice::from_raw_parts(chars, n));
        release(j.env, s, chars);
        Some(out)
    }
}

unsafe extern "Rust" {
    /// Defined by the app (`cleis-mobile`): a request of the Java screens, answered as JSON.
    safe fn cleis_native_call(request: &str) -> String;
}

/// `app.matv.cleis.Native.call(String)`: JNI's entry, on the Java caller's thread.
#[unsafe(no_mangle)]
pub extern "C" fn Java_app_matv_cleis_Native_call(
    env: *mut c_void,
    _class: *mut c_void,
    request: *mut c_void,
) -> *mut c_void {
    if env.is_null() {
        return std::ptr::null_mut();
    }
    let table = unsafe { *(env as *const *const *const c_void) };
    let j = Jni::from_env(env, table);
    let req = read_string(&j, request).unwrap_or_default();
    let answer = std::panic::catch_unwind(|| cleis_native_call(&req))
        .unwrap_or_else(|_| r#"{"error":"Cleis stopped"}"#.to_owned());
    new_string(&j, &answer)
}
