//! An item of the Vault (mockups 78a, 78g): its fields copied in one tap, the 2FA code with its
//! ring, the site opened, a favorite in one tap, Edit; the menu of a long press (the computer's
//! right-click: copy, open, favorite, move, trash), the spaces it may move to, and its history
//! (earlier passwords, one restored in a tap).

use crate::app::{MobileApp, Session, Sheet, icon, round_button, sheet_line, sheet_title};
use crate::i18n::tr;
use crate::swipe::RowId;
use crate::theme::*;
use crate::ui;
use cleis_core::{Entry, EntryId, SpaceId};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, SharedString, TestSupportExt, div, px};

/// Where an item lives: `My vault › Personal`, `Example Studio › Design`.
pub fn where_of(s: &Session, space: SpaceId) -> String {
    let name = s
        .spaces
        .iter()
        .find(|(id, _)| *id == space)
        .map(|(_, n)| crate::i18n::space(n))
        .unwrap_or_default();
    let owner = s
        .space_orgs
        .iter()
        .find(|(id, _)| *id == space)
        .map_or_else(|| tr("My vault").to_owned(), |(_, o)| o.clone());
    if name.is_empty() || name == owner {
        owner
    } else {
        format!("{owner} › {name}")
    }
}

/// The organization a space belongs to (`None`: the person's own vault).
pub fn org_of(s: &Session, space: SpaceId) -> Option<&str> {
    s.space_orgs
        .iter()
        .find(|(id, _)| *id == space)
        .map(|(_, o)| o.as_str())
}

/// The first letter of a name, in a rounded square.
pub fn avatar(name: &str, size: f32, t: &Tokens) -> Div {
    let letter: String = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    div()
        .size(px(size))
        .flex_none()
        .rounded(px(size / 4.))
        .bg(t.raised)
        .flex()
        .items_center()
        .justify_center()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_size(px(size * 0.42))
        .child(letter)
}

/// A website as the browser opens it (`https://` added when it has no scheme).
pub fn site_url(u: &str) -> String {
    if u.contains("://") {
        u.to_owned()
    } else {
        format!("https://{u}")
    }
}

fn date(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.format("%b %-d, %Y").to_string())
        .unwrap_or_default()
}

impl MobileApp {
    /// An item changed and saved; a sync goes after it.
    pub fn save_entry(&mut self, e: Entry, said: Option<&str>, cx: &mut Context<Self>) {
        let device = crate::org::phone_device(&self.path);
        let Some(s) = self.session() else { return };
        // The item as it was before this phone changed it, until a sync settles it (78k).
        if let Some(before) = s.entries.iter().find(|x| x.id == e.id) {
            crate::conflict::keep_base(s, &device, before);
        }
        let ok = s.vault.put_entry(&e).is_ok();
        match s.entries.iter_mut().find(|x| x.id == e.id) {
            Some(x) => *x = e,
            None => {
                s.entries.push(e);
                s.entries.sort_by_key(|e| cleis_core::text::fold(&e.name));
            }
        }
        s.dirty = true;
        match (ok, said) {
            (false, _) => self.say(tr("Not saved"), cx),
            (true, Some(m)) => self.say(m, cx),
            (true, None) => cx.notify(),
        }
    }

    /// The item to the trash (restorable from the computer's trash, D-184).
    pub fn trash_entry(&mut self, id: EntryId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let ok = s.vault.delete_entry(id).unwrap_or(false);
        if ok {
            s.entries.retain(|e| e.id != id);
            if s.open == Some(id) {
                s.open = None;
            }
            s.sheet = None;
            s.dirty = true;
        }
        self.say(
            if ok {
                tr("Moved to trash")
            } else {
                tr("Not moved")
            },
            cx,
        );
    }

    /// The item moved to another space. An organization's item stays in the organization
    /// (audit L-2); between two of its spaces it is a new item there and an erasure here, so
    /// the members of the space left lose it (as on the computer).
    pub fn move_entry(&mut self, id: EntryId, to: SpaceId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(mut e) = s.entries.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        s.sheet = None;
        if e.space == to {
            cx.notify();
            return;
        }
        let from_org = org_of(s, e.space).map(str::to_owned);
        if from_org.is_some() && from_org.as_deref() != org_of(s, to) {
            self.say(tr("An organization's items stay in the organization"), cx);
            return;
        }
        let name = where_of(s, to);
        if from_org.is_some() {
            let old = e.id;
            e.id = EntryId::new();
            let _ = s.vault.purge_entry(old);
            s.entries.retain(|x| x.id != old);
            if s.open == Some(old) {
                s.open = Some(e.id);
            }
        }
        e.space = to;
        e.touch(None);
        self.save_entry(e, Some(&format!("Moved to {name}")), cx);
    }

    /// An earlier password made the item's again (the current one goes to its history).
    pub fn restore_password(&mut self, id: EntryId, index: usize, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(mut e) = s.entries.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        let Some(old) = e.password_history.get(index).map(|h| h.password.clone()) else {
            return;
        };
        e.set_password(old, None);
        e.touch(None);
        self.save_entry(e, Some("Password restored"), cx);
    }

    /// A contact to the trash.
    pub fn trash_contact(&mut self, id: cleis_core::ContactId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let ok = s.vault.delete_contact(id).unwrap_or(false);
        if ok {
            s.contacts.retain(|c| c.id != id);
            if s.contact_open == Some(id) {
                s.contact_open = None;
            }
            s.sheet = None;
            s.dirty = true;
        }
        self.say(
            if ok {
                tr("Moved to trash")
            } else {
                tr("Not moved")
            },
            cx,
        );
    }

    /// The menu of a long press (78g), over the row.
    pub fn hold(&mut self, row: RowId, cx: &mut Context<Self>) {
        self.set(cx, |s| {
            s.swipe = None;
            s.sheet = Some(Sheet::Hold(row));
        });
    }
}

/// The item (78a): back to the Vault, the favorite and Edit; its name and where it lives; the
/// fields; the subscription; its history.
pub fn item_screen(s: &Session, e: &Entry, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let now = cleis_core::now();
    let id = e.id;
    let mut group = ui::group(t);
    if !e.username.is_empty() {
        let user = e.username.clone();
        group = group.child(crate::app::field_row(
            "m-field-user",
            tr("Username"),
            e.username.clone(),
            Some(
                round_button("m-copy-user".into(), "copy", t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_plain(user.clone(), "Username", cx)
                    }))
                    .test_support()
                    .into_any_element(),
            ),
            t,
        ));
    }
    if !e.password.is_empty() {
        let pass = e.password.clone();
        let shown_pw = if s.revealed {
            e.password.clone()
        } else {
            "•".repeat(12)
        };
        group =
            group.child(crate::app::field_row(
                "m-field-pass",
                tr("Password"),
                div().font_family("Geist Mono").child(shown_pw),
                Some(
                    div()
                        .flex()
                        .child(
                            round_button(
                                "m-reveal".into(),
                                if s.revealed { "eyeOff" } else { "eye" },
                                t,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set(cx, |s| s.revealed = !s.revealed)
                            }))
                            .test_support(),
                        )
                        .child(
                            round_button("m-copy-pass".into(), "copy", t)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy(pass.clone(), "Password", cx)
                                }))
                                .test_support(),
                        )
                        .into_any_element(),
                ),
                t,
            ));
    }
    if let Some(totp) = &e.totp {
        let code = totp.code_at(now);
        let left = totp.remaining(now);
        let period = u64::from(totp.period.max(1));
        let copy_code = code.clone();
        group = group.child(crate::app::field_row(
            "m-field-2fa",
            tr("2FA code"),
            div()
                .font_family("Geist Mono")
                .text_size(px(22.))
                .child(cleis_core::totp::Totp::display(&code)),
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(ui::ring(t, left as f32 / period as f32))
                    .child(
                        round_button("m-copy-2fa".into(), "copy", t)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy(copy_code.clone(), "2FA code", cx)
                            }))
                            .test_support(),
                    )
                    .into_any_element(),
            ),
            t,
        ));
    }
    let mut more = ui::group(t);
    let mut more_rows = 0;
    if let Some(url) = e.urls.first() {
        let open = site_url(url);
        more_rows += 1;
        more = more.child(crate::app::field_row(
            "m-field-site",
            tr("Website"),
            div().text_color(gpui_kit::rgb(LINK)).child(url.clone()),
            Some(
                round_button("m-open-site".into(), "external", t)
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&open)))
                    .test_support()
                    .into_any_element(),
            ),
            t,
        ));
    }
    if !e.notes.trim().is_empty() {
        more_rows += 1;
        more = more.child(
            ui::field(
                "m-field-notes",
                tr("Notes"),
                div().child(e.notes.trim().to_owned()),
                t,
            )
            .test_support(),
        );
    }
    let currency = s.prefs.currency.clone();
    let mut sub = ui::group(t);
    let mut sub_rows = 0;
    if let Some(p) = &e.price {
        sub_rows += 1;
        sub = sub.child(
            ui::row(
                "m-field-price",
                tr("Price"),
                cleis_core::edit::price_text(p),
                t,
            )
            .test_support(),
        );
    }
    if let Some(r) = &e.renewal {
        sub_rows += 1;
        sub = sub.child(ui::row("m-field-renewal", tr("Renewal"), r.clone(), t).test_support());
    }
    if let Some(l) = e.licenses {
        sub_rows += 1;
        sub = sub.child(ui::row(
            "m-field-licenses",
            tr("Licenses"),
            l.to_string(),
            t,
        ));
    }
    let _ = currency;
    let columns = crate::edit::shown_columns(s, e);
    let mut cols = ui::group(t);
    for (c, v) in &columns {
        let text = v.display(&c.kind);
        let secret = matches!(c.kind, cleis_core::column::ColumnKind::Secret);
        cols = cols.child(
            ui::row(
                &format!("m-col-{}", c.id.0),
                &c.name,
                if secret { "•".repeat(8) } else { text },
                t,
            )
            .test_support(),
        );
    }
    let leak = crate::health::issue_line(s, e);
    let fav = e.favorite;
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            ui::back("m-back", tr("Vault"), t, cx, |this, cx| {
                this.set(cx, |s| s.open = None)
            })
            .child(
                round_button("m-fav".into(), if fav { "starFill" } else { "star" }, t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.swipe_do(RowId::Entry(id), "favorite", cx)
                    }))
                    .test_support(),
            )
            .child(
                div()
                    .id("m-edit-item")
                    .px(px(10.))
                    .text_color(t.accent_text)
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .cursor_pointer()
                    .child(tr("Edit"))
                    .on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.open_edit(Some(id), window, cx)
                        }),
                    )
                    .test_support(),
            ),
        )
        .child(
            div()
                .id("m-item-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .pb(px(20.))
                .child(
                    div()
                        .px(px(18.))
                        .pb(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(avatar(&e.name, 44., t))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .id("m-item-name")
                                        .truncate()
                                        .text_size(px(22.))
                                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                        .child(e.name.clone())
                                        .test_support(),
                                )
                                .child(
                                    div()
                                        .id("m-item-where")
                                        .truncate()
                                        .text_size(TEXT_SM)
                                        .text_color(t.faint)
                                        .child(where_of(s, e.space))
                                        .test_support(),
                                ),
                        ),
                )
                .children(crate::conflict::banner(s, e, t, cx))
                .child(group)
                .when(more_rows > 0, |d| d.child(more))
                .when(sub_rows > 0, |d| {
                    d.child(ui::section(tr("Subscription"), t)).child(sub)
                })
                .when(!columns.is_empty(), |d| {
                    d.child(ui::section(tr("Columns"), t)).child(cols)
                })
                .when_some(leak, |d, (text, bad)| {
                    d.child(
                        div()
                            .id("m-item-health")
                            .mx(px(14.))
                            .mt(px(12.))
                            .px(px(14.))
                            .py(px(10.))
                            .rounded(RADIUS)
                            .bg(if bad { t.danger_bg } else { t.warn_bg })
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(TEXT_SM)
                            .text_color(if bad { t.danger } else { t.warn_text })
                            .child(icon("drop", 14., t.danger))
                            .child(div().flex_1().child(text))
                            .test_support(),
                    )
                })
                .child(
                    ui::group(t).child(
                        ui::line("m-history", "clock", tr("History"), None, true, t)
                            .border_b_0()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.set(cx, |s| s.history = true)),
                            )
                            .test_support(),
                    ),
                ),
        )
}

/// Who changed the item and when (78g "History"): its earlier passwords, newest first, each
/// restored in a tap, then its dates.
pub fn history_screen(e: &Entry, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let id = e.id;
    let mut list = div().flex().flex_col();
    let n = e.password_history.len();
    for (rank, h) in e.password_history.iter().enumerate().rev() {
        list = list.child(
            div()
                .id(SharedString::from(format!("m-hist-{rank}")))
                .px(px(18.))
                .py(px(10.))
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .mt(px(6.))
                        .size(px(7.))
                        .rounded_full()
                        .bg(if rank + 1 == n { t.accent } else { t.faint }),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .child(tr("Password changed")),
                        )
                        .child(
                            div()
                                .text_size(TEXT_SM)
                                .text_color(t.faint)
                                .child(crate::trf!("Replaced {}", date(h.replaced_at))),
                        ),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("m-restore-{rank}")))
                        .text_size(TEXT_SM)
                        .text_color(gpui_kit::rgb(LINK))
                        .cursor_pointer()
                        .child(tr("Restore"))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.restore_password(id, rank, cx)),
                        )
                        .test_support(),
                )
                .test_support(),
        );
    }
    for (label, at) in [
        ("Edited", e.updated),
        ("Password set", e.password_changed),
        ("Created", e.created),
    ] {
        list = list.child(
            div()
                .px(px(18.))
                .py(px(10.))
                .flex()
                .gap(px(10.))
                .child(div().mt(px(6.)).size(px(7.)).rounded_full().bg(t.faint))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(gpui_kit::FontWeight::MEDIUM).child(label))
                        .child(div().text_size(TEXT_SM).text_color(t.faint).child(date(at))),
                ),
        );
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-hist-back", &e.name, t, cx, |this, cx| {
            this.set(cx, |s| s.history = false)
        }))
        .child(ui::title(tr("History"), t))
        .child(
            div()
                .id("m-hist-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .child(list),
        )
}

/// A swipe action done from the long-press menu (the menu closes).
fn act_on(
    row: RowId,
    key: &'static str,
    cx: &mut Context<MobileApp>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        this.set(cx, |s| s.sheet = None);
        this.swipe_do(row, key, cx);
    })
}

/// A line of the long-press menu.
fn hold_line(
    id: String,
    label: &str,
    icon_name: &str,
    danger: bool,
    t: &Tokens,
) -> gpui_kit::Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .h(px(46.))
        .px(px(16.))
        .flex()
        .items_center()
        .border_b_1()
        .border_color(t.line)
        .cursor_pointer()
        .active(|d| d.bg(t.hover))
        .text_color(if danger { t.danger } else { t.text })
        .child(div().flex_1().child(label.to_owned()))
        .child(icon(
            icon_name,
            15.,
            if danger { t.danger } else { t.muted },
        ))
}

/// The long-press menu (78g): the row lifted above the veil, its actions under it.
pub fn hold_layer(s: &Session, row: RowId, t: &Tokens, cx: &mut Context<MobileApp>) -> AnyElement {
    let mut menu = div()
        .id("m-hold-menu")
        .mx(px(18.))
        .mt(px(8.))
        .rounded(RADIUS)
        .bg(t.raised)
        .border_1()
        .border_color(t.line_strong)
        .overflow_hidden()
        .flex()
        .flex_col();
    let (title, subtitle) = match row {
        RowId::Entry(id) => {
            let Some(e) = s.entries.iter().find(|e| e.id == id) else {
                return div().into_any_element();
            };
            if !e.username.is_empty() {
                menu = menu.child(
                    hold_line(
                        "m-hold-username".into(),
                        tr("Copy username"),
                        "copy",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Entry(id), "username", cx))
                    .test_support(),
                );
            }
            if !e.password.is_empty() {
                menu = menu.child(
                    hold_line(
                        "m-hold-password".into(),
                        tr("Copy password"),
                        "copy",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Entry(id), "password", cx))
                    .test_support(),
                );
            }
            if e.totp.is_some() {
                menu = menu.child(
                    hold_line("m-hold-code".into(), tr("Copy 2FA code"), "totp", false, t)
                        .on_click(act_on(RowId::Entry(id), "code", cx))
                        .test_support(),
                );
            }
            if !e.urls.is_empty() {
                menu = menu.child(
                    hold_line(
                        "m-hold-website".into(),
                        tr("Open website"),
                        "external",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Entry(id), "website", cx))
                    .test_support(),
                );
            }
            menu = menu
                .child(
                    hold_line(
                        "m-hold-favorite".into(),
                        if e.favorite {
                            tr("Remove from favorites")
                        } else {
                            tr("Add to favorites")
                        },
                        "star",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Entry(id), "favorite", cx))
                    .test_support(),
                )
                .child(
                    hold_line("m-hold-move".into(), tr("Move to…"), "folderUp", false, t)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set(cx, |s| s.sheet = Some(Sheet::MoveTo(id)))
                        }))
                        .test_support(),
                )
                .when(s.orgs.iter().any(|o| o.state.is_some()), |m| {
                    m.child(
                        hold_line(
                            "m-hold-share".into(),
                            tr("Share with a member"),
                            "upload",
                            false,
                            t,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set(cx, |s| {
                                s.share_with = None;
                                s.sheet = Some(Sheet::Share(id));
                            })
                        }))
                        .test_support(),
                    )
                })
                .child(
                    hold_line("m-hold-trash".into(), tr("Move to trash"), "trash", true, t)
                        .border_b_0()
                        .on_click(cx.listener(move |this, _, _, cx| this.trash_entry(id, cx)))
                        .test_support(),
                );
            (e.name.clone(), e.username.clone())
        }
        RowId::Contact(id) => {
            let Some(c) = s.contacts.iter().find(|c| c.id == id) else {
                return div().into_any_element();
            };
            for (key, label, icon_name) in [
                ("call", "Call", "phone"),
                ("message", "Message", "message"),
                ("mail", "Mail", "mail"),
                ("map", "Map", "map"),
            ] {
                if crate::swipe::contact_can(c, key) {
                    menu = menu.child(
                        hold_line(format!("m-hold-{key}"), label, icon_name, false, t)
                            .on_click(act_on(RowId::Contact(id), key, cx))
                            .test_support(),
                    );
                }
            }
            if let Some(p) = c.phones.first() {
                let number = p.value.clone();
                menu = menu.child(
                    hold_line(
                        "m-hold-copy-phone".into(),
                        tr("Copy number"),
                        "copy",
                        false,
                        t,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set(cx, |s| s.sheet = None);
                        this.copy_plain(number.clone(), "Number", cx)
                    }))
                    .test_support(),
                );
            }
            menu = menu
                .child(
                    hold_line(
                        "m-hold-favorite".into(),
                        if c.favorite {
                            tr("Remove from favorites")
                        } else {
                            tr("Add to favorites")
                        },
                        "star",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Contact(id), "favorite", cx))
                    .test_support(),
                )
                .child(
                    hold_line("m-hold-trash".into(), tr("Move to trash"), "trash", true, t)
                        .border_b_0()
                        .on_click(cx.listener(move |this, _, _, cx| this.trash_contact(id, cx)))
                        .test_support(),
                );
            (c.display_name(), crate::contacts::subtitle(c))
        }
        RowId::Page(id) => {
            let Some(n) = s.lib.nodes.get(&id) else {
                return div().into_any_element();
            };
            let fav = s.prefs.library.favorites.contains(&id.to_string());
            menu = menu
                .child(
                    hold_line(
                        "m-hold-favorite".into(),
                        if fav {
                            tr("Remove from favorites")
                        } else {
                            tr("Add to favorites")
                        },
                        "star",
                        false,
                        t,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.lib_favorite(id, cx)))
                    .test_support(),
                )
                .when(n.meta.kind != cleis_core::library::NodeKind::Page, |m| {
                    m.child(
                        hold_line(
                            "m-hold-new-page".into(),
                            tr("New page inside"),
                            "plus",
                            false,
                            t,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set(cx, |s| s.sheet = None);
                            this.lib_new(Some(id), window, cx)
                        }))
                        .test_support(),
                    )
                })
                .child(
                    hold_line("m-hold-trash".into(), tr("Move to trash"), "trash", true, t)
                        .border_b_0()
                        .on_click(cx.listener(move |this, _, _, cx| this.lib_trash_asked(id, cx)))
                        .test_support(),
                );
            (n.meta.title.clone(), String::new())
        }
        RowId::Task(id) => {
            let Some(task) = s.tasks.iter().find(|x| x.id == id) else {
                return div().into_any_element();
            };
            menu = menu
                .child(
                    hold_line(
                        "m-hold-done".into(),
                        if task.done.is_some() {
                            tr("Not done")
                        } else {
                            tr("Done")
                        },
                        "check",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Task(id), "done", cx))
                    .test_support(),
                )
                .child(
                    hold_line(
                        "m-hold-tomorrow".into(),
                        tr("Move to tomorrow"),
                        "clock",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Task(id), "tomorrow", cx))
                    .test_support(),
                )
                .child(
                    hold_line(
                        "m-hold-date".into(),
                        tr("Move to a date"),
                        "calendar",
                        false,
                        t,
                    )
                    .on_click(act_on(RowId::Task(id), "date", cx))
                    .test_support(),
                )
                .child(
                    hold_line("m-hold-edit".into(), tr("Edit"), "pen", false, t)
                        .border_b_0()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set(cx, |s| s.sheet = None);
                            this.open_form(
                                crate::work_form::FormKind::Task,
                                None,
                                Some(id),
                                window,
                                cx,
                            )
                        }))
                        .test_support(),
                );
            (task.title.clone(), String::new())
        }
    };
    let card = div()
        .mx(px(14.))
        .mt(px(120.))
        .px(px(14.))
        .py(px(10.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line_strong)
        .flex()
        .items_center()
        .gap(px(12.))
        .child(avatar(&title, 36., t))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .child(title),
                )
                .when(!subtitle.is_empty(), |d| {
                    d.child(
                        div()
                            .truncate()
                            .text_size(TEXT_SM)
                            .text_color(t.faint)
                            .child(subtitle),
                    )
                }),
        );
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .id("m-hold-scrim")
                .absolute()
                .inset_0()
                .bg(t.scrim)
                .occlude()
                .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = None)))
                .test_support(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .child(card.occlude())
                .child(menu.occlude().test_support()),
        )
        .into_any_element()
}

/// The spaces of the vault by owner (the person's own first, then each organization's); only
/// one organization's when `only` names it.
pub type SpaceGroups = Vec<(Option<String>, Vec<(SpaceId, String)>)>;

pub fn space_groups(s: &Session, only: Option<&str>) -> SpaceGroups {
    let mut groups: SpaceGroups = vec![];
    for (sp, name) in &s.spaces {
        let org = org_of(s, *sp).map(str::to_owned);
        if only.is_some() && org.as_deref() != only {
            continue;
        }
        match groups.iter_mut().find(|g| g.0 == org) {
            Some(g) => g.1.push((*sp, crate::i18n::space(name))),
            None => groups.push((org, vec![(*sp, crate::i18n::space(name))])),
        }
    }
    groups.sort_by_key(|g| g.0.is_some());
    groups
}

/// The spaces an item may move to (its organization's, or the person's own), the current one
/// ticked.
pub fn move_sheet(s: &Session, id: EntryId, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let Some(e) = s.entries.iter().find(|e| e.id == id) else {
        return div();
    };
    let from = org_of(s, e.space).map(str::to_owned);
    let mut d = div()
        .id("m-move-list")
        .flex()
        .flex_col()
        .child(sheet_title(tr("Move to"), t));
    let groups = space_groups(s, from.as_deref());
    for (org, spaces) in groups {
        d = d.child(
            div()
                .px(px(22.))
                .pt(px(8.))
                .pb(px(4.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(org.unwrap_or_else(|| tr("My vault").into()).to_uppercase()),
        );
        for (sp, name) in spaces {
            d = d.child(
                sheet_line(format!("m-move-to-{sp}"), name, sp == e.space, t)
                    .on_click(cx.listener(move |this, _, _, cx| this.move_entry(id, sp, cx)))
                    .test_support(),
            );
        }
    }
    div().child(d)
}
