//! Screen 03 — First launch: a vault on this computer only, or also an organization's server
//! (address and invitation code), then the master password.

use super::unlock::{logo, stage};
use crate::app::{CleisApp, Phase};
use crate::i18n::tr;
use crate::sync::{Provider, find_vaults};
use crate::theme::*;
use crate::ui::*;
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Entity, PathPromptOptions, SharedString, Window, div, px,
};
use std::path::PathBuf;

/// Screen 22: an existing vault from a sync place, opened with its master password.
pub struct Restore {
    pub provider: Option<Provider>,
    pub dir: Option<PathBuf>,
    pub found: Vec<PathBuf>,
    pub chosen: usize,
    pub password: Entity<InputState>,
    pub error: Option<SharedString>,
    pub busy: bool,
    /// GitHub / SFTP (D-65): the place being set up, then the one read.
    pub place: Option<super::places::PlaceDialog>,
    pub remote: Option<(crate::remote::RemotePlace, crate::remote::Secret)>,
    /// Signed in from the first screen (mockup 40c): the account's vault is opened on the same
    /// card, not on this restore screen.
    pub signed: Option<String>,
    /// The key kept in the account beside a vault without a password (D-96): it opens here with
    /// nothing to type.
    pub account_key: Option<crate::remote::AccountKey>,
}

impl Restore {
    /// The vault chosen is the one another computer works in (D-314).
    pub fn in_use(&self) -> bool {
        self.remote.is_none()
            && self
                .found
                .get(self.chosen)
                .is_some_and(|p| crate::folders::in_use_elsewhere(p))
    }
}

/// What the first screen starts with (mockups 40).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// The vault of another computer (D-314).
    Have,
    Local,
    Account,
    Org,
}

fn tip(
    text: &'static str,
) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    move |window, cx| crate::ui::tooltip(crate::i18n::tr_dynamic(text), window, cx)
}

/// D-314 (mockup 100, screen 3): the vault of another computer, in a folder kept on both (or on a
/// NAS, an SFTP server): where it is, the one found, its password.
fn have_fields(r: &Restore, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let which = match r.provider {
        Some(Provider::WebDav) => 1,
        Some(Provider::Sftp) => 2,
        _ => 0,
    };
    let kinds = [
        (
            "t-folder",
            "folder",
            "Folder",
            Provider::Folder,
            "A folder kept by Synology Drive, OneDrive, Dropbox…, a network share, a USB drive",
        ),
        (
            "t-webdav",
            "server",
            "NAS",
            Provider::WebDav,
            "Synology, QNAP, Nextcloud (WebDAV)",
        ),
        (
            "t-sftp",
            "window",
            "SFTP",
            Provider::Sftp,
            "Any server or NAS you reach over SSH",
        ),
    ];
    let seg = crate::ui::slide_seg(
        "have-where",
        t,
        which,
        kinds
            .into_iter()
            .enumerate()
            .map(|(i, (id, ico, label, p, why))| {
                let on = which == i;
                crate::ui::seg_option(id, t, on)
                    .gap(px(6.))
                    .child(icon(
                        ico,
                        14.,
                        if on { t.accent_text } else { t.text_muted },
                    ))
                    .child(tr(label))
                    .tooltip(tip(tr(why)))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.have_where(p, window, cx)),
                    )
                    .test_support()
                    .into_any_element()
            })
            .collect(),
    );
    let live = r.in_use();
    let mut found = div().flex().flex_col().gap(px(6.));
    for (i, p) in r.found.iter().take(3).enumerate() {
        let on = i == r.chosen;
        let several = r.found.len() > 1;
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // A place reached over the network: its own address, not the copy read here.
        let (title, under) = match &r.remote {
            Some((place, _)) => (place.label(), String::new()),
            None => (
                name,
                p.parent()
                    .map(|d| d.display().to_string())
                    .unwrap_or_default(),
            ),
        };
        let when = std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| crate::format::date(d.as_secs() as i64))
            .unwrap_or_default();
        found = found.child(
            div()
                .id(SharedString::from(format!("found-{i}")))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(8.))
                .rounded(RADIUS_MD)
                .bg(t.bg)
                .border_1()
                .border_color(if on && several {
                    t.accent_text
                } else {
                    t.line_strong
                })
                .child(icon(
                    "file",
                    16.,
                    if on { t.accent_text } else { t.text_muted },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(W_MEDIUM)
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .child(title),
                        )
                        .when(!under.is_empty(), |d| {
                            d.child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(TEXT_XS)
                                    .text_color(t.text_muted)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(under.clone()),
                            )
                        }),
                )
                .child(if on && !live {
                    chip(t, Tone::Ok, tr("Vault found"), true).into_any_element()
                } else {
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(when.clone())
                        .into_any_element()
                })
                .when(!under.is_empty(), |d| {
                    d.tooltip(tip_owned(format!("{} · {when}", p.display())))
                })
                .when(several, |d| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Phase::Welcome(w) = &mut this.phase
                                && let Some(r) = w.restore.as_mut()
                            {
                                r.chosen = i;
                                r.error = None;
                            }
                            cx.notify();
                        }))
                })
                .test_support(),
        );
    }
    if r.found.is_empty() {
        found = found.child(value_box(t).h(px(36.)).text_color(t.text_faint).child(tr(
            if r.dir.is_some() {
                "No Cleis vault in this folder"
            } else {
                "Choose the folder"
            },
        )));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().flex().child(seg))
                .when(which == 0, |d| {
                    d.child(
                        button("have-choose", t, BtnKind::Default, true)
                            .child(tr("Choose…"))
                            .on_click(cx.listener(|this, _, _, cx| this.restore_choose(cx)))
                            .test_support(),
                    )
                }),
        )
        .child(found)
        // The vault another computer works in: written from here, it would be replaced under it.
        .when(live, |d| {
            d.child(notice(
                "have-in-use",
                t,
                tr("This vault is open on another computer"),
                tr("There: Settings › Sync & backups › Keep a copy here").to_owned(),
                "That computer works in this very file: replaced from here, it could be damaged. Once it keeps its own copy, this file is shared by all. If that computer is gone, copy the file to another folder and choose it there",
            ))
        })
        .when(!r.found.is_empty() && !live, |d| {
            d.child(field(
                t,
                "Password or recovery key",
                Input::new(&r.password).id("restore-password").mask_toggle(),
            ))
        })
        .when_some(r.error.clone().map(|e| crate::i18n::tr_dynamic(&e)), |d, e| {
            d.child(div().text_size(TEXT_SM).text_color(t.danger_text).child(e))
        })
}

/// Something to know before going on, in the warning's colour: a title, a line, the rest in the
/// tooltip.
fn notice(
    id: &'static str,
    t: &Tokens,
    title: &str,
    line: String,
    why: &'static str,
) -> impl IntoElement + use<> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .py(px(10.))
        .rounded(RADIUS_MD)
        .bg(t.warning_bg)
        .border_1()
        .border_color(t.warning_text.opacity(0.4))
        .child(icon("file", 16., t.warning_text))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(W_MEDIUM).child(title.to_owned()))
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(line),
                ),
        )
        .tooltip(tip(tr(why)))
        .test_support()
}

/// Under "I already have a vault": Back, and the vault used here.
fn have_actions(r: &Restore, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let live = r.in_use();
    let ready = !r.busy && !r.found.is_empty();
    div()
        .flex()
        .justify_between()
        .child(
            button("restore-back", t, BtnKind::Ghost, false)
                .child(tr("Back"))
                .on_click(cx.listener(|this, _, _, cx| this.welcome_back(cx)))
                .test_support(),
        )
        .child(if live {
            button("have-again", t, BtnKind::Default, false)
                .child(tr("Look again"))
                .on_click(cx.listener(|this, _, _, cx| {
                    let dir = match &this.phase {
                        Phase::Welcome(w) => w.restore.as_ref().and_then(|r| r.dir.clone()),
                        _ => None,
                    };
                    if let Some(d) = dir {
                        this.restore_found(d, cx);
                    }
                }))
                .test_support()
                .into_any_element()
        } else {
            button("restore-go", t, BtnKind::Primary, false)
                .when(!ready, |b| b.opacity(0.6))
                .child(if r.busy {
                    tr("Opening…")
                } else {
                    tr("Use this vault")
                })
                .on_click(cx.listener(|this, _, window, cx| this.restore_vault(window, cx)))
                .test_support()
                .into_any_element()
        })
}

pub(crate) fn choice(t: &Tokens, active: bool, title: &str, sub: &str, ico: &str) -> Div {
    choice_with(t, active, title, sub, ico, None)
}

pub(crate) fn choice_with(
    t: &Tokens,
    active: bool,
    title: &str,
    sub: &str,
    ico: &str,
    extra: Option<Div>,
) -> Div {
    // A name alone is centred on its icon; with a line or boxes under it, it stays at the top.
    let alone = sub.is_empty() && extra.is_none();
    div()
        .flex()
        .gap(px(12.))
        .when(alone, |d| d.items_center())
        .when(!alone, |d| d.items_start())
        .p(px(16.))
        .rounded(RADIUS_LG)
        .border_1()
        .border_color(if active { t.accent_text } else { t.line_strong })
        .bg(t.surface_raised)
        .child(
            div()
                .mt(px(2.))
                .size(px(16.))
                .rounded_full()
                .border(px(if active { 5. } else { 1.5 }))
                .border_color(if active { t.accent_text } else { t.text_faint }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .flex_1()
                .child(
                    div()
                        .font_weight(W_MEDIUM)
                        .child(crate::i18n::tr_owned(title)),
                )
                // Settings show no sentence under a choice (charter §1.5): an empty `sub` is left
                // out, the caller puts it in a tooltip (27/11/2026).
                .when(!sub.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(TEXT_SM)
                            .text_color(t.text_muted)
                            .child(crate::i18n::tr_owned(sub)),
                    )
                })
                .when_some(extra, |d, e| d.child(div().pt(px(12.)).child(e))),
        )
        .child(
            div()
                .size(px(32.))
                .rounded(RADIUS_LG)
                .bg(t.surface_active)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(ico, 16., t.text)),
        )
}

/// Mockup 35i: how this computer will open the vault.
fn opening_choice(
    now: crate::opening::Mode,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> impl IntoElement {
    use crate::opening::Mode;
    let hello_ok = crate::opening::hello_available();
    let mut seg = div()
        .flex()
        .flex_none()
        .p(px(2.))
        .gap(px(2.))
        .bg(t.bg)
        .border_1()
        .border_color(t.line_strong)
        .rounded(RADIUS_MD);
    let mut modes = vec![
        (Mode::Password, "Password", None),
        (
            Mode::Pin,
            "PIN",
            Some("Digits only, on this computer; the recovery key after too many wrong tries"),
        ),
    ];
    if let Some(name) = crate::opening::hello_name() {
        modes.push((Mode::Hello, name, Some(crate::opening::hello_tip(hello_ok))));
    }
    modes.push((
        Mode::Nothing,
        "Nothing",
        Some(crate::opening::nothing_tip()),
    ));
    let chosen = modes.iter().position(|(m, ..)| *m == now).unwrap_or(0);
    for (mode, label, why) in modes {
        let on = now == mode;
        let allowed = mode != Mode::Hello || hello_ok;
        seg = seg.child(
            div()
                .id(SharedString::from(format!("first-opening-{mode:?}")))
                .h(px(24.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(RADIUS_SM)
                .font_weight(W_MEDIUM)
                .when(on, |d| d.text_color(t.accent_text))
                .when(!on, |d| d.text_color(t.text_muted))
                .when(allowed, |d| d.cursor_pointer())
                .when(!allowed, |d| d.opacity(0.45))
                .child(tr(label))
                .when_some(why, |d, w| d.tooltip(tip(tr(w))))
                .when(allowed, |d| {
                    d.on_click(cx.listener(move |this, _, window, cx| {
                        if let Phase::Welcome(w) = &mut this.phase {
                            w.opening = mode;
                            w.error = None;
                            if mode == Mode::Pin {
                                window.focus(&w.pin.focus, cx);
                            }
                        }
                        cx.notify();
                    }))
                })
                .test_support(),
        );
    }
    // The choices go under the label when both do not fit on one line (longer labels in French).
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(10.))
        // Its own width, never squeezed: with a basis of 0 (flex_1) the line always "fits" and the
        // label was cut to a few letters a line (Mac, French, 07/12/2026); grown to fill the line.
        .child(
            div()
                .flex_grow(1.)
                .flex_shrink_0()
                .whitespace_nowrap()
                .child(tr("Unlock Cleis with")),
        )
        // The highlight slides to the way chosen (D-161).
        .child(crate::ui::slide_under("first-opening", t, chosen, seg))
}

/// One option of the first screen (mockups 40): radio, name, icon, and what it holds. A card
/// that can be chosen takes the click and the hover on its whole surface; once chosen, only its
/// head does, so the boxes and buttons it holds work as such.
fn option(
    id: &'static str,
    t: &Tokens,
    (active, clickable): (bool, bool),
    (title, tip_text, ico): (&str, &'static str, &str),
    extra: Option<AnyElement>,
    on_head: impl Fn(&mut CleisApp, &mut Window, &mut Context<CleisApp>) + 'static,
    cx: &mut Context<CleisApp>,
) -> impl IntoElement {
    let line = if active { t.accent_text } else { t.line_strong };
    let whole = clickable && !active;
    let on_head = std::rc::Rc::new(on_head);
    let on_card = on_head.clone();
    div()
        .id(SharedString::from(format!("{id}-card")))
        .flex()
        .flex_col()
        .rounded(RADIUS_LG)
        .border_1()
        .border_color(line)
        .bg(t.surface_raised)
        // "Sign in" in the middle does nothing by itself (its providers do): no hover there.
        .when(whole, |d| {
            d.cursor_pointer()
                .hover(|d| d.bg(t.surface_hover))
                .on_click(cx.listener(move |this, _, window, cx| on_card(this, window, cx)))
        })
        .child(
            div()
                .id(id)
                .flex()
                .gap(px(12.))
                .items_center()
                .px(px(16.))
                .py(px(12.))
                .rounded(RADIUS_LG)
                .when(clickable, |d| d.cursor_pointer())
                .tooltip(tip(tr(tip_text)))
                .child(
                    div()
                        .size(px(16.))
                        .rounded_full()
                        .border(px(if active { 5. } else { 1.5 }))
                        .border_color(if active { t.accent_text } else { t.text_faint }),
                )
                .child(
                    div()
                        .flex_1()
                        .font_weight(W_MEDIUM)
                        .child(crate::i18n::tr_owned(title)),
                )
                .child(
                    div()
                        .size(px(32.))
                        .rounded(RADIUS_LG)
                        .bg(t.surface_active)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(ico, 16., t.text)),
                )
                .when(clickable && active, |d| {
                    d.on_click(cx.listener(move |this, _, window, cx| on_head(this, window, cx)))
                })
                .test_support(),
        )
        .when_some(extra, |d, e| {
            d.child(div().px(px(16.)).pb(px(16.)).pl(px(44.)).child(e))
        })
        .test_support()
}

pub fn render(
    app: &mut CleisApp,
    window: &mut Window,
    cx: &mut Context<CleisApp>,
) -> impl IntoElement {
    let t = app.tokens(cx).clone();
    let Phase::Welcome(w) = &app.phase else {
        unreachable!()
    };
    let opened = w.restore.as_ref().filter(|r| r.signed.is_some());
    let login = opened
        .and_then(|r| r.signed.clone())
        .or_else(|| app.github_after.as_ref().map(|n| n.login.clone()))
        .or_else(|| {
            app.cloud_after
                .as_ref()
                .and_then(|(p, _)| p.account().map(str::to_owned))
        });
    // Which account (D-104): Microsoft or Google by their place, GitHub otherwise.
    let account_cloud = app
        .cloud_after
        .as_ref()
        .and_then(|(p, _)| p.cloud())
        .or_else(|| {
            opened
                .and_then(|r| r.remote.as_ref())
                .and_then(|(p, _)| p.cloud())
        })
        .or_else(|| app.cloud.as_ref().map(|c| c.cloud));
    let chosen = if opened.is_some() || app.github_after.is_some() || app.cloud_after.is_some() {
        Some(Start::Account)
    } else {
        w.choice
    };
    let signing = (app.github.is_some() || app.cloud.is_some()) && chosen.is_none();
    let ms_ok = app
        .cloud_hosts
        .microsoft
        .usable(crate::cloud::Cloud::Microsoft);
    let google_ok = app.cloud_hosts.google.usable(crate::cloud::Cloud::Google);
    let signing_with = if app.github.is_some() {
        Some(Provider::GitHub)
    } else {
        app.cloud
            .as_ref()
            .map(|c| crate::cloud::CloudProvider::provider(c.cloud))
    };
    let busy = w.busy;
    let step2 = chosen.is_some();
    // The head of an option: in the middle it chooses; once up, it brings the options back down.
    let head = |c: Option<Start>| {
        move |this: &mut CleisApp, window: &mut Window, cx: &mut Context<CleisApp>| {
            let up = matches!(&this.phase, Phase::Welcome(w) if w.choice.is_some())
                || this.github_after.is_some()
                || this.cloud_after.is_some()
                || matches!(&this.phase, Phase::Welcome(w) if w.restore.is_some());
            if up {
                this.welcome_back(cx);
            } else if let Some(c) = c {
                this.welcome_choose(c, window, cx);
            }
        }
    };
    let providers = |cx: &mut Context<CleisApp>| {
        let acc = |id: &'static str,
                   ico: &str,
                   label: &str,
                   p: Provider,
                   planned: Option<&'static str>,
                   cx: &mut Context<CleisApp>| {
            button(id, &t, BtnKind::Default, true)
                .child(icon(ico, 14., t.text))
                .child(crate::i18n::tr_owned(label))
                .when(signing && signing_with == Some(p), |b| {
                    b.border_color(t.focus)
                })
                .when_some(planned, |b, why| b.opacity(0.45).tooltip(tip(tr(why))))
                // The card under it also takes clicks once it is up: the button keeps its own.
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if planned.is_none() {
                        this.sign_in_elsewhere(p, window, cx)
                    }
                }))
                .test_support()
        };
        let missing = Some("Not available in this build");
        div()
            .flex()
            .gap(px(8.))
            .child(acc(
                "signin-microsoft",
                "window",
                "Microsoft",
                Provider::OneDrive,
                (!ms_ok).then_some(missing).flatten(),
                cx,
            ))
            .child(acc(
                "signin-google",
                "globe",
                "Google",
                Provider::GoogleDrive,
                (!google_ok).then_some(missing).flatten(),
                cx,
            ))
            .child(acc(
                "signin-github",
                "repo",
                "GitHub",
                Provider::GitHub,
                None,
                cx,
            ))
            .into_any_element()
    };
    let account_row = |login: &str, cx: &mut Context<CleisApp>| {
        div()
            .id("signed-as")
            .flex()
            .items_center()
            .gap(px(8.))
            .child(avatar(
                &t,
                &login
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string(),
                20.,
            ))
            .child(if account_cloud.is_some() {
                login.to_owned()
            } else {
                format!("@{login}")
            })
            .child(chip(
                &t,
                Tone::Ok,
                account_cloud.map_or("GitHub", |c| c.name()),
                true,
            ))
            .child(div().flex_1())
            .child(
                button("signed-change", &t, BtnKind::Ghost, true)
                    .child(tr("Change"))
                    .tooltip(tip(tr("Another account or provider")))
                    .on_click(cx.listener(|this, _, _, cx| this.welcome_back(cx)))
                    .test_support(),
            )
            .test_support()
            .into_any_element()
    };
    // D-314 (mockup 100): a vault that exists already comes first, and is alone once chosen.
    let have = chosen == Some(Start::Have);
    let mut options = div().flex().flex_col().gap(px(12.));
    if have || chosen.is_none() {
        options = options.child(option(
            "have-vault",
            &t,
            (have, true),
            (
                "I already have a vault",
                "Made on another computer: in a folder kept on both (Synology Drive, OneDrive, Dropbox…), on a NAS or a server",
                "folder",
            ),
            w.restore
                .as_ref()
                .filter(|_| have)
                .map(|r| have_fields(r, &t, cx).into_any_element()),
            head(Some(Start::Have)),
            cx,
        ));
    }
    let options = options.when(!have, |d| {
        d.child(option(
            "local-only",
            &t,
            (chosen == Some(Start::Local), true),
            ("New vault", "Your vault stays on this computer", "plus"),
            None,
            head(Some(Start::Local)),
            cx,
        ))
        .child(option(
            "sign-in",
            &t,
            (chosen == Some(Start::Account) || signing, step2),
            (
                "Sign in",
                "Your vault follows you to your other computers",
                "user",
            ),
            Some(match &login {
                Some(l) => account_row(l, cx),
                None => providers(cx),
            }),
            head(None),
            cx,
        ))
        .child(option(
            "org-server",
            &t,
            (chosen == Some(Start::Org), true),
            (
                "Join an organization",
                "Shared spaces, on top of your personal vault",
                "server",
            ),
            (chosen == Some(Start::Org))
                .then(|| super::org::join_fields(&w.join, &t, cx).into_any_element()),
            head(Some(Start::Org)),
            cx,
        ))
    });
    // Moving up or down from where they were (mockups 40): half the height of what appears.
    let shift = (w.below_h.get().max(160.) + 16.) / 2.;
    let from = if w.up { shift } else { -shift };
    let options: AnyElement = if w.round == 0 {
        options.into_any_element()
    } else {
        use gpui_kit::AnimationExt;
        options
            .relative()
            .with_animation(
                ElementId::Name(format!("welcome-move-{}", w.round).into()),
                gpui_kit::Animation::new(std::time::Duration::from_millis(PAGE_MS + 40))
                    .with_easing(gpui_kit::ease_out_quint()),
                move |d, v| d.top(px((1. - v) * from)),
            )
            .into_any_element()
    };
    // Joining: how the vault opens appears once the invitation is checked, as after GitHub.
    let ready = chosen != Some(Start::Org) || w.join.info.is_some();
    let below: Option<AnyElement> = (step2 && ready).then(|| {
        let measure = w.below_h.clone();
        let body = match opened {
            None if have => match w.restore.as_ref() {
                Some(r) => have_actions(r, &t, cx),
                None => div(),
            },
            Some(r) => open_here(r, login.as_deref().unwrap_or(""), &t, cx),
            None => create_here(
                w,
                app.github_after.is_some() || app.cloud_after.is_some(),
                &t,
                window,
                cx,
            ),
        };
        crate::ui::page_in(
            format!("welcome-below-{}-{}", w.round, ready),
            div().flex().flex_col().gap(px(16.)).child(body).child(
                gpui_kit::canvas(
                    move |b, _, _| measure.set(f32::from(b.size.height)),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            ),
        )
        .into_any_element()
    });
    let _ = busy;
    let card = div()
        .w(px(460.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.))
                .child(logo(&t, 40.))
                .child(
                    div()
                        .text_size(TEXT_XL)
                        .line_height(px(26.))
                        .font_weight(W_STRONG)
                        .child(tr("Welcome to Cleis")),
                ),
        )
        .child(options)
        .when_some(below, |d, b| d.child(b));
    // The NAS or the server being set up.
    let dlg = w
        .restore
        .as_ref()
        .filter(|r| r.signed.is_none() && have)
        .and_then(|r| r.place.as_ref())
        .map(|d| super::places::place_dialog(d, &t, cx));
    stage(&t, card).relative().when_some(dlg, |d, x| d.child(x))
}

/// Under the options once one is chosen (mockups 40, 40b): how this computer opens the vault,
/// then Create vault.
fn create_here(
    w: &crate::app::Welcome,
    to_account: bool,
    t: &Tokens,
    window: &Window,
    cx: &mut Context<CleisApp>,
) -> Div {
    let busy = w.busy;
    // D-314 (mockup 100, screen 4): a vault is in that folder already: used, not made.
    if let Some(there) = w.there.as_ref().filter(|_| w.custom_place) {
        let when = std::fs::metadata(there)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| crate::format::date(d.as_secs() as i64))
            .unwrap_or_default();
        return div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(notice(
                "first-place-there",
                t,
                tr("A vault is already in this folder"),
                crate::trf!("Changed on {}", when),
                "Cleis can use it on this computer too: nothing is made again",
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(place_choice(w, t, cx))
                    .child(
                        button("use-there", t, BtnKind::Primary, false)
                            .child(tr("Use this vault"))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.use_vault_there(window, cx)),
                            )
                            .test_support(),
                    ),
            );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            section(t)
                .child(opening_choice(w.opening, t, cx))
                // Mockup 37h: the PIN's boxes, then the same again.
                .when(w.opening == crate::opening::Mode::Pin, |d| {
                    let get: super::pin::Get = |app| match &mut app.phase {
                        Phase::Welcome(w) => Some(&mut w.pin),
                        _ => None,
                    };
                    let get2: super::pin::Get = |app| match &mut app.phase {
                        Phase::Welcome(w) => Some(&mut w.pin_confirm),
                        _ => None,
                    };
                    let next: super::pin::Done = |app, window, cx| {
                        if let Phase::Welcome(w) = &app.phase {
                            window.focus(&w.pin_confirm.focus, cx);
                        }
                    };
                    let done: super::pin::Done = |app, window, cx| app.create_vault(window, cx);
                    d.child(super::pin::boxes(
                        "first-pin",
                        &w.pin,
                        t,
                        window,
                        get,
                        next,
                        cx,
                    ))
                    .child(
                        div()
                            .id("first-pin-confirm-label")
                            .flex()
                            .justify_center()
                            .text_size(TEXT_SM)
                            .text_color(t.text_muted)
                            .child(tr("Confirm"))
                            .tooltip(tip(tr("Typed a second time to confirm"))),
                    )
                    .child(super::pin::boxes(
                        "first-pin-confirm",
                        &w.pin_confirm,
                        t,
                        window,
                        get2,
                        done,
                        cx,
                    ))
                })
                .when(w.opening == crate::opening::Mode::Password, |d| {
                    d.child(field(
                        t,
                        "Password",
                        Input::new(&w.password).id("new-password").mask_toggle(),
                    ))
                    .child(field(
                        t,
                        "Confirm",
                        Input::new(&w.confirm).id("confirm-password").mask_toggle(),
                    ))
                })
                .when_some(
                    w.error.clone().map(|e| crate::i18n::tr_dynamic(&e)),
                    |d, e| d.child(div().text_size(TEXT_SM).text_color(t.danger_text).child(e)),
                ),
        )
        // D-211: where the vault goes, on the row of Create vault (no height added).
        .child(
            div().flex().items_center().gap(px(12.)).child(place_choice(w, t, cx)).child(
                button("create", t, BtnKind::Primary, false)
                    .when(busy, |b| b.opacity(0.6))
                    .tooltip(tip(if to_account {
                        tr("Then saved to a private repository cleis-vault on your account")
                    } else {
                        tr("A recovery key is shown next: it opens the vault on another computer")
                    }))
                    .child(if busy {
                        tr("Creating…")
                    } else {
                        tr("Create vault")
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.create_vault(window, cx)))
                    .test_support(),
            ),
        )
}

/// D-211: Cleis' data folder, or a folder of one's choice (its path in the tooltip, and under
/// the switch once chosen).
fn place_choice(w: &crate::app::Welcome, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let custom = w.custom_place;
    let shown = if custom {
        w.place.clone()
    } else {
        crate::folders::data_dir()
    }
    .map(|p| p.display().to_string());
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .id("first-place-label")
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(tr("Vault location"))
                        .when_some(shown.clone(), |d, p| d.tooltip(tip_owned(p)))
                        .test_support(),
                )
                .child(
                    div().flex().child(crate::ui::slide_seg(
                        "first-place",
                        t,
                        usize::from(custom),
                        [
                            (false, "first-place-default", "Default"),
                            (true, "first-place-custom", "Choose…"),
                        ]
                        .map(|(v, id, label)| {
                            crate::ui::seg_option(id, t, custom == v)
                                .px(px(10.))
                                .child(tr(label))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if v {
                                        this.choose_vault_place(cx);
                                    } else if let Phase::Welcome(w) = &mut this.phase {
                                        w.custom_place = false;
                                        w.error = None;
                                        cx.notify();
                                    }
                                }))
                                .test_support()
                                .into_any_element()
                        })
                        .into(),
                    )),
                ),
        )
        .when(custom, |d| {
            d.child(
                div()
                    .id("first-place-path")
                    .text_size(TEXT_XS)
                    .text_color(t.text_muted)
                    .font_family(FONT_MONO)
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(shown.unwrap_or_else(|| tr("No folder chosen").to_owned()))
                    .test_support(),
            )
        })
        // D-314: told by the folder itself when it can be, else by the user.
        .when(custom && w.place.is_some() && w.there.is_none(), |d| {
            d.child(
                div()
                    .id("first-place-synced")
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .text_size(TEXT_SM)
                    .text_color(t.text_muted)
                    .child(crate::ui::tick_box(t, w.synced))
                    .child(tr("Synchronized folder"))
                    .tooltip(tip(tr(
                        "Kept on your other computers by Synology Drive, OneDrive, Dropbox…: Cleis works in its own copy on this computer and keeps the one of this folder in step",
                    )))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Phase::Welcome(w) = &mut this.phase {
                            w.synced = !w.synced;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            )
        })
}

fn tip_owned(
    text: String,
) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    crate::ui::tip(text)
}

impl CleisApp {
    /// D-211: the folder of the vault to make, picked by the system's dialog.
    pub fn choose_vault_place(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Vault location").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(dir) = paths.into_iter().next()
            {
                this.update(cx, |this, cx| this.set_vault_place(dir, cx))
                    .ok();
            }
        })
        .detach();
    }

    /// The folder chosen for the new vault (the dialog, or the tests).
    pub fn set_vault_place(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if let Phase::Welcome(w) = &mut self.phase {
            w.custom_place = true;
            w.there = find_vaults(&dir).into_iter().next();
            w.synced = crate::folders::synced_by(&dir).is_some();
            w.place = Some(dir);
            w.error = None;
            cx.notify();
        }
    }

    /// D-314: the vault found where a new one was to be made, opened here instead.
    pub fn use_vault_there(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Welcome(w) = &self.phase else {
            return;
        };
        let Some(dir) = w.place.clone() else { return };
        self.welcome_choose(Start::Have, window, cx);
        self.restore_found(dir, cx);
        if let Phase::Welcome(w) = &self.phase
            && let Some(r) = &w.restore
        {
            r.password.clone().update(cx, |s, cx| s.focus(window, cx));
        }
    }

    /// Where the vault of another computer is: a folder (chosen beside), a NAS or a server (its
    /// dialog).
    fn have_where(&mut self, p: Provider, window: &mut Window, cx: &mut Context<Self>) {
        if p != Provider::Folder {
            self.open_place(p, window, cx);
            return;
        }
        if let Phase::Welcome(w) = &mut self.phase
            && let Some(r) = w.restore.as_mut()
            && r.remote.take().is_some()
        {
            r.found.clear();
        }
        if let Phase::Welcome(w) = &mut self.phase
            && let Some(r) = w.restore.as_mut()
        {
            r.provider = Some(Provider::Folder);
        }
        cx.notify();
    }
}

/// Signed in, a vault on the account (mockup 40c): opened here with its password or recovery
/// key; while it is looked for, a line says so.
fn open_here(r: &Restore, _login: &str, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let busy = r.busy;
    let place_err = r.place.as_ref().and_then(|p| p.error.clone());
    let label = r
        .remote
        .as_ref()
        .map(|(p, _)| match p {
            crate::remote::RemotePlace::GitHub { repo, .. } => repo.clone(),
            other => other.label(),
        })
        .unwrap_or_default();
    let found = !r.found.is_empty();
    let mut sec = section(t);
    if !found {
        sec = sec.child(match place_err {
            Some(e) => div()
                .text_size(TEXT_SM)
                .text_color(t.danger_text)
                .child(crate::i18n::tr_dynamic(&e))
                .into_any_element(),
            None => div()
                .id("finding-vault")
                .flex()
                .items_center()
                .gap(px(8.))
                .text_color(t.text_muted)
                .child(icon("sync", 14., t.accent_text))
                .child(tr("Finding your vault…"))
                .into_any_element(),
        });
        return div().flex().flex_col().child(sec);
    }
    sec = sec
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon(
                    r.remote
                        .as_ref()
                        .and_then(|(p, _)| p.cloud())
                        .map_or("repo", |c| c.icon()),
                    16.,
                    t.text_muted,
                ))
                .child(
                    div()
                        .flex_1()
                        .font_family(FONT_MONO)
                        .text_size(TEXT_SM)
                        .child(label),
                ),
        )
        // D-96: no password on this vault, its key kept in the account: nothing to type.
        .when(r.account_key.is_none(), |d| {
            d.child(field(
                t,
                "Password or recovery key",
                Input::new(&r.password).id("restore-password").mask_toggle(),
            ))
        })
        .when_some(r.error.clone(), |d, e| {
            d.child(div().text_size(TEXT_SM).text_color(t.danger_text).child(e))
        });
    div().flex().flex_col().gap(px(16.)).child(sec).child(
        div().flex().justify_end().child(
            button("restore-go", t, BtnKind::Primary, false)
                .when(busy, |b| b.opacity(0.6))
                .child(if busy {
                    tr("Opening…")
                } else {
                    tr("Open vault")
                })
                .on_click(cx.listener(|this, _, window, cx| this.restore_vault(window, cx)))
                .test_support(),
        ),
    )
}

impl CleisApp {
    /// An option chosen in the middle of the first screen: the options move up and how the vault
    /// opens appears under them (mockups 40).
    pub fn welcome_choose(&mut self, c: Start, window: &mut Window, cx: &mut Context<Self>) {
        if c == Start::Have {
            self.start_restore(window, cx);
        }
        if let Phase::Welcome(w) = &mut self.phase {
            w.choice = Some(c);
            w.org = c == Start::Org;
            w.error = None;
            w.round += 1;
            w.up = true;
            if w.opening == crate::opening::Mode::Password && c == Start::Local {
                let pw = w.password.clone();
                pw.update(cx, |s, cx| s.focus(window, cx));
            }
        }
        cx.notify();
    }

    /// Changing one's mind: the options come back down, nothing under them.
    pub fn welcome_back(&mut self, cx: &mut Context<Self>) {
        self.github = None;
        self.github_after = None;
        if let Some(c) = self.cloud.take().and_then(|c| c.cancel) {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.cloud_after = None;
        if let Phase::Welcome(w) = &mut self.phase {
            w.choice = None;
            w.org = false;
            w.restore = None;
            w.error = None;
            w.round += 1;
            w.up = false;
        }
        cx.notify();
    }
}

impl CleisApp {
    pub fn start_restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        if let Phase::Welcome(w) = &mut self.phase {
            w.restore = Some(Restore {
                provider: Some(Provider::Folder),
                dir: None,
                found: vec![],
                chosen: 0,
                password,
                error: None,
                busy: false,
                place: None,
                remote: None,
                signed: None,
                account_key: None,
            });
        }
        cx.notify();
    }

    fn restore_choose(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Open").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(dir) = paths.into_iter().next()
            {
                this.update(cx, |this, cx| this.restore_found(dir, cx)).ok();
            }
        })
        .detach();
        cx.notify();
    }

    /// Lists the vaults of the chosen folder ([`find_vaults`]).
    pub fn restore_found(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if let Phase::Welcome(w) = &mut self.phase
            && let Some(r) = w.restore.as_mut()
        {
            r.provider = Some(Provider::Folder);
            r.remote = None;
            r.found = find_vaults(&dir);
            r.dir = Some(dir);
            r.chosen = 0;
            r.error = None;
        }
        cx.notify();
    }

    /// Copies the vault from the place to this computer, opens it, and keeps the place as its
    /// sync place. A wrong password leaves nothing behind.
    pub fn restore_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Welcome(w) = &mut self.phase else {
            return;
        };
        let Some(r) = w.restore.as_mut() else { return };
        let Some(src) = r.found.get(r.chosen).cloned() else {
            return;
        };
        if r.busy || r.in_use() {
            return;
        }
        let pw = r.password.read(cx).value().to_string();
        let account_key = r.account_key.clone();
        let had_key = account_key.is_some();
        let provider = r.provider.unwrap_or_default();
        let remote = r.remote.clone();
        r.busy = true;
        r.error = None;
        cx.notify();
        let dest = self.path.clone();
        cx.spawn_in(window, async move |this, cx| {
            let d2 = dest.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    if let Some(dir) = d2.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    if d2.exists() {
                        return Err(tr("A vault already exists on this computer").to_owned());
                    }
                    std::fs::copy(&src, &d2).map_err(|e| e.to_string())?;
                    // D-96: the key kept in the account; this computer then opens with nothing.
                    if let Some(k) = &account_key {
                        let v = k.open(&d2);
                        let v = v.and_then(|v| {
                            crate::opening::set_nothing(&d2, &v)?;
                            Ok(v)
                        });
                        if v.is_err() {
                            let _ = std::fs::remove_file(&d2);
                            crate::opening::forget(&d2);
                        }
                        return v.map(|v| (v, src));
                    }
                    // The password, or the recovery key typed in its place (D-76).
                    let v = cleis_store::LockedVault::open(&d2)
                        .and_then(|l| {
                            if cleis_store::parse_recovery(&pw).is_some() {
                                l.unlock_recovery(&pw).or_else(|_| {
                                    cleis_store::LockedVault::open(&d2).and_then(|l| l.unlock(&pw))
                                })
                            } else {
                                l.unlock(&pw)
                            }
                        })
                        .map_err(|e| e.to_string());
                    if v.is_err() {
                        let _ = std::fs::remove_file(&d2);
                    }
                    v.map(|v| (v, src))
                })
                .await;
            this.update_in(cx, |this, window, cx| match res {
                Ok((v, src)) => {
                    let mut cfg = crate::sync::SyncConfig {
                        place: Some(src.clone()),
                        provider,
                        key_sent: had_key,
                        ..Default::default()
                    };
                    if let Some((place, secret)) = remote {
                        let cache = crate::sync::remote_cache(&dest);
                        let _ = std::fs::rename(&src, &cache);
                        let _ = v.set_org_setting(&cfg.secret_key(), &Some(secret));
                        cfg.place = Some(cache);
                        cfg.remote = Some(place);
                    }
                    crate::sync::save_config(&dest, &cfg);
                    this.enter(v, window, cx);
                }
                Err(e) => {
                    if let Phase::Welcome(w) = &mut this.phase
                        && let Some(r) = w.restore.as_mut()
                    {
                        r.busy = false;
                        r.error = Some(e.into());
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
