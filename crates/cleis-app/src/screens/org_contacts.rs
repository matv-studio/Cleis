//! Settings › <organization> › Contacts (mockup 69d): the organization's contacts kept in a
//! mailbox (Outlook, Google), Read only or Read and write, folder by folder.

use super::org::head;
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::mailbox::{MailboxUi, of_shown, org_folders};
use crate::theme::*;
use crate::ui::*;
use cleis_core::mailbox::Service;
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, deferred, div, px};

/// The page's id (its name in the navigation: Contacts).
pub const ORG_CONTACTS: &str = "Organization contacts";

fn toggle_menu(app: &mut CleisApp, which: &'static str, cx: &mut Context<CleisApp>) {
    if let Some(s) = app.session() {
        s.mailbox.menu = if s.mailbox.menu == Some(which) {
            None
        } else {
            Some(which)
        };
    }
    cx.notify();
}

pub fn page(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let ui: &MailboxUi = &s.mailbox;
    let m = of_shown(s);
    let mut card = section(t).child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(section_title(t, tr("Mailbox")))
            .child(hint(
                "mbox-info",
                t,
                "The organization's contacts kept in this mailbox: a contact made or changed on one side shows on the other at the next sync (every few minutes); deleted on one side, it goes to the other side's trash. Its fields are copied as they are; Outlook's categories are the labels. Its sign-in is kept sealed in the organization: any admin's Cleis syncs it.",
            )),
    );
    let Some(m) = m else {
        let menu = menu_box(t)
            .top(px(32.))
            .right_0()
            .w(px(220.))
            .child(
                menu_item(
                    "mbox-microsoft",
                    t,
                    Some("mail"),
                    tr("Microsoft (Outlook)").to_owned(),
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| this.mailbox_ask(Service::Outlook, cx)))
                .test_support(),
            )
            .child(
                menu_item(
                    "mbox-google",
                    t,
                    Some("mail"),
                    tr("Google").to_owned(),
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| this.mailbox_ask(Service::Google, cx)))
                .test_support(),
            );
        card = card.child(
            row(t, true)
                .child(
                    div()
                        .flex_1()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(tr(if ui.busy { "Signing in…" } else { "None" })),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            button("mbox-connect", t, BtnKind::Default, true)
                                .child(icon("plus", 13., t.text_muted))
                                .child(tr("Connect a mailbox"))
                                .on_click(
                                    cx.listener(|this, _, _, cx| toggle_menu(this, "connect", cx)),
                                )
                                .test_support(),
                        )
                        .when(ui.menu == Some("connect"), |d| {
                            d.child(deferred(crate::ui::drop_in(menu)))
                        }),
                ),
        );
        return div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(head(t, "Mailbox"))
            .child(card.when_some(ui.error.clone(), |d, e| d.child(error_line(t, &e))))
            .child(super::outside::subscriptions_card(s, t, cx));
    };
    let service = match m.service {
        Service::Outlook => "Outlook",
        Service::Google => "Google",
    };
    let login = card.child(mailbox_row(ui, &m, t, cx));
    // 13/12/2026: the contacts in a card of their own, under the subscriptions for everyone.
    let mut card = section(t).child(section_title(t, tr("Contacts")));
    // Mockup 73e: the switch of the contacts (the calendars have theirs below).
    let on = m.contacts_on;
    card = card.child(
        row(t, false)
            .child(
                div()
                    .flex_1()
                    .font_weight(W_MEDIUM)
                    .child(tr("Contacts → Organization contacts")),
            )
            .child(
                switch("mbox-con-on", t, on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.mailbox_with(|m| m.contacts_on = !on, cx)
                    }))
                    .test_support(),
            ),
    );
    // Read only: the mailbox is the source; Read and write: Cleis' changes go there too.
    let write = m.write;
    let mut seg = super::agenda::SegBox::new("mbox-write");
    seg = seg.opt(
        super::agenda::seg_button("mbox-ro", t, "Read only", !write)
            .on_click(cx.listener(|this, _, _, cx| this.mailbox_with(|m| m.write = false, cx)))
            .test_support(),
        !write,
    );
    seg = seg.opt(
        super::agenda::seg_button("mbox-rw", t, "Read and write", write)
            .on_click(cx.listener(|this, _, _, cx| this.mailbox_with(|m| m.write = true, cx)))
            .test_support(),
        write,
    );
    card = card.child(
        row(t, false)
            .child(
                div()
                    .id("mbox-access")
                    .flex_1()
                    .child(tr("Access"))
                    .tooltip(tip(tr(
                        "Read only: the mailbox's contacts come to Cleis. Read and write: what changes in Cleis goes to the mailbox too",
                    ))),
            )
            .child(div().flex().child(seg.build(t))),
    );
    // The folders linked.
    let folders = org_folders(s);
    // Mockup 88c: with several shared mailboxes, a folder is linked into one of them.
    let boxes = m.all_shared();
    let many = boxes.len() > 1;
    let cols = |d: Div| d.flex().items_center().gap(px(12.));
    let mut table = div().flex().flex_col().child(
        cols(row(t, false))
            .text_size(TEXT_XS)
            .text_color(t.text_faint)
            .child(div().w(px(200.)).child(tr("Cleis folder")))
            .child(div().flex_1().child(crate::trf!("{} folder", service)))
            .child(div().w(px(60.)).flex().justify_end().child(tr("Contacts")))
            .child(div().w(px(24.))),
    );
    for (i, f) in m.folders.iter().enumerate() {
        let name = folders
            .iter()
            .find(|x| x.id == f.space)
            .map(|x| crate::i18n::tr_dynamic(&x.name).to_string())
            .unwrap_or_else(|| tr("Folder").into());
        let n = s.contacts.iter().filter(|c| c.space == f.space).count();
        let space = f.space;
        table = table.child(
            cols(row(t, false))
                .id(SharedString::from(format!("mbox-folder-{i}")))
                .group("mbox-row")
                .child(
                    div()
                        .w(px(200.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon("folder", 14., t.text_muted))
                        .child(div().truncate().child(name)),
                )
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_color(t.text_muted)
                        .child(if many {
                            let at = if f.from.is_empty() {
                                m.shared_or_account()
                            } else {
                                f.from.as_str()
                            };
                            format!("{at} › {}", f.remote_name)
                        } else {
                            f.remote_name.clone()
                        }),
                )
                .child(
                    div()
                        .w(px(60.))
                        .flex()
                        .justify_end()
                        .text_color(t.text_muted)
                        .child(n.to_string()),
                )
                .child(
                    icon_button(SharedString::from(format!("mbox-unlink-{i}")), t, "x", true)
                        .tooltip(tip(tr("Unlink: the contacts stay on both sides")))
                        .on_click(cx.listener(move |this, _, _, cx| this.mailbox_unlink(space, cx)))
                        .test_support(),
                )
                .test_support(),
        );
    }
    let free: Vec<_> = folders
        .iter()
        .filter(|x| !m.folders.iter().any(|f| f.space == x.id))
        .collect();
    let mut menu = menu_box(t)
        .top(px(32.))
        .left_0()
        .w(px(if many { 320. } else { 240. }));
    for (bi, from) in if many {
        boxes
            .iter()
            .map(String::as_str)
            .enumerate()
            .collect::<Vec<_>>()
    } else {
        vec![(0, "")]
    } {
        if many {
            menu = menu.child(
                div()
                    .px(px(10.))
                    .pt(px(if bi == 0 { 4. } else { 10. }))
                    .pb(px(4.))
                    .text_size(TEXT_XS)
                    .text_color(t.text_faint)
                    .child(from.to_owned()),
            );
        }
        // The first mailbox is the record's own (`from` empty).
        let from = if bi == 0 {
            String::new()
        } else {
            from.to_owned()
        };
        for x in &free {
            let id = x.id;
            let from = from.clone();
            menu = menu.child(
                menu_item(
                    SharedString::from(format!("mbox-link-{bi}-{id}")),
                    t,
                    Some("folder"),
                    crate::i18n::tr_dynamic(&x.name).to_string(),
                    false,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.mailbox_link(id, from.clone(), cx)),
                )
                .test_support(),
            );
        }
    }
    table = table.child(
        row(t, false).child(
            div()
                .relative()
                .child(
                    button("mbox-link", t, BtnKind::Ghost, !free.is_empty())
                        .child(icon("plus", 13., t.text_muted))
                        .child(tr("Link a folder"))
                        .tooltip(tip(tr("A folder not listed stays in Cleis only")))
                        .on_click(cx.listener(|this, _, _, cx| toggle_menu(this, "link", cx)))
                        .test_support(),
                )
                .when(ui.menu == Some("link") && !free.is_empty(), |d| {
                    d.child(deferred(crate::ui::drop_in(menu)))
                }),
        ),
    );
    card = card.child(table);
    let err = ui.error.clone().or(m.last_error.clone());
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(head(t, "Mailbox"))
        .child(login.when_some(err, |d, e| d.child(error_line(t, &e))))
        .child(super::outside::subscriptions_card(s, t, cx))
        .child(card)
}

/// The mailbox's line (mockups 69d, 73e): its address, who synced it last, Sync now and
/// Disconnect.
fn mailbox_row(
    ui: &MailboxUi,
    m: &cleis_core::mailbox::Mailbox,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Div {
    let service = match m.service {
        Service::Outlook => "Outlook",
        Service::Google => "Google",
    };
    let state = if ui.busy {
        tr("Syncing…").to_owned()
    } else if m.last_at == 0 {
        crate::trf!("{} · not synced yet", service)
    } else if m.last_by.is_empty() {
        crate::trf!("{} · synced {}", service, super::sync::ago(m.last_at))
    } else {
        crate::trf!(
            "{} · synced {} by {}",
            service,
            super::sync::ago(m.last_at),
            m.last_by
        )
    };
    row(t, true)
        .h(px(52.))
        .child(icon("mail", 16., t.text_muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("mbox-account")
                        .truncate()
                        .font_weight(W_MEDIUM)
                        .child(m.shared_or_account().to_owned())
                        .test_support(),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(state),
                ),
        )
        .when_some(m.last_error.clone(), |d, _| {
            d.child(chip(t, Tone::Warn, tr("Not reached"), false))
        })
        .child(
            button("mbox-sync", t, BtnKind::Ghost, true)
                .child(tr("Sync now"))
                .on_click(cx.listener(|this, _, _, cx| this.mailbox_sync_told(cx)))
                .test_support(),
        )
        .child(
            button("mbox-disconnect", t, BtnKind::Default, true)
                .child(tr("Disconnect"))
                .on_click(cx.listener(|this, _, _, cx| this.mailbox_disconnect(cx)))
                .test_support(),
        )
}

fn error_line(t: &Tokens, e: &str) -> Div {
    div()
        .text_size(TEXT_SM)
        .text_color(t.danger_text)
        .child(crate::i18n::tr_dynamic(e).to_string())
}

/// Mockup 88c: Connect a mailbox › a provider: what the mailbox is used for, before the
/// browser. Shared mailboxes last (Microsoft only); ticked, one line per mailbox.
pub fn ask_dialog(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let a = s.mailbox.ask.as_ref()?;
    let ms = a.service == Service::Outlook;
    let tick_row = |id: &'static str, on: bool, label: &'static str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .child(tick_box(t, on))
            .child(tr(label))
    };
    let contacts = a.contacts;
    let write = a.write;
    let mut seg = super::agenda::SegBox::new("mbox-ask-access");
    for (k, label, on) in [("ro", "Read", !write), ("rw", "Read and write", write)] {
        let to = k == "rw";
        seg = seg.opt(
            super::agenda::seg_button(if to { "mbox-ask-rw" } else { "mbox-ask-ro" }, t, label, on)
                .on_click(
                    cx.listener(move |this, _, _, cx| this.mailbox_ask_with(|a| a.write = to, cx)),
                )
                .test_support(),
            on,
        );
    }
    let line = |d: Div| d.min_h(px(28.)).flex().items_center().gap(px(10.));
    let mut body = dialog_box(t)
        .w(px(440.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(icon("mail", 16., t.text_muted))
                .child(
                    div()
                        .text_size(TEXT_LG)
                        .line_height(px(20.))
                        .font_weight(W_MEDIUM)
                        .child(crate::trf!(
                            "Sign in with {}",
                            if ms { "Microsoft" } else { "Google" }
                        )),
                ),
        )
        .child(
            line(div())
                .child(
                    tick_row("mbox-ask-contacts", contacts, "Organization contacts")
                        .flex_1()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.mailbox_ask_with(|a| a.contacts = !contacts, cx)
                        }))
                        .test_support(),
                )
                .child(
                    div()
                        .flex()
                        .when(!contacts, |d| d.opacity(0.5))
                        .child(seg.build(t)),
                ),
        );
    if ms {
        let invites = a.invites;
        body = body.child(
            line(div())
                .child(
                    tick_row("mbox-ask-invites", invites, "Email invitations")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.mailbox_ask_with(|a| a.invites = !invites, cx)
                        }))
                        .test_support(),
                )
                .child(hint(
                    "mbox-ask-invites-info",
                    t,
                    "Sent by an admin's Cleis, from this mailbox",
                )),
        );
        let on = a.shared_on;
        body = body.child(
            line(div()).child(
                tick_row("mbox-ask-shared", on, "Shared mailboxes")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.mailbox_ask_with(|a| a.shared_on = !on, cx)
                    }))
                    .test_support(),
            ),
        );
        if on {
            let mut list = div().pl(px(26.)).flex().flex_col().gap(px(8.));
            for (i, input) in a.shared.iter().enumerate() {
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div().flex_1().child(
                                gpui_kit::component::input::Input::new(input)
                                    .id(SharedString::from(format!("mbox-ask-addr-{i}"))),
                            ),
                        )
                        .child(
                            icon_button(
                                SharedString::from(format!("mbox-ask-drop-{i}")),
                                t,
                                "trash",
                                true,
                            )
                            .tooltip(tip(tr("Remove")))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.mailbox_ask_drop(i, cx)),
                            )
                            .test_support(),
                        ),
                );
            }
            list = list.child(
                div().flex().child(
                    button("mbox-ask-add", t, BtnKind::Ghost, false)
                        .child(icon("plus", 13., t.text_muted))
                        .child(tr("Add a shared mailbox"))
                        .tooltip(tip(tr(
                            "The account signed in needs Full access and Send as on it",
                        )))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.mailbox_ask_with(|a| a.wanted = a.shared.len() + 1, cx)
                        }))
                        .test_support(),
                ),
            );
            body = body.child(list);
        }
    }
    body = body.child(
        div()
            .pt(px(8.))
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(
                button("mbox-ask-cancel", t, BtnKind::Default, false)
                    .child(tr("Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(s) = this.session() {
                            s.mailbox.ask = None;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(
                button("mbox-ask-continue", t, BtnKind::Primary, false)
                    .child(icon("external", 14., t.primary_ink))
                    .child(tr("Continue"))
                    .on_click(cx.listener(|this, _, _, cx| this.mailbox_ask_continue(cx)))
                    .test_support(),
            ),
    );
    Some(scrim(t).child(div().id("mbox-ask").occlude().child(body).test_support()))
}
