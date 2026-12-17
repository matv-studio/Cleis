//! The Contacts tab (mockup 78c, validated 15/12/2026): the vault's contacts by letter, the
//! place and the filters in the thin buttons as in the Vault, a search by name, company, e-mail
//! or number; a contact with call, message, mail and map in one tap, its fields and what is
//! linked to it (71d).

use crate::app::{
    ContactFilters, MobileApp, Session, Tab, field_row, icon, round_button, sheet_line, sheet_title,
};
use crate::i18n::tr;
use crate::theme::*;
use cleis_core::Contact;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, TestSupportExt, div, px};

/// What a contact's action opens: the phone's dialer, messages, mail or maps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Call,
    Message,
    Mail,
    Map,
}

impl Reach {
    pub const ALL: [Reach; 4] = [Reach::Call, Reach::Message, Reach::Mail, Reach::Map];

    fn label(self) -> &'static str {
        match self {
            Reach::Call => "Call",
            Reach::Message => "Message",
            Reach::Mail => "Mail",
            Reach::Map => "Map",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Reach::Call => "phone",
            Reach::Message => "message",
            Reach::Mail => "mail",
            Reach::Map => "map",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Reach::Call => "call",
            Reach::Message => "message",
            Reach::Mail => "mail",
            Reach::Map => "map",
        }
    }
}

/// The link an action opens for a contact (its first number, e-mail or address), or none when
/// it has nothing for it: `tel:`, `sms:`, `mailto:`, `geo:0,0?q=`.
pub fn link(c: &Contact, reach: Reach) -> Option<String> {
    let phone = || {
        c.phones
            .iter()
            .find(|p| p.preferred)
            .or(c.phones.first())
            .map(|p| dial(&p.value))
            .filter(|n| !n.is_empty())
    };
    match reach {
        Reach::Call => phone().map(|n| format!("tel:{n}")),
        Reach::Message => phone().map(|n| format!("sms:{n}")),
        Reach::Mail => c
            .emails
            .iter()
            .find(|e| e.preferred)
            .or(c.emails.first())
            .map(|e| e.value.trim().to_owned())
            .filter(|e| !e.is_empty())
            .map(|e| format!("mailto:{e}")),
        Reach::Map => c
            .addresses
            .first()
            .map(|a| a.value.one_line())
            .filter(|a| !a.trim().is_empty())
            .map(|a| format!("geo:0,0?q={}", encode(&a))),
    }
}

/// A number as a dialer takes it: digits and a leading `+`.
fn dial(n: &str) -> String {
    let n = n.trim();
    let mut out: String = n.chars().filter(char::is_ascii_digit).collect();
    if n.starts_with('+') {
        out.insert(0, '+');
    }
    out
}

/// Percent-encoding of a query value (RFC 3986 unreserved characters kept, spaces as `+`).
pub(crate) fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The contacts shown: the place, the filters, the search (name, company, e-mail, number).
pub fn shown_contacts(s: &Session, query: &str) -> Vec<Contact> {
    let q = cleis_core::text::fold(query.trim());
    let digits: String = query.chars().filter(char::is_ascii_digit).collect();
    let f = &s.contact_filters;
    s.contacts
        .iter()
        .filter(|c| s.contact_place.is_none_or(|p| c.space == p))
        .filter(|c| !f.favorites || c.favorite)
        .filter(|c| !f.with_phone || !c.phones.is_empty())
        .filter(|c| f.label.as_ref().is_none_or(|l| c.labels.contains(l)))
        .filter(|c| {
            q.is_empty()
                || cleis_core::text::fold(&c.display_name()).contains(&q)
                || cleis_core::text::fold(&c.company).contains(&q)
                || c.emails
                    .iter()
                    .any(|e| cleis_core::text::fold(&e.value).contains(&q))
                || (digits.len() >= 3 && c.phones.iter().any(|p| dial(&p.value).contains(&digits)))
        })
        .cloned()
        .collect()
}

/// The contacts a search finds anywhere (the Vault's search, 78a), places and filters aside.
pub fn shown_contacts_all(s: &Session, query: &str) -> Vec<Contact> {
    let q = cleis_core::text::fold(query.trim());
    if q.is_empty() {
        return vec![];
    }
    s.contacts
        .iter()
        .filter(|c| {
            cleis_core::text::fold(&c.display_name()).contains(&q)
                || cleis_core::text::fold(&c.company).contains(&q)
                || c.emails
                    .iter()
                    .any(|e| cleis_core::text::fold(&e.value).contains(&q))
        })
        .cloned()
        .collect()
}

/// The line under a contact's name: its company and job, else its first e-mail or number.
pub fn subtitle(c: &Contact) -> String {
    let work: Vec<&str> = [c.company.as_str(), c.job_title.as_str()]
        .into_iter()
        .filter(|v| !v.trim().is_empty())
        .collect();
    if !work.is_empty() && c.display_name() != c.company {
        return work.join(" · ");
    }
    c.emails
        .first()
        .map(|e| e.value.clone())
        .or_else(|| c.phones.first().map(|p| p.value.clone()))
        .unwrap_or_default()
}

/// The letter a contact is listed under.
fn letter(c: &Contact) -> String {
    cleis_core::text::fold(&c.display_name())
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().collect())
        .unwrap_or_else(|| "#".into())
}

fn avatar(c: &Contact, size: f32, t: &Tokens) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .rounded(px(size / 2.))
        .bg(t.raised)
        .border_1()
        .border_color(t.line_strong)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size * 0.36))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(t.muted)
        .child(c.initials())
}

pub fn contacts_screen(
    s: &Session,
    t: &Tokens,
    window: &mut gpui_kit::Window,
    cx: &mut Context<MobileApp>,
) -> Div {
    let width = f32::from(window.viewport_size().width);
    let query = s.contact_search.read(cx).value().to_string();
    let shown = shown_contacts(s, &query);
    let total = s.contacts.len();
    let count = if shown.len() == total {
        crate::trf!("{} contacts", total)
    } else {
        crate::trf!("{} of {} contacts", shown.len(), total)
    };
    let mut list = div()
        .id("m-contact-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col();
    if shown.is_empty() {
        list = list.child(nothing_found(s, t, cx));
    }
    let mut last = String::new();
    for c in shown {
        let head = letter(&c);
        if head != last {
            list = list.child(
                div()
                    .px(px(18.))
                    .pt(px(10.))
                    .pb(px(4.))
                    .text_size(TEXT_SM)
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(t.faint)
                    .child(head.clone()),
            );
            last = head;
        }
        let id = c.id;
        let front = div()
            .id(SharedString::from(format!("m-contact-{id}")))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(avatar(&c, 36., t))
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
                            .child(c.display_name()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(TEXT_SM)
                            .text_color(t.faint)
                            .child(subtitle(&c)),
                    ),
            )
            .when(c.favorite, |d| d.child(icon("star", 14., t.faint)));
        list = list.child(crate::swipe::row(
            s,
            crate::swipe::RowId::Contact(id),
            front,
            width,
            t,
            cx,
        ));
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(18.))
                .pt(px(14.))
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .text_size(TITLE)
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(tr("Contacts")),
                )
                .child(
                    div()
                        .id("m-contact-count")
                        .pb(px(6.))
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child(count)
                        .test_support(),
                ),
        )
        .child(
            div().px(px(14.)).py(px(10.)).child(
                Input::new(&s.contact_search)
                    .id("m-contact-search")
                    .prefix(icon("search", 15., t.faint)),
            ),
        )
        .child(list)
}

/// No contact to show: the filter that empties the list, taken off in one tap (as the Vault).
fn nothing_found(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let blocking = s.contact_filters.count() > 0;
    div()
        .py(px(40.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.))
        .text_color(t.faint)
        .child(tr("No contact"))
        .when(blocking, |d| {
            d.child(
                div()
                    .id("m-contact-drop-filters")
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(t.line_strong)
                    .text_color(t.text)
                    .cursor_pointer()
                    .child(tr("Clear the filters"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set(cx, |s| s.contact_filters = ContactFilters::default())
                    }))
                    .test_support(),
            )
        })
}

pub fn contact_screen(
    s: &Session,
    c: &Contact,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let mut actions = div().mx(px(14.)).flex().gap(px(8.));
    for reach in Reach::ALL {
        let url = link(c, reach);
        let on = url.is_some();
        actions = actions.child(
            div()
                .id(SharedString::from(format!("m-act-{}", reach.key())))
                .flex_1()
                .h(px(58.))
                .rounded(RADIUS)
                .bg(t.surface)
                .border_1()
                .border_color(t.line)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(4.))
                .text_size(TEXT_SM)
                .text_color(if on { t.text } else { t.faint })
                .when(!on, |d| d.opacity(0.45))
                .when(on, |d| d.cursor_pointer().active(|d| d.bg(t.hover)))
                .child(icon(reach.icon(), 18., if on { t.text } else { t.faint }))
                .child(tr(reach.label()))
                .when_some(url, |d, url| {
                    d.on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
                })
                .test_support(),
        );
    }
    let mut group = div()
        .mx(px(14.))
        .mt(px(14.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .flex_col();
    let mut rows = 0;
    for (n, p) in c.phones.iter().enumerate() {
        let label = if p.label.is_empty() {
            tr("Phone")
        } else {
            &p.label
        };
        let number = p.value.clone();
        group = group.child(field_row(
            &format!("m-cfield-phone-{n}"),
            label,
            p.value.clone(),
            Some(
                round_button(format!("m-ccopy-phone-{n}"), "copy", t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_plain(number.clone(), "Number", cx)
                    }))
                    .test_support()
                    .into_any_element(),
            ),
            t,
        ));
        rows += 1;
    }
    for (n, e) in c.emails.iter().enumerate() {
        let label = if e.label.is_empty() {
            tr("E-mail")
        } else {
            &e.label
        };
        let mail = e.value.clone();
        group = group.child(field_row(
            &format!("m-cfield-mail-{n}"),
            label,
            e.value.clone(),
            Some(
                round_button(format!("m-ccopy-mail-{n}"), "copy", t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_plain(mail.clone(), "E-mail", cx)
                    }))
                    .test_support()
                    .into_any_element(),
            ),
            t,
        ));
        rows += 1;
    }
    for (n, a) in c.addresses.iter().enumerate() {
        let label = if a.label.is_empty() {
            tr("Address")
        } else {
            &a.label
        };
        group = group.child(field_row(
            &format!("m-cfield-address-{n}"),
            label,
            a.value.one_line(),
            None,
            t,
        ));
        rows += 1;
    }
    if let Some(b) = &c.birthday {
        let month = crate::i18n::month_in(u32::from(b.month.clamp(1, 12)));
        let text = match b.year {
            Some(y) => format!("{} {month} {y}", b.day),
            None => format!("{} {month}", b.day),
        };
        group = group.child(field_row(
            "m-cfield-birthday",
            tr("Birthday"),
            text,
            None,
            t,
        ));
        rows += 1;
    }
    // What is linked to the contact (71d): its items, opened in the Vault in one tap.
    let linked: Vec<_> = c
        .linked_entries
        .iter()
        .filter_map(|id| s.entries.iter().find(|e| e.id == *id))
        .collect();
    let mut links = div().flex().flex_col();
    for e in &linked {
        let id = e.id;
        links = links.child(
            div()
                .id(SharedString::from(format!("m-clink-{id}")))
                .h(px(46.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
                .active(|d| d.bg(t.hover))
                .child(icon("lock", 15., t.muted))
                .child(div().flex_1().min_w_0().truncate().child(e.name.clone()))
                .child(icon("chevronR", 13., t.faint))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set(cx, |s| {
                        s.tab = Tab::Vault;
                        s.open = Some(id);
                        s.revealed = false;
                    })
                }))
                .test_support(),
        );
    }
    let sub = subtitle(c);
    div()
        .id("m-contact-body")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .pb(px(18.))
        .child(
            div().h(px(48.)).px(px(8.)).flex().items_center().child(
                round_button("m-contact-back".into(), "chevronL", t)
                    .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.contact_open = None)))
                    .test_support(),
            ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .pb(px(16.))
                .child(avatar(c, 72., t))
                .child(
                    div()
                        .id("m-contact-name")
                        .px(px(18.))
                        .text_size(px(22.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(c.display_name())
                        .test_support(),
                )
                .when(!sub.is_empty(), |d| {
                    d.child(div().text_size(TEXT_SM).text_color(t.faint).child(sub))
                }),
        )
        .child(actions)
        .when(rows > 0, |d| d.child(group))
        .when(!linked.is_empty(), |d| {
            d.child(
                div()
                    .px(px(22.))
                    .pt(px(16.))
                    .pb(px(6.))
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .child(tr("Linked")),
            )
            .child(
                div()
                    .mx(px(14.))
                    .rounded(RADIUS)
                    .bg(t.surface)
                    .border_1()
                    .border_color(t.line)
                    .overflow_hidden()
                    .child(links),
            )
        })
        .when(!c.notes.trim().is_empty(), |d| {
            d.child(
                div()
                    .mx(px(18.))
                    .mt(px(14.))
                    .text_size(TEXT_SM)
                    .text_color(t.muted)
                    .child(c.notes.clone()),
            )
        })
}

/// Where the contacts come from: all, or one contacts space (My contacts, an organization's).
pub fn place_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut d = div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Show"), t))
        .child(
            sheet_line(
                "m-cplace-all".into(),
                tr("All contacts").into(),
                s.contact_place.is_none(),
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.set(cx, |s| {
                    s.contact_place = None;
                    s.sheet = None;
                })
            }))
            .test_support(),
        );
    for (id, name) in &s.contact_spaces {
        let id = *id;
        d = d.child(
            sheet_line(
                format!("m-cplace-{id}"),
                crate::i18n::space(name),
                s.contact_place == Some(id),
                t,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set(cx, |s| {
                    s.contact_place = Some(id);
                    s.sheet = None;
                })
            }))
            .test_support(),
        );
    }
    // 78l: the phone's address book (Android only: nothing answers elsewhere).
    d.child(
        sheet_line(
            "m-cplace-import".into(),
            tr("Import from the phone").into(),
            false,
            t,
        )
        .on_click(cx.listener(|this, _, _, cx| this.import_phone_book(cx)))
        .test_support(),
    )
}

/// Favorites, with a number, and one label.
pub fn filters_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let count = |f: &dyn Fn(&Contact) -> bool| s.contacts.iter().filter(|c| f(c)).count();
    let fav = count(&|c| c.favorite);
    let phone = count(&|c| !c.phones.is_empty());
    let f = s.contact_filters.clone();
    let mut labels: Vec<String> = s
        .contacts
        .iter()
        .flat_map(|c| c.labels.iter().cloned())
        .collect();
    labels.sort_by_key(|l| cleis_core::text::fold(l));
    labels.dedup();
    let mut d = div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(22.))
                .pb(px(6.))
                .flex()
                .justify_between()
                .child(
                    div()
                        .id("m-cfilters-clear")
                        .text_size(TEXT_SM)
                        .text_color(t.muted)
                        .cursor_pointer()
                        .child(tr("Clear"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set(cx, |s| s.contact_filters = ContactFilters::default())
                        }))
                        .test_support(),
                )
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child(tr("Filters")),
                ),
        )
        .child(sheet_title(tr("Show"), t))
        .child(
            sheet_line(
                "m-cfilter-fav".into(),
                format!("Favorites · {fav}"),
                f.favorites,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.set(cx, |s| {
                    s.contact_filters.favorites = !s.contact_filters.favorites
                })
            }))
            .test_support(),
        )
        .child(
            sheet_line(
                "m-cfilter-phone".into(),
                format!("With a phone · {phone}"),
                f.with_phone,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.set(cx, |s| {
                    s.contact_filters.with_phone = !s.contact_filters.with_phone
                })
            }))
            .test_support(),
        );
    if !labels.is_empty() {
        d = d.child(sheet_title(tr("Label"), t).pt(px(8.)));
        for l in labels {
            let n = count(&|c| c.labels.contains(&l));
            let on = f.label.as_deref() == Some(l.as_str());
            let key = l.clone();
            d = d.child(
                sheet_line(format!("m-clabel-{l}"), format!("{l} · {n}"), on, t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let key = key.clone();
                        this.set(cx, |s| {
                            s.contact_filters.label =
                                if s.contact_filters.label.as_deref() == Some(key.as_str()) {
                                    None
                                } else {
                                    Some(key)
                                }
                        })
                    }))
                    .test_support(),
            );
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use cleis_core::contact::{Address, Labeled};

    #[test]
    fn links_of_a_contact() {
        let mut c = Contact::person(cleis_core::SpaceId::new(), "Clara", "Fontaine");
        assert_eq!(link(&c, Reach::Call), None);
        c.phones
            .push(Labeled::new("Mobile", "+33 6 99 00 12 34".into()));
        c.emails
            .push(Labeled::new("Work", "clara@example-print.com".into()));
        c.addresses.push(Labeled::new(
            "Work",
            Address::parse_line("12 Example Street, 69002 Lyon"),
        ));
        assert_eq!(link(&c, Reach::Call).as_deref(), Some("tel:+33699001234"));
        assert_eq!(
            link(&c, Reach::Message).as_deref(),
            Some("sms:+33699001234")
        );
        assert_eq!(
            link(&c, Reach::Mail).as_deref(),
            Some("mailto:clara@example-print.com")
        );
        assert_eq!(
            link(&c, Reach::Map).as_deref(),
            Some("geo:0,0?q=12+Example+Street%2C+69002+Lyon")
        );
    }
}
