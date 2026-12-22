//! Calendars of an account (Outlook by Microsoft Graph, D-163; Google Calendar, D-165) and `.ics`
//! links kept in step with the calendar, and my calendar published as a link. The network runs in
//! the background; the vault is changed on the interface's thread when the answers come.
//!
//! An account: its calendars are read whole over a window of days (Graph's delta only follows
//! the primary calendar; Google's sync token cannot be bounded by dates), every five minutes and
//! on demand; a change made in Cleis to one of their events is sent first (created, changed,
//! deleted, answered), then the calendar read again.
//! An event read from outside has an id made from its calendar and its id there (UUID v5), so
//! two computers reading the same event make the same event, and their vaults merge it.

use crate::app::{CleisApp, Session};
use crate::cloud::{self, Cloud};
use crate::i18n::tr;
use cleis_core::EventId;
use cleis_core::ics::{self, Instance};
use cleis_core::outside::{Details, OutsideCal, OutsideRef, Provider, Source};
use cleis_core::work::{Colour, Event};
use gpui_kit::Context;
use gpui_kit::prelude::*;
use serde::{Deserialize, Serialize};

/// What Cleis asks Microsoft for to keep Outlook's calendars.
pub const SCOPES: &str = "openid profile email offline_access User.Read Calendars.ReadWrite";
/// What Cleis asks Google for: the list of calendars, and their events read and written (both
/// "sensitive" scopes: declared on the consent screen and verified by Google).
pub const GOOGLE_SCOPES: &str = "openid email https://www.googleapis.com/auth/calendar.calendarlist.readonly https://www.googleapis.com/auth/calendar.events";
/// Seconds between two readings of an account.
pub const OUTLOOK_EVERY: i64 = 300;
/// The days read around today (a month back, a year ahead).
const BACK: i64 = 31;
const AHEAD: i64 = 366;

/// An account, kept sealed in the vault (`outlook:<address>`, `gcal:<address>`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Account {
    #[serde(default)]
    pub provider: Provider,
    pub account: String,
    pub refresh: String,
    /// Graph's address, or Google's (`https://www.googleapis.com`; stand-ins in the tests).
    pub api: String,
}

fn setting_key(p: Provider, account: &str) -> String {
    match p {
        Provider::Microsoft => format!("outlook:{account}"),
        Provider::Google => format!("gcal:{account}"),
    }
}

fn cloud_of(p: Provider) -> Cloud {
    match p {
        Provider::Microsoft => Cloud::Microsoft,
        Provider::Google => Cloud::Google,
    }
}

/// The Calendar API under Google's address.
fn gcal(api: &str) -> String {
    format!("{}/calendar/v3", api.trim_end_matches('/'))
}

/// A part of a Google address (calendar ids hold `@` and `#`).
fn seg(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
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
    // 07/12/2026: "private" counts too, added only when set (the fingerprints of the events
    // already sent stay the same).
    let h = seamline_crypto::sha256(
        format!(
            "{}\u{1}{}\u{1}{}\u{1}{}\u{1}{:?}\u{1}{:?}{}",
            e.title,
            e.notes,
            e.day,
            e.end_day,
            e.start,
            e.end,
            if e.private { "\u{1}private" } else { "" }
        )
        // Mockup 81c-A: a place typed on its card, added only when set (as "private").
        .chars()
        .chain(
            if e.place.is_empty() {
                String::new()
            } else {
                format!("\u{1}place {}", e.place)
            }
            .chars(),
        )
        // 17/12/2026: "free" (a task's copy) likewise: the copies written busy before are
        // sent once more, free.
        .chain(if e.free { "\u{1}free" } else { "" }.chars())
        .collect::<String>()
        .as_bytes(),
    );
    data_encoding::HEXLOWER.encode(&h[..8])
}

/// Mockup 66e: the calendar my tasks are written to — the default one for new events when
/// its Tasks box is ticked, else the first ticked.
pub fn tasks_calendar(s: &Session) -> Option<String> {
    let p = &s.prefs.calendar;
    let ok = |c: &&OutsideCal| c.tasks && c.used && c.writable() && c.is_account();
    p.new_in
        .as_ref()
        .and_then(|k| p.outside.iter().filter(ok).find(|c| &c.key == k))
        .or_else(|| p.outside.iter().find(ok))
        .map(|c| c.key.clone())
}

/// Mockup 84f: the calendar new events and tasks go to: the one chosen (`new_in`) while it
/// still takes them, else the first an account writes to; `None`: the Cleis calendar (while
/// there is one).
pub fn default_calendar(s: &Session) -> Option<String> {
    let p = &s.prefs.calendar;
    let takes = |c: &&OutsideCal| c.used && c.writable() && c.owner().is_none() && c.is_account();
    if let Some(k) = &p.new_in
        && p.outside.iter().filter(takes).any(|c| &c.key == k)
    {
        return Some(k.clone());
    }
    // Mockup 84g: another Cleis calendar.
    if let Some(k) = &p.new_in
        && let Some(id) = k.strip_prefix("cleis:")
        && p.cleis.iter().any(|c| c.id == id)
    {
        return Some(k.clone());
    }
    if !p.no_local {
        return None;
    }
    p.outside
        .iter()
        .filter(takes)
        .find(|c| c.mine)
        .or_else(|| p.outside.iter().find(takes))
        .map(|c| c.key.clone())
}

/// Mockup 69e: the calendar of `cals` (one account's) that My calendar is written to.
pub fn mine_calendar(cals: &[&OutsideCal]) -> Option<String> {
    cals.iter()
        .find(|c| c.mine && c.used && c.writable() && c.is_account())
        .map(|c| c.key.clone())
}

/// Mockup 69e: an event of My calendar (made in Cleis, not an organization's).
fn sent_event(s: &Session, e: &Event) -> bool {
    e.outside.is_none()
        && e.kept.is_none()
        && !e.team
        && !crate::screens::agenda_org::is_calendar(&s.agenda, e.space)
}

/// 16/12/2026: an event of My calendar that repeats an account's event (same title, days and
/// hours) — copied from it when the account left before D-…, then written back as a second
/// event. Its copy in the account is deleted and the Cleis event erased.
pub fn drop_written_twice(s: &mut Session) -> usize {
    let same = |a: &Event, b: &Event| {
        a.title == b.title
            && a.day == b.day
            && a.end_day == b.end_day
            && a.start == b.start
            && a.end == b.end
    };
    let twice: Vec<Event> =
        s.agenda
            .events
            .iter()
            // A repeated one: an occurrence of its own series read back is no second event.
            .filter(|e| single(e))
            .filter(|e| sent_event(s, e) && e.copy.as_ref().is_some_and(|r| !r.id.is_empty()))
            .filter(|e| {
                let copy = e.copy.as_ref().map(|r| event_id(&r.calendar, &r.id));
                s.agenda.events.iter().any(|o| {
                    o.outside.is_some() && Some(o.id) != copy && o.id != e.id && same(o, e)
                })
            })
            .cloned()
            .collect();
    for e in &twice {
        event_copy_gone(s, e);
        let _ = s.vault.purge_event(e.id);
    }
    let gone: Vec<EventId> = twice.iter().map(|e| e.id).collect();
    s.agenda.events.retain(|e| !gone.contains(&e.id));
    gone.len()
}

/// D-313: whether repeated events go to the accounts as series. Not while a computer of this
/// vault runs a Cleis before 0.5.8: it would take the occurrences read there for events written
/// twice, and erase the event. One copy, on its first day, is then written as before.
pub fn series_on(s: &Session) -> bool {
    const SEEN: i64 = 60 * 86_400;
    let me = s
        .vault
        .path()
        .map(|p| crate::screens::devices::this_device(&p));
    let now = cleis_core::now();
    iana_time_zone::get_timezone().is_ok()
        && !s.vault.devices().unwrap_or_default().iter().any(|d| {
            Some(d.id.as_str()) != me.as_deref()
                && !d.forgotten
                && matches!(d.os.as_str(), "Windows" | "macOS" | "Linux")
                && now - d.last_seen < SEEN
                && crate::update::newer("0.5.8", &d.version)
        })
}

/// An event as it goes to an account: repeated only when series are written.
fn as_series(mut e: Event, series: bool) -> Event {
    if !series {
        e.repeat = cleis_core::work::Repeat::Never;
    }
    e
}

/// Mockup 69e: the copy of an event of My calendar, as written to the account.
pub fn copy_event(e: &Event) -> Event {
    let mut c = e.clone();
    c.outside = c.copy.take();
    c.people.clear();
    c.invite = false;
    c
}

/// Mockup 69e: an event of My calendar erased — its copy in an account's calendar is deleted
/// there at the next reading (kept meanwhile as a deleted event, as a task's copy).
pub fn event_copy_gone(s: &mut Session, e: &Event) {
    if let Some(r) = e.copy.as_ref().filter(|r| !r.id.is_empty()) {
        // Under the id the account's event is known by when read (not the erased event's,
        // purged right after).
        let mut c = copy_event(e);
        c.id = event_id(&r.calendar, &r.id);
        if s.vault
            .put_event(&c)
            .and_then(|_| s.vault.delete_event(c.id))
            .is_ok()
        {
            s.agenda.trash_events.push(c);
        }
    }
}

/// Mockup 66e: my tasks with a day, not those of an organization's calendar.
fn sent_task(s: &Session, k: &cleis_core::work::Task) -> bool {
    // 17/12/2026: an organization's task given to me too (My Tasks shows it).
    k.day.is_some() && crate::screens::agenda_org::my_task(s, k)
}

/// The copy of a task in an account: noted in the task for one of mine, in my own vault for
/// one an organization gave me (17/12/2026).
fn task_copy<'a>(s: &'a Session, k: &'a cleis_core::work::Task) -> Option<&'a OutsideRef> {
    if crate::screens::agenda_org::is_calendar(&s.agenda, k.space) {
        s.task_copies.get(&k.id)
    } else {
        k.outside.as_ref()
    }
}

/// Graph's `transactionId` of a task's copy.
pub fn task_tx(id: cleis_core::TaskId) -> String {
    format!("cleis-task-{}", id.0)
}

/// 21/12/2026: the `transactionId` of an event Cleis makes in an account (Graph keeps it,
/// Google's id is made from it): found again there, it is changed, never made twice.
pub fn event_tx(id: EventId) -> String {
    format!("cleis-event-{}", id.0)
}

/// The Cleis event an event read in an account was made from.
fn tx_event(tx: &str) -> Option<EventId> {
    uuid::Uuid::parse_str(tx.strip_prefix("cleis-event-")?)
        .ok()
        .map(EventId)
}

/// An event that does not repeat: found again by its `transactionId` as one event.
fn single(e: &Event) -> bool {
    e.repeat == cleis_core::work::Repeat::Never
}

/// Whether an event read in an account was made by Cleis (an event's or a task's copy).
fn cleis_made(tx: &str) -> bool {
    tx_task(tx).is_some() || tx_event(tx).is_some()
}

/// The task a copy read in an account stands for.
fn tx_task(tx: &str) -> Option<cleis_core::TaskId> {
    uuid::Uuid::parse_str(tx.strip_prefix("cleis-task-")?)
        .ok()
        .map(cleis_core::TaskId)
}

/// The copies of an organization's tasks given to me, kept in my vault.
pub fn save_task_copies(s: &Session) {
    let _ = s.vault.set_org_setting(TASK_COPIES, &s.task_copies);
}

pub const TASK_COPIES: &str = "task_copies";

/// Mockup 66e: a task as the event written for it (at its time, or all day; ✓ when done).
pub fn task_event(k: &cleis_core::work::Task) -> Event {
    let day = k.day.unwrap_or_default();
    Event {
        id: EventId(k.id.0),
        space: k.space,
        title: if k.done.is_some() {
            format!("✓ {}", k.title)
        } else {
            k.title.clone()
        },
        notes: k.notes.clone(),
        day,
        end_day: k.end_day.unwrap_or(day).max(day),
        start: k.time,
        end: k
            .time
            .map(|t| (u32::from(t) + k.duration.unwrap_or(30).max(5)).min(24 * 60 - 1) as u16),
        reminder: k.reminder,
        outside: k.outside.clone(),
        // 17/12/2026: a task written to Teams / Outlook / Google doesn't make me busy.
        free: true,
        ..Default::default()
    }
}

/// Mockup 66e: a task erased — its copy in an account's calendar is deleted there at the next
/// reading (kept meanwhile as a deleted event, like an account's event deleted in Cleis).
pub fn task_copy_gone(s: &mut Session, k: &cleis_core::work::Task) {
    if k.outside.as_ref().is_some_and(|r| !r.id.is_empty()) {
        let e = task_event(k);
        if s.vault
            .put_event(&e)
            .and_then(|_| s.vault.delete_event(e.id))
            .is_ok()
        {
            s.agenda.trash_events.push(e);
        }
    }
}

/// Mockup 66f: an account's contacts read once (every page) with the sign-in's access, then
/// added to My contacts, those already there (same address or name) left out.
pub fn import_contacts(c: crate::cloud::Cloud, api: &str, token: &str, cx: &mut Context<CleisApp>) {
    use cleis_core::account_contacts::{from_graph, from_people, to_vcard};
    let (api, token) = (api.to_owned(), token.to_owned());
    let task = cx.background_spawn(async move {
        let mut url = c.contacts_url(&api);
        let mut all = vec![];
        for _ in 0..50 {
            let (_, v) = match c {
                Cloud::Microsoft => cloud::graph("GET", &url, &token, None)?,
                Cloud::Google => cloud::google("GET", &url, &token, None)?,
            };
            match c {
                Cloud::Microsoft => {
                    all.extend(from_graph(&v));
                    match v["@odata.nextLink"].as_str() {
                        Some(n) => url = n.to_owned(),
                        None => break,
                    }
                }
                Cloud::Google => {
                    all.extend(from_people(&v));
                    match v["nextPageToken"].as_str() {
                        Some(n) => {
                            let base = url.split("&pageToken=").next().unwrap_or(&url).to_owned();
                            url = format!("{base}&pageToken={n}");
                        }
                        None => break,
                    }
                }
            }
        }
        Ok::<_, String>(to_vcard(&all))
    });
    cx.spawn(async move |this, cx| {
        let r = task.await;
        this.update(cx, |app, cx| {
            let Some(s) = app.session() else { return };
            match r {
                Ok(text) => {
                    let Some(space) = crate::screens::contacts::personal_default(s) else {
                        return;
                    };
                    let mut cols: Vec<_> = s
                        .columns
                        .iter()
                        .filter(|c| c.table == cleis_core::column::Table::Contacts)
                        .cloned()
                        .collect();
                    let r = cleis_core::vcard::parse_into(
                        &text,
                        space,
                        &mut cols,
                        &crate::i18n::tr_dynamic,
                    );
                    let new: Vec<_> = r
                        .contacts
                        .into_iter()
                        .filter(|c| !crate::screens::contact_import::already_there(s, c))
                        .collect();
                    let n = new.len();
                    let ids: Vec<_> = new.iter().map(|c| c.id).collect();
                    s.remember_contacts(&ids);
                    let saved = if r.new_fields.is_empty() {
                        Ok(())
                    } else {
                        s.vault.set_contact_columns(&cols)
                    }
                    .and_then(|()| s.vault.put_contacts(&new));
                    s.toast = Some(match saved {
                        Ok(()) => {
                            if !r.new_fields.is_empty() {
                                s.columns
                                    .retain(|c| c.table != cleis_core::column::Table::Contacts);
                                s.columns.extend(cols);
                            }
                            s.contacts.extend(new);
                            crate::i18n::plural(n, "{} contact imported", "{} contacts imported")
                                .into()
                        }
                        Err(e) => crate::trf!("Not saved: {}", e).into(),
                    });
                }
                Err(e) => {
                    s.toast = Some(crate::trf!("Contacts not read: {}", e).into());
                }
            }
            cx.notify();
        })
        .ok();
    })
    .detach();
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
    e.private = i.private;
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
    // Mockup 66e: the copies of my tasks are not read back as events; 69e: nor those of My
    // calendar's events.
    // 17/12/2026: a task's copy written by another of my computers (its `transactionId`):
    // noted as the copy, never read back as an event.
    let mut adopted = false;
    for i in &read {
        let Some(tid) = i.tx.as_deref().and_then(tx_task) else {
            continue;
        };
        let Some(k) = s.agenda.tasks.iter().find(|k| k.id == tid) else {
            continue;
        };
        if !crate::screens::agenda_org::is_calendar(&s.agenda, k.space)
            || s.task_copies.get(&tid).is_some_and(|r| !r.id.is_empty())
        {
            continue;
        }
        let seen = sent_print(&task_event(k));
        s.task_copies.insert(
            tid,
            OutsideRef {
                calendar: key.to_owned(),
                id: i.id.clone(),
                change: i.change.clone(),
                seen,
                ..Default::default()
            },
        );
        adopted = true;
    }
    if adopted {
        save_task_copies(s);
    }
    let copies: std::collections::BTreeSet<String> = s
        .agenda
        .tasks
        .iter()
        .filter_map(|k| k.outside.as_ref())
        .chain(s.task_copies.values())
        .chain(s.agenda.events.iter().filter_map(|e| e.copy.as_ref()))
        .filter(|r| r.calendar == key && !r.id.is_empty())
        .map(|r| r.id.clone())
        .collect();
    // 21/12/2026: an event made by Cleis from one of mine (its `transactionId`, its Google id)
    // is never read back as a second one, its link lost or not.
    let here: std::collections::HashSet<EventId> = s.agenda.events.iter().map(|x| x.id).collect();
    let mine_made =
        |t: &str| tx_task(t).is_some() || tx_event(t).is_some_and(|e| here.contains(&e));
    for i in read
        .iter()
        .filter(|i| !copies.contains(&i.id) && !i.tx.as_deref().is_some_and(mine_made))
        // D-313: nor the occurrences of a series Cleis wrote.
        .filter(|i| !i.series.as_ref().is_some_and(|m| copies.contains(m)))
    {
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
        // An event made in Cleis for this calendar and repeated: each occurrence keeps what
        // only Cleis knows of it (its page, its people).
        let from = old
            .is_none()
            .then(|| {
                s.agenda
                    .series_from
                    .get(i.series.as_ref().unwrap_or(&i.id))
                    .map(|t| Event { id, ..t.clone() })
            })
            .flatten();
        let e = event_of(s, &cal, i, old.or(from.as_ref()));
        if old.is_some_and(|o| {
            o.outside == e.outside
                && o.title == e.title
                && o.notes == e.notes
                && o.private == e.private
        }) {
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
    if s.told.asked {
        s.told.pending.insert(key.to_owned());
    }
    if !s.agenda.outside_busy.insert(key.to_owned()) {
        return;
    }
    let host = url
        .split("://")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .unwrap_or_default()
        .to_owned();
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
                    told_done(app, &key, &host, None);
                }
                Err(e) => {
                    set_read(app, &key, Some(e.clone()), None, cx);
                    told_done(app, &key, &host, Some(e));
                }
            }
            cx.notify();
        })
        .ok();
    })
    .detach();
}

/// Connect an account (Outlook or Google): the browser asks the person, then the calendars are
/// listed. `hint`: the address to offer (the one the person joined the organization with).
pub fn connect(app: &mut CleisApp, p: Provider, hint: &str, cx: &mut Context<CleisApp>) {
    let c = cloud_of(p);
    let e = app.cloud_hosts.of(c).clone();
    if !e.usable(c) {
        app.toast(tr("Not available in this build"), cx);
        return;
    }
    // D-250: everything Cleis can use, asked at once.
    let scopes = c.all_scopes(false);
    let pending = match cloud::prepare_scoped(c, &e, hint, false, &scopes) {
        Ok(p) => p,
        Err(err) => {
            app.toast_for(err, 6, cx);
            return;
        }
    };
    app.outlook_url = Some(pending.url.clone());
    if !cfg!(test) && !app.demo && app.cloud_hosts.of(c).api == cloud::Endpoints::official(c).api {
        cx.open_url(&pending.url);
    }
    app.toast(
        match p {
            Provider::Microsoft => tr("Sign in to Microsoft in the browser"),
            Provider::Google => tr("Sign in to Google in the browser"),
        },
        cx,
    );
    let api = e.api.clone();
    let task = cx.background_spawn(async move { cloud::finish(pending) });
    cx.spawn(async move |this, cx| {
        let r = task.await;
        this.update(cx, |app, cx| match r {
            Ok(g) => adopt(app, p, g, api, cx),
            Err(e) if e == "Cancelled" => {}
            Err(e) => app.toast_for(e, 8, cx),
        })
        .ok();
    })
    .detach();
}

/// Whether a grant carries the calendars' access (the provider lists what was granted; Google
/// lets the person untick a scope on its consent page). No list: assumed granted.
pub fn grant_has_calendar(p: Provider, g: &cloud::Grant) -> bool {
    if g.scopes.is_empty() {
        return true;
    }
    let has = |s: &str| {
        g.scopes
            .split_whitespace()
            .any(|x| x.eq_ignore_ascii_case(s))
    };
    match p {
        Provider::Microsoft => has("Calendars.ReadWrite"),
        Provider::Google => {
            has("https://www.googleapis.com/auth/calendar.events")
                && has("https://www.googleapis.com/auth/calendar.calendarlist.readonly")
        }
    }
}

/// A calendar as its account lists it: (key, name, source, default).
pub(crate) type Listed = (String, String, Source, bool);

/// An account's calendars as its provider lists them (at the connection and at each reading,
/// D-249): (key, name, source, default). `account` may be empty for Google (its primary
/// calendar's id then names it).
pub(crate) fn list_calendars(
    p: Provider,
    api: &str,
    token: &str,
    account: &str,
) -> Result<(String, Vec<Listed>), String> {
    let account = account.to_owned();
    Ok(match p {
        Provider::Microsoft => {
            let v = ms_calendars(api, token)?;
            // A work or school account has an organization (tenant): Teams meetings.
            let work = !account.ends_with("@outlook.com")
                && !account.ends_with("@hotmail.com")
                && !account.ends_with("@live.com")
                && v["value"].as_array().is_some_and(|v| {
                    v.iter().any(|c| {
                        c["allowedOnlineMeetingProviders"]
                            .as_array()
                            .is_some_and(|p| p.iter().any(|x| x == "teamsForBusiness"))
                    })
                });
            let cals: Vec<Listed> = v["value"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| {
                    let id = c["id"].as_str()?.to_owned();
                    let default = c["isDefaultCalendar"].as_bool().unwrap_or(false);
                    // 16/12/2026 (D-…, replaces D-249, D-258): another person's calendar is
                    // not taken (Graph does not let it be read reliably); a calendar the
                    // account added (holidays, birthdays) is read as one of its own.
                    let foreign = c["owner"]["address"]
                        .as_str()
                        .is_some_and(|o| !o.is_empty() && !o.eq_ignore_ascii_case(&account));
                    if foreign && !default {
                        return None;
                    }
                    // D-258: a calendar the account added (a colleague's in Teams, holidays)
                    // is never shared as the account's own: its owner stays unknown (empty).
                    let added = !c["canShare"].as_bool().unwrap_or(true);
                    let owner = added.then(String::new).filter(|_| !default);
                    Some((
                        format!("ms:{account}:{id}"),
                        c["name"].as_str().unwrap_or("Calendar").to_owned(),
                        Source::Outlook {
                            account: account.clone(),
                            calendar: id,
                            can_edit: c["canEdit"].as_bool().unwrap_or(false),
                            default,
                            work,
                            owner,
                        },
                        default,
                    ))
                })
                .collect();
            (account, cals)
        }
        Provider::Google => {
            let mut cals = vec![];
            let mut account = account;
            let mut url = format!("{}/users/me/calendarList?maxResults=250", gcal(api));
            for _ in 0..20 {
                let (_, v) = cloud::google("GET", &url, token, None)?;
                for c in v["items"].as_array().into_iter().flatten() {
                    let Some(id) = c["id"].as_str() else { continue };
                    let primary = c["primary"].as_bool() == Some(true);
                    if primary && account.is_empty() {
                        account = id.to_owned();
                    }
                    let role = c["accessRole"].as_str().unwrap_or("reader");
                    if role == "freeBusyReader" {
                        continue;
                    }
                    // 16/12/2026: another person's calendar is not taken (a public one, such
                    // as holidays, is).
                    if role != "owner"
                        && !primary
                        && id.contains('@')
                        && !id.ends_with("calendar.google.com")
                    {
                        continue;
                    }
                    cals.push((
                        id.to_owned(),
                        c["summaryOverride"]
                            .as_str()
                            .or(c["summary"].as_str())
                            .unwrap_or("Calendar")
                            .to_owned(),
                        matches!(role, "owner" | "writer"),
                        primary,
                        None::<String>,
                    ));
                }
                match v["nextPageToken"].as_str() {
                    Some(t) => {
                        url = format!(
                            "{}/users/me/calendarList?maxResults=250&pageToken={}",
                            gcal(api),
                            seg(t)
                        )
                    }
                    None => break,
                }
            }
            let cals = cals
                .into_iter()
                .map(|(id, name, can_edit, primary, owner)| {
                    (
                        format!("g:{account}:{id}"),
                        name,
                        Source::Google {
                            account: account.clone(),
                            calendar: id,
                            can_edit,
                            default: primary,
                            owner,
                        },
                        primary,
                    )
                })
                .collect();
            (account, cals)
        }
    })
}

/// Every calendar of a Microsoft account (14/12/2026): `/me/calendars` page after page, then
/// each calendar group's (Outlook's "People's calendars": colleagues' calendars added there
/// are not always in `/me/calendars`), each calendar once. A group that cannot be read leaves
/// the list as it is. Answered as `{ "value": [...] }`.
fn ms_calendars(api: &str, token: &str) -> Result<serde_json::Value, String> {
    let mut all: Vec<serde_json::Value> = vec![];
    let mut add = |v: &serde_json::Value| {
        for c in v["value"].as_array().into_iter().flatten() {
            let id = c["id"].as_str().unwrap_or_default();
            if !id.is_empty() && !all.iter().any(|x| x["id"].as_str() == Some(id)) {
                all.push(c.clone());
            }
        }
    };
    let pages = |first: String, add: &mut dyn FnMut(&serde_json::Value)| -> Result<(), String> {
        let mut url = first;
        for _ in 0..20 {
            let (_, v) = cloud::graph("GET", &url, token, None)?;
            add(&v);
            match v["@odata.nextLink"].as_str() {
                Some(next) => url = next.to_owned(),
                None => break,
            }
        }
        Ok(())
    };
    pages(format!("{api}/me/calendars?$top=100"), &mut add)?;
    if let Ok((_, groups)) = cloud::graph("GET", &format!("{api}/me/calendarGroups"), token, None) {
        for g in groups["value"].as_array().into_iter().flatten() {
            let Some(gid) = g["id"].as_str() else {
                continue;
            };
            let _ = pages(
                format!("{api}/me/calendarGroups/{}/calendars?$top=100", seg(gid)),
                &mut add,
            );
        }
    }
    Ok(serde_json::json!({ "value": all }))
}

/// D-249: the calendars of an account as just listed: each one's source brought up to date
/// (another person's told apart), a new one added unticked.
fn source_provider(s: &Source) -> Option<Provider> {
    match s {
        Source::Outlook { .. } => Some(Provider::Microsoft),
        Source::Google { .. } => Some(Provider::Google),
        Source::Link { .. } => None,
    }
}

fn source_account(s: &Source) -> Option<&str> {
    match s {
        Source::Outlook { account, .. } | Source::Google { account, .. } => Some(account),
        Source::Link { .. } => None,
    }
}

fn relist(app: &mut CleisApp, listed: Vec<Listed>, cx: &mut Context<CleisApp>) {
    let Some(s) = app.session() else { return };
    // 16/12/2026: another person's calendar taken before is dropped with its events (none
    // copied into Cleis).
    let gone: Vec<String> = s
        .prefs
        .calendar
        .outside
        .iter()
        .filter(|c| {
            c.owner().is_some_and(|o| !o.is_empty())
                && !listed.iter().any(|(key, ..)| key == &c.key)
        })
        .map(|c| c.key.clone())
        .collect();
    for key in gone {
        let k = key.clone();
        app.calendar_prefs_with(
            move |cp| {
                if let Some(c) = cp.outside.iter_mut().find(|c| c.key == k) {
                    c.keep = false;
                }
            },
            cx,
        );
        app.remove_outside(&key, cx);
    }
    let Some(s) = app.session() else { return };
    let have = &s.prefs.calendar.outside;
    let changed = listed.iter().any(|(key, _, source, _)| {
        have.iter()
            .find(|c| &c.key == key)
            .is_none_or(|c| &c.source != source)
    });
    if !changed {
        return;
    }
    let taken = have.iter().filter(|c| c.is_account()).count();
    app.calendar_prefs_with(
        move |cp| {
            let colours = [Colour::Blue, Colour::Purple, Colour::Teal, Colour::Orange];
            for (n, (key, name, source, _)) in listed.into_iter().enumerate() {
                if let Some(c) = cp.outside.iter_mut().find(|c| c.key == key) {
                    c.source = source;
                    continue;
                }
                // 16/12/2026: a calendar new to an account turned Off stays off.
                let off = match (source_provider(&source), source_account(&source)) {
                    (Some(pv), Some(a)) => {
                        crate::screens::accounts::mode(cp, pv, a)
                            == crate::screens::accounts::Mode::Off
                    }
                    _ => false,
                };
                cp.outside.push(OutsideCal {
                    key,
                    source,
                    name,
                    colour: colours[(taken + n) % colours.len()],
                    own: None,
                    shown: false,
                    used: !off,
                    every: 5,
                    read: None,
                    error: None,
                    rename: None,
                    org: None,
                    tasks: false,
                    mine: false,
                    share: None,
                    keep: false,
                });
            }
        },
        cx,
    );
}

/// An account signed in (by Connect, or with the vault's own sign-in that asked for the
/// calendars too): its calendars listed, the account kept, the default calendar shown.
pub fn adopt(
    app: &mut CleisApp,
    p: Provider,
    g: cloud::Grant,
    api: String,
    cx: &mut Context<CleisApp>,
) {
    let e = app.cloud_hosts.of(cloud_of(p)).clone();
    let task = cx.background_spawn(async move {
        // Granted with the vault's sign-in on the first launch: the token may be old by the
        // time the vault is open.
        let g = if g.expires < cleis_core::now() + 60 && !g.refresh.is_empty() {
            match p {
                Provider::Microsoft => cloud::refresh_scoped(&e, &g.refresh, SCOPES)?,
                Provider::Google => cloud::refresh_google(&e, &g.refresh)?,
            }
        } else {
            g
        };
        let account = match p {
            Provider::Microsoft => {
                let (_, me) = cloud::graph("GET", &format!("{api}/me"), &g.token, None)?;
                me["mail"]
                    .as_str()
                    .or(me["userPrincipalName"].as_str())
                    .map(str::to_owned)
                    .unwrap_or(g.account.clone())
            }
            Provider::Google => g.account.clone(),
        };
        let (account, cals) = list_calendars(p, &api, &g.token, &account)?;
        Ok::<_, String>((g, account, cals, api))
    });
    cx.spawn(async move |this, cx| {
        let r = task.await;
        this.update(cx, |app, cx| match r {
            Ok((g, account, cals, api)) => {
                let Some(s) = app.session() else { return };
                let acc = Account {
                    provider: p,
                    account: account.clone(),
                    refresh: g.refresh,
                    api,
                };
                if let Err(e) = s
                    .vault
                    .set_org_setting(&setting_key(p, &account), &Some(acc))
                {
                    app.toast_for(crate::trf!("Not saved: {}", e), 6, cx);
                    return;
                }
                let colours = [Colour::Blue, Colour::Purple, Colour::Teal, Colour::Orange];
                let have = s.prefs.calendar.outside.clone();
                // 16/12/2026: an account already listed (signed in again, the vault's sign-in
                // that asked for the calendars too) keeps the choices made for it: never
                // turned back to "Read and write", nothing asked.
                let known = have
                    .iter()
                    .any(|c| c.provider() == Some(p) && c.account() == Some(account.as_str()));
                let off = known
                    && crate::screens::accounts::mode(&s.prefs.calendar, p, &account)
                        == crate::screens::accounts::Mode::Off;
                let taken = have.iter().filter(|c| c.is_account()).count();
                let mut list = vec![];
                for (n, (key, name, source, default)) in cals.into_iter().enumerate() {
                    if have.iter().any(|h| h.key == key) {
                        continue;
                    }
                    list.push(OutsideCal {
                        key,
                        source,
                        name,
                        colour: colours[(taken + n) % colours.len()],
                        own: None,
                        // The default calendar shown; the others ticked by the person.
                        shown: default && !known,
                        used: !off,
                        every: 5,
                        read: None,
                        error: None,
                        rename: None,
                        org: None,
                        tasks: false,
                        mine: false,
                        share: None,
                        keep: false,
                    });
                }
                // Mockups 74b, 74c: read and written at once (Cleis events into its default
                // calendar), the calendars others share with it shown; "Use it for" says so.
                let acc_key = account.clone();
                if known {
                    app.account_choice = None;
                    if !list.is_empty() {
                        app.calendar_prefs_with(move |cp| cp.outside.extend(list), cx);
                    }
                    read_accounts(app, cx);
                    return;
                }
                app.calendar_prefs_with(
                    move |cp| {
                        cp.outside.extend(list);
                        // 15/12/2026: its tasks written too.
                        crate::screens::accounts::write_fully(cp, p, &acc_key);
                        for c in cp.outside.iter_mut().filter(|c| {
                            c.provider() == Some(p) && c.account() == Some(acc_key.as_str())
                        }) {
                            // D-250: a new account's events kept in Cleis (74a).
                            c.keep = true;
                            if c.owner().is_some() {
                                c.shown = true;
                            }
                        }
                    },
                    cx,
                );
                match app.account_choice.take() {
                    // Asked before the sign-in (Add an account): applied, no "Use it for".
                    Some((vault, calendar, contacts)) => {
                        if !calendar {
                            let acc = account.clone();
                            app.calendar_prefs_with(
                                move |cp| {
                                    crate::screens::accounts::set_mode(
                                        cp,
                                        p,
                                        &acc,
                                        crate::screens::accounts::Mode::Off,
                                    )
                                },
                                cx,
                            );
                        }
                        if contacts {
                            app.set_account_contacts(
                                p,
                                &account,
                                crate::screens::accounts::Mode::Write,
                                cx,
                            );
                        }
                        if vault {
                            app.vault_to_account(p, &account, cx);
                        }
                    }
                    None => {
                        if let Some(s) = app.session() {
                            s.agenda.use_for = Some((p, account.clone()));
                        }
                    }
                }
                app.toast(crate::trf!("{} connected", account), cx);
                read_accounts(app, cx);
            }
            Err(e) if e == "Cancelled" => {}
            Err(e) => app.toast_for(e, 8, cx),
        })
        .ok();
    })
    .detach();
}

/// D-250: an account kept for its calendars (its renewal token, which carries every right asked
/// at its sign-in).
pub fn kept_account(s: &Session, p: Provider, account: &str) -> Option<Account> {
    s.vault
        .org_setting::<Option<Account>>(&setting_key(p, account))
        .ok()
        .flatten()
        .flatten()
}

/// The account given back: its keys forgotten on this vault (the provider keeps Cleis allowed
/// until the person removes it from their account's apps).
pub fn forget_account(app: &mut CleisApp, p: Provider, account: &str) {
    if let Some(s) = app.session() {
        let _ = s
            .vault
            .set_org_setting::<Option<Account>>(&setting_key(p, account), &None);
    }
}

fn accounts(s: &Session) -> Vec<Account> {
    let mut names: Vec<(Provider, String)> = s
        .prefs
        .calendar
        .outside
        .iter()
        .filter_map(|c| Some((c.provider()?, c.account()?.to_owned())))
        .collect();
    names.sort();
    names.dedup();
    names
        .iter()
        .filter_map(|(p, n)| {
            s.vault
                .org_setting::<Option<Account>>(&setting_key(*p, n))
                .ok()
                .flatten()
                .flatten()
                .map(|mut a| {
                    a.provider = *p;
                    a
                })
        })
        .collect()
}

/// An event sent to its account: its id there, its change key (etag), its meeting link.
type Sent = (String, String, Option<String>);

/// A change to send to an account. `cal`: the calendar's id there (Google's addresses need it).
enum Send {
    Create {
        cal: String,
        event: Event,
        meeting: bool,
        /// Graph's `transactionId` (a task's copy).
        tx: Option<String>,
    },
    Change {
        cal: String,
        id: String,
        event: Event,
        /// A copy Cleis made: written whole. An event of the account: only what changed.
        whole: bool,
        /// A series whose days, hours and rule are those already written: they are not sent
        /// again (Outlook would put back every occurrence changed or deleted there).
        same_times: bool,
        /// The copy was a series and no longer is.
        ends: bool,
    },
    Delete {
        cal: String,
        id: String,
        event: EventId,
    },
    Answer {
        cal: String,
        id: String,
        answer: String,
    },
}

/// Creates of task copies whose `transactionId` the calendar already holds become changes of
/// that copy; a task found more than once there keeps one copy (one this computer knows, else
/// the first), the others are deleted. The calendar is read once per calendar written to.
#[allow(clippy::too_many_arguments)]
fn no_task_twice(
    p: Provider,
    api: &str,
    token: &str,
    sends: Vec<Send>,
    known: &std::collections::BTreeSet<String>,
    check: Option<&str>,
    from: i64,
    to: i64,
) -> Vec<Send> {
    let cals: std::collections::BTreeSet<String> = sends
        .iter()
        .filter_map(|x| match x {
            Send::Create {
                cal,
                tx: Some(_),
                event,
                ..
            } if single(event) => Some(cal.clone()),
            _ => None,
        })
        .chain(check.map(str::to_owned))
        .collect();
    let mut held: std::collections::HashMap<(String, String), Vec<String>> = Default::default();
    for cal in &cals {
        let Ok(read) = read_calendar(p, api, token, cal, from, to) else {
            continue;
        };
        for i in read {
            // An occurrence of a series (Google: `<id>_<date>`) is not a second copy.
            if i.id.contains('_') && p == Provider::Google {
                continue;
            }
            if let Some(tx) = i.tx.filter(|t| cleis_made(t)) {
                let ids = held.entry((cal.clone(), tx)).or_default();
                if !ids.contains(&i.id) {
                    ids.push(i.id);
                }
            }
        }
    }
    // D-313: a series already there (Google refuses the second one itself).
    let mut series: std::collections::HashMap<String, std::collections::HashMap<String, String>> =
        Default::default();
    let mut out = vec![];
    for x in sends {
        match x {
            Send::Create {
                cal,
                event,
                tx: Some(tx),
                meeting,
            } if !single(&event) && p == Provider::Microsoft => {
                let there = series
                    .entry(cal.clone())
                    .or_insert_with(|| made_there(api, token, &cal));
                out.push(match there.get(&tx) {
                    Some(id) => Send::Change {
                        cal,
                        id: id.clone(),
                        event,
                        whole: true,
                        same_times: false,
                        ends: false,
                    },
                    None => Send::Create {
                        cal,
                        event,
                        tx: Some(tx),
                        meeting,
                    },
                });
            }
            Send::Create {
                cal,
                event,
                tx: Some(tx),
                meeting,
            } if single(&event) => {
                match held.get(&(cal.clone(), tx.clone())).and_then(|v| v.first()) {
                    Some(id) => {
                        let keep = held[&(cal.clone(), tx.clone())]
                            .iter()
                            .find(|i| known.contains(*i))
                            .unwrap_or(id)
                            .clone();
                        out.push(Send::Change {
                            cal,
                            id: keep,
                            event,
                            whole: true,
                            same_times: false,
                            ends: false,
                        })
                    }
                    None => out.push(Send::Create {
                        cal,
                        event,
                        tx: Some(tx),
                        meeting,
                    }),
                }
            }
            other => out.push(other),
        }
    }
    // Copies found twice are taken back to one: tasks' copies only (an event's occurrences
    // can share its id).
    for ((cal, tx), ids) in &held {
        if ids.len() < 2 || tx_task(tx).is_none() {
            continue;
        }
        let keep = ids.iter().find(|i| known.contains(*i)).unwrap_or(&ids[0]);
        for id in ids.iter().filter(|i| *i != keep) {
            out.push(Send::Delete {
                cal: cal.clone(),
                id: id.clone(),
                // Not a local event: nothing here follows this deletion.
                event: EventId(uuid::Uuid::nil()),
            });
        }
    }
    out
}

/// 17/12/2026 (user's report): an all-day event written at midnight UTC showed from 1:00 to
/// 1:00 the next day to a colleague in Paris. Written at midnight in this computer's zone
/// (IANA name, which Graph accepts), it stays on its day for everyone.
fn local_all_day(v: &mut serde_json::Value) {
    if v["isAllDay"].as_bool() != Some(true) {
        return;
    }
    let Ok(zone) = iana_time_zone::get_timezone() else {
        return;
    };
    for k in ["start", "end"] {
        v[k]["timeZone"] = serde_json::Value::String(zone.clone());
    }
}

/// What a copy written by Cleis (a task, an event of My calendar) was last sent as: its
/// fingerprint, and for an all-day one the zone fix above (sent again once).
///
/// D-313: a series adds its rule, days and hours, told apart from the rest ([`series_print`]).
pub fn sent_print(e: &Event) -> String {
    let mut f = fingerprint(e);
    if e.start.is_none() {
        f.push_str("~day");
    }
    if !single(e) {
        f.push_str(&format!(
            "~rep:{:?}:{}:{}:{:?}:{:?}",
            e.repeat, e.day, e.end_day, e.start, e.end
        ));
    }
    f
}

/// The series part of what a copy was last sent as.
fn series_print(seen: &str) -> Option<&str> {
    seen.find("~rep:").map(|i| &seen[i..])
}

/// This computer's zone as the accounts name it.
fn zone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into())
}

/// `more`'s fields put in `body`.
fn put_all(body: &mut serde_json::Value, more: serde_json::Value) {
    if let (Some(o), serde_json::Value::Object(m)) = (body.as_object_mut(), more) {
        o.extend(m);
    }
}

/// A change of a series Cleis wrote: its rule too, or nothing of its times when they are the
/// same.
fn series_fields(
    body: &mut serde_json::Value,
    p: Provider,
    e: &Event,
    same_times: bool,
    ends: bool,
) {
    if same_times {
        if let Some(o) = body.as_object_mut() {
            for k in ["start", "end", "isAllDay"] {
                o.remove(k);
            }
        }
    } else if !single(e) || ends {
        put_all(
            body,
            match p {
                Provider::Microsoft => ics::graph_series(e, &zone()),
                Provider::Google => ics::google_series(e, &zone()),
            },
        );
    }
}

/// An event of the account given a repeat in Cleis: the rule goes with the change, unless it is
/// itself an occurrence of a series (it stays one).
fn repeat_given(body: &mut serde_json::Value, p: Provider, now: &serde_json::Value, e: &Event) {
    let one_of_many = match p {
        Provider::Microsoft => {
            matches!(now["type"].as_str(), Some("occurrence" | "exception"))
                || now["seriesMasterId"]
                    .as_str()
                    .is_some_and(|x| !x.is_empty())
        }
        Provider::Google => now["recurringEventId"].is_string(),
    };
    if !single(e) && !one_of_many {
        series_fields(body, p, e, false, false);
    }
}

/// The events of a calendar by their `transactionId` (Graph lists the series there, which a
/// reading by days gives as occurrences): a series is found again as a single event is.
fn made_there(api: &str, token: &str, cal: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let mut url = format!("{api}/me/calendars/{cal}/events?$select=id,transactionId,type&$top=500");
    for _ in 0..20 {
        let Ok((_, v)) = cloud::graph("GET", &url, token, None) else {
            break;
        };
        for e in v["value"].as_array().into_iter().flatten() {
            if let (Some(id), Some(tx)) = (e["id"].as_str(), e["transactionId"].as_str())
                && cleis_made(tx)
            {
                out.entry(tx.to_owned()).or_insert_with(|| id.to_owned());
            }
        }
        match v["@odata.nextLink"].as_str() {
            Some(n) => url = n.to_owned(),
            None => break,
        }
    }
    out
}

/// One change sent to Graph.
fn send_graph(api: &str, token: &str, x: &Send) -> Result<Option<(EventId, Option<Sent>)>, String> {
    match x {
        Send::Create {
            cal,
            event,
            meeting,
            tx,
        } => cloud::graph(
            "POST",
            &format!("{api}/me/calendars/{cal}/events"),
            token,
            Some(&{
                let mut v = ics::to_graph(event, &to_utc, *meeting);
                local_all_day(&mut v);
                series_fields(&mut v, Provider::Microsoft, event, false, false);
                // A task's copy carries its id: another computer reading the account knows
                // it for the copy it is (and Graph makes it once).
                if let Some(tx) = tx {
                    v["transactionId"] = serde_json::Value::String(tx.clone());
                }
                v
            }),
        )
        .map(|(_, v)| {
            Some((
                event.id,
                Some((
                    v["id"].as_str().unwrap_or_default().to_owned(),
                    v["changeKey"].as_str().unwrap_or_default().to_owned(),
                    v["onlineMeeting"]["joinUrl"].as_str().map(str::to_owned),
                )),
            ))
        }),
        Send::Change {
            id,
            event,
            whole,
            same_times,
            ends,
            ..
        } => {
            let url = format!("{api}/me/events/{id}");
            let mut body = if *whole {
                let mut v = ics::to_graph(event, &to_utc, false);
                local_all_day(&mut v);
                series_fields(&mut v, Provider::Microsoft, event, *same_times, *ends);
                v
            } else {
                let (_, now) = cloud::graph("GET", &url, token, None)?;
                // A series whose occurrences were not read yet: written whole.
                let mut v = if now["type"].as_str() == Some("seriesMaster") {
                    ics::to_graph(event, &to_utc, false)
                } else {
                    ics::graph_change(&now, event, &to_local, &to_utc)
                };
                repeat_given(&mut v, Provider::Microsoft, &now, event);
                v
            };
            local_all_day(&mut body);
            let v = if body.as_object().is_some_and(|o| o.is_empty()) {
                serde_json::Value::Null
            } else {
                cloud::graph("PATCH", &url, token, Some(&body))?.1
            };
            Ok(Some((
                event.id,
                Some((
                    id.clone(),
                    v["changeKey"].as_str().unwrap_or_default().to_owned(),
                    None,
                )),
            )))
        }
        Send::Delete { id, event, .. } => gone_ok(cloud::graph(
            "DELETE",
            &format!("{api}/me/events/{id}"),
            token,
            None,
        ))
        .map(|_| Some((*event, None))),
        Send::Answer { id, answer, .. } => {
            let verb = match answer.as_str() {
                "accepted" => "accept",
                "tentative" => "tentativelyAccept",
                _ => "decline",
            };
            cloud::graph(
                "POST",
                &format!("{api}/me/events/{id}/{verb}"),
                token,
                Some(&serde_json::json!({ "sendResponse": true })),
            )
            .map(|_| None)
        }
    }
}

/// One change sent to Google Calendar: the organizer's guests told (`sendUpdates=all`).
fn send_google(
    api: &str,
    token: &str,
    x: &Send,
) -> Result<Option<(EventId, Option<Sent>)>, String> {
    let base = gcal(api);
    let sent = |event: EventId, id: String, v: &serde_json::Value| {
        let join = v["hangoutLink"].as_str().map(str::to_owned);
        Some((
            event,
            Some((id, v["etag"].as_str().unwrap_or_default().to_owned(), join)),
        ))
    };
    match x {
        Send::Create {
            cal,
            event,
            meeting,
            tx,
        } => {
            let mut body = ics::to_google(event, &to_utc, *meeting);
            series_fields(&mut body, Provider::Google, event, false, false);
            let gid = tx.as_deref().and_then(ics::google_id);
            if let Some(g) = &gid {
                body["id"] = serde_json::Value::String(g.clone());
            }
            let made = cloud::google(
                "POST",
                &format!(
                    "{base}/calendars/{}/events?conferenceDataVersion=1&sendUpdates=all",
                    seg(cal)
                ),
                token,
                Some(&body),
            );
            match (made, gid) {
                // 21/12/2026: already made (another computer, an answer lost): changed, and
                // brought back if it was deleted.
                (Err(e), Some(g)) if e.contains("(409)") => {
                    body["status"] = serde_json::Value::String("confirmed".into());
                    if let Some(o) = body.as_object_mut() {
                        o.remove("id");
                    }
                    cloud::google(
                        "PATCH",
                        &format!(
                            "{base}/calendars/{}/events/{}?sendUpdates=all",
                            seg(cal),
                            seg(&g)
                        ),
                        token,
                        Some(&body),
                    )
                    .map(|(_, v)| sent(event.id, g, &v))
                }
                (r, _) => r.map(|(_, v)| {
                    let id = v["id"].as_str().unwrap_or_default().to_owned();
                    sent(event.id, id, &v)
                }),
            }
        }
        Send::Change {
            cal,
            id,
            event,
            whole,
            same_times,
            ends,
        } => {
            let url = format!("{base}/calendars/{}/events/{}", seg(cal), seg(id));
            let body = if *whole {
                let mut v = ics::to_google(event, &to_utc, false);
                series_fields(&mut v, Provider::Google, event, *same_times, *ends);
                v
            } else {
                let (_, now) = cloud::google("GET", &url, token, None)?;
                let mut v = ics::google_change(&now, event, &to_local, &to_utc);
                repeat_given(&mut v, Provider::Google, &now, event);
                v
            };
            if body.as_object().is_some_and(|o| o.is_empty()) {
                return Ok(sent(event.id, id.clone(), &serde_json::Value::Null));
            }
            cloud::google(
                "PATCH",
                &format!("{url}?sendUpdates=all"),
                token,
                Some(&body),
            )
            .map(|(_, v)| sent(event.id, id.clone(), &v))
        }
        Send::Delete { cal, id, event } => gone_ok(cloud::google(
            "DELETE",
            &format!(
                "{base}/calendars/{}/events/{}?sendUpdates=all",
                seg(cal),
                seg(id)
            ),
            token,
            None,
        ))
        .map(|_| Some((*event, None))),
        Send::Answer { cal, id, answer } => {
            // Google has no "answer" call: my line among the guests is changed, the others kept.
            let url = format!("{base}/calendars/{}/events/{}", seg(cal), seg(id));
            let (_, v) = cloud::google("GET", &url, token, None)?;
            let mut guests = v["attendees"].as_array().cloned().unwrap_or_default();
            let status = match answer.as_str() {
                "accepted" => "accepted",
                "tentative" => "tentative",
                _ => "declined",
            };
            for g in guests.iter_mut() {
                if g["self"].as_bool() == Some(true) {
                    g["responseStatus"] = serde_json::Value::String(status.into());
                }
            }
            cloud::google(
                "PATCH",
                &format!("{url}?sendUpdates=all"),
                token,
                Some(&serde_json::json!({ "attendees": guests })),
            )
            .map(|_| None)
        }
    }
}

/// A deletion of what is already gone (404, 410) is done.
fn gone_ok(
    r: Result<(u16, serde_json::Value), String>,
) -> Result<(u16, serde_json::Value), String> {
    r.or_else(|e| {
        if e.contains("(404)") || e.contains("(410)") {
            Ok((404, serde_json::Value::Null))
        } else {
            Err(e)
        }
    })
}

/// A calendar read whole over the window, page after page.
fn read_calendar(
    p: Provider,
    api: &str,
    token: &str,
    calendar: &str,
    from: i64,
    to: i64,
) -> Result<Vec<Instance>, String> {
    let mut got = vec![];
    let mut url = match p {
        Provider::Microsoft => {
            let iso = |d: i64| format!("{}T00:00:00", cleis_core::work::iso(d));
            format!(
                "{api}/me/calendars/{calendar}/calendarView?startDateTime={}&endDateTime={}&$top=200",
                iso(from),
                iso(to + 1)
            )
        }
        Provider::Google => {
            let iso = |d: i64| format!("{}T00:00:00Z", cleis_core::work::iso(d));
            format!(
                "{}/calendars/{}/events?singleEvents=true&maxResults=2500&timeMin={}&timeMax={}",
                gcal(api),
                seg(calendar),
                iso(from),
                iso(to + 1)
            )
        }
    };
    let first = url.clone();
    for _ in 0..50 {
        let (_, v) = match p {
            Provider::Microsoft => cloud::graph("GET", &url, token, None)?,
            Provider::Google => cloud::google("GET", &url, token, None)?,
        };
        let items = match p {
            Provider::Microsoft => &v["value"],
            Provider::Google => &v["items"],
        };
        for ev in items.as_array().into_iter().flatten() {
            let i = match p {
                Provider::Microsoft => ics::from_graph(ev, &to_local),
                Provider::Google => ics::from_google(ev, &to_local),
            };
            if let Some(i) = i {
                got.push(i);
            }
        }
        match p {
            Provider::Microsoft => match v["@odata.nextLink"].as_str() {
                Some(n) => url = n.to_owned(),
                None => break,
            },
            Provider::Google => match v["nextPageToken"].as_str() {
                Some(t) => url = format!("{first}&pageToken={}", seg(t)),
                None => break,
            },
        }
    }
    Ok(got)
}

/// Every account read now (Outlook and Google): Cleis' changes sent first, then each calendar.
/// 10/12/2026: an account kept in the vault (signed in on this computer or another) whose
/// calendars are missing from the settings (a sync took back the list written elsewhere): its
/// calendars listed again, once per session.
fn restore_accounts(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    let Some(s) = app.session() else { return };
    let mut found = vec![];
    for (p, prefix) in [
        (Provider::Microsoft, "outlook:"),
        (Provider::Google, "gcal:"),
    ] {
        for key in s.vault.setting_names(prefix).unwrap_or_default() {
            let Some(acc) = s
                .vault
                .org_setting::<Option<Account>>(&key)
                .ok()
                .flatten()
                .flatten()
            else {
                continue;
            };
            let listed = s
                .prefs
                .calendar
                .outside
                .iter()
                .any(|c| c.provider() == Some(p) && c.account() == Some(acc.account.as_str()));
            if !listed
                && !acc.refresh.is_empty()
                && s.agenda.outside_busy.insert(format!("restore:{key}"))
            {
                found.push((p, acc));
            }
        }
    }
    for (p, acc) in found {
        let g = cloud::Grant {
            refresh: acc.refresh.clone(),
            account: acc.account.clone(),
            ..Default::default()
        };
        adopt(app, p, g, acc.api.clone(), cx);
    }
}

pub fn read_accounts(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    if !crate::screens::org_move::shown() {
        restore_accounts(app, cx);
    }
    let Some(s) = app.session() else { return };
    drop_written_twice(s);
    let today = crate::screens::agenda::today();
    let (from, to) = (today - BACK, today + AHEAD);
    let series = series_on(s);
    for acc in accounts(s) {
        let p = acc.provider;
        let busy_key = setting_key(p, &acc.account);
        // Asked by hand: told when this reading (or the one already running) ends.
        if s.told.asked {
            s.told.pending.insert(busy_key.clone());
        }
        if !s.agenda.outside_busy.insert(busy_key.clone()) {
            continue;
        }
        let cals: Vec<OutsideCal> = s
            .prefs
            .calendar
            .outside
            .iter()
            .filter(|c| c.provider() == Some(p) && c.account() == Some(acc.account.as_str()))
            .cloned()
            .collect();
        // Changes made in Cleis: new events, changed ones, deleted ones, answers.
        let mut sends = vec![];
        for c in &cals {
            let Some(calendar) = c.remote_id() else {
                continue;
            };
            let can_edit = c.writable();
            for e in &s.agenda.events {
                let Some(r) = e.outside.as_ref().filter(|r| r.calendar == c.key) else {
                    continue;
                };
                if r.id.is_empty() && can_edit {
                    sends.push(Send::Create {
                        cal: calendar.to_owned(),
                        event: as_series(e.clone(), series),
                        meeting: c.meetings() && r.teams,
                        tx: Some(event_tx(e.id)),
                    });
                } else if can_edit && (r.seen != fingerprint(e) || series && !single(e)) {
                    sends.push(Send::Change {
                        cal: calendar.to_owned(),
                        id: r.id.clone(),
                        event: as_series(e.clone(), series),
                        whole: false,
                        same_times: false,
                        ends: false,
                    });
                }
            }
            for e in &s.agenda.trash_events {
                if let Some(r) = e
                    .outside
                    .as_ref()
                    .filter(|r| r.calendar == c.key && !r.id.is_empty())
                    && can_edit
                {
                    sends.push(Send::Delete {
                        cal: calendar.to_owned(),
                        id: r.id.clone(),
                        event: e.id,
                    });
                }
            }
        }
        // Mockup 66e: my tasks, written as events to the calendar that takes them; taken
        // back from one that no longer does.
        let to_cal = tasks_calendar(s);
        let mut task_sends: Vec<(EventId, String)> = vec![];
        for c in &cals {
            let Some(calendar) = c.remote_id() else {
                continue;
            };
            if !c.writable() {
                continue;
            }
            let takes = to_cal.as_deref() == Some(c.key.as_str());
            for k in &s.agenda.tasks {
                // 17/12/2026: a task of an organization given to me goes to my account too;
                // its copy is noted in my own vault (`task_copies`), never in the shared task.
                let copy = task_copy(s, k);
                let here = copy.filter(|r| r.calendar == c.key);
                let wanted = takes && sent_task(s, k);
                match (here, wanted) {
                    (Some(r), false) if !r.id.is_empty() => {
                        sends.push(Send::Delete {
                            cal: calendar.to_owned(),
                            id: r.id.clone(),
                            event: EventId(k.id.0),
                        });
                        task_sends.push((EventId(k.id.0), String::new()));
                    }
                    (Some(r), true) if !r.id.is_empty() => {
                        let e = task_event(k);
                        if r.seen != sent_print(&e) {
                            sends.push(Send::Change {
                                cal: calendar.to_owned(),
                                id: r.id.clone(),
                                event: e,
                                whole: true,
                                same_times: false,
                                ends: false,
                            });
                            task_sends.push((EventId(k.id.0), c.key.clone()));
                        }
                    }
                    (_, true) if copy.is_none_or(|r| r.id.is_empty()) => {
                        sends.push(Send::Create {
                            cal: calendar.to_owned(),
                            event: task_event(k),
                            meeting: false,
                            tx: Some(task_tx(k.id)),
                        });
                        task_sends.push((EventId(k.id.0), c.key.clone()));
                    }
                    _ => {}
                }
            }
            // The copy of an organization's task no longer there (erased, or no longer
            // mine to see): taken back.
            for (id, r) in &s.task_copies {
                if !s.vault.has_unread("task", None)
                    && r.calendar == c.key
                    && !r.id.is_empty()
                    && !s.agenda.tasks.iter().any(|k| k.id == *id)
                {
                    sends.push(Send::Delete {
                        cal: calendar.to_owned(),
                        id: r.id.clone(),
                        event: EventId(id.0),
                    });
                    task_sends.push((EventId(id.0), String::new()));
                }
            }
        }
        // Mockup 69e: My calendar's events, copied to the account's calendar that takes them
        // ("Read and write"); taken back when it no longer does.
        let to_mine = mine_calendar(&cals.iter().collect::<Vec<_>>());
        let mut copy_sends: Vec<(EventId, String)> = vec![];
        for c in &cals {
            let Some(calendar) = c.remote_id() else {
                continue;
            };
            if !c.writable() {
                continue;
            }
            let takes = to_mine.as_deref() == Some(c.key.as_str());
            for e in &s.agenda.events {
                let here = e.copy.as_ref().filter(|r| r.calendar == c.key);
                let wanted = takes && sent_event(s, e);
                match (here, wanted) {
                    (Some(r), false) if !r.id.is_empty() => {
                        sends.push(Send::Delete {
                            cal: calendar.to_owned(),
                            id: r.id.clone(),
                            event: e.id,
                        });
                        copy_sends.push((e.id, String::new()));
                    }
                    (Some(r), true) if !r.id.is_empty() => {
                        let x = as_series(copy_event(e), series);
                        let now = sent_print(&x);
                        if r.seen != now {
                            let (was, is) = (series_print(&r.seen), series_print(&now));
                            sends.push(Send::Change {
                                cal: calendar.to_owned(),
                                id: r.id.clone(),
                                whole: true,
                                same_times: is.is_some() && was == is,
                                ends: was.is_some() && is.is_none(),
                                event: x,
                            });
                            copy_sends.push((e.id, c.key.clone()));
                        }
                    }
                    (_, true) if e.copy.as_ref().is_none_or(|r| r.id.is_empty()) => {
                        sends.push(Send::Create {
                            cal: calendar.to_owned(),
                            event: as_series(copy_event(e), series),
                            meeting: false,
                            tx: Some(event_tx(e.id)),
                        });
                        copy_sends.push((e.id, c.key.clone()));
                    }
                    _ => {}
                }
            }
        }
        let keys: Vec<&str> = cals.iter().map(|c| c.key.as_str()).collect();
        let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut s.agenda.outside_answers)
            .into_iter()
            .partition(|(k, _, _)| keys.contains(&k.as_str()));
        s.agenda.outside_answers = others;
        for (k, id, answer) in mine {
            if let Some(cal) = cals.iter().find(|c| c.key == k).and_then(|c| c.remote_id()) {
                sends.push(Send::Answer {
                    cal: cal.to_owned(),
                    id,
                    answer,
                });
            }
        }
        // Once a run, the tasks' calendar is looked over for copies written twice.
        let check_cal = (!s.agenda.task_twice_checked.contains(&busy_key))
            .then(|| {
                let k = tasks_calendar(s)?;
                cals.iter()
                    .find(|c| c.key == k)?
                    .remote_id()
                    .map(str::to_owned)
            })
            .flatten();
        if check_cal.is_some() {
            s.agenda.task_twice_checked.insert(busy_key.clone());
        }
        // The copies of tasks this computer knows (kept when a task's copy is found twice).
        let known: std::collections::BTreeSet<String> = s
            .agenda
            .tasks
            .iter()
            .filter_map(|k| k.outside.as_ref())
            .chain(s.task_copies.values())
            .filter(|r| !r.id.is_empty())
            .map(|r| r.id.clone())
            .collect();
        let e = cloud::Endpoints::of_api(cloud_of(p), &acc.api);
        let api = acc.api.clone();
        let account = acc.account.clone();
        let listed_as = account.clone();
        let task = cx.background_spawn(async move {
            let g = match p {
                Provider::Microsoft => cloud::refresh_scoped(&e, &acc.refresh, SCOPES)?,
                Provider::Google => cloud::refresh_google(&e, &acc.refresh)?,
            };
            let token = g.token.clone();
            // D-249: the list read again each time (a calendar added in Outlook, another
            // person's calendar told apart); an error leaves the list as it was.
            let listed = list_calendars(p, &api, &token, &listed_as)
                .ok()
                .map(|x| x.1);
            // 17/12/2026 (user's report: tasks written twice to Teams): a task's copy already
            // in the account (written by another of my computers, or a write whose answer was
            // lost) is changed, never written again; copies found twice are taken back to one.
            // 21/12/2026: Google too, and every event Cleis makes (its `transactionId`, its
            // Google id): one copy per calendar, whatever got lost on the way.
            let sends = no_task_twice(
                p,
                &api,
                &token,
                sends,
                &known,
                check_cal.as_deref(),
                from,
                to,
            );
            // 22/12/2026 (audit): each event as it was when sent: one changed in Cleis while
            // the account answered is still to send (it was taken for sent, then put back as
            // the account had it).
            // The events of the accounts given a repeat: read again as their occurrences.
            let spread: Vec<EventId> = sends
                .iter()
                .filter_map(|x| match x {
                    Send::Create { event, .. } | Send::Change { event, .. }
                        if event.outside.is_some() && !single(event) =>
                    {
                        Some(event.id)
                    }
                    _ => None,
                })
                .collect();
            let as_sent: std::collections::HashMap<EventId, (String, String)> = sends
                .iter()
                .filter_map(|x| match x {
                    Send::Create { event, .. } | Send::Change { event, .. } => {
                        Some((event.id, (fingerprint(event), sent_print(event))))
                    }
                    _ => None,
                })
                .collect();
            // Sent: (local event, its new outside id and change key) or a deletion done.
            let mut sent: Vec<(EventId, Option<Sent>)> = vec![];
            let mut errors = vec![];
            for x in sends {
                let r = match p {
                    Provider::Microsoft => send_graph(&api, &token, &x),
                    Provider::Google => send_google(&api, &token, &x),
                };
                match (r, &x) {
                    (Ok(Some(done)), _) => sent.push(done),
                    (Ok(None), _) => {}
                    // The copy was deleted there: made again at the next round (it failed at
                    // each one). An event of the account's own goes with the reading below.
                    (Err(e), Send::Change { event, whole, .. })
                        if e.contains("(404)") || e.contains("(410)") =>
                    {
                        if *whole {
                            sent.push((event.id, None));
                        }
                    }
                    (Err(e), _) => errors.push(e),
                }
            }
            let mut read = vec![];
            for c in &cals {
                let Some(calendar) = c.remote_id() else {
                    continue;
                };
                match read_calendar(p, &api, &token, calendar, from, to) {
                    Ok(got) => read.push((c.key.clone(), got, None)),
                    Err(e) => read.push((c.key.clone(), vec![], Some(e))),
                }
            }
            Ok::<_, String>((g.refresh, sent, as_sent, spread, errors, read, listed))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                if let Some(s) = app.session() {
                    s.agenda.outside_busy.remove(&busy_key);
                }
                match r {
                    Ok((refresh, sent, as_sent, spread, errors, read, listed)) => {
                        if let Some(listed) = listed {
                            relist(app, listed, cx);
                        }
                        if let Some(s) = app.session() {
                            let acc = Account {
                                provider: p,
                                account: account.clone(),
                                refresh,
                                api: api_of(s, p, &account),
                            };
                            let _ = s
                                .vault
                                .set_org_setting(&setting_key(p, &account), &Some(acc));
                            for (id, done) in sent {
                                // Mockup 69e: a copy of My calendar's event (still there; one
                                // erased is the deleted stand-in below).
                                if let Some((_, key)) = copy_sends.iter().find(|(x, _)| *x == id)
                                    && let Some(e) = s.agenda.events.iter_mut().find(|e| e.id == id)
                                {
                                    match done {
                                        Some((gid, ck, _)) => {
                                            let mut r = e.copy.take().unwrap_or_default();
                                            r.calendar = key.clone();
                                            if !gid.is_empty() {
                                                r.id = gid;
                                            }
                                            r.change = ck;
                                            e.copy = Some(r);
                                            let fp = as_sent
                                                .get(&id)
                                                .map(|x| x.1.clone())
                                                .unwrap_or_default();
                                            if let Some(r) = e.copy.as_mut() {
                                                r.seen = fp;
                                            }
                                        }
                                        None => e.copy = None,
                                    }
                                    let _ = s.vault.put_event(e);
                                    continue;
                                }
                                // Mockup 66e: a task's copy.
                                if let Some((_, key)) = task_sends.iter().find(|(t, _)| *t == id) {
                                    let tid = cleis_core::TaskId(id.0);
                                    let shared =
                                        s.agenda.tasks.iter().find(|k| k.id == tid).is_none_or(
                                            |k| {
                                                crate::screens::agenda_org::is_calendar(
                                                    &s.agenda, k.space,
                                                )
                                            },
                                        );
                                    if shared {
                                        let fp = s
                                            .agenda
                                            .tasks
                                            .iter()
                                            .any(|k| k.id == tid)
                                            .then(|| as_sent.get(&id).map(|x| x.1.clone()))
                                            .flatten();
                                        match (done, fp) {
                                            (Some((gid, ck, _)), Some(fp)) => {
                                                let r = s.task_copies.entry(tid).or_default();
                                                r.calendar = key.clone();
                                                if !gid.is_empty() {
                                                    r.id = gid;
                                                }
                                                r.change = ck;
                                                r.seen = fp;
                                            }
                                            _ => {
                                                s.task_copies.remove(&tid);
                                            }
                                        }
                                        save_task_copies(s);
                                        continue;
                                    }
                                    let Some(k) =
                                        s.agenda.tasks.iter_mut().find(|k| k.id.0 == id.0)
                                    else {
                                        continue;
                                    };
                                    match done {
                                        Some((gid, ck, _)) => {
                                            let mut r = k.outside.take().unwrap_or_default();
                                            r.calendar = key.clone();
                                            if !gid.is_empty() {
                                                r.id = gid;
                                            }
                                            r.change = ck;
                                            k.outside = Some(r);
                                            let fp = as_sent
                                                .get(&id)
                                                .map(|x| x.1.clone())
                                                .unwrap_or_default();
                                            if let Some(r) = k.outside.as_mut() {
                                                r.seen = fp;
                                            }
                                        }
                                        None => k.outside = None,
                                    }
                                    let _ = s.vault.put_task(k);
                                    continue;
                                }
                                // D-313: an event of the account given a repeat: its
                                // occurrences, read just after, take its place.
                                if let Some((gid, _, _)) = &done
                                    && spread.contains(&id)
                                    && let Some(i) = s.agenda.events.iter().position(|e| {
                                        e.id == id && as_sent[&id].0 == fingerprint(e)
                                    })
                                {
                                    let mut e = s.agenda.events.remove(i);
                                    let _ = s.vault.purge_event(id);
                                    e.repeat = cleis_core::work::Repeat::Never;
                                    e.outside = None;
                                    s.agenda.series_from.insert(gid.clone(), e);
                                    continue;
                                }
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
                                            let fp = as_sent
                                                .get(&id)
                                                .map(|x| x.0.clone())
                                                .unwrap_or_default();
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
                        // New events made in Cleis now have their ids there: those read are
                        // the same events (made again under their stable id below).
                        let failed = read
                            .iter()
                            .find_map(|(_, _, e)| e.clone())
                            .or(errors.first().cloned());
                        for (key, got, err) in read {
                            let today = crate::screens::agenda::today();
                            if err.is_none() {
                                rekey(app, &key);
                                apply(app, &key, got, today - BACK, today + AHEAD);
                            }
                            set_read(app, &key, err.or(errors.first().cloned()), None, cx);
                        }
                        told_done(app, &busy_key, &account, failed);
                    }
                    Err(e) => {
                        told_done(app, &busy_key, &account, Some(e.clone()));
                        let keys: Vec<String> = app
                            .session()
                            .map(|s| {
                                s.prefs
                                    .calendar
                                    .outside
                                    .iter()
                                    .filter(|c| {
                                        c.provider() == Some(p)
                                            && c.account() == Some(account.as_str())
                                    })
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

/// 17/12/2026 (user's request): a reading asked by hand (⟳, Read / Write, Tasks, Sync now)
/// ends with a message, as the devices' sync does: "Calendars synced", or what failed.
#[derive(Default)]
pub struct Told {
    /// Set while `read_accounts` runs for a hand-made request.
    pub asked: bool,
    /// The accounts still being read for it.
    pub pending: std::collections::BTreeSet<String>,
    pub failed: Vec<String>,
}

/// `read_accounts`, its outcome told once every account has answered.
pub fn read_accounts_told(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    told(app, cx, read_accounts);
}

/// An account's ⟳ (17/12/2026, user's request): its calendars and its contacts, read and
/// written now, the outcome told.
pub fn sync_accounts_told(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    told(app, cx, |app, cx| {
        read_accounts(app, cx);
        app.account_contacts_sync_all(cx);
    });
}

/// Whatever `f` reads (accounts, links), its outcome told once all of it has answered.
pub fn told(
    app: &mut CleisApp,
    cx: &mut Context<CleisApp>,
    f: impl FnOnce(&mut CleisApp, &mut Context<CleisApp>),
) {
    if let Some(s) = app.session() {
        s.told.asked = true;
    }
    f(app, cx);
    let Some(s) = app.session() else { return };
    s.told.asked = false;
}

pub(crate) fn told_done(app: &mut CleisApp, busy_key: &str, account: &str, failed: Option<String>) {
    let Some(s) = app.session() else { return };
    if !s.told.pending.remove(busy_key) {
        return;
    }
    if let Some(e) = failed {
        s.told
            .failed
            .push(format!("{account}: {}", crate::i18n::tr_dynamic(&e)));
    }
    if s.told.pending.is_empty() {
        let failed = std::mem::take(&mut s.told.failed);
        if failed.is_empty() {
            s.toast_tone(crate::i18n::tr("Accounts synced"), true);
        } else {
            s.toast_tone(crate::trf!("Not synced: {}", failed.join(" · ")), false);
        }
    }
}

/// The Outlook accounts and the Google ones: one reading (kept for the tests' names).
pub fn read_outlook(app: &mut CleisApp, cx: &mut Context<CleisApp>) {
    read_accounts(app, cx);
}

fn api_of(s: &Session, p: Provider, account: &str) -> String {
    s.vault
        .org_setting::<Option<Account>>(&setting_key(p, account))
        .ok()
        .flatten()
        .flatten()
        .map(|a| a.api)
        .unwrap_or_else(|| cloud::Endpoints::official(cloud_of(p)).api)
}

/// An event made in Cleis, now known to its account, takes the id every computer gives it.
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

/// My answer to an invitation (Outlook, Google), shown at once and sent at the next reading.
pub fn answer(app: &mut CleisApp, id: EventId, answer: &str, cx: &mut Context<CleisApp>) {
    let Some(s) = app.session() else { return };
    let Some(e) = s.agenda.events.iter_mut().find(|e| e.id == id) else {
        return;
    };
    let Some(r) = e.outside.as_mut() else { return };
    r.answer = Some(answer.to_owned());
    let (cal, gid) = (r.calendar.clone(), r.id.clone());
    let _ = s.vault.put_event(e);
    s.agenda
        .outside_answers
        .retain(|(c, g, _)| (c, g) != (&cal, &gid));
    s.agenda.outside_answers.push((cal, gid, answer.to_owned()));
    read_accounts(app, cx);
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
    // Its own organization's server, whichever organization is shown.
    let Some((key, _, _)) = crate::screens::outside::publish_server(s) else {
        return;
    };
    let ics = p.on.then(|| my_calendar_ics(s, p.details));
    let stamp = ics.as_deref().map(|t| {
        // DTSTAMP changes every time: compare without it.
        let body: String = t.lines().filter(|l| !l.starts_with("DTSTAMP")).collect();
        data_encoding::HEXLOWER
            .encode(&seamline_crypto::sha256(format!("{}{body}", p.token).as_bytes())[..8])
    });
    if s.agenda.published == stamp && stamp.is_some() {
        return;
    }
    s.agenda.published = stamp;
    let req = cleis_core::org::PublishCalendar {
        token: p.token.clone(),
        ics,
    };
    app.in_org(&key, |app| {
        app.org_request::<_, serde_json::Value>("/v1/me/calendar", req, |_, _, _| {}, cx)
    });
}

impl CleisApp {
    /// Every second (from `agenda_tick`): accounts read every five minutes, each link at its
    /// interval, my published calendar sent again when it changed (checked every minute).
    pub fn outside_tick(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        let Some(s) = self.session() else { return };
        let now = cleis_core::now();
        let p = &s.prefs.calendar;
        let outlook_due = p.outside.iter().filter(|c| c.is_account()).any(|c| {
            c.read.is_none_or(|r| now - r >= OUTLOOK_EVERY)
                && !c
                    .error
                    .as_deref()
                    .is_some_and(|e| e.ends_with("sign in again"))
        });
        let links: Vec<String> = p
            .outside
            .iter()
            .filter(|c| !c.is_account())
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
            read_accounts(self, cx);
        }
        for k in links {
            read_link(self, &k, cx);
        }
        if publish_due {
            publish(self, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 17/12/2026: an all-day event goes out at midnight in this computer's zone, not UTC
    /// (a colleague in another zone saw it from 1:00 to 1:00 the next day); a timed one keeps
    /// its UTC times. Its copy is sent once more (`sent_print`).
    #[test]
    fn all_day_written_in_the_local_zone() {
        let zone = iana_time_zone::get_timezone().unwrap();
        let day = Event {
            title: "Order business cards".into(),
            ..Default::default()
        };
        let mut v = ics::to_graph(&day, &to_utc, false);
        local_all_day(&mut v);
        assert_eq!(v["isAllDay"], true);
        assert_eq!(v["start"]["timeZone"], zone.as_str());
        assert_eq!(v["end"]["timeZone"], zone.as_str());
        assert!(
            v["start"]["dateTime"]
                .as_str()
                .unwrap()
                .ends_with("T00:00:00")
        );
        assert_ne!(sent_print(&day), fingerprint(&day));
        let timed = Event {
            start: Some(9 * 60),
            end: Some(10 * 60),
            ..day
        };
        let mut v = ics::to_graph(&timed, &to_utc, false);
        local_all_day(&mut v);
        assert_eq!(v["start"]["timeZone"], "UTC");
        assert_eq!(sent_print(&timed), fingerprint(&timed));
    }
}
