//! Opening a link in another app, and a light vibration, (`startActivity` of an implicit intent) through JNI, for GPUI's
//! `open_url` (D-282: call, message, mail, map from a contact). Written for Cleis; gpui-mobile
//! only logged the request.
//!
//! `tel:` opens the dialer (`ACTION_DIAL`, no permission: the person presses call), `sms:` and
//! `mailto:` the app that writes them (`ACTION_SENDTO`), anything else (`geo:`, `https:`)
//! `ACTION_VIEW`. No app for it: the exception is cleared and `false` returned.

use super::clipboard::{Jni, Obj};
use super::jni_entry::activity_as_ptr;

/// The intent's action for a link.
pub fn action_for(url: &str) -> &'static str {
    let scheme = url.split(':').next().unwrap_or("").to_ascii_lowercase();
    match scheme.as_str() {
        "tel" => "android.intent.action.DIAL",
        "sms" | "smsto" | "mailto" => "android.intent.action.SENDTO",
        _ => "android.intent.action.VIEW",
    }
}

/// `activity.startActivity(new Intent(action, Uri.parse(url)))`.
pub fn open(url: &str) -> bool {
    let Some(j) = Jni::get() else { return false };
    let activity = activity_as_ptr();
    if activity.is_null() {
        return false;
    }
    let uri_cls = j.class(c"android/net/Uri");
    let parse = j.static_method(uri_cls, c"parse", c"(Ljava/lang/String;)Landroid/net/Uri;");
    let text = j.string(url);
    let uri: Obj = if parse.is_null() || text.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe {
            let call: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) -> Obj = j.f(116);
            let u = call(j.env, uri_cls, parse, [text as i64].as_ptr());
            if j.failed() { std::ptr::null_mut() } else { u }
        }
    };
    j.drop_ref(text);
    j.drop_ref(uri_cls);
    if uri.is_null() {
        return false;
    }
    let intent_cls = j.class(c"android/content/Intent");
    let init = j.method(
        intent_cls,
        c"<init>",
        c"(Ljava/lang/String;Landroid/net/Uri;)V",
    );
    let action = j.string(action_for(url));
    let intent: Obj = if init.is_null() || action.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe {
            // NewObjectA (JNINativeInterface 30).
            let new: unsafe extern "C" fn(Obj, Obj, Obj, *const i64) -> Obj = j.f(30);
            let i = new(
                j.env,
                intent_cls,
                init,
                [action as i64, uri as i64].as_ptr(),
            );
            if j.failed() { std::ptr::null_mut() } else { i }
        }
    };
    j.drop_ref(action);
    j.drop_ref(uri);
    j.drop_ref(intent_cls);
    if intent.is_null() {
        return false;
    }
    let ok = j.call_void(
        activity,
        c"startActivity",
        c"(Landroid/content/Intent;)V",
        &[intent as i64],
    );
    j.drop_ref(intent);
    ok
}

/// A light tap of the vibration motor (`View.performHapticFeedback`, no permission needed):
/// `HapticFeedbackConstants.CONTEXT_CLICK` (6, API 23) on the activity's decor view.
pub fn haptic() -> bool {
    let Some(j) = Jni::get() else { return false };
    let activity = activity_as_ptr();
    if activity.is_null() {
        return false;
    }
    let window = j.call_obj(activity, c"getWindow", c"()Landroid/view/Window;", &[]);
    if window.is_null() {
        return false;
    }
    let view = j.call_obj(window, c"getDecorView", c"()Landroid/view/View;", &[]);
    j.drop_ref(window);
    if view.is_null() {
        return false;
    }
    let ok = j.call_bool(view, c"performHapticFeedback", c"(I)Z", &[6]);
    j.drop_ref(view);
    ok
}

#[cfg(test)]
mod tests {
    use super::action_for;

    #[test]
    fn actions_by_scheme() {
        assert_eq!(action_for("tel:+33699001234"), "android.intent.action.DIAL");
        assert_eq!(
            action_for("sms:+33699001234"),
            "android.intent.action.SENDTO"
        );
        assert_eq!(
            action_for("mailto:a@example-print.com"),
            "android.intent.action.SENDTO"
        );
        assert_eq!(action_for("geo:0,0?q=Lyon"), "android.intent.action.VIEW");
    }
}
