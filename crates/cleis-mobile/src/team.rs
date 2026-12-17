//! Team on a phone (mockup 78j "Team"): the week's working days in columns, one line per person
//! of the organization, each day filled by what they have planned (their tasks and what their
//! published calendar holds, as the computer's Team view counts it, D-149); the team or a group
//! from the place button, the people from Filters; a day tapped lists that person's items.
//! An event's invitation answered in one tap (Going, Maybe, No) is a reply record of its own,
//! sent with the organization's next sync (D-147).

use crate::app::{MobileApp, Session, icon, sheet_line, sheet_title};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui;
use cleis_core::work::{self, Answer, Event, Reply};
use cleis_core::{GroupId, MemberId};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, TestSupportExt, div, px};

/// A working day of 7 hours.
const DAY_MINUTES: f32 = 7. * 60.;

/// The people of the organizations this phone is a member of, by name, those not shown left
/// out (the place's group, Filters' people).
pub fn people(s: &Session) -> Vec<(MemberId, String)> {
    let mut all: Vec<(MemberId, String)> = vec![];
    for o in &s.orgs {
        for (id, name) in &o.members {
            if !all.iter().any(|(x, _)| x == id) {
                all.push((*id, name.clone()));
            }
        }
    }
    if let Some(g) = s.cal.team.and_then(|g| s.groups.iter().find(|x| x.id == g)) {
        all.retain(|(id, _)| g.members.contains(id));
    }
    all
}

/// Whether the phone shows Team (an organization with people).
pub fn has_team(s: &Session) -> bool {
    s.orgs.iter().any(|o| !o.members.is_empty())
}

/// This phone's member ids (one per organization).
pub fn me_ids(s: &Session) -> Vec<MemberId> {
    s.orgs.iter().map(|o| o.m.member).collect()
}

/// What `m` has planned on `day`: (title, minutes) of their tasks and their published items.
pub fn items_of(s: &Session, m: MemberId, day: i64) -> Vec<(String, u32)> {
    let mut out = vec![];
    let me = me_ids(s).contains(&m);
    for k in s.tasks.iter().filter(|k| k.on(day)) {
        let mine = k.done_by(m) || (me && k.assignees.is_empty());
        if mine {
            out.push((
                k.title.clone(),
                k.duration.unwrap_or(0) / (k.span() as u32 + 1),
            ));
        }
    }
    for mi in s
        .mirrors
        .iter()
        .filter(|x| x.member == m && x.share != work::Share::Nobody)
        .flat_map(|x| x.items.iter())
        .filter(|i| (i.day..=i.end_day.max(i.day)).contains(&day))
    {
        let minutes = mi.minutes.unwrap_or(match (mi.start, mi.end) {
            (Some(a), Some(b)) if b > a => u32::from(b - a),
            _ => 0,
        });
        let title = if mi.private || mi.title.is_empty() {
            "Busy".to_owned()
        } else {
            mi.title.clone()
        };
        out.push((title, minutes));
    }
    out
}

fn short_day(day: i64) -> String {
    const N: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
    format!("{}{}", N[work::weekday(day) as usize % 7], work::ymd(day).2)
}

/// The days shown: the working days of the week of the day chosen (78j: five days a screen).
pub fn days(s: &Session) -> Vec<i64> {
    let monday = s.cal.day - i64::from(work::weekday(s.cal.day));
    (0..5).map(|i| monday + i).collect()
}

/// Team (78j): the grid, then the items of the day tapped.
pub fn team_view(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> gpui_kit::AnyElement {
    let days = days(s);
    let shown: Vec<(MemberId, String)> = people(s)
        .into_iter()
        .filter(|(id, _)| !s.cal.team_hidden.contains(id))
        .collect();
    let mut head = div()
        .flex()
        .items_center()
        .child(div().w(px(70.)).flex_none());
    for d in &days {
        head = head.child(
            div()
                .flex_1()
                .text_center()
                .text_size(px(11.))
                .text_color(if *d == s.today { t.text } else { t.faint })
                .child(short_day(*d)),
        );
    }
    let mut grid = div()
        .id("m-team-grid")
        .px(px(14.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(head);
    for (m, name) in &shown {
        let first = name.split_whitespace().next().unwrap_or(name).to_owned();
        let mut line = div().flex().items_center().gap(px(4.)).child(
            div()
                .w(px(66.))
                .flex_none()
                .truncate()
                .text_size(TEXT_SM)
                .child(first),
        );
        for d in &days {
            let minutes: u32 = items_of(s, *m, *d).iter().map(|(_, n)| n).sum();
            let fill = (minutes as f32 / DAY_MINUTES).min(1.);
            let on = s.cal.team_day == Some((*m, *d));
            let (m, d) = (*m, *d);
            line = line.child(
                div()
                    .id(SharedString::from(format!("m-team-{m}-{d}")))
                    .flex_1()
                    .h(px(26.))
                    .rounded(px(6.))
                    .bg(if minutes == 0 {
                        t.raised
                    } else {
                        t.accent.opacity(0.35 + 0.65 * fill)
                    })
                    .when(on, |x| x.border_2().border_color(t.text))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cal(cx, |c| {
                            c.team_day = if c.team_day == Some((m, d)) {
                                None
                            } else {
                                Some((m, d))
                            }
                        })
                    }))
                    .test_support(),
            );
        }
        grid = grid.child(line);
    }
    let mut below = div().id("m-team-day").flex().flex_col();
    match s.cal.team_day {
        Some((m, d)) => {
            let name = shown
                .iter()
                .find(|(x, _)| *x == m)
                .map_or(String::new(), |(_, n)| n.clone());
            below = below.child(ui::section(
                &format!("{name} · {}", crate::calendar::day_short(d)),
                t,
            ));
            let items = items_of(s, m, d);
            if items.is_empty() {
                below = below.child(
                    div()
                        .px(px(18.))
                        .py(px(8.))
                        .text_color(t.faint)
                        .child(tr("Nothing planned")),
                );
            }
            for (title, minutes) in items {
                below = below.child(
                    div()
                        .px(px(18.))
                        .py(px(8.))
                        .flex()
                        .gap(px(10.))
                        .child(div().flex_1().truncate().child(title))
                        .when(minutes > 0, |x| {
                            x.child(
                                div()
                                    .text_size(TEXT_SM)
                                    .text_color(t.faint)
                                    .child(work::duration(minutes)),
                            )
                        }),
                );
            }
        }
        None => {
            below = below.child(
                div()
                    .px(px(18.))
                    .pt(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .child(div().size(px(9.)).rounded(px(2.)).bg(t.raised))
                    .child(tr("Nothing planned · Tap a day for its items")),
            );
        }
    }
    div()
        .id("m-team")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .child(grid)
        .child(below.test_support())
        .into_any_element()
}

/// The place button in Team: the team or a group.
pub fn place_label(s: &Session) -> String {
    match s.cal.team.and_then(|g| s.groups.iter().find(|x| x.id == g)) {
        Some(g) => g.name.clone(),
        None => s
            .orgs
            .first()
            .map_or("Team".to_owned(), |o| crate::trf!("{} team", o.m.name)),
    }
}

/// The team or one of its groups (78j: "Studio team").
pub fn place_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut d = div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Team"), t))
        .child(
            sheet_line(
                "m-teamp-all".into(),
                place_label_all(s),
                s.cal.team.is_none(),
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.cal(cx, |c| c.team = None);
                this.set(cx, |s| s.sheet = None);
            }))
            .test_support(),
        );
    for g in &s.groups {
        let id: GroupId = g.id;
        d = d.child(
            sheet_line(
                format!("m-teamp-{id}"),
                format!("{} · {}", g.name, g.members.len()),
                s.cal.team == Some(id),
                t,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cal(cx, |c| c.team = Some(id));
                this.set(cx, |s| s.sheet = None);
            }))
            .test_support(),
        );
    }
    d
}

fn place_label_all(s: &Session) -> String {
    s.orgs.first().map_or("Everyone".to_owned(), |o| {
        crate::trf!("Everyone · {}", o.m.name)
    })
}

/// The people shown (78j: "People").
pub fn people_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut d = div().flex().flex_col().child(sheet_title(tr("People"), t));
    for (id, name) in people(s) {
        let on = !s.cal.team_hidden.contains(&id);
        d = d.child(
            sheet_line(format!("m-teamf-{id}"), name, on, t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.cal(cx, |c| {
                        if !c.team_hidden.remove(&id) {
                            c.team_hidden.insert(id);
                        }
                    })
                }))
                .test_support(),
        );
    }
    d
}

/// This member's answer to an invitation (the latest).
pub fn my_answer(s: &Session, e: &Event) -> Option<Answer> {
    let me = me_for(s, e)?;
    s.replies
        .iter()
        .filter(|r| r.event == e.id && r.member == me)
        .max_by_key(|r| r.at)
        .map(|r| r.answer)
}

/// The member this phone is in the organization of an event's calendar, when it is invited.
pub fn me_for(s: &Session, e: &Event) -> Option<MemberId> {
    let me = s
        .org_cals
        .iter()
        .find(|(sp, _, _)| *sp == e.space)
        .map(|(_, _, m)| *m)?;
    (e.invite && e.involves(me) && e.author != Some(me)).then_some(me)
}

impl MobileApp {
    /// An invitation answered (78j): a reply record in the event's calendar space.
    pub fn answer(&mut self, event: cleis_core::EventId, a: Answer, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(e) = s.events.iter().find(|e| e.id == event).cloned() else {
            return;
        };
        let Some(me) = me_for(s, &e) else { return };
        let r = Reply {
            event,
            member: me,
            answer: a,
            day: None,
            start: None,
            note: String::new(),
            at: cleis_core::now(),
        };
        let ok = s.vault.put_reply(e.space, &r).is_ok();
        if ok {
            s.replies.push(r);
            s.dirty = true;
        }
        self.say(
            match (ok, a) {
                (false, _) => tr("Not saved"),
                (true, Answer::Yes) => tr("Going"),
                (true, Answer::Maybe) => tr("Maybe"),
                (true, _) => tr("Not going"),
            },
            cx,
        );
    }
}

/// Going, Maybe, No (78j "An event").
pub fn answers(
    s: &Session,
    e: &Event,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Option<gpui_kit::AnyElement> {
    me_for(s, e)?;
    let mine = my_answer(s, e);
    let id = e.id;
    let mut row = div()
        .id("m-ev-answers")
        .mx(px(14.))
        .mt(px(14.))
        .p(px(4.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .gap(px(4.));
    for (key, label, a) in [
        ("yes", "Going", Answer::Yes),
        ("maybe", "Maybe", Answer::Maybe),
        ("no", "No", Answer::No),
    ] {
        let on = mine == Some(a);
        row = row.child(
            div()
                .id(SharedString::from(format!("m-ev-answer-{key}")))
                .flex_1()
                .h(px(38.))
                .rounded(px(9.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(t.accent)
                        .text_color(gpui_kit::white())
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.bg(t.raised).text_color(t.text))
                .when(on, |d| d.child(icon("check", 13., gpui_kit::white())))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| this.answer(id, a, cx)))
                .test_support(),
        );
    }
    Some(row.test_support().into_any_element())
}
