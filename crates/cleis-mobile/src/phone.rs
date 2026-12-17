//! The phone's own settings (mockup 78k "Security", 78d "More"): how long Cleis stays open in
//! the background, how long a copied secret stays on the clipboard, Cleis hidden from the app
//! switcher and screenshots, the theme. They concern this phone only, so they live beside the
//! vault (`<vault>.phone.json`), never in the synced preferences (CONCEPTION-telephone § 5).
//! "Forget this phone" erases the vault and everything Cleis kept on it.

use crate::app::{MobileApp, Phase, sheet_line, sheet_title};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, TestSupportExt, Window, div, px};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    #[default]
    Dark,
    Light,
    System,
}

impl Look {
    pub const ALL: [Look; 3] = [Look::System, Look::Dark, Look::Light];

    pub fn label(self) -> &'static str {
        match self {
            Look::Dark => "Dark",
            Look::Light => "Light",
            Look::System => "As the phone",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneSettings {
    /// Seconds in the background before Cleis locks (`None`: never; 0: at once).
    pub lock_after: Option<u64>,
    /// Seconds a copied secret stays on the clipboard (`None`: until replaced).
    pub clear_after: Option<u64>,
    /// Hidden in the app switcher, screenshots refused (Android's `FLAG_SECURE`).
    pub secure: bool,
    pub look: Look,
    /// When this phone opened its vault the first time.
    pub added: Option<i64>,
    /// The interface's language (`en`, `fr`), More › Language.
    pub lang: String,
    /// Android's leave to notify was asked once (the reminders, D-295).
    pub asked_notify: bool,
}

/// What the phone's system says (D-295), read when Security opens and each second while it
/// shows: empty `bio` off Android.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NativeState {
    /// "ready", "none", "absent"; "" where there is no Java.
    pub bio: String,
    pub bio_on: bool,
    pub autofill: bool,
    /// "yes", "no", "absent".
    pub caller: String,
    pub notify: bool,
}

impl Default for PhoneSettings {
    fn default() -> Self {
        Self {
            lock_after: Some(60),
            clear_after: Some(30),
            secure: true,
            look: Look::Dark,
            added: None,
            lang: "en".into(),
            asked_notify: false,
        }
    }
}

pub const LOCK_AFTER: [Option<u64>; 5] = [Some(0), Some(60), Some(300), Some(900), None];
pub const CLEAR_AFTER: [Option<u64>; 4] = [Some(30), Some(60), Some(120), None];

pub fn lock_text(v: Option<u64>) -> String {
    match v {
        None => tr("Never").into(),
        Some(0) => tr("At once in background").into(),
        Some(s) => crate::trf!("{} min in background", s / 60),
    }
}

pub fn clear_text(v: Option<u64>) -> String {
    match v {
        None => tr("Never").into(),
        Some(s) if s < 60 => format!("{s} s"),
        Some(s) => crate::trf!("{} min", s / 60),
    }
}

fn path_of(vault: &Path) -> PathBuf {
    let mut p = vault.as_os_str().to_owned();
    p.push(".phone.json");
    PathBuf::from(p)
}

pub fn load(vault: &Path) -> PhoneSettings {
    std::fs::read(path_of(vault))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(vault: &Path, s: &PhoneSettings) {
    if let Ok(b) = serde_json::to_vec_pretty(s) {
        let _ = std::fs::write(path_of(vault), b);
    }
}

/// Everything Cleis keeps beside the vault on this phone (the vault itself, its copy of the
/// place, the place's settings, the device's id, these settings).
pub fn files_of(vault: &Path) -> Vec<PathBuf> {
    let mut out = vec![vault.to_path_buf()];
    if let Some(dir) = vault.parent()
        && let Some(name) = vault.file_name().and_then(|n| n.to_str())
        && let Ok(rd) = std::fs::read_dir(dir)
    {
        for e in rd.flatten() {
            let n = e.file_name();
            if n.to_str()
                .is_some_and(|n| n.starts_with(&format!("{name}.")))
            {
                out.push(e.path());
            }
        }
    }
    out
}

/// Android: Cleis hidden from the app switcher and screenshots (`FLAG_SECURE`, set on the
/// activity's thread by the NDK).
pub fn apply_secure(on: bool) {
    #[cfg(target_os = "android")]
    if let Some(app) = cleis_android::android::jni_entry::android_app() {
        use android_activity::WindowManagerFlags as F;
        if on {
            app.set_window_flags(F::SECURE, F::empty());
        } else {
            app.set_window_flags(F::empty(), F::SECURE);
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = on;
}

/// Which sheet of the Security page is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choose {
    OpenWith,
    LockAfter,
    ClearAfter,
    Forget,
}

impl MobileApp {
    /// The phone's settings changed: saved beside the vault, applied.
    /// The search boxes, made in the former language, take the new one's placeholders.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else {
            return;
        };
        let mut boxes = vec![
            (s.search.clone(), "Search"),
            (s.contact_search.clone(), "Search"),
        ];
        boxes.extend(s.lib.search.clone().map(|b| (b, "Search pages")));
        for (b, p) in boxes {
            b.update(cx, |i, cx| {
                i.set_placeholder(crate::i18n::tr(p), window, cx)
            });
        }
    }

    pub fn phone(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut PhoneSettings),
    ) {
        let before = self.phone.lang.clone();
        f(&mut self.phone);
        let relabel = before != self.phone.lang;
        crate::i18n::set_language(&self.phone.lang);
        save(&self.path, &self.phone);
        apply_secure(self.phone.secure);
        self.apply_look(window, cx);
        if let Some(s) = self.session() {
            s.sheet = None;
        }
        if relabel {
            self.relabel(window, cx);
        }
        cx.notify();
    }

    /// The theme chosen (or the phone's) given to the screens and to gpui-component.
    pub fn apply_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let light = match self.phone.look {
            Look::Light => true,
            Look::Dark => false,
            Look::System => matches!(
                window.appearance(),
                gpui_kit::WindowAppearance::Light | gpui_kit::WindowAppearance::VibrantLight
            ),
        };
        let accent = match &self.phase {
            Phase::Main(s) => s.prefs.accent.clone(),
            _ => None,
        };
        self.tokens = if light {
            Tokens::light(accent.as_deref())
        } else {
            Tokens::dark(accent.as_deref())
        };
        apply(&self.tokens, cx);
    }

    /// Cleis left the screen or came back: it locks after the delay chosen (78k).
    pub fn activation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.is_window_active() {
            let away = self.away.take();
            let locked = !matches!(self.phase, Phase::Main(_));
            if let (Some(at), Some(after), false) = (away, self.phone.lock_after, locked)
                && at.elapsed() >= Duration::from_secs(after)
            {
                self.lock(window, cx);
            }
        } else {
            self.away = Some(Instant::now());
            if self.phone.lock_after == Some(0) && matches!(self.phase, Phase::Main(_)) {
                self.lock(window, cx);
            }
        }
    }

    /// "Forget this phone": the vault and everything Cleis kept here erased; the first launch
    /// again. Its copies elsewhere (the place, the computers, the organizations) stay.
    pub fn forget_phone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_sync(cx);
        // What the Java keeps (widget, caller names, reminders) and the fingerprint's key.
        self.java.call("forgetKept", &[]);
        self.java.call("bioForget", &[]);
        // The vault closed first: Windows does not erase a file still open.
        self.phase = Phase::Welcome(Default::default());
        for f in files_of(&self.path) {
            let _ = std::fs::remove_file(f);
        }
        self.phone = PhoneSettings::default();
        let me = Self::new(self.path.clone(), window, cx);
        self.phase = me.phase;
        self._subs = me._subs;
        cx.notify();
    }
}

fn added_text(at: Option<i64>) -> String {
    use chrono::TimeZone;
    at.and_then(|t| chrono::Local.timestamp_opt(t, 0).single())
        .map(|d| crate::trf!("added {}", d.format("%b %-d")))
        .unwrap_or_default()
}

fn opens(
    c: Choose,
    cx: &mut Context<MobileApp>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
    cx.listener(move |this, _, _, cx| this.set(cx, |s| s.sheet = Some(crate::app::Sheet::Phone(c))))
}

/// More › Security (78k).
pub fn security_screen(
    p: &PhoneSettings,
    n: &NativeState,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    let secure = p.secure;
    let android = !n.bio.is_empty();
    let open_with = if n.bio_on {
        tr("Fingerprint")
    } else {
        tr("Password")
    };
    let on_off = |on: bool| if on { tr("On") } else { tr("Off") };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-sec-back", tr("More"), t, cx, |this, cx| {
            this.set(cx, |s| s.page = None)
        }))
        .child(ui::title(tr("Security"), t))
        .child(
            div()
                .id("m-sec-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .child(
                    ui::group(t)
                        .child(
                            ui::row(
                                "m-sec-open",
                                tr("Open with"),
                                ui::chosen(open_with.to_owned(), t),
                                t,
                            )
                            .cursor_pointer()
                            .on_click(opens(Choose::OpenWith, cx))
                            .test_support(),
                        )
                        .child(
                            ui::row(
                                "m-sec-lock",
                                tr("Lock after"),
                                ui::chosen(lock_text(p.lock_after), t),
                                t,
                            )
                            .cursor_pointer()
                            .on_click(opens(Choose::LockAfter, cx))
                            .test_support(),
                        )
                        .child(
                            ui::row(
                                "m-sec-clear",
                                tr("Empty the clipboard after"),
                                ui::chosen(clear_text(p.clear_after), t),
                                t,
                            )
                            .border_b_0()
                            .cursor_pointer()
                            .on_click(opens(Choose::ClearAfter, cx))
                            .test_support(),
                        ),
                )
                .child(
                    ui::group(t).child(
                        ui::row(
                            "m-sec-secure",
                            tr("Hide in the app switcher and screenshots"),
                            ui::switch("m-sec-secure-switch", secure, t),
                            t,
                        )
                        .border_b_0()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.phone(window, cx, |p| p.secure = !secure)
                        }))
                        .test_support(),
                    ),
                )
                .when(android, |d| {
                    // The phone's own services (78b, 78c, 78l): turned on in Android's settings.
                    let mut g = ui::group(t)
                        .child(
                            ui::row(
                                "m-sec-autofill",
                                tr("Autofill"),
                                ui::chosen(on_off(n.autofill).to_owned(), t),
                                t,
                            )
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.java.call("openAutofill", &[]);
                                cx.notify();
                            }))
                            .test_support(),
                        )
                        .child(
                            ui::row(
                                "m-sec-notify",
                                tr("Reminders"),
                                ui::chosen(on_off(n.notify).to_owned(), t),
                                t,
                            )
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.java
                                    .call("permission", &["android.permission.POST_NOTIFICATIONS"]);
                                cx.notify();
                            }))
                            .test_support(),
                        );
                    if n.caller != "absent" {
                        g = g.child(
                            ui::row(
                                "m-sec-caller",
                                tr("Names on calls"),
                                ui::chosen(on_off(n.caller == "yes").to_owned(), t),
                                t,
                            )
                            .border_b_0()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.java.call("askCaller", &[]);
                                cx.notify();
                            }))
                            .test_support(),
                        );
                    }
                    d.child(g)
                })
                .child(
                    ui::group(t)
                        .child(ui::row(
                            "m-sec-this",
                            tr("This phone"),
                            added_text(p.added),
                            t,
                        ))
                        .child(
                            div()
                                .id("m-sec-forget")
                                .h(px(50.))
                                .px(px(14.))
                                .flex()
                                .items_center()
                                .text_color(t.danger)
                                .cursor_pointer()
                                .child(tr("Forget this phone"))
                                .on_click(opens(Choose::Forget, cx))
                                .test_support(),
                        ),
                ),
        )
}

/// More › Appearance.
pub fn appearance_screen(p: &PhoneSettings, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut g = ui::group(t);
    for (i, look) in Look::ALL.into_iter().enumerate() {
        let on = p.look == look;
        g = g.child(
            ui::row(
                &format!("m-look-{i}"),
                tr(look.label()),
                div().when(on, |d| d.child(crate::app::icon("check", 15., t.text))),
                t,
            )
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, _, window, cx| this.phone(window, cx, |p| p.look = look)),
            )
            .test_support(),
        );
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-look-back", tr("More"), t, cx, |this, cx| {
            this.set(cx, |s| s.page = None)
        }))
        .child(ui::title(tr("Appearance"), t))
        .child(g)
        .child(
            div()
                .px(px(18.))
                .pt(px(10.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(tr(
                    "The accent colour is the vault's, chosen on the computer.",
                )),
        )
}

/// More › Language.
pub fn language_screen(p: &PhoneSettings, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut g = ui::group(t);
    for (tag, name) in crate::i18n::LANGUAGES {
        let on = p.lang == tag;
        g = g.child(
            ui::row(
                &format!("m-lang-{tag}"),
                name,
                div().when(on, |d| d.child(crate::app::icon("check", 15., t.text))),
                t,
            )
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.phone(window, cx, |p| p.lang = tag.into())
            }))
            .test_support(),
        );
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-lang-back", tr("More"), t, cx, |this, cx| {
            this.set(cx, |s| s.page = None)
        }))
        .child(ui::title(tr("Language"), t))
        .child(g)
}

/// A choice of the Security page, in a sheet.
pub fn choose_sheet(
    p: &PhoneSettings,
    n: &NativeState,
    c: Choose,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    let mut d = div().flex().flex_col();
    match c {
        Choose::OpenWith => {
            d = d.child(sheet_title(tr("Open with"), t)).child(
                sheet_line(
                    "m-open-password".into(),
                    tr("Password").to_owned(),
                    !n.bio_on,
                    t,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.bio_turn_off(cx);
                    this.refresh_native();
                    this.set(cx, |s| s.sheet = None);
                }))
                .test_support(),
            );
            if n.bio == "ready" || n.bio == "none" {
                d = d.child(
                    sheet_line(
                        "m-open-bio".into(),
                        tr("Fingerprint").to_owned(),
                        n.bio_on,
                        t,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.set(cx, |s| s.sheet = None);
                        this.bio_turn_on(window, cx);
                    }))
                    .test_support(),
                );
            }
        }
        Choose::LockAfter => {
            d = d.child(sheet_title(tr("Lock after"), t));
            for (i, v) in LOCK_AFTER.into_iter().enumerate() {
                d = d.child(
                    sheet_line(format!("m-lock-{i}"), lock_text(v), p.lock_after == v, t)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.phone(window, cx, |p| p.lock_after = v)
                        }))
                        .test_support(),
                );
            }
        }
        Choose::ClearAfter => {
            d = d.child(sheet_title(tr("Empty the clipboard after"), t));
            for (i, v) in CLEAR_AFTER.into_iter().enumerate() {
                d = d.child(
                    sheet_line(format!("m-clear-{i}"), clear_text(v), p.clear_after == v, t)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.phone(window, cx, |p| p.clear_after = v)
                        }))
                        .test_support(),
                );
            }
        }
        Choose::Forget => {
            d = d
                .child(
                    div()
                        .px(px(22.))
                        .pb(px(6.))
                        .text_size(TEXT_LG)
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(tr("Forget this phone?")),
                )
                .child(
                    div()
                        .px(px(22.))
                        .pb(px(16.))
                        .text_size(TEXT_SM)
                        .text_color(t.muted)
                        .child(
                            "The vault and everything Cleis keeps on this phone are erased. \
                             The vault stays at its place and on the computers.",
                        ),
                )
                .child(
                    ui::wide("m-forget-yes", tr("Forget this phone"), true, t)
                        .bg(t.danger)
                        .text_color(t.bg)
                        .on_click(cx.listener(|this, _, window, cx| this.forget_phone(window, cx)))
                        .test_support(),
                )
                .child(div().h(px(10.)))
                .child(
                    ui::wide("m-forget-no", tr("Cancel"), false, t)
                        .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = None)))
                        .test_support(),
                );
        }
    }
    d.child(div().id(SharedString::from("m-phone-sheet")).test_support())
}

impl MobileApp {
    /// What the system says now (Security shown, D-295).
    pub fn refresh_native(&mut self) {
        let j = self.java.clone();
        self.native = match j.call("bioState", &[]) {
            None => NativeState::default(),
            Some(bio) => NativeState {
                bio,
                bio_on: crate::bio::is_on(&self.path),
                autofill: j.call("autofillOn", &[]).as_deref() == Some("yes"),
                caller: j.call("callerOn", &[]).unwrap_or_else(|| "absent".into()),
                notify: j
                    .call("permitted", &["android.permission.POST_NOTIFICATIONS"])
                    .as_deref()
                    == Some("yes"),
            },
        };
    }
}
