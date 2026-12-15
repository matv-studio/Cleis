//! Android entry point (D-282): `android-activity` loads the library from a `NativeActivity` and
//! calls `android_main` on its own thread; the app runs there on GPUI's Android platform
//! (`cleis-android`). The vault lives in the app's internal storage. Until the phone can fetch
//! a vault from a place, a first start makes the fictitious demo vault there (password in
//! `demo::PASSWORD`).

use crate::app::MobileApp;
use android_activity::AndroidApp;
use cleis_android::android::{init_logger, jni_entry};
use gpui_kit::{AppContext, WindowOptions};

// The one `unsafe` of the crate: the symbol the system looks the entry point up by.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    init_logger();
    jni_entry::install_panic_hook();
    let dir = app
        .internal_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp"));
    let path = dir.join("vault.cleis");
    if !path.exists()
        && let Err(e) = crate::demo::create(&path)
    {
        log::error!("demo vault not made: {e:#}");
    }
    jni_entry::init_platform(&app);
    let Some(platform) = jni_entry::shared_platform() else {
        log::error!("no platform");
        return;
    };
    gpui_kit::Application::with_platform(platform.into_rc())
        .with_assets(crate::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            crate::assets::load_fonts(cx);
            let path = path.clone();
            if let Err(e) =
                gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                    cx.new(|cx| MobileApp::new(path, window, cx))
                })
            {
                log::error!("window not opened: {e:#}");
            }
        });
}
