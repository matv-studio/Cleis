//! iOS entry point (D-282): called by the Xcode project's `main`, it runs the app on Zed's
//! UIKit platform of the same gpui-pre snapshot. The vault lives in the app's Documents
//! folder. Not built yet: the iMac needs Xcode first (setup-ios.sh says so).

use crate::app::MobileApp;
use gpui_kit::{AppContext, WindowOptions};

/// # Safety
/// Called once, from the main thread, by the app's `main` (UIKit's `UIApplicationMain` runs
/// inside and never returns).
// The one `unsafe` of the crate: the symbol the system looks the entry point up by.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn cleis_ios_main() {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = std::path::PathBuf::from(home)
        .join("Documents")
        .join("vault.cleis");
    gpui_kit::Application::with_platform(gpui_ios::current_platform(false))
        .with_assets(crate::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            crate::assets::load_fonts(cx);
            let path = path.clone();
            let _ = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                cx.new(|cx| MobileApp::new(path, window, cx))
            });
        });
}
