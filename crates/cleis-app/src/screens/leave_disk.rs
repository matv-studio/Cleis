//! Mockup 91 (8), S-13: Cleis 0.5.3 keeps nothing of an organization reached on a server on this
//! computer. At the first start, once per organization: compared with the server, what it lacks
//! or holds older sent, then everything of the organization erased from the vault file (and its
//! pieces from the Stack folder); it comes back from the server, in memory only. Close stays off
//! until it is done; the server out of reach: nothing erased, tried again at the next start.
//!
//! 21/12/2026: shown like the organization's lock card, in its places only (its Vault, its
//! Library sections, its Team planning, Billing), never over the whole window: the rest of the
//! vault stays usable meanwhile.

use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, div, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Comparing,
    Sending,
    Erasing,
    /// Erased here; the organization comes back from the server.
    Reloading,
    Done,
    /// The server did not answer: nothing erased.
    Unreached,
}

#[derive(Clone, Debug)]
pub struct LeaveDisk {
    /// The organization's key.
    pub org: String,
    pub name: String,
    /// Rows the vault file held at the start.
    pub on_disk: u64,
    /// Rows sent to the server meanwhile.
    pub sent: u64,
    pub step: Step,
    /// Closed by the person (shown again at the next start if not done).
    pub closed: bool,
}

/// Before a sync of `key`: an organization on a server whose spaces are still in the vault file
/// starts its move to memory; one already out of the file is kept in memory at once.
pub fn before_sync(s: &mut Session, key: &str) {
    let Some(o) = s.org.as_ref() else { return };
    if o.m.in_folder() || s.vault.is_volatile_org(key) {
        return;
    }
    match s.vault.org_spaces_on_disk(key) {
        Ok(0) => s.vault.set_volatile(key),
        Ok(_) => {
            if s.leave_disk
                .as_ref()
                .is_none_or(|l| l.org != key && l.closed)
            {
                let on_disk = s.vault.org_on_disk(key).map(|x| x.0).unwrap_or(0);
                s.leave_disk = Some(LeaveDisk {
                    org: key.to_owned(),
                    name: o.m.name.clone(),
                    on_disk,
                    sent: 0,
                    step: Step::Comparing,
                    closed: false,
                });
            }
        }
        Err(_) => {}
    }
}

/// After a sync of `key` that reached the server (`sent`: rows it took): more to send, or
/// everything held by the server and erased here, or the full copy back in memory.
pub fn after_sync(s: &mut Session, key: &str, sent: usize, refused: bool) {
    let Some(l) = s.leave_disk.as_mut().filter(|l| l.org == key) else {
        return;
    };
    if s.vault.is_volatile_org(key) {
        if l.step == Step::Reloading {
            let more = s.org.as_ref().is_some_and(|o| o.again);
            if !more {
                l.step = Step::Done;
            }
        }
        return;
    }
    l.sent += sent as u64;
    let waiting = refused
        || s.vault.org_has_dirty(key).unwrap_or(true)
        || !s
            .vault
            .org_unsent_purges(key)
            .unwrap_or_default()
            .is_empty();
    if waiting {
        l.step = Step::Sending;
        if let Some(o) = s.org.as_mut() {
            o.again = true;
        }
        return;
    }
    l.step = Step::Erasing;
    match s.vault.forget_org_here(key) {
        Ok(_) => {
            s.vault.set_volatile(key);
            l.step = Step::Reloading;
            // Everything again, from the start, in memory.
            if let Some(o) = s.org.as_mut() {
                o.again = true;
                o.full.clear();
                o.full_after = None;
            }
        }
        Err(_) => l.step = Step::Sending,
    }
}

/// The server did not answer during the move: nothing erased (said, Close on).
pub fn unreached(s: &mut Session, key: &str) {
    if let Some(l) = s.leave_disk.as_mut().filter(|l| l.org == key)
        && !s.vault.is_volatile_org(key)
    {
        l.step = Step::Unreached;
    }
}

fn line(t: &Tokens, state: u8, title: String, detail: String) -> gpui_kit::Div {
    // 0: to come, 1: running, 2: done.
    let mark = div()
        .size(px(18.))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .mt(px(1.))
        .bg(match state {
            2 => t.success_text.opacity(0.14),
            1 => t.accent_soft,
            _ => t.surface_active,
        })
        .child(match state {
            2 => icon("check", 11., t.success_text).into_any_element(),
            1 => div()
                .text_size(TEXT_XS)
                .text_color(t.accent_text)
                .child("…")
                .into_any_element(),
            _ => div().into_any_element(),
        });
    div().flex().gap(px(10.)).items_start().child(mark).child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .when(state > 0, |d| d.font_weight(W_STRONG))
                    .when(state == 0, |d| d.text_color(t.text_muted))
                    .child(title),
            )
            .when(!detail.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.text_faint)
                        .child(detail),
                )
            }),
    )
}

/// The organization moving its data to the server, while its card is up.
pub fn leaving(s: &Session) -> Option<&str> {
    s.leave_disk
        .as_ref()
        .filter(|l| !l.closed)
        .map(|l| l.org.as_str())
}

/// The space belongs to the organization moving its data (its places show the card).
pub fn holds(s: &Session, space: cleis_core::SpaceId) -> bool {
    leaving(s).is_some_and(|k| s.org_of(space).is_some_and(|o| o.m.key() == k))
}

/// The card, in the place of the organization's items, centred like its lock card.
pub fn card(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> impl IntoElement {
    div()
        .id("leave-disk-place")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.))
        .children(body(s, t, cx))
}

fn body(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<impl IntoElement> {
    let l = s.leave_disk.as_ref().filter(|l| !l.closed)?;
    let at = match l.step {
        Step::Comparing | Step::Unreached => 0,
        Step::Sending => 1,
        Step::Erasing | Step::Reloading => 2,
        Step::Done => 4,
    };
    let state = |i: usize| -> u8 {
        if at > i {
            2
        } else if at == i && l.step != Step::Unreached {
            1
        } else {
            0
        }
    };
    let finished = matches!(l.step, Step::Done | Step::Unreached);
    let body = dialog_box(t)
        .id("leave-disk")
        .w(px(560.))
        .max_w_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .font_weight(W_STRONG)
                .text_size(TEXT_LG)
                .child(icon("cloud", 16., t.text))
                .child(tr("Moving local data to server")),
        )
        .child(line(
            t,
            state(0),
            tr("Compared with the server").to_string(),
            crate::i18n::plural(l.on_disk as usize, "{} item here", "{} items here"),
        ))
        .child(line(
            t,
            state(1),
            tr("Sent to the server what it did not have, or older").to_string(),
            if l.sent > 0 {
                crate::i18n::plural(l.sent as usize, "{} change", "{} changes")
            } else {
                String::new()
            },
        ))
        .child(line(
            t,
            state(2),
            crate::trf!("Erasing {} from this computer", l.name),
            tr("Items, contacts, pages, files, calendar, the Stack folder's copy").to_string(),
        ))
        .child(line(t, state(3), tr("Done").to_string(), String::new()))
        .child(
            div()
                .pt(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(TEXT_SM)
                        .text_color(if l.step == Step::Unreached {
                            t.warning_text
                        } else {
                            t.text_faint
                        })
                        .when(l.step == Step::Unreached, |d| {
                            d.child(tr(
                                "Server not reached: nothing erased, tried again at the next start",
                            ))
                        }),
                )
                .child(
                    button("leave-disk-close", t, BtnKind::Primary, false)
                        .when(!finished, |b| b.opacity(0.4))
                        .child(tr("Close"))
                        .when(finished, |b| {
                            b.on_click(cx.listener(|this, _, _, cx| {
                                if let Some(s) = this.session()
                                    && let Some(l) = s.leave_disk.as_mut()
                                {
                                    l.closed = true;
                                }
                                cx.notify();
                            }))
                        })
                        .test_support(),
                ),
        );
    Some(body.test_support())
}
