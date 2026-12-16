//! The phone's colours and sizes: the dark theme of the "Apps interne" charter (as the desktop
//! app's `theme::Tokens::dark`), the accent from the vault's preferences.

use gpui_kit::{Hsla, Pixels, Rgba, px, rgb};

pub const FONT: &str = "Geist";
pub const TEXT_SM: Pixels = px(12.);
pub const TEXT_MD: Pixels = px(14.);
pub const TEXT_LG: Pixels = px(17.);
pub const TITLE: Pixels = px(28.);
/// Height of a row of a list (mockup 78a).
pub const ROW: Pixels = px(58.);
/// The tab bar and the thin buttons under it (mockup 78f, validated 13/12 21:31).
pub const TAB_BAR: Pixels = px(54.);
pub const THIN_BAR: Pixels = px(38.);
pub const RADIUS: Pixels = px(12.);

#[derive(Clone, Debug)]
pub struct Tokens {
    pub bg: Hsla,
    pub surface: Hsla,
    pub raised: Hsla,
    pub hover: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub accent: Hsla,
    pub accent_soft: Hsla,
    /// The accent made readable as text on the dark ground (a dark accent lightened).
    pub accent_text: Hsla,
    pub scrim: Hsla,
    /// A warning's ground and text (offline, a weak password), a danger's ground (a leak).
    pub warn_bg: Hsla,
    pub warn_text: Hsla,
    pub danger_bg: Hsla,
    pub light: bool,
}

fn c(v: Rgba) -> Hsla {
    v.into()
}

impl Tokens {
    pub fn dark(accent: Option<&str>) -> Self {
        let accent = accent
            .and_then(parse_hex)
            .or_else(|| parse_hex(cleis_core::settings::DEFAULT_ACCENT))
            .unwrap_or_else(|| c(rgb(0x494a6a)));
        Self {
            bg: c(rgb(0x191919)),
            surface: c(rgb(0x1f1f1f)),
            raised: c(rgb(0x262626)),
            hover: c(rgb(0x2e2e2e)),
            line: c(rgb(0x2a2a2a)),
            line_strong: c(rgb(0x383838)),
            text: c(rgb(0xededed)),
            muted: c(rgb(0xa3a3a3)),
            faint: c(rgb(0x8a8a8a)),
            danger: c(rgb(0xff9b92)),
            success: c(rgb(0x7fd6a3)),
            accent,
            accent_soft: accent.opacity(0.22),
            accent_text: Hsla {
                l: accent.l.max(0.72),
                ..accent
            },
            scrim: gpui_kit::hsla(0., 0., 0., 0.55),
            warn_bg: c(rgb(0x3a3220)),
            warn_text: c(rgb(0xf3c969)),
            danger_bg: c(rgb(0x3a1f1f)),
            light: false,
        }
    }

    /// The charter's light theme (as the computer's).
    pub fn light(accent: Option<&str>) -> Self {
        let accent = accent
            .and_then(parse_hex)
            .or_else(|| parse_hex(cleis_core::settings::DEFAULT_ACCENT))
            .unwrap_or_else(|| c(rgb(0x494a6a)));
        Self {
            bg: c(rgb(0xf4f4f4)),
            surface: c(rgb(0xffffff)),
            raised: c(rgb(0xffffff)),
            hover: c(rgb(0xececec)),
            line: c(rgb(0xe6e6e6)),
            line_strong: c(rgb(0xd4d4d4)),
            text: c(rgb(0x1a1a1a)),
            muted: c(rgb(0x626262)),
            faint: c(rgb(0x767676)),
            danger: c(rgb(0xb3261e)),
            success: c(rgb(0x1b7a4b)),
            accent,
            accent_soft: accent.opacity(0.16),
            accent_text: Hsla {
                l: accent.l.min(0.38),
                ..accent
            },
            scrim: gpui_kit::hsla(0., 0., 0., 0.32),
            warn_bg: c(rgb(0xfbefd9)),
            warn_text: c(rgb(0x8a5300)),
            danger_bg: c(rgb(0xfdeceb)),
            light: true,
        }
    }
}

/// `#rrggbb` to a colour.
/// Swipe actions' colours (mockups 78g, 78n): copy the password, copy the 2FA code, favorite.
pub const SWIPE_PASSWORD: u32 = 0x494a87;
pub const SWIPE_CODE: u32 = 0x977327;
pub const SWIPE_FAVORITE: u32 = 0x3a8a5a;
pub const SWIPE_USERNAME: u32 = 0x4f6d7a;
pub const SWIPE_WEBSITE: u32 = 0x2f7a8a;
pub const SWIPE_TRASH: u32 = 0xa8453c;
/// A link to open (join a call), as the mockups draw it (78j).
pub const LINK: u32 = 0x7fb0ff;
/// Width of one swipe action.
pub const SWIPE_W: f32 = 70.;

pub fn parse_hex(s: &str) -> Option<Hsla> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(c(rgb(v)))
}

/// The charter's dark theme given to gpui-component too (its inputs and scrollbars), as the
/// desktop app's `theme::apply` does.
pub fn apply(t: &Tokens, cx: &mut gpui_kit::App) {
    use gpui_kit::component::theme::{Theme, ThemeMode};
    Theme::change(
        if t.light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        },
        None,
        cx,
    );
    let th = Theme::global_mut(cx);
    th.font_family = FONT.into();
    th.font_size = TEXT_MD;
    th.radius = px(10.);
    th.radius_lg = RADIUS;
    th.shadow = false;
    th.focus_ring = false;
    let col = &mut th.colors;
    col.background = t.raised;
    col.foreground = t.text;
    col.border = t.line_strong;
    col.input = t.line_strong;
    col.ring = t.accent;
    col.caret = t.text;
    col.muted_foreground = t.faint;
    col.popover = t.raised;
    col.popover_foreground = t.text;
    col.scrollbar = gpui_kit::Hsla::transparent_black();
    col.scrollbar_thumb = t.faint;
}

#[cfg(test)]
mod tests {
    #[test]
    fn hex_colours_read() {
        assert!(super::parse_hex("#494a6a").is_some());
        assert!(super::parse_hex("494a6a").is_none());
        assert!(super::parse_hex("#49").is_none());
    }
}
