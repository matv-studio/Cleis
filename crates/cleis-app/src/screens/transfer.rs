//! Mockup 84g: My calendar and Team planning go away. At the opening, when a calendar of an
//! account (or another Cleis calendar) takes writing, their events move to a calendar of the
//! person's, one choice per line; nothing is deleted before it is moved. My calendar may also
//! stay, as a Cleis calendar (kept in the vault). Each member moves the events they made in
//! Team planning. Tasks stay in Cleis (a copy goes to the calendar marked Default). Later:
//! asked again at the next opening.

use super::agenda::{MoveTarget, cleis_choices, cleis_main_name};
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::EventId;
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, div, px};
use std::collections::BTreeMap;

/// What the dialog keeps while it is open.
#[derive(Default)]
pub struct TransferUi {
    /// Each line's destination, as chosen (the Default calendar otherwise).
    pub picks: BTreeMap<String, MoveTarget>,
    /// The line whose menu is open.
    pub menu: Option<String>,
    /// Later: not asked again before the next opening.
    pub later: bool,
    /// The empty lines settled, once per opening.
    pub settled: bool,
}

/// One line: My calendar (`mine`) or an organization's Team planning (`team-<key>`).
pub struct Line {
    pub key: String,
    pub name: String,
    pub events: Vec<EventId>,
    pub tasks: usize,
}

/// My calendar's events (made in Cleis, in the first Cleis calendar).
fn mine_events(s: &Session) -> Vec<EventId> {
    s.agenda
        .events
        .iter()
        .filter(|e| {
            e.outside.is_none()
                && e.cal.is_none()
                && !super::agenda_org::is_calendar(&s.agenda, e.space)
        })
        .map(|e| e.id)
        .collect()
}

/// The events I made in an organization's Team planning.
fn team_events(s: &Session, org: &str) -> Vec<EventId> {
    s.agenda
        .events
        .iter()
        .filter(|e| {
            e.outside.is_none()
                && super::agenda_org::is_calendar(&s.agenda, e.space)
                && s.org_of(e.space).is_some_and(|o| o.m.key() == org)
                && super::agenda_org::me_in(s, e.space).is_some_and(|m| e.author == Some(m))
        })
        .map(|e| e.id)
        .collect()
}

/// The calendars of the accounts that take new events.
fn account_targets(s: &Session) -> Vec<(MoveTarget, String)> {
    s.prefs
        .calendar
        .outside
        .iter()
        .filter(|c| c.used && c.writable() && c.owner().is_none() && c.is_account())
        .map(|c| {
            (
                MoveTarget::Outside(c.key.clone()),
                format!("{} · {}", c.label(), c.account().unwrap_or_default()),
            )
        })
        .collect()
}

/// Where a line's events can go: My calendar stays a Cleis calendar, or goes to an account's
/// or another Cleis calendar's; Team planning's go to a calendar of mine.
pub fn targets(s: &Session, line: &str) -> Vec<(MoveTarget, String)> {
    let mut v = account_targets(s);
    for (k, name) in cleis_choices(s) {
        match k {
            None if line == "mine" => {
                v.push((MoveTarget::Mine, tr("Keep as Cleis calendar").into()))
            }
            None => v.push((MoveTarget::Mine, name)),
            Some(k) => v.push((
                MoveTarget::Cleis(k.trim_start_matches("cleis:").to_owned()),
                name,
            )),
        }
    }
    v
}

/// The lines to ask about; the empty ones are settled without asking.
pub fn lines(s: &Session) -> Vec<Line> {
    let p = &s.prefs.calendar;
    let mut v = vec![];
    if !p.moved && !p.no_local {
        let events = mine_events(s);
        let tasks = s
            .agenda
            .tasks
            .iter()
            .filter(|k| !super::agenda_org::is_calendar(&s.agenda, k.space))
            .count();
        if !events.is_empty() {
            v.push(Line {
                key: "mine".into(),
                name: tr("My calendar").into(),
                events,
                tasks,
            });
        }
    }
    for o in s.all_orgs() {
        let k = o.m.key();
        if p.team_moved.contains(&k) {
            continue;
        }
        let events = team_events(s, &k);
        if !events.is_empty() {
            v.push(Line {
                key: format!("team-{k}"),
                name: format!("{} · {}", tr("Team Planning"), o.m.name),
                events,
                tasks: 0,
            });
        }
    }
    v
}

/// The destination of a line: the one picked, else the calendar marked Default.
pub fn pick(s: &Session, line: &str) -> Option<MoveTarget> {
    let all = targets(s, line);
    if let Some(t) = s.agenda.transfer.picks.get(line)
        && all.iter().any(|(x, _)| x == t)
    {
        return Some(t.clone());
    }
    let default = crate::outlook::default_calendar(s).map(|k| match k.strip_prefix("cleis:") {
        Some(id) => MoveTarget::Cleis(id.to_owned()),
        None => MoveTarget::Outside(k),
    });
    default
        .filter(|d| all.iter().any(|(x, _)| x == d))
        .or_else(|| all.first().map(|(x, _)| x.clone()))
}

/// Whether the dialog shows: something to move, and somewhere of mine to move it.
pub fn due(s: &Session) -> bool {
    !s.agenda.transfer.later
        && !(account_targets(s).is_empty() && s.prefs.calendar.cleis.is_empty())
        && !lines(s).is_empty()
}

impl CleisApp {
    /// What has nothing to move is settled at once: an empty My calendar goes when an account
    /// takes new events (or stays as the Cleis calendar), an organization without events of
    /// mine is done.
    pub fn transfer_settle_empty(&mut self, cx: &mut Context<Self>) {
        let quiet = self.demo || self.no_shortcuts;
        let Some(s) = self.session() else { return };
        if s.agenda.transfer.settled {
            return;
        }
        // The demo and the tests ask nothing (a test that wants the dialog opens it).
        if quiet {
            s.agenda.transfer.settled = true;
            s.agenda.transfer.later = true;
            return;
        }
        if !s.agenda.loaded {
            return;
        }
        s.agenda.transfer.settled = true;
        let p = &s.prefs.calendar;
        let accounts = !account_targets(s).is_empty();
        let mine_empty = !p.moved && !p.no_local && mine_events(s).is_empty() && accounts;
        let orgs: Vec<String> = s
            .all_orgs()
            .map(|o| o.m.key())
            .filter(|k| !p.team_moved.contains(k))
            .filter(|k| team_events(s, k).is_empty())
            .collect();
        if !mine_empty && orgs.is_empty() {
            return;
        }
        self.calendar_prefs_with(
            move |p| {
                if mine_empty {
                    p.moved = true;
                    p.no_local = true;
                }
                p.team_moved.extend(orgs);
            },
            cx,
        );
    }

    /// Move: each line's events go to its calendar; My calendar leaves (or stays, as the Cleis
    /// calendar), Team planning's events I made leave it.
    pub fn transfer_move(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let plan: Vec<(Line, MoveTarget)> = lines(s)
            .into_iter()
            .filter_map(|l| pick(s, &l.key).map(|t| (l, t)))
            .collect();
        let home = s.vault.home_space();
        let mut failed = None;
        let mut mine_kept = false;
        let mut mine_to: Option<String> = None;
        let mut teams = vec![];
        for (line, to) in &plan {
            if line.key == "mine" && *to == MoveTarget::Mine {
                mine_kept = true;
                continue;
            }
            for id in &line.events {
                let Some(old) = s.agenda.events.iter().find(|e| e.id == *id).cloned() else {
                    continue;
                };
                let mut e = old.clone();
                e.id = EventId::new();
                e.space = home;
                e.team = false;
                e.updated = cleis_core::now();
                e.copy = None;
                e.outside = match to {
                    MoveTarget::Outside(k) => Some(cleis_core::outside::OutsideRef {
                        calendar: k.clone(),
                        ..Default::default()
                    }),
                    _ => None,
                };
                e.cal = match to {
                    MoveTarget::Cleis(k) => Some(k.clone()),
                    _ => None,
                };
                // Its copy written to an account before (69e) goes: the moved event takes
                // its place.
                if old.copy.as_ref().is_some_and(|r| !r.id.is_empty()) {
                    crate::outlook::event_copy_gone(s, &old);
                }
                match s
                    .vault
                    .put_event(&e)
                    .and_then(|_| s.vault.purge_event(old.id))
                {
                    Ok(_) => {
                        s.agenda.events.retain(|x| x.id != old.id);
                        s.agenda.events.push(e);
                    }
                    Err(x) => failed = Some(x.to_string()),
                }
            }
            if line.key == "mine" {
                if let MoveTarget::Outside(k) = to {
                    mine_to = Some(k.clone());
                }
            } else if let Some(k) = line.key.strip_prefix("team-") {
                teams.push(k.to_owned());
            }
        }
        let had_mine = plan.iter().any(|(l, _)| l.key == "mine");
        s.agenda.transfer = TransferUi {
            settled: true,
            ..Default::default()
        };
        s.agenda.mirror_dirty = true;
        if let Some(e) = failed {
            s.toast = Some(crate::trf!("Not saved: {}", e).into());
            cx.notify();
            return;
        }
        self.calendar_prefs_with(
            move |p| {
                if had_mine {
                    p.moved = true;
                    p.no_local = !mine_kept;
                }
                if let Some(k) = &mine_to
                    && p.new_in.is_none()
                {
                    super::accounts::make_default(p, k);
                }
                p.team_moved.extend(teams);
            },
            cx,
        );
        if !self.demo {
            crate::outlook::read_accounts(self, cx);
        }
        if self.session().is_some_and(|s| s.org.is_some()) {
            self.org_sync(None, cx);
        }
        cx.notify();
    }

    pub fn transfer_later(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.session() {
            s.agenda.transfer.later = true;
            s.agenda.transfer.menu = None;
        }
        cx.notify();
    }
}

/// The dialog (mockup 84g).
pub fn dialog(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    if !due(s) {
        return None;
    }
    let ls = lines(s);
    let mut list = div()
        .flex()
        .flex_col()
        .rounded(RADIUS_MD)
        .border_1()
        .border_color(t.line);
    for (i, l) in ls.iter().enumerate() {
        let all = targets(s, &l.key);
        let now = pick(s, &l.key);
        let now_name = all
            .iter()
            .find(|(x, _)| Some(x) == now.as_ref())
            .map(|(_, n)| n.clone())
            .unwrap_or_default();
        let open = s.agenda.transfer.menu.as_deref() == Some(l.key.as_str());
        let mut m = menu_box(t).relative().w(px(300.));
        for (j, (target, name)) in all.into_iter().enumerate() {
            let here = Some(&target) == now.as_ref();
            let key = l.key.clone();
            m = m.child(
                menu_item(
                    format!("transfer-to-{i}-{j}"),
                    t,
                    here.then_some("check"),
                    name,
                    false,
                )
                .when(!here, |d| d.pl(px(30.)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(s) = this.session() {
                        s.agenda.transfer.picks.insert(key.clone(), target.clone());
                        s.agenda.transfer.menu = None;
                    }
                    cx.notify();
                }))
                .test_support(),
            );
        }
        let what = if l.tasks > 0 {
            format!(
                "{} · {}",
                crate::i18n::plural(l.events.len(), "{} event", "{} events"),
                crate::i18n::plural(l.tasks, "{} task", "{} tasks")
            )
        } else if l.key == "mine" {
            crate::i18n::plural(l.events.len(), "{} event", "{} events")
        } else {
            crate::i18n::plural(l.events.len(), "{} event you made", "{} events you made")
        };
        let key = l.key.clone();
        list = list.child(
            div()
                .px(px(12.))
                .py(px(8.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(i > 0, |d| d.border_t_1().border_color(t.line))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().child(l.name.clone()))
                        .child(
                            div()
                                .text_size(TEXT_SM)
                                .text_color(t.text_muted)
                                .child(what),
                        ),
                )
                .child(icon("arrowR", 13., t.text_muted))
                .child(
                    div()
                        .relative()
                        .child(
                            button(
                                SharedString::from(format!("transfer-pick-{i}")),
                                t,
                                BtnKind::Default,
                                false,
                            )
                            .max_w(px(300.))
                            .child(div().truncate().child(now_name))
                            .child(icon("chevron", 12., t.text_muted))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(s) = this.session() {
                                    s.agenda.transfer.menu = if s.agenda.transfer.menu.as_deref()
                                        == Some(key.as_str())
                                    {
                                        None
                                    } else {
                                        Some(key.clone())
                                    };
                                }
                                cx.notify();
                            }))
                            .test_support(),
                        )
                        .when(open, |d| {
                            d.child(popup_below(menu_in("transfer-menu", m), CONTROL_MD))
                        }),
                ),
        );
    }
    let title = if ls.iter().any(|l| l.key == "mine") && ls.iter().any(|l| l.key != "mine") {
        "My calendar and Team planning go away"
    } else if ls.iter().any(|l| l.key == "mine") {
        "My calendar goes away"
    } else {
        "Team planning goes away"
    };
    let _ = cleis_main_name;
    let body = dialog_box(t)
        .id("transfer")
        .w(px(600.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .text_size(TEXT_LG)
                .font_weight(W_MEDIUM)
                .child(tr(title)),
        )
        .child(
            div()
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(tr(
                    "What they hold moves to a calendar of yours first; nothing is deleted before.",
                )),
        )
        .child(list)
        .child(
            div()
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(tr(
                    "Each member moves the events they made, at their next opening. Tasks keep their subtasks and project in Cleis; a copy goes to the calendar.",
                )),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    button("transfer-later", t, BtnKind::Default, false)
                        .child(tr("Later"))
                        .on_click(cx.listener(|this, _, _, cx| this.transfer_later(cx)))
                        .test_support(),
                )
                .child(
                    button("transfer-move", t, BtnKind::Primary, false)
                        .child(tr("Move"))
                        .on_click(cx.listener(|this, _, _, cx| this.transfer_move(cx)))
                        .test_support(),
                ),
        );
    Some(scrim(t).child(body.test_support()))
}
