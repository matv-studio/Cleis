//! Calendars from outside Cleis (D-163): Outlook calendars (Microsoft Graph, read and written),
//! calendars published as an `.ics` link (read), and my calendar published as a link. This file
//! draws them: Settings › Calendar, the calendar's sidebar, an event's panel, the form's
//! Calendar row and the "Subscribe to a calendar" dialog.

use super::agenda::{Detail, check, hue};
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::outside::{Details, OutsideCal, Source};
use cleis_core::work::{Colour, Event};
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, SharedString, Subscription, Window, div, px};

/// The "Subscribe to a calendar" dialog.
pub struct SubscribeForm {
    pub url: Entity<InputState>,
    pub name: Entity<InputState>,
    pub colour: Colour,
    pub every: u32,
    pub error: Option<SharedString>,
    _subs: Vec<Subscription>,
}

/// The intervals offered for reading a link again.
const EVERY: [(u32, &str); 4] = [
    (15, "Every 15 minutes"),
    (60, "Every hour"),
    (360, "Every 6 hours"),
    (1440, "Every day"),
];

fn every_label(m: u32) -> &'static str {
    EVERY
        .iter()
        .find(|(v, _)| *v == m)
        .map_or("Every hour", |(_, l)| l)
}

/// The outside calendar an event was read from.
pub fn cal_of<'a>(s: &'a Session, e: &Event) -> Option<&'a OutsideCal> {
    let r = e.outside.as_ref()?;
    s.prefs
        .calendar
        .outside
        .iter()
        .find(|c| c.key == r.calendar)
}

/// Whether the grid shows an event read from outside: its calendar exists and is ticked.
pub fn shows(s: &Session, e: &Event) -> bool {
    e.outside.is_none() || cal_of(s, e).is_some_and(|c| c.shown)
}

/// An event's colour: its own, else its outside calendar's.
pub fn colour_of(s: &Session, e: &Event) -> Colour {
    match (e.colour, cal_of(s, e)) {
        (Colour::None, Some(c)) => c.colour,
        (c, _) => c,
    }
}

/// When a calendar was last read, for tooltips: "Read 3 min ago", or its error.
fn read_text(c: &OutsideCal) -> String {
    if let Some(e) = &c.error {
        return crate::i18n::tr_dynamic(e);
    }
    match c.read {
        None => tr("Not read yet").to_owned(),
        Some(at) => {
            let mins = ((cleis_core::now() - at).max(0) / 60) as u32;
            if mins < 1 {
                tr("Read just now").to_owned()
            } else if mins < 60 {
                crate::trf!("Read {} min ago", mins)
            } else {
                crate::trf!("Read at {}", crate::format::date_time(at))
            }
        }
    }
}

/// A dot in a calendar's colour.
fn dot(t: &crate::theme::Tokens, c: Colour) -> Div {
    div()
        .size(px(10.))
        .flex_none()
        .rounded_full()
        .bg(hue(t, c).unwrap_or(t.text_faint))
}

// ---------------------------------------------------------------- sidebar

/// The sidebar's Outlook and Links sections, under the calendars (folded like the others).
pub fn sidebar_sections(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Vec<Div> {
    let cals = &s.prefs.calendar.outside;
    let mut out = vec![];
    for (key, title, outlook) in [
        ("cal-sec-outlook", "Outlook", true),
        ("cal-sec-links", "Subscriptions", false),
    ] {
        let list: Vec<&OutsideCal> = cals.iter().filter(|c| c.is_outlook() == outlook).collect();
        if list.is_empty() {
            continue;
        }
        let folded = s.prefs.folded_sections.contains(key);
        let mut rows = div().flex().flex_col().gap(px(2.));
        for c in list {
            let k = c.key.clone();
            let colour = hue(t, c.colour).unwrap_or(t.primary);
            let warn = c.error.is_some();
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("out-{}", c.key)))
                    .h(px(28.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(RADIUS_MD)
                    .cursor_pointer()
                    .hover(|d| d.bg(t.surface_hover))
                    .child(check(t, c.shown, colour))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if c.shown { t.text } else { t.text_muted })
                            .child(c.name.clone()),
                    )
                    .when(warn, |d| d.child(icon("warn", 13., t.warning_text)))
                    .when(outlook && !c.writable(), |d| {
                        d.child(icon("lock", 12., t.text_faint))
                    })
                    .tooltip(tip(read_text(c)))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_outside(&k, cx)))
                    .test_support(),
            );
        }
        let head = crate::ui::fold_head(key, key, title, folded, t, cx)
            .child(
                icon_button(
                    SharedString::from(format!("{key}-sync")),
                    t,
                    "refresh",
                    true,
                )
                .tooltip(tip(tr("Read again now")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.read_outside_now(outlook, cx)
                }))
                .test_support(),
            )
            .test_support();
        out.push(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(head)
                .when(!folded, |d| {
                    d.child(crate::ui::unfold(
                        SharedString::from(format!("{key}-in")),
                        rows,
                    ))
                }),
        );
    }
    out
}

// ---------------------------------------------------------------- event panel

/// The rows of an event's panel that say where it comes from: the calendar, Join, Open in
/// Outlook, the organizer, my answer (an Outlook invitation), "Read only" for a link.
pub fn detail_rows(s: &Session, e: &Event, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let r = e.outside.as_ref()?;
    let c = cal_of(s, e)?;
    let id = e.id;
    let colour = colour_of(s, e);
    let mut d = div()
        .px(px(14.))
        .py(px(10.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .border_b_1()
        .border_color(t.line);
    // Join first: what is wanted a minute before a meeting.
    if let Some(join) = r.join.clone() {
        let teams = join.contains("teams.microsoft.com") || join.contains("teams.live.com");
        d = d.child(
            button("detail-join", t, BtnKind::Primary, false)
                .w_full()
                .justify_center()
                .child(icon("video", 14., t.primary_ink))
                .child(if teams {
                    tr("Join the Teams meeting")
                } else {
                    tr("Join the meeting")
                })
                .on_click(cx.listener(move |this, _, _, cx| this.open_link(&join, cx)))
                .test_support(),
        );
    }
    let source = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(dot(t, colour))
        .child(icon(
            if c.is_outlook() { "window" } else { "link" },
            13.,
            t.text_muted,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(match c.account() {
                    Some(a) => format!("{} · {}", c.name, a),
                    None => c.name.clone(),
                }),
        )
        .when_some(r.web.clone(), |d, web| {
            d.child(
                icon_button("detail-web", t, "external", true)
                    .tooltip(tip(tr("Open in Outlook")))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_link(&web, cx)))
                    .test_support(),
            )
        });
    d = d.child(super::agenda::prop_row(t, tr("Calendar"), source));
    if let Some(o) = &r.organizer {
        d = d.child(super::agenda::prop_row(
            t,
            tr("Organizer"),
            div().truncate().child(o.clone()),
        ));
    }
    if let Some(p) = &r.place {
        d = d.child(super::agenda::prop_row(
            t,
            tr("Place"),
            div().truncate().child(p.clone()),
        ));
    }
    // My answer to an Outlook invitation, changed here (sent to Outlook).
    let answer = r.answer.as_deref().unwrap_or("");
    if c.is_outlook() && !matches!(answer, "" | "organizer") {
        let mut seg = super::agenda::seg_box(t);
        for (v, label, key) in [
            ("accepted", "Yes", "detail-answer-yes"),
            ("tentative", "Maybe", "detail-answer-maybe"),
            ("declined", "No", "detail-answer-no"),
        ] {
            seg = seg.child(
                super::agenda::seg_button(key, t, label, answer == v)
                    .on_click(cx.listener(move |this, _, _, cx| this.answer_outside(id, v, cx)))
                    .test_support(),
            );
        }
        d = d.child(super::agenda::prop_row(t, tr("Going?"), seg));
    }
    if !c.writable() {
        d = d.child(
            div()
                .id("detail-read-only")
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(icon("lock", 12., t.text_faint))
                .child(tr("Read only"))
                .tooltip(tip(if c.is_outlook() {
                    tr("Outlook does not let this account change this calendar")
                } else {
                    tr("A subscribed link is read only: change it where it is published")
                })),
        );
    }
    Some(d)
}

// ---------------------------------------------------------------- settings

/// Settings › Calendar: Outlook, Subscriptions, Publish my calendar.
pub fn settings_sections(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Vec<Div> {
    let p = &s.prefs.calendar;
    let mut out = vec![];

    // Outlook: the accounts, each with its calendars.
    let mut accounts: Vec<&str> = p.outside.iter().filter_map(|c| c.account()).collect();
    accounts.dedup();
    let mut sec = section(t).child(
        div()
            .flex()
            .items_center()
            .child(section_title(t, "Outlook").flex_1())
            .child(
                button("set-outlook-add", t, BtnKind::Default, true)
                    .child(icon("plus", 13., t.text_muted))
                    .child(tr("Connect an account"))
                    .tooltip(tip(tr(
                        "Outlook.com or Microsoft 365: Teams meetings are in its calendar",
                    )))
                    .on_click(cx.listener(|this, _, _, cx| this.connect_outlook(cx)))
                    .test_support(),
            ),
    );
    if accounts.is_empty() {
        sec = sec.child(
            div()
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(tr("No account connected")),
        );
    }
    for (ai, acc) in accounts.iter().enumerate() {
        let acc_owned = acc.to_string();
        let cals: Vec<&OutsideCal> = p
            .outside
            .iter()
            .filter(|c| c.account() == Some(acc))
            .collect();
        let read = cals.first().map(|c| read_text(c)).unwrap_or_default();
        sec = sec.child(
            row(t, true)
                .when(ai > 0, |d| d.border_t_1().border_color(t.line).pt(px(12.)))
                .child(icon("window", 16., t.text_muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().child(acc.to_string()))
                        .child(
                            div()
                                .text_size(TEXT_SM)
                                .text_color(t.text_muted)
                                .child(read),
                        ),
                )
                .child(
                    icon_button(
                        SharedString::from(format!("set-outlook-sync-{ai}")),
                        t,
                        "refresh",
                        true,
                    )
                    .tooltip(tip(tr("Read again now")))
                    .on_click(cx.listener(|this, _, _, cx| this.read_outside_now(true, cx)))
                    .test_support(),
                )
                .child(
                    button(
                        SharedString::from(format!("set-outlook-off-{ai}")),
                        t,
                        BtnKind::Default,
                        true,
                    )
                    .child(tr("Disconnect"))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.disconnect_outlook(&acc_owned, cx)),
                    )
                    .test_support(),
                ),
        );
        for c in cals {
            sec = sec.child(cal_row(t, c, cx));
        }
    }
    // Where new events go: my calendar or a writable Outlook calendar.
    let writable: Vec<&OutsideCal> = p.outside.iter().filter(|c| c.writable()).collect();
    if !writable.is_empty() {
        let current = p
            .new_in
            .as_ref()
            .and_then(|k| writable.iter().find(|c| &c.key == k))
            .map(|c| c.name.clone())
            .unwrap_or_else(|| tr("My calendar").to_owned());
        let open = s.agenda.out_menu == Some(OutMenu::NewIn);
        let mut m = menu_box(t).relative().w(px(240.));
        let mut choices: Vec<(Option<String>, String)> = vec![(None, tr("My calendar").to_owned())];
        choices.extend(
            writable
                .iter()
                .map(|c| (Some(c.key.clone()), format!("Outlook › {}", c.name))),
        );
        for (i, (key, label)) in choices.into_iter().enumerate() {
            let on = p.new_in == key;
            m = m.child(
                menu_item(
                    format!("set-newin-{i}"),
                    t,
                    on.then_some("check"),
                    label,
                    false,
                )
                .when(!on, |d| d.pl(px(30.)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let key = key.clone();
                    this.calendar_prefs_with(move |p| p.new_in = key, cx);
                    this.out_menu(None, cx);
                }))
                .test_support(),
            );
        }
        sec = sec.child(
            row(t, false)
                .child(
                    div()
                        .id("set-newin-label")
                        .flex_1()
                        .child(tr("New events go to"))
                        .tooltip(tip(tr("Changed for one event in its form"))),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            button("set-newin", t, BtnKind::Default, false)
                                .child(current)
                                .child(icon("chevron", 12., t.text_muted))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.out_menu(Some(OutMenu::NewIn), cx)
                                }))
                                .test_support(),
                        )
                        .when(open, |d| {
                            d.child(popup_below(menu_in("set-newin-menu", m), CONTROL_MD))
                        }),
                ),
        );
    }
    out.push(sec);

    // Subscriptions: .ics links read on a schedule.
    let links: Vec<&OutsideCal> = p.outside.iter().filter(|c| !c.is_outlook()).collect();
    let mut sec = section(t).child(
        div()
            .flex()
            .items_center()
            .child(section_title(t, "Subscriptions").flex_1())
            .child(
                button("set-subscribe", t, BtnKind::Default, true)
                    .child(icon("plus", 13., t.text_muted))
                    .child(tr("Subscribe to a link…"))
                    .tooltip(tip(tr(
                        "An .ics or webcal:// address: school holidays, a team's Outlook, a club",
                    )))
                    .on_click(cx.listener(|this, _, window, cx| this.open_subscribe(window, cx)))
                    .test_support(),
            ),
    );
    if links.is_empty() {
        sec = sec.child(
            div()
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(tr("No subscription")),
        );
    }
    for (i, c) in links.into_iter().enumerate() {
        let k = c.key.clone();
        let k2 = c.key.clone();
        let open = s.agenda.out_menu == Some(OutMenu::Every(c.key.clone()));
        let mut m = menu_box(t).relative().w(px(200.));
        for (v, label) in EVERY {
            let on = c.every == v;
            let k = c.key.clone();
            m = m.child(
                menu_item(
                    format!("set-every-{i}-{v}"),
                    t,
                    on.then_some("check"),
                    tr(label),
                    false,
                )
                .when(!on, |d| d.pl(px(30.)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_outside_every(&k, v, cx);
                    this.out_menu(None, cx);
                }))
                .test_support(),
            );
        }
        sec = sec.child(
            row(t, false)
                .child(dot(t, c.colour))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().child(c.name.clone()))
                        .child(
                            div()
                                .text_size(TEXT_SM)
                                .text_color(if c.error.is_some() {
                                    t.warning_text
                                } else {
                                    t.text_muted
                                })
                                .truncate()
                                .child(format!(
                                    "{} · {}",
                                    c.host().unwrap_or_default(),
                                    read_text(c)
                                )),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            button(
                                SharedString::from(format!("set-every-{i}")),
                                t,
                                BtnKind::Default,
                                true,
                            )
                            .child(icon("refresh", 12., t.text_muted))
                            .child(tr(every_label(c.every)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.out_menu(Some(OutMenu::Every(k.clone())), cx)
                            }))
                            .test_support(),
                        )
                        .when(open, |d| {
                            d.child(popup_below(
                                menu_in(SharedString::from(format!("set-every-menu-{i}")), m),
                                CONTROL_SM,
                            ))
                        }),
                )
                .child(
                    icon_button(
                        SharedString::from(format!("set-unsubscribe-{i}")),
                        t,
                        "trash",
                        true,
                    )
                    .tooltip(tip(tr("Unsubscribe")))
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_outside(&k2, cx)))
                    .test_support(),
                ),
        );
    }
    out.push(sec);

    // Publish my calendar: a link for Outlook, Google Calendar, Apple Calendar.
    let pb = &p.publish;
    let server = s
        .org
        .as_ref()
        .filter(|o| !o.m.in_folder())
        .map(|o| o.m.address.clone());
    let mut sec = section(t).child(section_title(t, "Publish my calendar"));
    sec = sec.child(
        row(t, true)
            .child(
                div()
                    .id("set-publish-label")
                    .flex_1()
                    .child(tr("A link for Outlook, Google, Apple"))
                    .tooltip(tip(if server.is_some() {
                        tr("Served by your organization's server, which Outlook, Google or Apple must reach from the internet (a recognised certificate); they read it again every few hours")
                    } else {
                        tr("Needs an organization with a server; export a file instead")
                    })),
            )
            .child({
                let sw = switch("set-publish", t, pb.on && server.is_some());
                if server.is_some() {
                    sw.on_click(cx.listener(|this, _, _, cx| this.toggle_publish(cx)))
                        .test_support()
                } else {
                    sw.opacity(0.5).test_support()
                }
            }),
    );
    if pb.on && server.is_some() {
        let link = publish_link(server.as_deref().unwrap_or_default(), &pb.token);
        let link2 = link.clone();
        sec = sec
            .child(
                row(t, false)
                    .child(
                        div()
                            .id("set-publish-link")
                            .flex_1()
                            .min_w_0()
                            .h(CONTROL_MD)
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .rounded(RADIUS_MD)
                            .bg(t.surface)
                            .border_1()
                            .border_color(t.line)
                            .font_family(FONT_MONO)
                            .text_size(TEXT_SM)
                            .truncate()
                            .child(link)
                            .test_support(),
                    )
                    .child(
                        button("set-publish-copy", t, BtnKind::Default, false)
                            .child(icon("copy", 13., t.text_muted))
                            .child(tr("Copy"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                    link2.clone(),
                                ));
                                if let Some(s) = this.session() {
                                    s.toast = Some(tr("Link copied").into());
                                }
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(
                        button("set-publish-new", t, BtnKind::Default, false)
                            .child(tr("New link"))
                            .tooltip(tip(tr("The old link stops working")))
                            .on_click(cx.listener(|this, _, _, cx| this.new_publish_link(cx)))
                            .test_support(),
                    ),
            )
            .child({
                let mut seg = super::agenda::seg_box(t);
                for (v, label, key) in [
                    (Details::Busy, "Busy times only", "set-details-busy"),
                    (Details::Titles, "Titles", "set-details-titles"),
                    (Details::Everything, "Everything", "set-details-all"),
                ] {
                    seg = seg.child(
                        super::agenda::seg_button(key, t, label, pb.details == v)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.calendar_prefs_with(move |p| p.publish.details = v, cx)
                            }))
                            .test_support(),
                    );
                }
                row(t, false)
                    .child(
                        div()
                            .id("set-details-label")
                            .flex_1()
                            .child(tr("Shown"))
                            .tooltip(tip(tr("Private events are never shown"))),
                    )
                    .child(seg)
            })
            .child(
                row(t, false)
                    .child(div().flex_1().child(tr("Tasks with a time")))
                    .child(
                        switch("set-publish-tasks", t, pb.tasks)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.calendar_prefs_with(|p| p.publish.tasks = !p.publish.tasks, cx)
                            }))
                            .test_support(),
                    ),
            );
    }
    sec = sec.child(
        row(t, false)
            .child(div().flex_1().child(tr("A file to import once")))
            .child(
                button("set-export-ics", t, BtnKind::Default, false)
                    .child(icon("download", 13., t.text_muted))
                    .child(tr("Export .ics…"))
                    .on_click(cx.listener(|this, _, _, cx| this.export_ics(cx)))
                    .test_support(),
            ),
    );
    out.push(sec);
    out
}

/// One Outlook calendar in Settings: colour, name, read only, shown.
fn cal_row(t: &Tokens, c: &OutsideCal, cx: &mut Context<CleisApp>) -> Div {
    let k = c.key.clone();
    row(t, false)
        .pl(px(28.))
        .child(dot(t, c.colour))
        .child(div().flex_1().min_w_0().truncate().child(c.name.clone()))
        .when(!c.writable(), |d| {
            d.child(chip(t, Tone::Neutral, tr("Read only"), false))
        })
        .when(
            matches!(c.source, Source::Outlook { default: true, .. }),
            |d| d.child(chip(t, Tone::Set, tr("Default"), false)),
        )
        .child(
            switch(SharedString::from(format!("set-out-{}", c.key)), t, c.shown)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_outside(&k, cx)))
                .test_support(),
        )
}

/// The address of my published calendar on the organization's server.
pub fn publish_link(server: &str, token: &str) -> String {
    let host = server.trim_end_matches('/');
    let host = host
        .strip_prefix("https://")
        .or(host.strip_prefix("http://"))
        .unwrap_or(host);
    format!("https://{host}/cal/{token}.ics")
}

/// The menus of these sections (one open at a time).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutMenu {
    NewIn,
    Every(String),
    /// The form's Calendar row.
    FormCalendar,
}

// ---------------------------------------------------------------- dialog

pub fn subscribe_dialog(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let f = s.agenda.subscribe.as_ref()?;
    let mut colours = div().flex().gap(px(6.));
    for c in Colour::ALL.into_iter().filter(|c| *c != Colour::None) {
        let on = f.colour == c;
        colours = colours.child(
            div()
                .id(SharedString::from(
                    format!("sub-colour-{c:?}").to_lowercase(),
                ))
                .size(px(22.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .border_2()
                .border_color(if on {
                    t.text
                } else {
                    gpui_kit::transparent_black()
                })
                .child(dot(t, c).size(px(14.)))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(f) = this.session().and_then(|s| s.agenda.subscribe.as_mut()) {
                        f.colour = c;
                    }
                    cx.notify();
                }))
                .test_support(),
        );
    }
    let mut every = super::agenda::seg_box(t);
    for (v, label) in EVERY {
        let short = match v {
            15 => "15 min",
            60 => "1 h",
            360 => "6 h",
            _ => "1 day",
        };
        every = every.child(
            super::agenda::seg_button(
                match v {
                    15 => "sub-every-15",
                    60 => "sub-every-60",
                    360 => "sub-every-360",
                    _ => "sub-every-1440",
                },
                t,
                short,
                f.every == v,
            )
            .tooltip(tip(tr(label)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(f) = this.session().and_then(|s| s.agenda.subscribe.as_mut()) {
                    f.every = v;
                }
                cx.notify();
            }))
            .test_support(),
        );
    }
    let label = |l: &str| {
        div()
            .text_size(TEXT_SM)
            .text_color(t.text_muted)
            .child(crate::i18n::tr_owned(l))
    };
    let card = dialog_box(t)
        .w(px(460.))
        .child(
            div()
                .text_size(TEXT_LG)
                .line_height(px(20.))
                .font_weight(W_MEDIUM)
                .child(tr("Subscribe to a calendar")),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(label("Address"))
                .child(Input::new(&f.url).id("sub-url")),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(label("Name"))
                .child(Input::new(&f.name).id("sub-name")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(label("Colour").w(px(90.)))
                .child(colours),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(label("Read again").w(px(90.)))
                .child(every),
        )
        .when_some(f.error.clone(), |d, e| {
            d.child(
                div()
                    .id("sub-error")
                    .text_size(TEXT_SM)
                    .text_color(t.danger_text)
                    .child(e)
                    .test_support(),
            )
        })
        .child(
            div()
                .pt(px(8.))
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    button("sub-cancel", t, BtnKind::Default, false)
                        .child(tr("Cancel"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.session() {
                                s.agenda.subscribe = None;
                            }
                            cx.notify();
                        }))
                        .test_support(),
                )
                .child(
                    button("sub-ok", t, BtnKind::Primary, false)
                        .child(tr("Subscribe"))
                        .on_click(cx.listener(|this, _, _, cx| this.subscribe_ok(cx)))
                        .test_support(),
                ),
        );
    Some(
        scrim(t).child(
            div()
                .id("subscribe-dialog")
                .occlude()
                .child(dialog_in("subscribe-dialog", card))
                .test_support(),
        ),
    )
}

// ---------------------------------------------------------------- actions

impl CleisApp {
    pub fn out_menu(&mut self, m: Option<OutMenu>, cx: &mut Context<Self>) {
        if let Some(s) = self.session() {
            s.agenda.out_menu = if s.agenda.out_menu == m { None } else { m };
        }
        cx.notify();
    }

    pub fn toggle_outside(&mut self, key: &str, cx: &mut Context<Self>) {
        let key = key.to_owned();
        self.calendar_prefs_with(
            move |p| {
                if let Some(c) = p.outside.iter_mut().find(|c| c.key == key) {
                    c.shown = !c.shown;
                }
            },
            cx,
        );
    }

    pub fn set_outside_every(&mut self, key: &str, every: u32, cx: &mut Context<Self>) {
        let key = key.to_owned();
        self.calendar_prefs_with(
            move |p| {
                if let Some(c) = p.outside.iter_mut().find(|c| c.key == key) {
                    c.every = every;
                }
            },
            cx,
        );
    }

    /// A calendar dropped: its events leave the vault with it.
    pub fn remove_outside(&mut self, key: &str, cx: &mut Context<Self>) {
        let key = key.to_owned();
        if let Some(s) = self.session() {
            let gone: Vec<cleis_core::EventId> = s
                .agenda
                .events
                .iter()
                .filter(|e| e.outside.as_ref().is_some_and(|r| r.calendar == key))
                .map(|e| e.id)
                .collect();
            for id in &gone {
                let _ = s.vault.purge_event(*id);
            }
            s.agenda.events.retain(|e| !gone.contains(&e.id));
            if s.agenda
                .detail
                .is_some_and(|d| matches!(d, Detail::Event(i) if gone.contains(&i)))
            {
                s.agenda.detail = None;
            }
        }
        self.calendar_prefs_with(
            move |p| {
                p.outside.retain(|c| c.key != key);
                if p.new_in.as_deref() == Some(key.as_str()) {
                    p.new_in = None;
                }
            },
            cx,
        );
    }

    pub fn disconnect_outlook(&mut self, account: &str, cx: &mut Context<Self>) {
        let keys: Vec<String> = self
            .session()
            .map(|s| {
                s.prefs
                    .calendar
                    .outside
                    .iter()
                    .filter(|c| c.account() == Some(account))
                    .map(|c| c.key.clone())
                    .collect()
            })
            .unwrap_or_default();
        for k in keys {
            self.remove_outside(&k, cx);
        }
        crate::outlook::forget_account(self, account);
    }

    pub fn open_subscribe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://calendar.example-school.com/term.ics")
        });
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(tr("School holidays")));
        url.update(cx, |i, cx| i.focus(window, cx));
        let subs = vec![
            cx.subscribe_in(&url, window, |this: &mut CleisApp, st, ev, window, cx| {
                if let InputEvent::Change = ev {
                    // The name follows the address's host while it is left empty.
                    let v = st.read(cx).value().to_string();
                    if let Some(f) = this.session().and_then(|s| s.agenda.subscribe.as_mut()) {
                        f.error = None;
                        let name = f.name.clone();
                        if name.read(cx).value().is_empty() && !v.is_empty() {
                            let _ = (name, window);
                        }
                    }
                    cx.notify();
                }
                if let InputEvent::PressEnter { .. } = ev {
                    this.subscribe_ok(cx);
                }
            }),
            cx.subscribe_in(&name, window, |this: &mut CleisApp, _, ev, _, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.subscribe_ok(cx);
                }
            }),
        ];
        if let Some(s) = self.session() {
            s.agenda.subscribe = Some(SubscribeForm {
                url,
                name,
                colour: Colour::Teal,
                every: 60,
                error: None,
                _subs: subs,
            });
        }
        cx.notify();
    }

    /// The dialog's Subscribe: the address checked, the calendar added and read at once.
    pub fn subscribe_ok(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(f) = s.agenda.subscribe.as_mut() else {
            return;
        };
        let url = f.url.read(cx).value().trim().to_string();
        let name = f.name.read(cx).value().trim().to_string();
        let url = match cleis_core::ics::link_address(&url) {
            Ok(u) => u,
            Err(e) => {
                f.error = Some(crate::i18n::tr_dynamic(e).into());
                cx.notify();
                return;
            }
        };
        if s.prefs
            .calendar
            .outside
            .iter()
            .any(|c| matches!(&c.source, Source::Link { url: u } if *u == url))
        {
            f.error = Some(tr("Already subscribed").into());
            cx.notify();
            return;
        }
        let cal = OutsideCal {
            key: format!("ics:{}", uuid::Uuid::new_v4().simple()),
            name: if name.is_empty() {
                cleis_core::ics::name_from_url(&url)
            } else {
                name
            },
            source: Source::Link { url },
            colour: f.colour,
            shown: true,
            every: f.every,
            read: None,
            error: None,
        };
        let key = cal.key.clone();
        s.agenda.subscribe = None;
        self.calendar_prefs_with(move |p| p.outside.push(cal), cx);
        crate::outlook::read_link(self, &key, cx);
    }

    pub fn read_outside_now(&mut self, outlook: bool, cx: &mut Context<Self>) {
        let keys: Vec<String> = self
            .session()
            .map(|s| {
                s.prefs
                    .calendar
                    .outside
                    .iter()
                    .filter(|c| c.is_outlook() == outlook)
                    .map(|c| c.key.clone())
                    .collect()
            })
            .unwrap_or_default();
        if outlook {
            crate::outlook::read_outlook(self, cx);
        } else {
            for k in keys {
                crate::outlook::read_link(self, &k, cx);
            }
        }
    }

    pub fn connect_outlook(&mut self, cx: &mut Context<Self>) {
        crate::outlook::connect(self, cx);
    }

    pub fn answer_outside(
        &mut self,
        id: cleis_core::EventId,
        answer: &str,
        cx: &mut Context<Self>,
    ) {
        crate::outlook::answer(self, id, answer, cx);
    }

    pub fn open_link(&mut self, url: &str, cx: &mut Context<Self>) {
        cx.open_url(url);
    }

    pub fn toggle_publish(&mut self, cx: &mut Context<Self>) {
        self.calendar_prefs_with(
            |p| {
                p.publish.on = !p.publish.on;
                if p.publish.on && p.publish.token.is_empty() {
                    p.publish.token = cleis_core::ics::new_token();
                }
            },
            cx,
        );
        crate::outlook::publish(self, cx);
    }

    pub fn new_publish_link(&mut self, cx: &mut Context<Self>) {
        self.calendar_prefs_with(|p| p.publish.token = cleis_core::ics::new_token(), cx);
        if let Some(s) = self.session() {
            s.toast = Some(tr("New link: the old one no longer works").into());
        }
        crate::outlook::publish(self, cx);
    }

    /// My calendar written to an `.ics` file, for Outlook, Google or Apple to import once.
    pub fn export_ics(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let text = crate::outlook::my_calendar_ics(s, Details::Everything);
        let dir = directories::UserDirs::new()
            .and_then(|u| u.document_dir().map(std::path::Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir);
        let rx = cx.prompt_for_new_path(&dir, Some("Cleis.ics"));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let r = std::fs::write(&path, text.as_bytes());
                this.update(cx, |this, cx| {
                    if let Some(s) = this.session() {
                        s.toast = Some(match r {
                            Ok(()) => tr("Exported").into(),
                            Err(e) => crate::trf!("Not saved: {}", e).into(),
                        });
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}

/// The form's Calendar row (an event): my calendar or a writable Outlook calendar, and a Teams
/// meeting for a work or school account. An event already in Outlook stays in its calendar.
pub fn form_calendar(
    s: &Session,
    f: &super::agenda::WorkForm,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Option<Div> {
    let p = &s.prefs.calendar;
    let writable: Vec<&OutsideCal> = p.outside.iter().filter(|c| c.writable()).collect();
    if writable.is_empty() && f.outside.is_none() {
        return None;
    }
    let fixed = f
        .event
        .as_ref()
        .is_some_and(|e| e.outside.as_ref().is_some_and(|r| !r.id.is_empty()));
    let current = f
        .outside
        .as_ref()
        .and_then(|k| p.outside.iter().find(|c| &c.key == k));
    let label = current
        .map(|c| format!("Outlook › {}", c.name))
        .unwrap_or_else(|| tr("My calendar").to_owned());
    let colour = current.map_or(Colour::None, |c| c.colour);
    let work = current.is_some_and(|c| matches!(c.source, Source::Outlook { work: true, .. }));
    let open = s.agenda.out_menu == Some(OutMenu::FormCalendar);
    let mut m = menu_box(t).relative().w(px(260.));
    let mut choices: Vec<(Option<String>, String, Colour)> =
        vec![(None, tr("My calendar").to_owned(), Colour::None)];
    choices.extend(writable.iter().map(|c| {
        (
            Some(c.key.clone()),
            format!("Outlook › {}", c.name),
            c.colour,
        )
    }));
    for (i, (key, name, col)) in choices.into_iter().enumerate() {
        let on = f.outside == key;
        m = m.child(
            menu_item(
                format!("form-cal-{i}"),
                t,
                on.then_some("check"),
                name,
                false,
            )
            .when(!on, |d| d.pl(px(30.)))
            .child(div().flex_1())
            .when(col != Colour::None, |d| d.child(dot(t, col)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let key = key.clone();
                if let Some(f) = this.session().and_then(|s| s.agenda.form.as_mut()) {
                    f.outside = key;
                    f.teams = false;
                }
                this.out_menu(None, cx);
            }))
            .test_support(),
        );
    }
    let picker = div()
        .relative()
        .child(
            button("form-calendar", t, BtnKind::Default, false)
                .when(colour != Colour::None, |d| d.child(dot(t, colour)))
                .child(label)
                .when(!fixed, |d| d.child(icon("chevron", 12., t.text_muted)))
                .when(fixed, |d| {
                    d.opacity(0.7)
                        .tooltip(tip(tr("An event already in Outlook stays in its calendar")))
                })
                .when(!fixed, |d| {
                    d.on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.out_menu(Some(OutMenu::FormCalendar), cx)
                    }))
                })
                .test_support(),
        )
        .when(open && !fixed, |d| {
            d.child(popup_below_left(menu_in("form-cal-menu", m), CONTROL_MD))
        });
    Some(
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(picker)
            .when(work, |d| {
                d.child(
                    div()
                        .id("form-teams-row")
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            switch("form-teams", t, f.teams)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(f) =
                                        this.session().and_then(|s| s.agenda.form.as_mut())
                                    {
                                        f.teams = !f.teams;
                                    }
                                    cx.notify();
                                }))
                                .test_support(),
                        )
                        .child(icon("video", 14., t.text_muted))
                        .child(tr("Teams meeting"))
                        .tooltip(tip(tr("Outlook adds the link to join"))),
                )
            }),
    )
}
