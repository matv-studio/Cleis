//! The system clipboard (`android.content.ClipboardManager`) through JNI, for GPUI's
//! `write_to_clipboard` / `read_from_clipboard` (D-282). Written for Cleis; gpui-mobile kept the
//! text in the process only.
//!
//! A copy is marked sensitive (`android.content.extra.IS_SENSITIVE`, API 33+): Android then
//! shows no preview of it. An empty text clears the clipboard (`clearPrimaryClip`, API 28+).
//! Since Android 10 an app in the background reads nothing back (`None`).

use std::ffi::{CStr, c_void};

use super::jni_entry::{activity_as_ptr, java_vm, jni_fns};

pub(crate) type Obj = *mut c_void;

/// The few JNI functions used here, taken from the `JNIEnv` function table by index
/// (`JNINativeInterface`, jni.h).
pub(crate) struct Jni {
    pub(crate) env: Obj,
    table: *const *const c_void,
}

impl Jni {
    /// The current thread's environment (attached on the way if needed).
    pub(crate) fn get() -> Option<Self> {
        let vm = java_vm();
        if vm.is_null() {
            return None;
        }
        let env = unsafe { jni_fns::get_env_from_vm(vm) };
        if env.is_null() {
            return None;
        }
        let table = unsafe { *(env as *const *const *const c_void) };
        Some(Self { env, table })
    }

    /// The environment JNI handed to a native method.
    pub(crate) fn from_env(env: Obj, table: *const *const c_void) -> Self {
        Self { env, table }
    }

    pub(crate) unsafe fn f<T: Copy>(&self, index: usize) -> T {
        unsafe { std::mem::transmute_copy(&*self.table.add(index)) }
    }

    /// Clears a pending Java exception; true when there was one.
    pub(crate) fn failed(&self) -> bool {
        unsafe {
            let check: unsafe extern "C" fn(Obj) -> u8 = self.f(228);
            if check(self.env) != 0 {
                let clear: unsafe extern "C" fn(Obj) = self.f(17);
                clear(self.env);
                return true;
            }
        }
        false
    }

    pub(crate) fn drop_ref(&self, obj: Obj) {
        if !obj.is_null() {
            unsafe {
                let delete: unsafe extern "C" fn(Obj, Obj) = self.f(23);
                delete(self.env, obj);
            }
        }
    }

    pub(crate) fn class(&self, name: &CStr) -> Obj {
        let c = unsafe {
            let find: unsafe extern "C" fn(Obj, *const i8) -> Obj = self.f(6);
            find(self.env, name.as_ptr() as *const i8)
        };
        if self.failed() {
            std::ptr::null_mut()
        } else {
            c
        }
    }

    pub(crate) fn class_of(&self, obj: Obj) -> Obj {
        unsafe {
            let get: unsafe extern "C" fn(Obj, Obj) -> Obj = self.f(31);
            get(self.env, obj)
        }
    }

    pub(crate) fn method(&self, cls: Obj, name: &CStr, sig: &CStr) -> Obj {
        let m = unsafe {
            let get: unsafe extern "C" fn(Obj, Obj, *const i8, *const i8) -> Obj = self.f(33);
            get(
                self.env,
                cls,
                name.as_ptr() as *const i8,
                sig.as_ptr() as *const i8,
            )
        };
        if self.failed() {
            std::ptr::null_mut()
        } else {
            m
        }
    }

    pub(crate) fn static_method(&self, cls: Obj, name: &CStr, sig: &CStr) -> Obj {
        let m = unsafe {
            let get: unsafe extern "C" fn(Obj, Obj, *const i8, *const i8) -> Obj = self.f(113);
            get(
                self.env,
                cls,
                name.as_ptr() as *const i8,
                sig.as_ptr() as *const i8,
            )
        };
        if self.failed() {
            std::ptr::null_mut()
        } else {
            m
        }
    }

    /// `obj.name(args)` returning an object (null on failure).
    pub(crate) fn call_obj(&self, obj: Obj, name: &CStr, sig: &CStr, args: &[i64]) -> Obj {
        let cls = self.class_of(obj);
        let m = self.method(cls, name, sig);
        self.drop_ref(cls);
        if m.is_null() {
            return std::ptr::null_mut();
        }
        let out = unsafe {
            let call: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) -> Obj = self.f(36);
            call(self.env, obj, m, args.as_ptr())
        };
        if self.failed() {
            std::ptr::null_mut()
        } else {
            out
        }
    }

    /// `obj.name(args)` returning nothing; false on failure.
    pub(crate) fn call_void(&self, obj: Obj, name: &CStr, sig: &CStr, args: &[i64]) -> bool {
        let cls = self.class_of(obj);
        let m = self.method(cls, name, sig);
        self.drop_ref(cls);
        if m.is_null() {
            return false;
        }
        unsafe {
            let call: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) = self.f(63);
            call(self.env, obj, m, args.as_ptr());
        }
        !self.failed()
    }

    /// `obj.name(args)` returning a boolean; false on failure.
    pub(crate) fn call_bool(&self, obj: Obj, name: &CStr, sig: &CStr, args: &[i64]) -> bool {
        let cls = self.class_of(obj);
        let m = self.method(cls, name, sig);
        self.drop_ref(cls);
        if m.is_null() {
            return false;
        }
        let out = unsafe {
            // CallBooleanMethodA (JNINativeInterface 39).
            let call: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) -> u8 = self.f(39);
            call(self.env, obj, m, args.as_ptr())
        };
        !self.failed() && out != 0
    }

    /// `obj.name(args)` returning an int; `None` on failure.
    pub(crate) fn call_int(&self, obj: Obj, name: &CStr, sig: &CStr, args: &[i64]) -> Option<i32> {
        let cls = self.class_of(obj);
        let m = self.method(cls, name, sig);
        self.drop_ref(cls);
        if m.is_null() {
            return None;
        }
        let out = unsafe {
            // CallIntMethodA (JNINativeInterface 51).
            let call: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) -> i32 = self.f(51);
            call(self.env, obj, m, args.as_ptr())
        };
        (!self.failed()).then_some(out)
    }

    /// A `String[]` of the texts (null on failure).
    pub(crate) fn string_array(&self, texts: &[&str]) -> Obj {
        let cls = self.class(c"java/lang/String");
        if cls.is_null() {
            return std::ptr::null_mut();
        }
        let arr = unsafe {
            // NewObjectArray (JNINativeInterface 172).
            let new: unsafe extern "C" fn(Obj, i32, Obj, Obj) -> Obj = self.f(172);
            new(self.env, texts.len() as i32, cls, std::ptr::null_mut())
        };
        self.drop_ref(cls);
        if self.failed() || arr.is_null() {
            return std::ptr::null_mut();
        }
        for (i, t) in texts.iter().enumerate() {
            let s = self.string(t);
            unsafe {
                // SetObjectArrayElement (JNINativeInterface 174).
                let set: unsafe extern "C" fn(Obj, Obj, i32, Obj) = self.f(174);
                set(self.env, arr, i as i32, s);
            }
            self.drop_ref(s);
            if self.failed() {
                self.drop_ref(arr);
                return std::ptr::null_mut();
            }
        }
        arr
    }

    pub(crate) fn string(&self, text: &str) -> Obj {
        // Modified UTF-8 differs from UTF-8 only for NUL and characters past the BMP; a NUL
        // ends the text here, which is fine for what a clipboard carries from Cleis.
        let mut bytes: Vec<u8> = text.bytes().take_while(|b| *b != 0).collect();
        bytes.push(0);
        let s = unsafe {
            let new: unsafe extern "C" fn(Obj, *const i8) -> Obj = self.f(167);
            new(self.env, bytes.as_ptr() as *const i8)
        };
        if self.failed() {
            std::ptr::null_mut()
        } else {
            s
        }
    }

    pub(crate) fn rust_string(&self, s: Obj) -> Option<String> {
        if s.is_null() {
            return None;
        }
        unsafe {
            let get: unsafe extern "C" fn(Obj, Obj, *mut u8) -> *const i8 = self.f(169);
            let release: unsafe extern "C" fn(Obj, Obj, *const i8) = self.f(170);
            let chars = get(self.env, s, std::ptr::null_mut());
            if chars.is_null() {
                self.failed();
                return None;
            }
            let out = CStr::from_ptr(chars as *const std::ffi::c_char)
                .to_string_lossy()
                .into_owned();
            release(self.env, s, chars);
            Some(out)
        }
    }

    /// The activity's `ClipboardManager`.
    fn clipboard(&self) -> Obj {
        let activity = activity_as_ptr();
        if activity.is_null() {
            return std::ptr::null_mut();
        }
        let name = self.string("clipboard");
        let cm = self.call_obj(
            activity,
            c"getSystemService",
            c"(Ljava/lang/String;)Ljava/lang/Object;",
            &[name as i64],
        );
        self.drop_ref(name);
        cm
    }
}

/// Puts `text` on the system clipboard, marked sensitive; an empty text clears it.
pub fn write(text: &str) -> bool {
    let Some(j) = Jni::get() else { return false };
    let cm = j.clipboard();
    if cm.is_null() {
        return false;
    }
    if text.is_empty() {
        let ok = j.call_void(cm, c"clearPrimaryClip", c"()V", &[]);
        j.drop_ref(cm);
        return ok;
    }
    let clip_data = j.class(c"android/content/ClipData");
    let new_plain = j.static_method(
        clip_data,
        c"newPlainText",
        c"(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
    );
    let label = j.string("Cleis");
    let value = j.string(text);
    let clip = if new_plain.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe {
            let call: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) -> Obj = j.f(116);
            let c = call(
                j.env,
                clip_data,
                new_plain,
                [label as i64, value as i64].as_ptr(),
            );
            if j.failed() { std::ptr::null_mut() } else { c }
        }
    };
    j.drop_ref(label);
    j.drop_ref(value);
    j.drop_ref(clip_data);
    if clip.is_null() {
        j.drop_ref(cm);
        return false;
    }
    mark_sensitive(&j, clip);
    let ok = j.call_void(
        cm,
        c"setPrimaryClip",
        c"(Landroid/content/ClipData;)V",
        &[clip as i64],
    );
    j.drop_ref(clip);
    j.drop_ref(cm);
    ok
}

/// `clip.getDescription().setExtras(bundle with IS_SENSITIVE = true)`; nothing below API 33
/// (the extra is then ignored, or the calls fail quietly).
fn mark_sensitive(j: &Jni, clip: Obj) {
    let desc = j.call_obj(
        clip,
        c"getDescription",
        c"()Landroid/content/ClipDescription;",
        &[],
    );
    if desc.is_null() {
        return;
    }
    let bundle_cls = j.class(c"android/os/PersistableBundle");
    if bundle_cls.is_null() {
        j.drop_ref(desc);
        return;
    }
    let ctor = j.method(bundle_cls, c"<init>", c"()V");
    let bundle = if ctor.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe {
            let new: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) -> Obj = j.f(30);
            let b = new(j.env, bundle_cls, ctor, std::ptr::null());
            if j.failed() { std::ptr::null_mut() } else { b }
        }
    };
    j.drop_ref(bundle_cls);
    if !bundle.is_null() {
        let key = j.string("android.content.extra.IS_SENSITIVE");
        if j.call_void(
            bundle,
            c"putBoolean",
            c"(Ljava/lang/String;Z)V",
            &[key as i64, 1],
        ) {
            j.call_void(
                desc,
                c"setExtras",
                c"(Landroid/os/PersistableBundle;)V",
                &[bundle as i64],
            );
        }
        j.drop_ref(key);
        j.drop_ref(bundle);
    }
    j.drop_ref(desc);
}

/// The clipboard's text, when this app may read it (in front).
pub fn read() -> Option<String> {
    let j = Jni::get()?;
    let cm = j.clipboard();
    if cm.is_null() {
        return None;
    }
    let clip = j.call_obj(cm, c"getPrimaryClip", c"()Landroid/content/ClipData;", &[]);
    j.drop_ref(cm);
    if clip.is_null() {
        return None;
    }
    let item = j.call_obj(
        clip,
        c"getItemAt",
        c"(I)Landroid/content/ClipData$Item;",
        &[0],
    );
    j.drop_ref(clip);
    if item.is_null() {
        return None;
    }
    let seq = j.call_obj(item, c"getText", c"()Ljava/lang/CharSequence;", &[]);
    j.drop_ref(item);
    if seq.is_null() {
        return None;
    }
    let s = j.call_obj(seq, c"toString", c"()Ljava/lang/String;", &[]);
    j.drop_ref(seq);
    let out = j.rust_string(s);
    j.drop_ref(s);
    out
}
