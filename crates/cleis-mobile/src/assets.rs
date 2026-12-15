//! The desktop app's icons and the charter typeface, shared rather than copied: the same files
//! of `cleis-app/assets` (D-282).

use gpui_kit::{App, AssetSource, Result, SharedString};
use std::borrow::Cow;

#[path = "../../cleis-app/src/icons_data.rs"]
mod icons_data;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icons_data::ICONS
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(icons_data::ICONS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

/// Geist (SIL OFL 1.1, © Vercel), as in the desktop app.
pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!(
            "../../cleis-app/assets/fonts/Geist-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../cleis-app/assets/fonts/Geist-Medium.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../cleis-app/assets/fonts/Geist-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../cleis-app/assets/fonts/GeistMono-Regular.ttf"
        )),
    ];
    let _ = cx.text_system().add_fonts(fonts);
}
