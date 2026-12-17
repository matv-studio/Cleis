//! Calendar and tasks (0.3.0, D-128 to D-147): events and tasks are sealed records like entries
//! and contacts, kept in a space (the personal vault or an organisation's space).
//!
//! Dates are whole days since 1970-01-01 and times minutes after midnight, both in the local time
//! of whoever reads them (a "floating" time, as an `.ics` `DATE-TIME` without a zone): the people
//! of one organisation share a time zone. Zones come with external calendars.

use crate::ids::{ContactId, EventId, GroupId, MemberId, SpaceId, TaskId, Timestamp, now};
use serde::{Deserialize, Serialize};

/// A card's colour (D-143): none by default, else one of the charter's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Colour {
    #[default]
    None,
    Accent,
    Teal,
    Purple,
    Blue,
    Green,
    Orange,
    Pink,
}

impl Colour {
    pub const ALL: [Colour; 8] = [
        Colour::None,
        Colour::Accent,
        Colour::Teal,
        Colour::Purple,
        Colour::Blue,
        Colour::Green,
        Colour::Orange,
        Colour::Pink,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    #[default]
    Never,
    Daily,
    /// Monday to Friday.
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
}

impl Repeat {
    pub const ALL: [Repeat; 6] = [
        Repeat::Never,
        Repeat::Daily,
        Repeat::Weekdays,
        Repeat::Weekly,
        Repeat::Monthly,
        Repeat::Yearly,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Repeat::Never => "Never",
            Repeat::Daily => "Every day",
            Repeat::Weekdays => "Every weekday",
            Repeat::Weekly => "Every week",
            Repeat::Monthly => "Every month",
            Repeat::Yearly => "Every year",
        }
    }
}

/// Someone an event or a task is about: a member of an organisation or a contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Person {
    Member(MemberId),
    Contact(ContactId),
}

/// An answer to an invitation (D-147: only when the event was created with "Create invite").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Yes,
    Maybe,
    No,
    /// Another time proposed (`Reply::day`, `Reply::start`).
    Other,
}

/// A member's answer to an event, a record of its own (kind `reply`, id `{event}.{member}`):
/// the organizer never rewrites the event for an answer, so no answer is lost to a merge
/// (conception § 5.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub event: EventId,
    pub member: MemberId,
    pub answer: Answer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u16>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub at: Timestamp,
}

impl Reply {
    pub fn record_id(event: EventId, member: MemberId) -> String {
        format!("{event}.{member}")
    }
}

/// People shown together (the sidebar's groups, the Team view's teams), kind `group`, in the
/// organization's calendar space: everyone sees the same groups.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub id: GroupId,
    /// The calendar space it is kept in (its organization).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<SpaceId>,
    pub name: String,
    pub members: Vec<MemberId>,
    #[serde(default)]
    pub updated: Timestamp,
}

/// A calendar link an organization's admins subscribe everyone to (mockup 59h): read in each
/// member's calendar, read only; members may hide it, not remove it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrgSub {
    pub id: String,
    /// The calendar space it is kept in (its organization).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<SpaceId>,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub colour: Colour,
    /// For these groups only; empty: everyone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupId>,
    #[serde(default)]
    pub updated: Timestamp,
}

/// What others see of my calendar (D-131, Settings › Calendar › My calendar on other screens).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Share {
    /// My events and tasks, titles included (private ones as a hatched "Busy", mockup 59d).
    #[default]
    Members,
    /// "Busy", never a title or a person.
    Busy,
    Nobody,
}

/// One of my personal events or tasks as others may see it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorItem {
    pub day: i64,
    pub end_day: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<u16>,
    /// Empty with `Share::Busy`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Minutes of a task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    /// A private event (mockup 59d): shown hatched, "Busy", never its title.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// A task (07/12/2026: listed in My Tasks of the Team view); before, a task was known by
    /// its minutes only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub task: bool,
}

impl MirrorItem {
    pub fn is_task(&self) -> bool {
        self.task || self.minutes.is_some()
    }
}

/// My personal calendar published to an organization (kind `mirror`, id = my member id), in its
/// calendar space: recomputed by my app when my events change, over a window around today.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mirror {
    pub member: MemberId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<SpaceId>,
    pub share: Share,
    pub items: Vec<MirrorItem>,
    pub updated: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    pub id: EventId,
    pub space: SpaceId,
    pub title: String,
    pub notes: String,
    /// First day, and the last one for an event over several days (same day otherwise).
    pub day: i64,
    pub end_day: i64,
    /// Minutes after midnight; `None` for the whole day.
    pub start: Option<u16>,
    pub end: Option<u16>,
    pub repeat: Repeat,
    /// The others concerned; the author always is (D-147).
    pub people: Vec<Person>,
    pub author: Option<MemberId>,
    pub colour: Colour,
    /// Minutes before the start; `None`: no reminder.
    pub reminder: Option<u16>,
    /// "Create invite": the people answer; off, the event is simply in their calendars.
    pub invite: bool,
    /// The whole organization's (the Team calendar, D-131).
    pub team: bool,
    /// Never shown to others, whatever my calendar's sharing (right-click › Private).
    pub private: bool,
    /// The project (a page of the Library, a row of a project table) it belongs to (D-156).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<crate::PageId>,
    /// Read from an Outlook calendar or a link (D-163): where it comes from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outside: Option<crate::outside::OutsideRef>,
    /// Mockup 69e: an event of My calendar, its copy in an account's calendar ("Read and
    /// write"); the copy is not read back as an event of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<crate::outside::OutsideRef>,
    /// 16/12/2026: copied from an account's calendar when it left ("Copy into Cleis
    /// calendar"), the key of that calendar: never written to an account (it is there already).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<String>,
    /// Mockup 84g: the Cleis calendar it is in, when not the first one (`CleisCal::id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cal: Option<String>,
    /// Mockup 70f: the activity of the project it is (an id of Billing's catalog), and whether
    /// its time is left out of the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub uncounted: bool,
    /// 17/12/2026: shown as free in an account's calendar (a task's copy: written there
    /// without making its owner busy).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    /// Mockup 81c-A: where it takes place, typed on its card (an event of an account keeps
    /// its own in `outside.place`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    pub created: Timestamp,
    pub updated: Timestamp,
}

impl Default for Event {
    fn default() -> Self {
        let t = now();
        let today = crate::entry::today_days();
        Self {
            id: EventId::new(),
            space: SpaceId::new(),
            title: String::new(),
            notes: String::new(),
            day: today,
            end_day: today,
            start: None,
            end: None,
            repeat: Repeat::Never,
            people: Vec::new(),
            author: None,
            colour: Colour::None,
            reminder: None,
            invite: false,
            team: false,
            private: false,
            page: None,
            outside: None,
            copy: None,
            kept: None,
            cal: None,
            activity: None,
            uncounted: false,
            free: false,
            place: String::new(),
            created: t,
            updated: t,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Subtask {
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub id: TaskId,
    pub space: SpaceId,
    pub title: String,
    pub notes: String,
    /// The day it is planned for; `None`: no date (My Tasks lists it under "No date").
    pub day: Option<i64>,
    /// Its last day when it runs over several (its card's edge dragged).
    pub end_day: Option<i64>,
    /// A fixed time; `None`: anytime that day.
    pub time: Option<u16>,
    /// Estimated duration in minutes, shown on the card ("2h").
    pub duration: Option<u32>,
    pub repeat: Repeat,
    /// Who does it (D-144): one or several, oneself or others; they and the author may edit it.
    /// Empty: the author.
    pub assignees: Vec<Person>,
    pub author: Option<MemberId>,
    pub colour: Colour,
    pub reminder: Option<u16>,
    pub subtasks: Vec<Subtask>,
    /// When it was done.
    pub done: Option<Timestamp>,
    pub created: Timestamp,
    pub updated: Timestamp,
    /// The Library page it belongs to: a project's tasks (D-151).
    pub page: Option<crate::PageId>,
    /// Names typed for someone who is not a member (D-184), beside `assignees`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub named: Vec<String>,
    /// Mockup 66e: its copy in an account's calendar (written there as an event).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outside: Option<crate::outside::OutsideRef>,
    /// Mockup 70f: the activity of the project it is (Billing's catalog), and whether its time
    /// is left out of the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub uncounted: bool,
}

impl Default for Task {
    fn default() -> Self {
        let t = now();
        Self {
            id: TaskId::new(),
            space: SpaceId::new(),
            title: String::new(),
            notes: String::new(),
            day: None,
            end_day: None,
            time: None,
            duration: None,
            repeat: Repeat::Never,
            assignees: Vec::new(),
            author: None,
            colour: Colour::None,
            reminder: None,
            subtasks: Vec::new(),
            done: None,
            created: t,
            updated: t,
            page: None,
            named: Vec::new(),
            outside: None,
            activity: None,
            uncounted: false,
        }
    }
}

impl Task {
    pub fn subtasks_done(&self) -> usize {
        self.subtasks.iter().filter(|s| s.done).count()
    }
}

// ---------- days ----------

/// Year, month (1–12) and day of a day number (H. Hinnant's `civil_from_days`).
pub fn ymd(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The day number of a date, `None` when it is not one.
pub fn days_from_ymd(y: i64, m: u32, d: u32) -> Option<i64> {
    if !(1..=12).contains(&m) || d == 0 || d > 31 {
        return None;
    }
    let day = days(y, m, d);
    (ymd(day) == (y, m, d)).then_some(day)
}

/// The day number of a date.
pub fn days(y: i64, m: u32, d: u32) -> i64 {
    crate::entry::iso_days(&format!("{y:04}-{m:02}-{d:02}")).unwrap_or(0)
}

/// 0 for Monday … 6 for Sunday.
/// `YYYY-MM-DD` of a day.
pub fn iso(day: i64) -> String {
    let (y, m, d) = ymd(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The day of a `YYYY-MM-DD` date.
pub fn parse_iso(s: &str) -> Option<i64> {
    let mut it = s.trim().splitn(3, '-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.get(..2)?.parse().ok()?;
    ((1..=12).contains(&m) && d >= 1 && d <= month_len(y, m)).then(|| days(y, m, d))
}

pub fn weekday(days: i64) -> u32 {
    // 1970-01-01 was a Thursday.
    (days + 3).rem_euclid(7) as u32
}

/// The first of the `n` working days before `today` (weekends not counted): overdue tasks
/// older than it are folded (request of 15/12/2026, 11:40).
pub fn working_days_back(today: i64, n: u32) -> i64 {
    let mut d = today;
    let mut left = n;
    while left > 0 {
        d -= 1;
        if weekday(d) < 5 {
            left -= 1;
        }
    }
    d
}

/// The Monday of the week holding `days`.
pub fn week_start(days: i64) -> i64 {
    days - weekday(days) as i64
}

pub fn month_len(y: i64, m: u32) -> u32 {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const WEEKDAYS_LONG: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// `10:00`.
pub fn clock(mins: u16) -> String {
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

/// `2h`, `30 min`, `1h30`.
pub fn duration(mins: u32) -> String {
    match (mins / 60, mins % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h{m:02}"),
    }
}

/// Reads `14:00`, `14h`, `14h30`, `9`, `930`.
pub fn parse_clock(s: &str) -> Option<u16> {
    let s = s.trim().to_lowercase().replace('h', ":");
    let (h, m) = match s.split_once(':') {
        Some((h, m)) => (h.trim().parse::<u16>().ok()?, {
            let m = m.trim();
            if m.is_empty() {
                0
            } else {
                m.parse::<u16>().ok()?
            }
        }),
        None => {
            let n: u16 = s.parse().ok()?;
            if n < 24 { (n, 0) } else { (n / 100, n % 100) }
        }
    };
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Reads `2h`, `1h30`, `45 min`, `45`, `1.5h`.
pub fn parse_duration(s: &str) -> Option<u32> {
    let s = s.trim().to_lowercase().replace(' ', "");
    if s.is_empty() {
        return None;
    }
    if let Some(m) = s.strip_suffix("min") {
        return m.parse().ok().filter(|&m: &u32| m > 0);
    }
    if let Some((h, m)) = s.split_once('h') {
        let hours: f64 = h.replace(',', ".").parse().ok()?;
        let mins: u32 = if m.is_empty() { 0 } else { m.parse().ok()? };
        let total = (hours * 60.0).round() as u32 + mins;
        return (total > 0).then_some(total);
    }
    s.parse().ok().filter(|&m: &u32| m > 0)
}

// ---------- occurrences ----------

/// Whether something that starts on `first` and repeats so falls on `day`.
pub fn occurs(first: i64, repeat: Repeat, day: i64) -> bool {
    if day < first {
        return false;
    }
    match repeat {
        Repeat::Never => day == first,
        Repeat::Daily => true,
        Repeat::Weekdays => weekday(day) < 5,
        Repeat::Weekly => (day - first) % 7 == 0,
        Repeat::Monthly => {
            let (_, _, d0) = ymd(first);
            let (y, m, d) = ymd(day);
            d == d0.min(month_len(y, m))
        }
        Repeat::Yearly => {
            let (_, m0, d0) = ymd(first);
            let (y, m, d) = ymd(day);
            m == m0 && d == d0.min(month_len(y, m))
        }
    }
}

impl Event {
    /// Whether the event is on `day` (a repeated one on each of its days; one over several days
    /// on each day it covers).
    pub fn on(&self, day: i64) -> bool {
        let span = (self.end_day - self.day).max(0);
        if span == 0 {
            return occurs(self.day, self.repeat, day);
        }
        (0..=span).any(|k| occurs(self.day, self.repeat, day - k))
    }
    /// Minutes the event lasts, when it has a start and an end on one day.
    pub fn minutes(&self) -> Option<u32> {
        match (self.start, self.end) {
            (Some(a), Some(b)) if b > a && self.end_day == self.day => Some((b - a) as u32),
            _ => None,
        }
    }
    /// The small line under a card's title: `10:00 · 1h`, `All day`.
    pub fn meta(&self) -> String {
        match (self.start, self.minutes()) {
            (Some(s), Some(m)) => format!("{} · {}", clock(s), duration(m)),
            (Some(s), None) => clock(s),
            _ => "All day".into(),
        }
    }
    pub fn spans(&self) -> bool {
        self.end_day > self.day
    }
}

impl Task {
    pub fn on(&self, day: i64) -> bool {
        let Some(d) = self.day else { return false };
        let span = self.span();
        if span == 0 {
            return occurs(d, self.repeat, day);
        }
        (0..=span).any(|k| occurs(d, self.repeat, day - k))
    }
    /// Days after the first that it covers.
    pub fn span(&self) -> i64 {
        match (self.day, self.end_day) {
            (Some(a), Some(b)) => (b - a).max(0),
            _ => 0,
        }
    }
    pub fn last_day(&self) -> Option<i64> {
        self.day.map(|d| d + self.span())
    }
    /// `10:00 · 2h`, `2h`, ``.
    pub fn meta(&self) -> String {
        let mut parts = Vec::new();
        if let Some(t) = self.time {
            parts.push(clock(t));
        }
        if let Some(d) = self.duration {
            parts.push(duration(d));
        }
        parts.join(" · ")
    }
    /// Late: planned before `today` and not done.
    pub fn overdue(&self, today: i64) -> bool {
        self.done.is_none()
            && self.repeat == Repeat::Never
            && self.last_day().is_some_and(|d| d < today)
    }
}

// ---------- who ----------

impl Event {
    /// Whether the event is on `m`'s calendar: its author or one of its people (D-147).
    pub fn involves(&self, m: MemberId) -> bool {
        self.author == Some(m) || self.people.contains(&Person::Member(m))
    }
    /// The members it concerns, its author first.
    pub fn members(&self) -> Vec<MemberId> {
        let mut v: Vec<MemberId> = self.author.into_iter().collect();
        for p in &self.people {
            if let Person::Member(id) = p
                && !v.contains(id)
            {
                v.push(*id);
            }
        }
        v
    }
}

impl Task {
    /// Whether `m` does it: an assignee, or its author when nobody is assigned (D-131: a task
    /// given to someone goes to their calendar, not the author's).
    pub fn done_by(&self, m: MemberId) -> bool {
        let assigned: Vec<MemberId> = self
            .assignees
            .iter()
            .filter_map(|p| match p {
                Person::Member(id) => Some(*id),
                Person::Contact(_) => None,
            })
            .collect();
        if assigned.is_empty() {
            self.author == Some(m)
        } else {
            assigned.contains(&m)
        }
    }
}

/// What `member` publishes of their personal events and tasks between `from` and `to`
/// (private events as "Busy" without their title, mockup 59d; titles left out with
/// `Share::Busy`).
pub fn mirror(
    member: MemberId,
    share: Share,
    events: &[&Event],
    tasks: &[&Task],
    from: i64,
    to: i64,
) -> Mirror {
    let mut items = Vec::new();
    if share != Share::Nobody {
        let title = |t: &str| {
            if share == Share::Busy {
                String::new()
            } else {
                t.to_owned()
            }
        };
        for e in events.iter() {
            for day in from..=to {
                // A repeated or long event: each day it starts on, in the window.
                let starts = if e.end_day > e.day {
                    occurs(e.day, e.repeat, day)
                } else {
                    e.on(day)
                };
                if starts {
                    items.push(MirrorItem {
                        day,
                        end_day: day + (e.end_day - e.day).max(0),
                        start: e.start,
                        end: e.end,
                        title: if e.private {
                            String::new()
                        } else {
                            title(&e.title)
                        },
                        minutes: None,
                        private: e.private,
                        task: false,
                    });
                }
            }
        }
        for t in tasks.iter().filter(|t| t.done.is_none()) {
            let Some(d) = t.day else { continue };
            for day in from..=to {
                if occurs(d, t.repeat, day) {
                    items.push(MirrorItem {
                        day,
                        end_day: day + t.span(),
                        start: t.time,
                        end: None,
                        title: title(&t.title),
                        minutes: t.duration,
                        private: false,
                        task: true,
                    });
                }
            }
        }
    }
    items.sort_by(|a, b| {
        (a.day, a.start, &a.title, a.end_day, a.end)
            .cmp(&(b.day, b.start, &b.title, b.end_day, b.end))
    });
    // 07/12/2026: one meeting in several of my calendars (an Outlook meeting in a group's
    // calendar too) is published once.
    items.dedup();
    Mirror {
        member,
        space: None,
        share,
        items,
        updated: now(),
    }
}

// ---------- From Cleis (D-133) ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkKind {
    /// A subscription's renewal date (Vault).
    Renewal,
    /// A contact's birthday.
    Birthday,
    /// A dated row of a Library table (a project, a post of a Social media planning).
    Row,
}

/// A date the app already knows, shown as a thin line at the top of its day.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub day: i64,
    pub kind: MarkKind,
    /// The item or the contact.
    pub title: String,
    /// What opens on a click.
    pub entry: Option<crate::EntryId>,
    pub contact: Option<ContactId>,
    /// The price of a renewal.
    pub price: Option<crate::Money>,
    /// A table's row (its page) and the table.
    pub page: Option<crate::PageId>,
    pub table: Option<crate::PageId>,
}

/// The renewals of running subscriptions between `from` and `to` (inclusive): each billing
/// period's date, from the one stored (D-122: the stored date is moved on as it passes).
pub fn renewals(entries: &[crate::Entry], from: i64, to: i64) -> Vec<Mark> {
    use crate::entry::{Subscription, add_months, iso_days};
    let mut out = Vec::new();
    for e in entries {
        for p in e.plans() {
            if !matches!(
                p.subscription,
                Subscription::Active | Subscription::RenewSoon
            ) {
                continue;
            }
            let Some(r) = p.renewal.as_deref() else {
                continue;
            };
            let months = match p.price.as_ref().and_then(|m| m.period) {
                Some(crate::Period::Month) => 1,
                Some(crate::Period::Quarter) => 3,
                Some(crate::Period::Year) => 12,
                _ => 0,
            };
            let title = if p.name.is_empty() {
                e.name.clone()
            } else {
                format!("{} · {}", e.name, p.name)
            };
            let mut push = |d: i64| {
                if (from..=to).contains(&d) {
                    out.push(Mark {
                        day: d,
                        kind: MarkKind::Renewal,
                        title: title.clone(),
                        entry: Some(e.id),
                        page: None,
                        table: None,
                        contact: None,
                        price: p.price.clone(),
                    });
                }
            };
            if months == 0 {
                if let Some(d) = iso_days(r) {
                    push(d);
                }
                continue;
            }
            for k in 0..=1200 {
                let Some(d) = add_months(r, k * months).as_deref().and_then(iso_days) else {
                    break;
                };
                if d > to {
                    break;
                }
                push(d);
            }
        }
    }
    out.sort_by(|a, b| (a.day, &a.title).cmp(&(b.day, &b.title)));
    out
}

/// Birthdays between `from` and `to` (29 February on the 28th in other years).
pub fn birthdays(contacts: &[crate::Contact], from: i64, to: i64) -> Vec<Mark> {
    let mut out = Vec::new();
    let (y0, _, _) = ymd(from);
    let (y1, _, _) = ymd(to);
    for c in contacts {
        let Some(b) = c.birthday else { continue };
        if !(1..=12).contains(&b.month) || b.day == 0 {
            continue;
        }
        for y in y0..=y1 {
            let m = u32::from(b.month);
            let d = days(y, m, u32::from(b.day).min(month_len(y, m)));
            if (from..=to).contains(&d) {
                out.push(Mark {
                    day: d,
                    kind: MarkKind::Birthday,
                    title: c.display_name(),
                    entry: None,
                    contact: Some(c.id),
                    price: None,
                    page: None,
                    table: None,
                });
            }
        }
    }
    out.sort_by(|a, b| (a.day, &a.title).cmp(&(b.day, &b.title)));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn two_working_days_back_skip_the_weekend() {
        let mon = days(2026, 12, 14);
        assert_eq!(weekday(mon), 0);
        // Monday: Friday and Thursday.
        assert_eq!(working_days_back(mon, 2), days(2026, 12, 10));
        // Wednesday: Tuesday and Monday.
        assert_eq!(working_days_back(mon + 2, 2), mon);
        // Sunday: Friday and Thursday.
        assert_eq!(working_days_back(mon - 1, 2), days(2026, 12, 10));
    }

    use super::*;

    #[test]
    fn days_round_trip() {
        for d in [-1000, 0, 19_000, 20_423, 20_788, 30_000] {
            let (y, m, dd) = ymd(d);
            assert_eq!(days(y, m, dd), d);
        }
        assert_eq!(ymd(0), (1970, 1, 1));
        let dec1 = days(2026, 12, 1);
        assert_eq!(weekday(dec1), 1, "1 Dec 2026 is a Tuesday");
        assert_eq!(ymd(week_start(dec1)), (2026, 11, 30));
    }

    #[test]
    fn clocks_and_durations() {
        assert_eq!(parse_clock("14:00"), Some(840));
        assert_eq!(parse_clock("9h30"), Some(570));
        assert_eq!(parse_clock("930"), Some(570));
        assert_eq!(parse_clock("25:00"), None);
        assert_eq!(parse_duration("1h30"), Some(90));
        assert_eq!(parse_duration("45 min"), Some(45));
        assert_eq!(parse_duration("1.5h"), Some(90));
        assert_eq!(parse_duration("2h"), Some(120));
        assert_eq!(duration(30), "30 min");
        assert_eq!(duration(90), "1h30");
        assert_eq!(clock(570), "09:30");
    }

    #[test]
    fn repeats() {
        let mon = days(2026, 11, 30);
        assert!(occurs(mon, Repeat::Weekly, mon + 7));
        assert!(!occurs(mon, Repeat::Weekly, mon + 8));
        assert!(occurs(mon, Repeat::Weekdays, mon + 4));
        assert!(!occurs(mon, Repeat::Weekdays, mon + 5));
        let jan31 = days(2027, 1, 31);
        assert!(
            occurs(jan31, Repeat::Monthly, days(2027, 2, 28)),
            "last day of a short month"
        );
        assert!(!occurs(jan31, Repeat::Monthly, days(2027, 2, 27)));
        let e = Event {
            day: mon + 3,
            end_day: mon + 4,
            ..Default::default()
        };
        assert!(e.on(mon + 3) && e.on(mon + 4) && !e.on(mon + 5));
    }

    #[test]
    fn metas() {
        let e = Event {
            start: Some(600),
            end: Some(660),
            ..Default::default()
        };
        assert_eq!(e.meta(), "10:00 · 1h");
        let t = Task {
            duration: Some(120),
            ..Default::default()
        };
        assert_eq!(t.meta(), "2h");
        let late = Task {
            day: Some(10),
            ..Default::default()
        };
        assert!(late.overdue(11) && !late.overdue(10));
    }

    #[test]
    fn from_cleis() {
        use crate::entry::Subscription;
        let mut e = crate::Entry::new(crate::SpaceId::new(), "Notion");
        e.subscription = Subscription::Active;
        e.price = Some(crate::Money {
            cents: 1000,
            currency: "EUR".into(),
            period: Some(crate::Period::Month),
        });
        e.renewal = Some("2026-10-31".into());
        let dec = days(2026, 12, 1);
        let m = renewals(&[e], dec - 30, dec + 61);
        let got: Vec<_> = m.iter().map(|m| ymd(m.day)).collect();
        assert_eq!(got, vec![(2026, 11, 30), (2026, 12, 31), (2027, 1, 31)]);
        let mut c = crate::Contact::new(crate::SpaceId::new());
        c.given = "Camille".into();
        c.birthday = Some(crate::PartialDate {
            year: None,
            month: 2,
            day: 29,
        });
        let b = birthdays(&[c], days(2027, 1, 1), days(2028, 12, 31));
        let got: Vec<_> = b.iter().map(|m| ymd(m.day)).collect();
        assert_eq!(got, vec![(2027, 2, 28), (2028, 2, 29)]);
    }

    #[test]
    fn who_and_mirror() {
        let (a, b, c) = (MemberId::new(), MemberId::new(), MemberId::new());
        let e = Event {
            author: Some(a),
            people: vec![Person::Member(b)],
            title: "Review".into(),
            day: 10,
            end_day: 10,
            start: Some(600),
            end: Some(660),
            ..Default::default()
        };
        assert!(e.involves(a) && e.involves(b) && !e.involves(c));
        assert_eq!(e.members(), vec![a, b]);
        let mine = Task {
            author: Some(a),
            day: Some(11),
            end_day: Some(13),
            ..Default::default()
        };
        let given = Task {
            author: Some(a),
            assignees: vec![Person::Member(b)],
            ..Default::default()
        };
        assert!(mine.done_by(a) && !given.done_by(a) && given.done_by(b));
        assert!(mine.on(12) && !mine.on(14) && mine.overdue(14) && !mine.overdue(13));
        let secret = Event {
            private: true,
            ..e.clone()
        };
        let m = mirror(a, Share::Busy, &[&e, &secret], &[&mine], 0, 20);
        assert_eq!(
            m.items.len(),
            3,
            "a private event is published as Busy (59d)"
        );
        assert_eq!(m.items.iter().filter(|i| i.private).count(), 1);
        let open = mirror(a, Share::Members, &[&secret], &[], 0, 20);
        assert!(open.items[0].private && open.items[0].title.is_empty());
        assert!(m.items.iter().all(|i| i.title.is_empty()));
        assert!(
            m.items.iter().any(|i| i.end_day == 13),
            "the task over several days"
        );
        assert!(mirror(a, Share::Nobody, &[&e], &[], 0, 20).items.is_empty());
        assert_eq!(
            mirror(a, Share::Members, &[&e], &[], 0, 20).items[0].title,
            "Review"
        );
        // 07/12/2026: one meeting in two of my calendars is published once; a task says so.
        let twice = mirror(a, Share::Members, &[&e, &e], &[&mine], 0, 20);
        assert_eq!(
            twice.items.iter().filter(|i| i.title == "Review").count(),
            1
        );
        assert!(twice.items.iter().any(|i| i.task && i.is_task()));
        assert!(
            twice
                .items
                .iter()
                .filter(|i| i.title == "Review")
                .all(|i| !i.is_task())
        );
    }
}
