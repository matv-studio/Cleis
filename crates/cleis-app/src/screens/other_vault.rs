//! A sync place that holds another vault (D-172): this computer started on its own vault, then
//! was connected to an account where a vault already was. Nothing made here: the account's vault
//! is taken at once. Otherwise the person chooses: both merged, the same ones replaced by this
//! computer's, or the account's vault used (this computer's kept in a dated backup).

use crate::app::{CleisApp, Phase};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, SharedString, Window, div, px};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Everything of both kept.
    Merge,
    /// Both kept; what is the same in both (an item's name, login, address…) is this computer's.
    MergeReplace,
    /// The account's vault on this computer; what was here goes to a dated backup.
    UseOnline,
}

pub struct Ask {
    /// The vault read from the place.
    pub copy: PathBuf,
    /// Where it is, as shown ("Google Drive").
    pub place: String,
    /// Nothing made on this computer yet: taken without asking.
    pub empty: bool,
    pub choice: Choice,
    /// The account vault's master password (merges open it here).
    pub password: Option<Entity<InputState>>,
    pub error: Option<SharedString>,
    pub busy: bool,
    /// `empty`: already under way.
    pub started: bool,
}

/// The message a sync gives when the other copy is another vault.
pub fn is_other_vault(err: &str) -> bool {
    err == cleis_store::StoreError::OtherVault.to_string()
}

pub fn dialog(app: &CleisApp, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let Phase::Main(s) = &app.phase else {
        return None;
    };
    let a = s.other_vault.as_ref()?;
    if a.empty {
        return None;
    }
    let option = |id: &'static str, c: Choice, label: &'static str, hint: &'static str| {
        let on = a.choice == c;
        div()
            .id(id)
            .p(px(10.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded(RADIUS_MD)
            .border_1()
            .border_color(if on { t.accent_text } else { t.line })
            .bg(if on {
                t.accent_soft
            } else {
                gpui_kit::transparent_black()
            })
            .cursor_pointer()
            .child(
                div()
                    .size(px(14.))
                    .flex_none()
                    .rounded_full()
                    .border_1()
                    .border_color(if on { t.accent_text } else { t.line_strong })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(on, |d| {
                        d.child(div().size(px(6.)).rounded_full().bg(t.accent_text))
                    }),
            )
            .child(div().flex_1().child(tr(label)))
            .tooltip(tip(tr(hint)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.session()
                    && let Some(a) = s.other_vault.as_mut()
                {
                    a.choice = c;
                    a.error = None;
                }
                cx.notify();
            }))
            .test_support()
    };
    let merging = a.choice != Choice::UseOnline;
    let card = dialog_box(t)
        .w(px(460.))
        .child(
            div()
                .text_size(TEXT_LG)
                .line_height(px(20.))
                .font_weight(W_MEDIUM)
                .child(crate::trf!("{} already holds a vault", a.place)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(option(
                    "ov-merge",
                    Choice::Merge,
                    "Merge both vaults",
                    "Everything of both is kept: what is in both twice",
                ))
                .child(option(
                    "ov-replace",
                    Choice::MergeReplace,
                    "Merge, this computer's version replaces the same items",
                    "Items with the same name, login and address, contacts with the same name and e-mail, the same events and tasks: this computer's are kept",
                ))
                .child(option(
                    "ov-online",
                    Choice::UseOnline,
                    "Use the online vault on this computer",
                    "This computer's vault goes to a dated backup (Settings › Sync & backups)",
                )),
        )
        .when_some(a.password.clone().filter(|_| merging), |d, p| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(TEXT_XS)
                            .font_weight(W_MEDIUM)
                            .text_color(t.text_muted)
                            .child(tr("Master password of the online vault")),
                    )
                    .child(Input::new(&p).id("ov-password").mask_toggle()),
            )
        })
        .when_some(a.error.clone(), |d, e| {
            d.child(div().text_size(TEXT_SM).text_color(t.danger_text).child(e))
        })
        .child(
            div()
                .pt(px(8.))
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    button("ov-cancel", t, BtnKind::Default, false)
                        .child(tr("Disconnect the place"))
                        .tooltip(tip(tr("Nothing changes on this computer or online")))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.session() {
                                s.other_vault = None;
                            }
                            this.disconnect_sync(cx);
                        }))
                        .test_support(),
                )
                .child(
                    button("ov-go", t, BtnKind::Primary, false)
                        .when(a.busy, |b| b.opacity(0.6))
                        .child(if a.busy {
                            tr("Working…")
                        } else {
                            tr("Continue")
                        })
                        .on_click(cx.listener(|this, _, window, cx| this.other_vault_go(window, cx)))
                        .test_support(),
                ),
        );
    Some(
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(t.overlay)
            .child(div().id("other-vault").occlude().child(card).test_support()),
    )
}

impl CleisApp {
    /// The sync found another vault at the main place.
    pub fn other_vault_found(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        if s.other_vault.is_some() {
            return;
        }
        let Some(copy) = s.sync.place.clone() else {
            return;
        };
        let empty = s.vault.holds_nothing().unwrap_or(false);
        s.other_vault = Some(Ask {
            copy,
            place: s.sync.provider.name().to_owned(),
            empty,
            choice: Choice::Merge,
            password: None,
            error: None,
            busy: false,
            started: false,
        });
        cx.notify();
    }

    /// Its password box (made with the window); a vault with nothing in it takes the account's
    /// vault at once.
    pub fn ensure_other_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(a) = s.other_vault.as_mut() else {
            return;
        };
        if a.empty {
            if !a.started {
                a.started = true;
                cx.defer_in(window, |this, window, cx| this.use_online(window, cx));
            }
            return;
        }
        if a.password.is_none() {
            let p = crate::app::password_input(window, cx, "");
            a.password = Some(p);
        }
    }

    pub fn other_vault_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(a) = s.other_vault.as_mut() else {
            return;
        };
        if a.busy {
            return;
        }
        if a.choice == Choice::UseOnline {
            self.use_online(window, cx);
            return;
        }
        let pw = a
            .password
            .as_ref()
            .map(|p| p.read(cx).value().to_string())
            .unwrap_or_default();
        if pw.is_empty() {
            a.error = Some(tr("Type the master password of the online vault").into());
            cx.notify();
            return;
        }
        a.busy = true;
        a.error = None;
        let (copy, replace) = (a.copy.clone(), a.choice == Choice::MergeReplace);
        cx.notify();
        let p2 = pw.clone();
        let task = cx.background_spawn(async move {
            cleis_store::LockedVault::open(&copy).and_then(|l| l.unlock(&p2))
        });
        cx.spawn_in(window, async move |this, cx| {
            let online = task.await;
            this.update_in(cx, |this, window, cx| {
                let fail = |this: &mut CleisApp, msg: SharedString, cx: &mut Context<CleisApp>| {
                    if let Some(s) = this.session()
                        && let Some(a) = s.other_vault.as_mut()
                    {
                        a.busy = false;
                        a.error = Some(msg);
                    }
                    cx.notify();
                };
                let mut online = match online {
                    Ok(v) => v,
                    Err(cleis_store::StoreError::WrongPassword) => {
                        return fail(this, tr("Wrong password").into(), cx);
                    }
                    Err(e) => return fail(this, e.to_string().into(), cx),
                };
                let Some(s) = this.session() else { return };
                if let Err(e) = online.import_from(&s.vault, replace) {
                    return fail(this, e.to_string().into(), cx);
                }
                drop(online);
                this.take_online(Some(pw.clone()), window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The account's vault, as it is, on this computer.
    fn use_online(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_online(None, window, cx);
    }

    /// The place's vault (merged or not) becomes this computer's: this one backed up, then
    /// replaced; opened at once when its password is known, else the unlock screen asks it.
    fn take_online(
        &mut self,
        password: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.flush_edits(cx);
        let path = self.path.clone();
        let Some(s) = self.session() else { return };
        let Some(a) = s.other_vault.take() else {
            return;
        };
        if !a.empty {
            let dir = crate::sync::backups_dir(&path);
            let _ = std::fs::create_dir_all(&dir);
            let file = dir.join(format!(
                "vault-{}.cleis",
                crate::sync::stamp(cleis_core::now())
            ));
            if let Err(e) = s.vault.copy_to(&file) {
                s.other_vault = Some(Ask {
                    error: Some(crate::trf!("Not backed up: {}", e).into()),
                    busy: false,
                    ..a
                });
                cx.notify();
                return;
            }
        }
        // The vault closed before its file is replaced; ways of opening it made for the old
        // keys go (PIN, Hello: set again for the new vault).
        let old = self.show_unlock_taking(window, cx);
        drop(old);
        let tmp = path.with_extension("adopt");
        let done = std::fs::copy(&a.copy, &tmp).and_then(|_| std::fs::rename(&tmp, &path));
        crate::opening::forget(&path);
        let place = a.place.clone();
        if let Phase::Unlock(u) = &mut self.phase {
            u.has_password = true;
            u.mode = crate::opening::Mode::Password;
            u.error = Some(match &done {
                Ok(()) => crate::trf!(
                    "The vault from {} is on this computer: type its master password",
                    place
                )
                .into(),
                Err(e) => crate::trf!("Not replaced: {}", e).into(),
            });
        }
        cx.notify();
        if let (Ok(()), Some(pw)) = (done, password) {
            if let Phase::Unlock(u) = &mut self.phase {
                u.password.update(cx, |i, cx| i.set_value(pw, window, cx));
            }
            self.unlock(window, cx);
        }
    }
}
