//! Outlook calendars and `.ics` links kept in step with the calendar (D-163), and my calendar
//! published as a link. The network runs in the background; the vault is changed on the
//! interface's thread when the answers come.
//!
//! Outlook: the account's calendars are read whole over a window of days (Graph's delta only
//! follows the primary calendar), every five minutes and on demand; a change made in Cleis to
//! one of their events is sent first (created, changed, deleted), then the calendar read again.
//! An event read from outside has an id made from its calendar and its id there (UUID v5), so
//! two computers reading the same event make the same event, and their vaults merge it.

use crate::app::{CleisApp, Session};
use crate::cloud::{self, Cloud};
use crate::i18n::tr;
use cleis_core::EventId;
use cleis_core::ics::{self, Instance};
use cleis_core::outside::{Details, OutsideCal, OutsideRef, Source};
use cleis_core::work::{Colour, Event};
use gpui_kit::Context;
use gpui_kit::prelude::*;
use serde::{Deserialize, Serialize};

/// What Cleis asks Microsoft for to keep Outlook's calendars.
pub const SCOPES: &str = "openid profile email offline_access User.Read Calendars.ReadWrite";
/// Seconds between two readings of Outlook.
pub const OUTLOOK_EVERY: i64 = 300;
/// The days read around today (a month back, a year ahead).
const BACK: i64 = 31;
const AHEAD: i64 = 366;

/// An Outlook account, kept sealed in the vault (`outlook:<address>`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Account {
    pub account: String,
    pub refresh: String,
    /// Graph's address (a stand-in in the tests).
    pub api: String,
}

fn setting_key(account: &str) -> String {
    format!("outlook:{account}")
}

/// The id of an event read from outside: the same on every computer.
pub fn event_id(calendar: &str, id: &str) -> EventId {
    EventId(uuid::Uuid::new_v5(
        &uuid::Uuid::NAMESPACE_URL,
        format!("cleis-outside:{calendar}:{id}").as_bytes(),
    ))
}

/// What an event shows, to see whether Cleis changed it since it was read.
pub fn fingerprint(e: &Event) -> String {
    let h = cleis_crypto::sha256(
        format!(
            "{}\u{1}{}\u{1}{}\u{1}{}\u{1}{:?}\u{1}{:?}",
            e.title, e.notes, e.day, e.end_day, e.start, e.end
        )
        .as_bytes(),
    );
    data_encoding::HEXLOWER.encode(&h[..8])
}

/// This computer's time zone, both ways (chrono's local zone).
pub fn to_local(unix: i64) -> (i64, u16) {
    use chrono::{Local, TimeZone, Timelike};
    match Local.timestamp_opt(unix, 0).single() {
        Some(t) => {
            let naive = t.naive_local();
            let day = naive.and_utc().timestamp().div_euclid(86_400);
            (day, (t.hour() * 60 + t.minute()) as u16)
        }
        None => (
            unix.div_euclid(86_400),
            ((unix.rem_euclid(86_400)) / 60) as u16,
        ),
    }
}

pub fn to_utc(day: i64, minutes: u16) -> i64 {
    use chrono::{Local, TimeZone};
    let wall = day * 86_400 + i64::from(minutes) * 60;
    let naive = chrono::DateTime::from_timestamp(wall, 0)
        .map(|d| d.naive_utc())
        .unwrap_or_default();
    // A time skipped by the change to summer time: the one an hour later.
    match Local.from_local_datetime(&naive).earliest().or_else(|| {
        Local
            .from_local_datetime(&(naive + chrono::Duration::hours(1)))
            .earliest()
    }) {
        Some(t) => t.timestamp(),
        None => wall,
    }
}

/// An instance read from outside, as an event of my calendar.
fn event_of(s: &Session, cal: &OutsideCal, i: &Instance, old: Option<&Event>) -> Event {
    let mut e = old.cloned().unwrap_or_else(|| Event {
        id: event_id(&cal.key, &i.id),
        space: s.vault.home_space(),
        ..Default::default()
    });
    e.title = i.title.clone();
    e.notes = i.notes.clone();
    e.day = i.day;
    e.end_day = i.end_day;
    e.start = i.start;
    e.end = i.end;
    e.updated = cleis_core::now();
    let mut r = OutsideRef {
        calendar: cal.key.clone(),
        id: i.id.clone(),
        change: i.change.clone(),
        join: i.join.clone(),
        web: i.web.clone(),
        organizer: i.organizer.clone(),
        place: i.place.clone(),
        answer: i.answer.clone(),
        seen: String::new(),
        teams: old
            .and_then(|o| o.outside.as_ref())
            .is_some_and(|r| r.teams),
    };
    r.seen = fingerprint(&e);
    e.outside = Some(r);
    e
}

/// The calendar's events replaced by those read: added, changed, gone (only those of the
/// window read; an event changed in Cleis and not yet sent is left alone).
fn apply(app: &mut CleisApp, key: &str, read: Vec<Instance>, from: i64, to: i64) -> usize {
    let Some(s) = app.session() else { return 0 };
    let Some(cal) = s
        .prefs
        .calendar
        .outside
        .iter()
        .find(|c| c.key == key)
        .cloned()
    else {
        return 0;
    };
    let mut changed = 0;
    let mut seen = std::collections::BTreeSet::new();
    for i in &read {
        let id = event_id(&cal.key, &i.id);
        seen.insert(id);
        let old = s.agenda.events.iter().find(|e| e.id == id);
        if old.is_some_and(|o| {
            o.outside
                .as_ref()
                .is_some_and(|r| r.seen != fingerprint(o) && cal.writable())
        }) {
            continue;
        }
        let e = event_of(s, &cal, i, old);
        if old.is_some_and(|o| o.outside == e.outside && o.title == e.title && o.notes == e.notes) {
            continue;
        }
        if s.vault.put_event(&e).is_ok() {
            changed += 1;
            match s.agenda.events.iter_mut().find(|x| x.id == e.id) {
                Some(x) => *x = e,
                None => s.agenda.events.push(e),
            }
        }
    }
    let gone: Vec<EventId> = s
        .agenda
        .events
        .iter()
        .filter(|e| {
            e.outside
                .as_ref()
                .is_some_and(|r| r.calendar == key && !r.id.is_empty())
                && !seen.contains(&e.id)
                && e.end_day >= from
                && e.day <= to
        })
        .map(|e| e.id)
        .collect();
    for id in &gone {
        let _ = s.vault.purge_event(*id);
        changed += 1;
    }
    s.agenda.events.retain(|e| !gone.contains(&e.id));
    changed
}

fn set_read(
    app: &mut CleisApp,
    key: &str,
    err: Option<String>,
    name: Option<String>,
    cx: &mut Context<CleisApp>,
) {
    let key = key.to_owned();
    app.calendar_prefs_with(
        move |p| {
            if let Some(c) = p.outside.iter_mut().find(|c| c.key == key) {
                if err.is_none() {
                    c.read = Some(cleis_core::now());
                }
                c.error = err;
                if let Some(n) = name
                    && c.name.trim().is_empty()
                {
                    c.name = n;
                }
            }
        },
        cx,
    );
}

/// A subscribed link read now.
pub fn read_link(app: &mut CleisApp, key: &str, cx: &mut Context<CleisApp>) {
    let Some(s) = app.session() else { return };
    let Some(url) = s
        .prefs
        .calendar
        .outside
        .iter()
        .find_map(|c| match &c.source {
            Source::Link { url } if c.key == key => Some(url.clone()),
            _ => None,
        })
    else {
        return;
    };
    if !s.agenda.outside_busy.insert(key.to_owned()) {
        return;
    }
    let today = crate::screens::agenda::today();
    let (from, to) = (today - BACK, today + AHEAD);
    let key = key.to_owned();
    let stand_in = app.ics_stand_in.clone();
    let task = cx.background_spawn(async move {
        let text = match stand_in {
            Some(t) => Ok(t),
            None => cloud::fetch(&url),
        }?;
        let name = ics::calendar_name(&text);
        ics::read(&text, from, to, &to_local)
            .map(|v| (v, name))
            .map_err(str::to_owned)
    });
    cx.spawn(async move |this, cx| {
        let r = task.await;
        this.update(cx, |app, cx| {
            if let Some(s) = app.session() {
                s.agenda.outside_busy.remove(&key);
            }
            match r {
                Ok((read, name)) => {
                    apply(app, &key, read, from, to);
                    set_read(app, &key, None, name, cx);
                }
                Err(e) => set_read(app, &key, Some(e), None, cx),
            }
            cx.notify();
        })
        .ok();
    })
    .detach();
}

/// Connect an Outlook account: the browser asks the person, then the calendars are listed.
pub fn connect(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    let e = app.cloud_hosts.of(Cloud::Microsoft).clone();
    if !e.usable(Cloud::Microsoft) {
        app.toast(tr("Not available in this build"), cx);
        return;
    }
    let pending = match cloud::prepare_scoped(Cloud::Microsoft, &e, "", false, SCOPES) {
        Ok(p) => p,
        Err(err) => {
            app.toast_for(err, 6, cx);
            return;
        }
    };
    app.outlook_url = Some(pending.url.clone());
    if !cfg!(test)
        && !app.demo
        && app.cloud_hosts.of(Cloud::Microsoft).api
            == cloud::Endpoints::official(Cloud::Microsoft).api
    {
        cx.open_url(&pending.url);
    }
    app.toast(tr("Sign in to Microsoft in the browser"), cx);
    let api = e.api.clone();
    let task = cx.background_spawn(async move {
        let g = cloud::finish(pending)?;
        let (_, me) = cloud::graph("GET", &format!("{api}/me"), &g.token, None)?;
        let account = me["mail"]
            .as_str()
            .or(me["userPrincipalName"].as_str())
            .map(str::to_owned)
            .unwrap_or(g.account.clone());
        let (_, cals) = cloud::graph("GET", &format!("{api}/me/calendars"), &g.token, None)?;
        // A work or school account has an organization (tenant): Teams meetings can be made.
        let work = !account.ends_with("@outlook.com")
            && !account.ends_with("@hotmail.com")
            && !account.ends_with("@live.com")
            && cals["value"].as_array().is_some_and(|v| {
                v.iter().any(|c| {
                    c["allowedOnlineMeetingProviders"]
                        .as_array()
                        .is_some_and(|p| p.iter().any(|x| x == "teamsForBusiness"))
                })
            });
        Ok::<_, String>((g, account, cals, work, api))
    });
    cx.spawn(async move |this, cx| {
        let r = task.await;
        this.update(cx, |app, cx| match r {
            Ok((g, account, cals, work, api)) => {
                let Some(s) = app.session() else { return };
                let acc = Account {
                    account: account.clone(),
                    refresh: g.refresh,
                    api,
                };
                if let Err(e) = s.vault.set_org_setting(&setting_key(&account), &Some(acc)) {
                    app.toast_for(crate::trf!("Not saved: {}", e), 6, cx);
                    return;
                }
                let colours = [Colour::Blue, Colour::Purple, Colour::Teal, Colour::Orange];
                let have = s.prefs.calendar.outside.clone();
                let mut list = vec![];
                for (n, c) in cals["value"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                {
                    let Some(id) = c["id"].as_str() else { continue };
                    let key = format!("ms:{account}:{id}");
                    if have.iter().any(|h| h.key == key) {
                        continue;
                    }
                    list.push(OutsideCal {
                        key,
                        source: Source::Outlook {
                            account: account.clone(),
                            calendar: id.to_owned(),
                            can_edit: c["canEdit"].as_bool().unwrap_or(false),
                            default: c["isDefaultCalendar"].as_bool().unwrap_or(false),
                            work,
                        },
                        name: c["name"].as_str().unwrap_or("Calendar").to_owned(),
                        colour: colours[n % colours.len()],
                        // The default calendar shown; the others ticked by the person.
                        shown: c["isDefaultCalendar"].as_bool().unwrap_or(n == 0),
                        every: 5,
                        read: None,
                        error: None,
                    });
                }
                app.calendar_prefs_with(move |p| p.outside.extend(list), cx);
                app.toast(crate::trf!("{} connected", account), cx);
                read_outlook(app, cx);
            }
            Err(e) if e == "Cancelled" => {}
            Err(e) => app.toast_for(e, 8, cx),
        })
        .ok();
    })
    .detach();
}

/// The account given back: its keys forgotten on this vault (Microsoft keeps Cleis allowed
/// until the person removes it from their account's apps).
pub fn forget_account(app: &mut CleisApp, account: &str) {
    if let Some(s) = app.session() {
        let _ = s
            .vault
            .set_org_setting::<Option<Account>>(&setting_key(account), &None);
    }
}

fn accounts(s: &Session) -> Vec<Account> {
    let mut names: Vec<String> = s
        .prefs
        .calendar
        .outside
        .iter()
        .filter_map(|c| c.account().map(str::to_owned))
        .collect();
    names.sort();
    names.dedup();
    names
        .iter()
        .filter_map(|n| {
            s.vault
                .org_setting::<Option<Account>>(&setting_key(n))
                .ok()
                .flatten()
                .flatten()
        })
        .collect()
}

/// An event sent to Outlook: its id there, its change key, its Teams link.
type Sent = (String, String, Option<String>);

/// A change to send to Outlook.
enum Send {
    Create {
        cal: String,
        event: Event,
        teams: bool,
    },
    Change {
        id: String,
        event: Event,
    },
    Delete {
        id: String,
        event: EventId,
    },
    Answer {
        id: String,
        answer: String,
    },
}

/// Every Outlook account read now: Cleis' changes sent first, then each calendar read.
pub fn read_outlook(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    let Some(s) = app.session() else { return };
    let today = crate::screens::agenda::today();
    let (from, to) = (today - BACK, today + AHEAD);
    for acc in accounts(s) {
        let busy_key = format!("outlook:{}", acc.account);
        if !s.agenda.outside_busy.insert(busy_key.clone()) {
            continue;
        }
        let cals: Vec<OutsideCal> = s
            .prefs
            .calendar
            .outside
            .iter()
            .filter(|c| c.account() == Some(acc.account.as_str()))
            .cloned()
            .collect();
        // Changes made in Cleis: new events, changed ones, deleted ones, answers.
        let mut sends = vec![];
        for c in &cals {
            let Source::Outlook {
                calendar,
                can_edit,
                work,
                ..
            } = &c.source
            else {
                continue;
            };
            for e in &s.agenda.events {
                let Some(r) = e.outside.as_ref().filter(|r| r.calendar == c.key) else {
                    continue;
                };
                if r.id.is_empty() && *can_edit {
                    sends.push(Send::Create {
                        cal: calendar.clone(),
                        event: e.clone(),
                        teams: *work && r.teams,
                    });
                } else if *can_edit && r.seen != fingerprint(e) {
                    sends.push(Send::Change {
                        id: r.id.clone(),
                        event: e.clone(),
                    });
                }
            }
            for e in &s.agenda.trash_events {
                if let Some(r) = e
                    .outside
                    .as_ref()
                    .filter(|r| r.calendar == c.key && !r.id.is_empty())
                    && *can_edit
                {
                    sends.push(Send::Delete {
                        id: r.id.clone(),
                        event: e.id,
                    });
                }
            }
        }
        for (id, answer) in std::mem::take(&mut s.agenda.outside_answers) {
            sends.push(Send::Answer { id, answer });
        }
        let e = cloud::Endpoints::of_api(Cloud::Microsoft, &acc.api);
        let api = acc.api.clone();
        let account = acc.account.clone();
        let task = cx.background_spawn(async move {
            let g = cloud::refresh_scoped(&e, &acc.refresh, SCOPES)?;
            let token = g.token.clone();
            // Sent: (local event, its new outside id and change key) or a deletion done.
            let mut sent: Vec<(EventId, Option<Sent>)> = vec![];
            let mut errors = vec![];
            for x in sends {
                let r = match &x {
                    Send::Create { cal, event, teams } => cloud::graph(
                        "POST",
                        &format!("{api}/me/calendars/{cal}/events"),
                        &token,
                        Some(&ics::to_graph(event, &to_utc, *teams)),
                    )
                    .map(|(_, v)| {
                        sent.push((
                            event.id,
                            Some((
                                v["id"].as_str().unwrap_or_default().to_owned(),
                                v["changeKey"].as_str().unwrap_or_default().to_owned(),
                                v["onlineMeeting"]["joinUrl"].as_str().map(str::to_owned),
                            )),
                        ))
                    }),
                    Send::Change { id, event } => cloud::graph(
                        "PATCH",
                        &format!("{api}/me/events/{id}"),
                        &token,
                        Some(&ics::to_graph(event, &to_utc, false)),
                    )
                    .map(|(_, v)| {
                        sent.push((
                            event.id,
                            Some((
                                id.clone(),
                                v["changeKey"].as_str().unwrap_or_default().to_owned(),
                                None,
                            )),
                        ))
                    }),
                    Send::Delete { id, event } => {
                        cloud::graph("DELETE", &format!("{api}/me/events/{id}"), &token, None)
                            .or_else(|e| if e.contains("(404)") { Ok((404, serde_json::Value::Null)) } else { Err(e) })
                            .map(|_| sent.push((*event, None)))
                    }
                    Send::Answer { id, answer } => {
                        let verb = match answer.as_str() {
                            "accepted" => "accept",
                            "tentative" => "tentativelyAccept",
                            _ => "decline",
                        };
                        cloud::graph(
                            "POST",
                            &format!("{api}/me/events/{id}/{verb}"),
                            &token,
                            Some(&serde_json::json!({ "sendResponse": true })),
                        )
                        .map(|_| ())
                    }
                };
                if let Err(e) = r {
                    errors.push(e);
                }
            }
            // Every calendar read whole over the window, page after page.
            let iso = |d: i64| format!("{}T00:00:00", cleis_core::work::iso(d));
            let mut read = vec![];
            for c in &cals {
                let Source::Outlook { calendar, .. } = &c.source else { continue };
                let mut url = format!(
                    "{api}/me/calendars/{calendar}/calendarView?startDateTime={}&endDateTime={}&$top=200",
                    iso(from),
                    iso(to + 1)
                );
                let mut got = vec![];
                let mut err = None;
                for _ in 0..50 {
                    match cloud::graph("GET", &url, &token, None) {
                        Ok((_, v)) => {
                            for ev in v["value"].as_array().into_iter().flatten() {
                                if let Some(i) = ics::from_graph(ev, &to_local) {
                                    got.push(i);
                                }
                            }
                            match v["@odata.nextLink"].as_str() {
                                Some(n) => url = n.to_owned(),
                                None => break,
                            }
                        }
                        Err(e) => {
                            err = Some(e);
                            break;
                        }
                    }
                }
                read.push((c.key.clone(), got, err));
            }
            Ok::<_, String>((g.refresh, sent, errors, read))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                if let Some(s) = app.session() {
                    s.agenda.outside_busy.remove(&busy_key);
                }
                match r {
                    Ok((refresh, sent, errors, read)) => {
                        if let Some(s) = app.session() {
                            let acc = Account {
                                account: account.clone(),
                                refresh,
                                api: api_of(s, &account),
                            };
                            let _ = s.vault.set_org_setting(&setting_key(&account), &Some(acc));
                            for (id, done) in sent {
                                match done {
                                    Some((gid, ck, join)) => {
                                        if let Some(e) =
                                            s.agenda.events.iter_mut().find(|e| e.id == id)
                                        {
                                            if let Some(r) = e.outside.as_mut() {
                                                r.id = gid;
                                                r.change = ck;
                                                if join.is_some() {
                                                    r.join = join;
                                                }
                                            }
                                            let fp = fingerprint(e);
                                            if let Some(r) = e.outside.as_mut() {
                                                r.seen = fp;
                                            }
                                            let _ = s.vault.put_event(e);
                                        }
                                    }
                                    None => {
                                        let _ = s.vault.purge_event(id);
                                        s.agenda.trash_events.retain(|e| e.id != id);
                                    }
                                }
                            }
                        }
                        // New events made in Cleis now have their Outlook ids: those read are
                        // the same events (made again under their stable id below).
                        for (key, got, err) in read {
                            let today = crate::screens::agenda::today();
                            if err.is_none() {
                                rekey(app, &key);
                                apply(app, &key, got, today - BACK, today + AHEAD);
                            }
                            set_read(app, &key, err.or(errors.first().cloned()), None, cx);
                        }
                    }
                    Err(e) => {
                        let keys: Vec<String> = app
                            .session()
                            .map(|s| {
                                s.prefs
                                    .calendar
                                    .outside
                                    .iter()
                                    .filter(|c| c.account() == Some(account.as_str()))
                                    .map(|c| c.key.clone())
                                    .collect()
                            })
                            .unwrap_or_default();
                        for k in keys {
                            set_read(app, &k, Some(e.clone()), None, cx);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

fn api_of(s: &Session, account: &str) -> String {
    s.vault
        .org_setting::<Option<Account>>(&setting_key(account))
        .ok()
        .flatten()
        .flatten()
        .map(|a| a.api)
        .unwrap_or_else(|| cloud::Endpoints::official(Cloud::Microsoft).api)
}

/// An event made in Cleis, now known to Outlook, takes the id every computer gives it.
fn rekey(app: &mut CleisApp, key: &str) {
    let Some(s) = app.session() else { return };
    let moves: Vec<(EventId, EventId)> = s
        .agenda
        .events
        .iter()
        .filter_map(|e| {
            let r = e
                .outside
                .as_ref()
                .filter(|r| r.calendar == key && !r.id.is_empty())?;
            let want = event_id(key, &r.id);
            (want != e.id).then_some((e.id, want))
        })
        .collect();
    for (old, new) in moves {
        if let Some(e) = s.agenda.events.iter_mut().find(|e| e.id == old) {
            e.id = new;
            let _ = s.vault.put_event(e);
            let _ = s.vault.purge_event(old);
        }
        if s.agenda.detail == Some(crate::screens::agenda::Detail::Event(old)) {
            s.agenda.detail = Some(crate::screens::agenda::Detail::Event(new));
        }
    }
}

/// My answer to an Outlook invitation, shown at once and sent at the next reading.
pub fn answer(app: &mut CleisApp, id: EventId, answer: &str, cx: &mut Context<CleisApp>) {
    let Some(s) = app.session() else { return };
    let Some(e) = s.agenda.events.iter_mut().find(|e| e.id == id) else {
        return;
    };
    let Some(r) = e.outside.as_mut() else { return };
    r.answer = Some(answer.to_owned());
    let gid = r.id.clone();
    let _ = s.vault.put_event(e);
    s.agenda.outside_answers.push((gid, answer.to_owned()));
    read_outlook(app, cx);
    cx.notify();
}

/// My calendar as an `.ics`: my events (not those read from outside), tasks with a time when
/// asked; private ones never.
pub fn my_calendar_ics(s: &Session, details: Details) -> String {
    let busy = details == Details::Busy;
    let mut out = vec![];
    for e in &s.agenda.events {
        if e.private || e.outside.is_some() {
            continue;
        }
        if crate::screens::agenda_org::is_calendar(&s.agenda, e.space) && !e.team {
            // An organization's event: mine when I am in it.
            let me = crate::screens::agenda_org::me_in(s, e.space);
            if !me.is_some_and(|m| e.involves(m)) {
                continue;
            }
        }
        out.push(ics::Out {
            uid: format!("{}@cleis", e.id),
            title: e.title.clone(),
            notes: if details == Details::Everything {
                e.notes.clone()
            } else {
                String::new()
            },
            place: String::new(),
            day: e.day,
            end_day: e.end_day,
            start: e.start,
            end: e.end,
            rule: ics::rule_of(e.repeat, e.day),
            busy_only: busy,
            updated: e.updated,
        });
    }
    if s.prefs.calendar.publish.tasks {
        for k in &s.agenda.tasks {
            let (Some(day), Some(time)) = (k.day, k.time) else {
                continue;
            };
            out.push(ics::Out {
                uid: format!("{}@cleis", k.id),
                title: k.title.clone(),
                day,
                end_day: day,
                start: Some(time),
                end: Some(
                    time.saturating_add(k.duration.unwrap_or(30).clamp(15, 1439) as u16)
                        .min(1439),
                ),
                busy_only: busy,
                updated: k.updated,
                ..Default::default()
            });
        }
    }
    let name = s
        .org
        .as_ref()
        .and_then(|o| o.me().map(|m| m.name.clone()))
        .unwrap_or_else(|| "Cleis".to_owned());
    ics::write(&name, &out, &to_utc, cleis_core::now())
}

/// My published calendar sent to the organization's server (or stopped there).
pub fn publish(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    let Some(s) = app.session() else { return };
    let p = s.prefs.calendar.publish.clone();
    if s.org.as_ref().is_none_or(|o| o.m.in_folder()) {
        return;
    }
    let ics = p.on.then(|| my_calendar_ics(s, p.details));
    let stamp = ics.as_deref().map(|t| {
        // DTSTAMP changes every time: compare without it.
        let body: String = t.lines().filter(|l| !l.starts_with("DTSTAMP")).collect();
        data_encoding::HEXLOWER
            .encode(&cleis_crypto::sha256(format!("{}{body}", p.token).as_bytes())[..8])
    });
    if s.agenda.published == stamp && stamp.is_some() {
        return;
    }
    s.agenda.published = stamp;
    let req = cleis_core::org::PublishCalendar {
        token: p.token.clone(),
        ics,
    };
    app.org_request::<_, serde_json::Value>("/v1/me/calendar", req, |_, _, _| {}, cx);
}

impl CleisApp {
    /// Every second (from `agenda_tick`): Outlook read every five minutes, each link at its
    /// interval, my published calendar sent again when it changed (checked every minute).
    pub fn outside_tick(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        let Some(s) = self.session() else { return };
        let now = cleis_core::now();
        let p = &s.prefs.calendar;
        let outlook_due = p.outside.iter().filter(|c| c.is_outlook()).any(|c| {
            c.read.is_none_or(|r| now - r >= OUTLOOK_EVERY)
                && c.error.as_deref() != Some("Outlook: sign in again")
        });
        let links: Vec<String> = p
            .outside
            .iter()
            .filter(|c| !c.is_outlook())
            .filter(|c| {
                let every = i64::from(c.every.max(15)) * 60;
                // After an error, again in a quarter of an hour.
                let since = c.read.unwrap_or(0);
                now - since >= every
                    && (c.error.is_none()
                        || now - s.agenda.outside_tried.get(&c.key).copied().unwrap_or(0) >= 900)
            })
            .map(|c| c.key.clone())
            .collect();
        let publish_due = p.publish.on && now - s.agenda.publish_checked >= 60;
        for k in &links {
            s.agenda.outside_tried.insert(k.clone(), now);
        }
        if publish_due {
            s.agenda.publish_checked = now;
        }
        if outlook_due && now - s.agenda.outlook_tried >= 60 {
            s.agenda.outlook_tried = now;
            read_outlook(self, cx);
        }
        for k in links {
            read_link(self, &k, cx);
        }
        if publish_due {
            publish(self, cx);
        }
    }
}
