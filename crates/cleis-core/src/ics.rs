//! iCalendar (RFC 5545) read and written (D-163), and Microsoft Graph's events read and
//! written: the calendars Cleis subscribes to, the Outlook calendars it keeps in step with, and
//! my calendar published as a link or a file.
//!
//! Reading gives [`Instance`]s: one per occurrence inside a window of days, each already in this
//! computer's time (the caller gives the conversion, the model has no clock). Recurring events
//! are expanded (`RRULE` with `FREQ`, `INTERVAL`, `COUNT`, `UNTIL`, `BYDAY`, `BYMONTHDAY`,
//! `BYMONTH`, `BYSETPOS`; `EXDATE`; `RECURRENCE-ID` overrides). Times with a `TZID` are read
//! with the file's own `VTIMEZONE` (what Outlook, Google and Apple publish).

use std::collections::BTreeMap;

/// Unix seconds (UTC) → (day, minutes after midnight) in this computer's time.
pub type ToLocal<'a> = &'a dyn Fn(i64) -> (i64, u16);
/// (day, minutes) in this computer's time → Unix seconds (UTC).
pub type ToUtc<'a> = &'a dyn Fn(i64, u16) -> i64;

/// One occurrence of an event read from a link or from Outlook, in local time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Instance {
    /// `UID` (with the occurrence's start for a repeated one): stable between two readings.
    pub id: String,
    pub title: String,
    pub notes: String,
    pub place: Option<String>,
    pub organizer: Option<String>,
    pub join: Option<String>,
    pub web: Option<String>,
    pub day: i64,
    pub end_day: i64,
    /// `None`: all day.
    pub start: Option<u16>,
    pub end: Option<u16>,
    /// `SEQUENCE` and `LAST-MODIFIED`, or Graph's `changeKey`.
    pub change: String,
    pub answer: Option<String>,
    /// Private there (`CLASS`, Graph's `sensitivity`, Google's `visibility`).
    pub private: bool,
    /// Graph's `transactionId`, when an app set one (a copy of a Cleis task: 17/12/2026).
    pub tx: Option<String>,
    /// The series it is an occurrence of (Graph's `seriesMasterId`, Google's
    /// `recurringEventId`).
    pub series: Option<String>,
}

// ---------------------------------------------------------------- lines

#[derive(Clone, Debug)]
struct Prop {
    name: String,
    params: BTreeMap<String, String>,
    value: String,
}

#[derive(Clone, Debug, Default)]
struct Comp {
    name: String,
    props: Vec<Prop>,
    subs: Vec<Comp>,
}

impl Comp {
    fn get(&self, name: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.name == name)
    }
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Prop> + 'a {
        self.props.iter().filter(move |p| p.name == name)
    }
    fn text(&self, name: &str) -> Option<String> {
        self.get(name)
            .map(|p| unescape(&p.value))
            .filter(|v| !v.trim().is_empty())
    }
}

/// Lines unfolded (a line starting with a space or a tab continues the one before).
fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix([' ', '\t'])
            && let Some(last) = out.last_mut()
        {
            last.push_str(rest);
        } else if !line.is_empty() {
            out.push(line.to_owned());
        }
    }
    out
}

fn parse_prop(line: &str) -> Option<Prop> {
    // The value starts at the first ':' outside double quotes.
    let mut quoted = false;
    let mut at = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ':' if !quoted => {
                at = Some(i);
                break;
            }
            _ => {}
        }
    }
    let at = at?;
    let (head, value) = (&line[..at], &line[at + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.trim().to_ascii_uppercase();
    let mut params = BTreeMap::new();
    for p in parts {
        if let Some((k, v)) = p.split_once('=') {
            params.insert(
                k.trim().to_ascii_uppercase(),
                v.trim_matches('"').to_owned(),
            );
        }
    }
    Some(Prop {
        name,
        params,
        value: value.to_owned(),
    })
}

fn parse_tree(text: &str) -> Result<Comp, &'static str> {
    let mut stack: Vec<Comp> = vec![Comp::default()];
    for line in unfold(text) {
        let Some(p) = parse_prop(&line) else { continue };
        match p.name.as_str() {
            "BEGIN" => stack.push(Comp {
                name: p.value.trim().to_ascii_uppercase(),
                ..Default::default()
            }),
            "END" => {
                if stack.len() < 2 {
                    return Err("This is not a calendar (.ics)");
                }
                let c = stack.pop().unwrap_or_default();
                if let Some(parent) = stack.last_mut() {
                    parent.subs.push(c);
                }
            }
            _ => {
                if let Some(c) = stack.last_mut() {
                    c.props.push(p);
                }
            }
        }
    }
    let root = stack.into_iter().next().unwrap_or_default();
    root.subs
        .into_iter()
        .find(|c| c.name == "VCALENDAR")
        .ok_or("This is not a calendar (.ics)")
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            o => out.push(o),
        }
    }
    out
}

/// A content line folded at 75 octets (never inside a character), ended by CRLF.
fn fold_line(out: &mut String, line: &str) {
    let mut width = 0;
    for c in line.chars() {
        let n = c.len_utf8();
        if width + n > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += n;
    }
    out.push_str("\r\n");
}

// ---------------------------------------------------------------- times

/// A time as written in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stamp {
    /// A whole day.
    Date(i64),
    /// Wall-clock minutes since 1970 in a zone (`None`: floating, this computer's time).
    Wall(i64, Option<usize>),
    /// UTC minutes since 1970.
    Utc(i64),
}

fn parse_date(v: &str) -> Option<i64> {
    let v = v.trim();
    if v.len() < 8 {
        return None;
    }
    let y: i64 = v.get(0..4)?.parse().ok()?;
    let m: u32 = v.get(4..6)?.parse().ok()?;
    let d: u32 = v.get(6..8)?.parse().ok()?;
    if !(1..=12).contains(&m) || d == 0 || d > crate::work::month_len(y, m) {
        return None;
    }
    Some(crate::work::days(y, m, d))
}

/// `YYYYMMDDTHHMMSS[Z]` → (day, minutes, utc).
fn parse_datetime(v: &str) -> Option<(i64, i64, bool)> {
    let v = v.trim();
    let day = parse_date(v)?;
    let t = v.get(9..)?;
    let h: i64 = t.get(0..2)?.parse().ok()?;
    let mi: i64 = t.get(2..4)?.parse().ok()?;
    Some((day, h * 60 + mi, t.ends_with('Z')))
}

/// A zone of the file: its changes of offset.
#[derive(Clone, Debug, Default)]
struct Zone {
    id: String,
    /// (rule's first wall time in minutes, offset before, offset after, rule).
    parts: Vec<(i64, i64, i64, Option<Rule>)>,
}

fn parse_offset(v: &str) -> Option<i64> {
    let v = v.trim();
    let sign = if v.starts_with('-') { -1 } else { 1 };
    let d = v.trim_start_matches(['+', '-']);
    let h: i64 = d.get(0..2)?.parse().ok()?;
    let m: i64 = d.get(2..4)?.parse().ok()?;
    Some(sign * (h * 60 + m))
}

impl Zone {
    fn of(c: &Comp) -> Option<Zone> {
        let id = c.get("TZID")?.value.trim().to_owned();
        let mut parts = vec![];
        for s in c
            .subs
            .iter()
            .filter(|s| s.name == "STANDARD" || s.name == "DAYLIGHT")
        {
            let from = parse_offset(&s.get("TZOFFSETFROM")?.value)?;
            let to = parse_offset(&s.get("TZOFFSETTO")?.value)?;
            let (d, m, _) = parse_datetime(&s.get("DTSTART")?.value)
                .or_else(|| parse_date(&s.get("DTSTART")?.value).map(|d| (d, 0, false)))?;
            let rule = s.get("RRULE").and_then(|p| Rule::parse(&p.value));
            parts.push((d * 1440 + m, from, to, rule));
        }
        Some(Zone { id, parts })
    }

    /// Every change of offset between two years, as (UTC minute, offset after).
    fn changes(&self, y0: i64, y1: i64) -> Vec<(i64, i64)> {
        let mut out = vec![];
        for (first, from, to, rule) in &self.parts {
            match rule {
                Some(r) => {
                    let (fd, fm) = (first.div_euclid(1440), first.rem_euclid(1440));
                    for day in r.expand(
                        fd,
                        crate::work::days(y0, 1, 1),
                        crate::work::days(y1, 12, 31),
                    ) {
                        out.push((day * 1440 + fm - from, *to));
                    }
                }
                None => out.push((first - from, *to)),
            }
        }
        out.sort();
        out
    }

    /// The offset (minutes east of UTC) in force at a wall-clock minute: the offset whose UTC
    /// instant falls in its own period (a wall time skipped or repeated by a change takes the
    /// offset before it).
    fn offset_at_wall(&self, wall: i64) -> i64 {
        if self.parts.is_empty() {
            return 0;
        }
        let (y, _, _) = crate::work::ymd(wall.div_euclid(1440));
        let changes = self.changes(y - 1, y + 1);
        let before = changes
            .first()
            .and_then(|(at, _)| {
                self.parts
                    .iter()
                    .find(|p| changes.iter().any(|(a, to)| a == at && *to == p.2))
                    .map(|p| p.1)
            })
            .unwrap_or(self.parts[0].1);
        let at_utc = |u: i64| {
            changes
                .iter()
                .take_while(|(at, _)| *at <= u)
                .last()
                .map_or(before, |(_, to)| *to)
        };
        let mut offs: Vec<i64> = self.parts.iter().flat_map(|p| [p.1, p.2]).collect();
        offs.sort();
        offs.dedup();
        offs.iter()
            .rev()
            .find(|off| at_utc(wall - **off) == **off)
            .copied()
            .unwrap_or_else(|| at_utc(wall - before))
    }
}

/// Times read from a file: zones known, conversions given.
struct Clock<'a> {
    zones: Vec<Zone>,
    local: ToLocal<'a>,
}

impl Clock<'_> {
    fn stamp(&self, p: &Prop) -> Option<Stamp> {
        let v = p.value.trim();
        let date_only = p.params.get("VALUE").is_some_and(|v| v == "DATE") || v.len() == 8;
        if date_only {
            return parse_date(v).map(Stamp::Date);
        }
        let (d, m, utc) = parse_datetime(v)?;
        if utc {
            return Some(Stamp::Utc(d * 1440 + m));
        }
        let zone = p.params.get("TZID").and_then(|id| {
            let id = id.trim();
            self.zones.iter().position(|z| z.id == id)
        });
        Some(Stamp::Wall(d * 1440 + m, zone))
    }

    /// A stamp in this computer's time: (day, minutes); a date stays a date.
    fn local(&self, s: Stamp) -> (i64, Option<u16>) {
        match s {
            Stamp::Date(d) => (d, None),
            Stamp::Wall(w, None) => (w.div_euclid(1440), Some(w.rem_euclid(1440) as u16)),
            Stamp::Wall(w, Some(z)) => {
                let off = self.zones[z].offset_at_wall(w);
                let (d, m) = (self.local)((w - off) * 60);
                (d, Some(m))
            }
            Stamp::Utc(u) => {
                let (d, m) = (self.local)(u * 60);
                (d, Some(m))
            }
        }
    }
}

// ---------------------------------------------------------------- recurrence

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<usize>,
    /// Last day included.
    until: Option<i64>,
    /// (nth: 0 = every, 1…5, -1…-5; weekday 0 = Monday).
    by_day: Vec<(i32, u32)>,
    by_month_day: Vec<i32>,
    by_month: Vec<u32>,
    by_set_pos: Vec<i32>,
}

fn weekday_of(code: &str) -> Option<u32> {
    Some(match code {
        "MO" => 0,
        "TU" => 1,
        "WE" => 2,
        "TH" => 3,
        "FR" => 4,
        "SA" => 5,
        "SU" => 6,
        _ => return None,
    })
}

const CODES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

impl Rule {
    fn parse(v: &str) -> Option<Rule> {
        let mut r = Rule {
            freq: Freq::Daily,
            interval: 1,
            count: None,
            until: None,
            by_day: vec![],
            by_month_day: vec![],
            by_month: vec![],
            by_set_pos: vec![],
        };
        let mut freq = None;
        for part in v.split(';') {
            let Some((k, val)) = part.split_once('=') else {
                continue;
            };
            match k.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    freq = Some(match val.trim().to_ascii_uppercase().as_str() {
                        "DAILY" => Freq::Daily,
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        _ => return None,
                    })
                }
                "INTERVAL" => r.interval = val.trim().parse().ok().filter(|n| *n > 0)?,
                "COUNT" => r.count = val.trim().parse().ok(),
                "UNTIL" => r.until = parse_date(val),
                "BYDAY" => {
                    for d in val.split(',') {
                        let d = d.trim().to_ascii_uppercase();
                        let (n, code) = d.split_at(d.len().saturating_sub(2));
                        let wd = weekday_of(code)?;
                        let n: i32 = if n.is_empty() { 0 } else { n.parse().ok()? };
                        r.by_day.push((n, wd));
                    }
                }
                "BYMONTHDAY" => {
                    r.by_month_day = val
                        .split(',')
                        .filter_map(|x| x.trim().parse().ok())
                        .collect()
                }
                "BYMONTH" => {
                    r.by_month = val
                        .split(',')
                        .filter_map(|x| x.trim().parse().ok())
                        .collect()
                }
                "BYSETPOS" => {
                    r.by_set_pos = val
                        .split(',')
                        .filter_map(|x| x.trim().parse().ok())
                        .collect()
                }
                _ => {}
            }
        }
        r.freq = freq?;
        Some(r)
    }

    /// The days of a month matching the rule's day filters (sorted).
    fn month_days(&self, y: i64, m: u32, first: i64) -> Vec<i64> {
        let len = crate::work::month_len(y, m) as i64;
        let start = crate::work::days(y, m, 1);
        let mut out: Vec<i64> = vec![];
        if !self.by_day.is_empty() {
            for &(n, wd) in &self.by_day {
                let all: Vec<i64> = (0..len)
                    .map(|i| start + i)
                    .filter(|d| crate::work::weekday(*d) == wd)
                    .collect();
                match n {
                    0 => out.extend(all),
                    n if n > 0 => out.extend(all.get(n as usize - 1).copied()),
                    n => out.extend(all.len().checked_sub((-n) as usize).map(|i| all[i])),
                }
            }
            if !self.by_month_day.is_empty() {
                out.retain(|d| {
                    let md = d - start + 1;
                    self.by_month_day
                        .iter()
                        .any(|x| *x as i64 == md || (*x < 0 && len + 1 + *x as i64 == md))
                });
            }
        } else if !self.by_month_day.is_empty() {
            for &x in &self.by_month_day {
                let md = if x > 0 { x as i64 } else { len + 1 + x as i64 };
                if (1..=len).contains(&md) {
                    out.push(start + md - 1);
                }
            }
        } else {
            // The first occurrence's day of the month (skipped where the month is shorter).
            let (_, _, fd) = crate::work::ymd(first);
            if (fd as i64) <= len {
                out.push(start + fd as i64 - 1);
            }
        }
        out.sort();
        out.dedup();
        if !self.by_set_pos.is_empty() {
            let all = out.clone();
            out = self
                .by_set_pos
                .iter()
                .filter_map(|p| match *p {
                    p if p > 0 => all.get(p as usize - 1).copied(),
                    p => all.len().checked_sub((-p) as usize).map(|i| all[i]),
                })
                .collect();
            out.sort();
        }
        out
    }

    /// The days the rule gives from `first` (the first occurrence, always kept), up to `to`.
    fn expand(&self, first: i64, from: i64, to: i64) -> Vec<i64> {
        let mut out = vec![];
        let mut n = 0usize;
        let last = self.until.map_or(to, |u| u.min(to));
        let mut push = |d: i64, out: &mut Vec<i64>| -> bool {
            if d < first {
                return true;
            }
            if self.count.is_some_and(|c| n >= c) || d > last {
                return false;
            }
            n += 1;
            if d >= from {
                out.push(d);
            }
            true
        };
        // A hard stop against a rule that never ends inside the window.
        const STEPS: usize = 20_000;
        match self.freq {
            Freq::Daily => {
                let mut d = first;
                for _ in 0..STEPS {
                    let (_, m, _) = crate::work::ymd(d);
                    let ok = (self.by_month.is_empty() || self.by_month.contains(&m))
                        && (self.by_day.is_empty()
                            || self
                                .by_day
                                .iter()
                                .any(|(_, w)| *w == crate::work::weekday(d)));
                    if ok && !push(d, &mut out) {
                        break;
                    }
                    d += self.interval;
                    if d > last {
                        break;
                    }
                }
            }
            Freq::Weekly => {
                let days: Vec<u32> = if self.by_day.is_empty() {
                    vec![crate::work::weekday(first)]
                } else {
                    let mut v: Vec<u32> = self.by_day.iter().map(|(_, w)| *w).collect();
                    v.sort();
                    v.dedup();
                    v
                };
                let mut week = crate::work::week_start(first);
                'w: for _ in 0..STEPS {
                    for wd in &days {
                        let d = week + *wd as i64;
                        let (_, m, _) = crate::work::ymd(d);
                        if !self.by_month.is_empty() && !self.by_month.contains(&m) {
                            continue;
                        }
                        if !push(d, &mut out) {
                            break 'w;
                        }
                    }
                    week += 7 * self.interval;
                    if week > last {
                        break;
                    }
                }
            }
            Freq::Monthly => {
                let (mut y, mut m, _) = crate::work::ymd(first);
                'm: for _ in 0..STEPS {
                    if self.by_month.is_empty() || self.by_month.contains(&m) {
                        for d in self.month_days(y, m, first) {
                            if !push(d, &mut out) {
                                break 'm;
                            }
                        }
                    }
                    let next = m as i64 - 1 + self.interval;
                    y += next.div_euclid(12);
                    m = (next.rem_euclid(12) + 1) as u32;
                    if crate::work::days(y, m, 1) > last {
                        break;
                    }
                }
            }
            Freq::Yearly => {
                let (mut y, fm, _) = crate::work::ymd(first);
                'y: for _ in 0..STEPS {
                    let months: Vec<u32> = if self.by_month.is_empty() {
                        vec![fm]
                    } else {
                        self.by_month.clone()
                    };
                    for m in months {
                        let ds = self.month_days(y, m, first);
                        for d in ds {
                            if !push(d, &mut out) {
                                break 'y;
                            }
                        }
                    }
                    y += self.interval;
                    if crate::work::days(y, 1, 1) > last {
                        break;
                    }
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------- reading

/// A meeting address in an event: Teams, Zoom, Google Meet, Webex.
pub fn meeting_link(text: &str) -> Option<String> {
    const HOSTS: [&str; 6] = [
        "https://teams.microsoft.com/",
        "https://teams.live.com/",
        "https://meet.google.com/",
        ".zoom.us/j/",
        "https://zoom.us/j/",
        ".webex.com/",
    ];
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'')) {
        let w = word.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | '.'));
        if w.starts_with("https://") && HOSTS.iter().any(|h| w.contains(h)) {
            return Some(w.to_owned());
        }
    }
    None
}

/// The calendar's own name (`X-WR-CALNAME`), when it gives one.
pub fn calendar_name(text: &str) -> Option<String> {
    parse_tree(text).ok()?.text("X-WR-CALNAME")
}

/// Every occurrence of a calendar between two days (both included), in this computer's time.
pub fn read(text: &str, from: i64, to: i64, local: ToLocal) -> Result<Vec<Instance>, &'static str> {
    let cal = parse_tree(text)?;
    let clock = Clock {
        zones: cal
            .subs
            .iter()
            .filter(|c| c.name == "VTIMEZONE")
            .filter_map(Zone::of)
            .collect(),
        local,
    };
    let events: Vec<&Comp> = cal.subs.iter().filter(|c| c.name == "VEVENT").collect();
    // Overrides of one occurrence (RECURRENCE-ID), by UID and original start.
    let mut overrides: BTreeMap<(String, String), &Comp> = BTreeMap::new();
    for e in &events {
        if let (Some(uid), Some(rid)) = (e.get("UID"), e.get("RECURRENCE-ID")) {
            overrides.insert(
                (uid.value.trim().to_owned(), rid.value.trim().to_owned()),
                e,
            );
        }
    }
    let mut out = vec![];
    for e in &events {
        if e.get("RECURRENCE-ID").is_some() {
            continue;
        }
        let Some(start_p) = e.get("DTSTART") else {
            continue;
        };
        let Some(start) = clock.stamp(start_p) else {
            continue;
        };
        let uid = e
            .get("UID")
            .map(|p| p.value.trim().to_owned())
            .unwrap_or_else(|| {
                format!(
                    "{}-{}",
                    start_p.value,
                    e.text("SUMMARY").unwrap_or_default()
                )
            });
        // Length: DTEND, else DURATION, else one day (a date) or nothing (a time).
        let length = match (
            e.get("DTEND").and_then(|p| clock.stamp(p)),
            e.get("DURATION"),
        ) {
            (Some(end), _) => minutes_between(start, end),
            (None, Some(d)) => parse_duration(&d.value).unwrap_or(0),
            (None, None) => {
                if matches!(start, Stamp::Date(_)) {
                    1440
                } else {
                    0
                }
            }
        };
        let rule = e.get("RRULE").and_then(|p| Rule::parse(&p.value));
        let excluded: Vec<i64> = e
            .all("EXDATE")
            .flat_map(|p| {
                p.value
                    .split(',')
                    .filter_map(|v| {
                        let one = Prop {
                            name: p.name.clone(),
                            params: p.params.clone(),
                            value: v.to_owned(),
                        };
                        clock.stamp(&one).map(stamp_minutes)
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let starts: Vec<Stamp> = match &rule {
            None => vec![start],
            Some(r) => {
                let (first_day, wall) = match start {
                    Stamp::Date(d) => (d, None),
                    Stamp::Wall(w, _) | Stamp::Utc(w) => {
                        (w.div_euclid(1440), Some(w.rem_euclid(1440)))
                    }
                };
                // A little before the window: an occurrence may run into it.
                let span = (length / 1440).max(0) + 1;
                r.expand(first_day, from - span, to + 1)
                    .into_iter()
                    .map(|d| match start {
                        Stamp::Date(_) => Stamp::Date(d),
                        Stamp::Wall(_, z) => Stamp::Wall(d * 1440 + wall.unwrap_or(0), z),
                        Stamp::Utc(_) => Stamp::Utc(d * 1440 + wall.unwrap_or(0)),
                    })
                    .collect()
            }
        };
        for s in starts {
            if excluded.contains(&stamp_minutes(s)) {
                continue;
            }
            let rid = stamp_text(s, start_p);
            let (comp, s, len) = match overrides.get(&(uid.clone(), rid.clone())) {
                Some(o) => {
                    let os = o.get("DTSTART").and_then(|p| clock.stamp(p)).unwrap_or(s);
                    let ol = match o.get("DTEND").and_then(|p| clock.stamp(p)) {
                        Some(end) => minutes_between(os, end),
                        None => length,
                    };
                    (*o, os, ol)
                }
                None => (*e, s, length),
            };
            if comp
                .get("STATUS")
                .is_some_and(|p| p.value.trim().eq_ignore_ascii_case("CANCELLED"))
            {
                continue;
            }
            if let Some(i) = instance(&clock, comp, &uid, rule.is_some().then_some(&rid), s, len)
                && i.end_day >= from
                && i.day <= to
            {
                out.push(i);
            }
        }
    }
    out.sort_by(|a, b| (a.day, a.start, &a.id).cmp(&(b.day, b.start, &b.id)));
    Ok(out)
}

fn stamp_minutes(s: Stamp) -> i64 {
    match s {
        Stamp::Date(d) => d * 1440,
        Stamp::Wall(w, _) | Stamp::Utc(w) => w,
    }
}

/// The occurrence's start written as the file writes `RECURRENCE-ID`.
fn stamp_text(s: Stamp, like: &Prop) -> String {
    let (d, m) = (
        stamp_minutes(s).div_euclid(1440),
        stamp_minutes(s).rem_euclid(1440),
    );
    let (y, mo, da) = crate::work::ymd(d);
    match s {
        Stamp::Date(_) => format!("{y:04}{mo:02}{da:02}"),
        _ => {
            let z = if like.value.trim().ends_with('Z') {
                "Z"
            } else {
                ""
            };
            format!("{y:04}{mo:02}{da:02}T{:02}{:02}00{z}", m / 60, m % 60)
        }
    }
}

fn minutes_between(a: Stamp, b: Stamp) -> i64 {
    match (a, b) {
        (Stamp::Wall(x, za), Stamp::Wall(y, zb)) if za == zb => y - x,
        (Stamp::Date(x), Stamp::Date(y)) => (y - x) * 1440,
        _ => stamp_minutes(b) - stamp_minutes(a),
    }
    .max(0)
}

/// `P1D`, `PT1H30M`, `P1W`, `-PT15M` → minutes.
fn parse_duration(v: &str) -> Option<i64> {
    let v = v.trim();
    let (sign, v) = match v.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, v.trim_start_matches('+')),
    };
    let v = v.strip_prefix('P')?;
    let mut total = 0i64;
    let mut num = String::new();
    for c in v.chars() {
        match c {
            '0'..='9' => num.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                total += match c {
                    'W' => n * 7 * 1440,
                    'D' => n * 1440,
                    'H' => n * 60,
                    'M' => n,
                    _ => n / 60,
                };
            }
            _ => return None,
        }
    }
    Some(sign * total)
}

fn instance(
    clock: &Clock,
    e: &Comp,
    uid: &str,
    rid: Option<&String>,
    start: Stamp,
    len: i64,
) -> Option<Instance> {
    let (day, st) = clock.local(start);
    let (end_day, en) = match start {
        Stamp::Date(d) => {
            // DTEND of a date is the day after the last one.
            let last = d + (len / 1440).max(1) - 1;
            (last, None)
        }
        Stamp::Wall(w, z) => clock.local(Stamp::Wall(w + len, z)),
        Stamp::Utc(u) => clock.local(Stamp::Utc(u + len)),
    };
    let (end_day, en) = match (st, en) {
        // Ending at midnight: the day before, at 24:00 shown as the end of it.
        (Some(_), Some(0)) if end_day > day => (end_day - 1, Some(1439)),
        other => (end_day, other.1),
    };
    let notes = e.text("DESCRIPTION").unwrap_or_default();
    let place = e.text("LOCATION");
    let join = e
        .text("X-MICROSOFT-SKYPETEAMSMEETINGURL")
        .or_else(|| e.text("X-GOOGLE-CONFERENCE"))
        .or_else(|| e.text("URL").filter(|u| meeting_link(u).is_some()))
        .or_else(|| meeting_link(&notes))
        .or_else(|| place.as_deref().and_then(meeting_link));
    let organizer = e.get("ORGANIZER").map(|p| {
        p.params.get("CN").cloned().unwrap_or_else(|| {
            p.value
                .trim()
                .trim_start_matches("mailto:")
                .trim_start_matches("MAILTO:")
                .to_owned()
        })
    });
    let change = format!(
        "{}/{}",
        e.get("SEQUENCE").map(|p| p.value.trim()).unwrap_or("0"),
        e.get("LAST-MODIFIED")
            .or(e.get("DTSTAMP"))
            .map(|p| p.value.trim())
            .unwrap_or("")
    );
    Some(Instance {
        id: match rid {
            Some(r) => format!("{uid}/{r}"),
            None => uid.to_owned(),
        },
        title: e.text("SUMMARY").unwrap_or_default(),
        notes,
        place,
        organizer,
        join,
        web: e.text("URL").filter(|u| meeting_link(u).is_none()),
        day,
        end_day: end_day.max(day),
        start: st,
        end: en.filter(|_| st.is_some()),
        change,
        answer: None,
        private: e
            .text("CLASS")
            .is_some_and(|c| matches!(c.trim(), "PRIVATE" | "CONFIDENTIAL")),
        tx: None,
        series: None,
    })
}

// ---------------------------------------------------------------- links

/// A link typed by the person, made ready to read: `webcal://` read as `https://`.
pub fn link_address(v: &str) -> Result<String, &'static str> {
    let v = v.trim();
    if v.is_empty() {
        return Err("Type the calendar's address");
    }
    let lower = v.to_ascii_lowercase();
    let url = if let Some(rest) = lower
        .strip_prefix("webcals://")
        .or(lower.strip_prefix("webcal://"))
    {
        let at = v.len() - rest.len();
        format!("https://{}", &v[at..])
    } else if lower.starts_with("https://") {
        v.to_owned()
    } else if lower.starts_with("http://") {
        return Err("The address must be secure (https:// or webcal://)");
    } else {
        return Err("The address starts with https:// or webcal://");
    };
    match url::Url::parse(&url) {
        Ok(u) if u.host_str().is_some_and(|h| !h.is_empty()) => Ok(url),
        _ => Err("This address cannot be read"),
    }
}

/// A name for a link nobody named: its file, else its host.
pub fn name_from_url(url: &str) -> String {
    let Ok(u) = url::Url::parse(url) else {
        return url.to_owned();
    };
    let file = u
        .path_segments()
        .and_then(|mut s| s.next_back())
        .map(|f| f.trim_end_matches(".ics").replace(['-', '_'], " "))
        .filter(|f| f.chars().any(char::is_alphabetic) && f.len() <= 40);
    match file {
        Some(f) => {
            let mut c = f.chars();
            c.next()
                .map(|x| x.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or(f)
        }
        None => u
            .host_str()
            .unwrap_or(url)
            .trim_start_matches("www.")
            .to_owned(),
    }
}

/// The secret part of a published link: 128 random bits, in letters and digits.
pub fn new_token() -> String {
    let a = uuid::Uuid::new_v4();
    let b = uuid::Uuid::new_v4();
    let mut bytes = a.as_bytes()[..8].to_vec();
    bytes.extend_from_slice(&b.as_bytes()[..8]);
    data_encoding::BASE32_NOPAD
        .encode(&bytes)
        .to_ascii_lowercase()
}

// ---------------------------------------------------------------- writing

/// One event to write.
#[derive(Clone, Debug, Default)]
pub struct Out {
    pub uid: String,
    pub title: String,
    pub notes: String,
    pub place: String,
    pub day: i64,
    pub end_day: i64,
    pub start: Option<u16>,
    pub end: Option<u16>,
    /// `FREQ=WEEKLY` and the like, or empty.
    pub rule: String,
    pub busy_only: bool,
    pub updated: i64,
}

fn utc_text(unix: i64) -> String {
    let d = unix.div_euclid(86_400);
    let s = unix.rem_euclid(86_400);
    let (y, m, da) = crate::work::ymd(d);
    format!(
        "{y:04}{m:02}{da:02}T{:02}{:02}{:02}Z",
        s / 3600,
        (s / 60) % 60,
        s % 60
    )
}

fn date_text(day: i64) -> String {
    let (y, m, d) = crate::work::ymd(day);
    format!("{y:04}{m:02}{d:02}")
}

/// A calendar file: times in UTC (read right in every zone), whole days as dates.
pub fn write(name: &str, events: &[Out], to_utc: ToUtc, now: i64) -> String {
    let mut s = String::new();
    for l in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Cleis//Calendar//EN",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ] {
        fold_line(&mut s, l);
    }
    fold_line(&mut s, &format!("X-WR-CALNAME:{}", escape(name)));
    // Read again every hour by those who honour it (Apple, Outlook.com).
    fold_line(&mut s, "REFRESH-INTERVAL;VALUE=DURATION:PT1H");
    fold_line(&mut s, "X-PUBLISHED-TTL:PT1H");
    for e in events {
        fold_line(&mut s, "BEGIN:VEVENT");
        fold_line(&mut s, &format!("UID:{}", escape(&e.uid)));
        fold_line(&mut s, &format!("DTSTAMP:{}", utc_text(now)));
        if e.updated > 0 {
            fold_line(&mut s, &format!("LAST-MODIFIED:{}", utc_text(e.updated)));
        }
        match (e.start, e.end) {
            (Some(a), b) => {
                let b = b.unwrap_or(a.saturating_add(60).min(1439));
                fold_line(&mut s, &format!("DTSTART:{}", utc_text(to_utc(e.day, a))));
                fold_line(
                    &mut s,
                    &format!("DTEND:{}", utc_text(to_utc(e.end_day.max(e.day), b))),
                );
            }
            (None, _) => {
                fold_line(&mut s, &format!("DTSTART;VALUE=DATE:{}", date_text(e.day)));
                fold_line(
                    &mut s,
                    &format!("DTEND;VALUE=DATE:{}", date_text(e.end_day.max(e.day) + 1)),
                );
            }
        }
        if !e.rule.is_empty() {
            fold_line(&mut s, &format!("RRULE:{}", e.rule));
        }
        if e.busy_only {
            fold_line(&mut s, "SUMMARY:Busy");
            fold_line(&mut s, "CLASS:PRIVATE");
        } else {
            fold_line(&mut s, &format!("SUMMARY:{}", escape(&e.title)));
            if !e.notes.trim().is_empty() {
                fold_line(&mut s, &format!("DESCRIPTION:{}", escape(&e.notes)));
            }
            if !e.place.trim().is_empty() {
                fold_line(&mut s, &format!("LOCATION:{}", escape(&e.place)));
            }
        }
        fold_line(&mut s, "TRANSP:OPAQUE");
        fold_line(&mut s, "END:VEVENT");
    }
    fold_line(&mut s, "END:VCALENDAR");
    s
}

/// Cleis' repeat as an `RRULE`.
pub fn rule_of(r: crate::work::Repeat, first: i64) -> String {
    use crate::work::Repeat;
    match r {
        Repeat::Never => String::new(),
        Repeat::Daily => "FREQ=DAILY".into(),
        Repeat::Weekdays => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR".into(),
        Repeat::Weekly => format!(
            "FREQ=WEEKLY;BYDAY={}",
            CODES[crate::work::weekday(first) as usize]
        ),
        // D-313: the 29th, 30th or 31st falls on the last day of a shorter month, as in Cleis
        // (a plain rule skips that month).
        Repeat::Monthly => match crate::work::ymd(first).2 {
            d if d > 28 => format!(
                "FREQ=MONTHLY;BYMONTHDAY={};BYSETPOS=-1",
                (28..=d)
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            _ => "FREQ=MONTHLY".into(),
        },
        Repeat::Yearly => match crate::work::ymd(first) {
            (_, 2, 29) => "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=28,29;BYSETPOS=-1".into(),
            _ => "FREQ=YEARLY".into(),
        },
    }
}

/// The first day of a repeated event as an account takes it: a rule for the weekdays starts on
/// one.
fn series_start(e: &crate::work::Event) -> i64 {
    let w = i64::from(crate::work::weekday(e.day));
    if e.repeat == crate::work::Repeat::Weekdays && w >= 5 {
        e.day + 7 - w
    } else {
        e.day
    }
}

/// `2026-12-03T10:00:00`, the time on the wall.
fn wall(day: i64, m: u16) -> String {
    format!("{}T{:02}:{:02}:00", crate::work::iso(day), m / 60, m % 60)
}

/// The days and hours of a repeated event for an account, on the wall of `zone` (IANA): the
/// hour stays the same in summer and in winter. First (day, hour), last (day, hour).
fn series_span(e: &crate::work::Event) -> ((i64, u16), (i64, u16)) {
    let d0 = series_start(e);
    let d1 = d0 + (e.end_day - e.day).max(0);
    match e.start {
        Some(a) => {
            let b = e.end.unwrap_or(a.saturating_add(60).min(1439));
            ((d0, a), (d1, b))
        }
        // The end day excluded.
        None => ((d0, 0), (d1 + 1, 0)),
    }
}

/// What a repeated event adds to [`to_graph`]: its days and hours, and how it repeats
/// (`recurrence`). Graph takes the last day of a month shorter than `dayOfMonth`, as Cleis.
pub fn graph_series(e: &crate::work::Event, zone: &str) -> serde_json::Value {
    use crate::work::Repeat;
    const DAYS: [&str; 7] = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let ((d0, a), (d1, b)) = series_span(e);
    let (_, m, d) = crate::work::ymd(d0);
    let pattern = match e.repeat {
        Repeat::Never => return serde_json::json!({ "recurrence": null }),
        Repeat::Daily => serde_json::json!({ "type": "daily", "interval": 1 }),
        Repeat::Weekdays => serde_json::json!({
            "type": "weekly", "interval": 1, "daysOfWeek": DAYS[..5], "firstDayOfWeek": "monday",
        }),
        Repeat::Weekly => serde_json::json!({
            "type": "weekly", "interval": 1, "firstDayOfWeek": "monday",
            "daysOfWeek": [DAYS[crate::work::weekday(d0) as usize]],
        }),
        Repeat::Monthly => {
            serde_json::json!({ "type": "absoluteMonthly", "interval": 1, "dayOfMonth": d })
        }
        Repeat::Yearly => serde_json::json!({
            "type": "absoluteYearly", "interval": 1, "dayOfMonth": d, "month": m,
        }),
    };
    serde_json::json!({
        "start": { "dateTime": wall(d0, a), "timeZone": zone },
        "end": { "dateTime": wall(d1, b), "timeZone": zone },
        "isAllDay": e.start.is_none(),
        "recurrence": {
            "pattern": pattern,
            "range": {
                "type": "noEnd",
                "startDate": crate::work::iso(d0),
                "recurrenceTimeZone": zone,
            },
        },
    })
}

/// [`graph_series`] for Google Calendar.
pub fn google_series(e: &crate::work::Event, zone: &str) -> serde_json::Value {
    if e.repeat == crate::work::Repeat::Never {
        return serde_json::json!({ "recurrence": [] });
    }
    let ((d0, a), (d1, b)) = series_span(e);
    let at = |d: i64, m: u16| match e.start {
        Some(_) => serde_json::json!({ "dateTime": wall(d, m), "timeZone": zone }),
        None => serde_json::json!({ "date": crate::work::iso(d) }),
    };
    serde_json::json!({
        "start": at(d0, a),
        "end": at(d1, b),
        "recurrence": [format!("RRULE:{}", rule_of(e.repeat, d0))],
    })
}

// ---------------------------------------------------------------- Microsoft Graph

/// `2026-12-01T09:30:00.0000000` (UTC, asked by `Prefer: outlook.timezone="UTC"`) → Unix.
fn graph_time(v: &serde_json::Value) -> Option<i64> {
    let s = v["dateTime"].as_str()?;
    let day = crate::work::parse_iso(s.get(0..10)?)?;
    let h: i64 = s.get(11..13)?.parse().ok()?;
    let m: i64 = s.get(14..16)?.parse().ok()?;
    Some(day * 86_400 + h * 3600 + m * 60)
}

/// One event of Graph's `calendarView` (times in UTC) in this computer's time; `None` for a
/// cancelled one or a series master (its occurrences come one by one).
pub fn from_graph(v: &serde_json::Value, local: ToLocal) -> Option<Instance> {
    if v["isCancelled"].as_bool() == Some(true) || v["type"].as_str() == Some("seriesMaster") {
        return None;
    }
    let id = v["id"].as_str()?.to_owned();
    let (a, b) = (graph_time(&v["start"])?, graph_time(&v["end"])?);
    let all_day = v["isAllDay"].as_bool() == Some(true);
    let (day, start, end_day, end) = if all_day {
        // An all-day event is midnight to midnight in its own zone: its dates, as they are.
        let d0 = a.div_euclid(86_400);
        let d1 = (b.div_euclid(86_400) - 1).max(d0);
        (d0, None, d1, None)
    } else {
        let (d0, m0) = local(a);
        let (mut d1, mut m1) = local(b);
        if m1 == 0 && d1 > d0 {
            d1 -= 1;
            m1 = 1439;
        }
        (d0, Some(m0), d1, Some(m1))
    };
    let notes = match v["body"]["contentType"].as_str() {
        Some("text") => v["body"]["content"].as_str().unwrap_or_default().to_owned(),
        _ => v["bodyPreview"].as_str().unwrap_or_default().to_owned(),
    };
    let place = v["location"]["displayName"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned);
    let join = v["onlineMeeting"]["joinUrl"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| v["onlineMeetingUrl"].as_str().map(str::to_owned))
        .or_else(|| meeting_link(&notes))
        .or_else(|| place.as_deref().and_then(meeting_link));
    let organizer = v["organizer"]["emailAddress"]["name"]
        .as_str()
        .or(v["organizer"]["emailAddress"]["address"].as_str())
        .map(str::to_owned);
    let answer = v["responseStatus"]["response"]
        .as_str()
        .map(|r| match r {
            "tentativelyAccepted" => "tentative".to_owned(),
            "notResponded" => "none".to_owned(),
            o => o.to_owned(),
        })
        .filter(|r| r != "none" || v["isOrganizer"].as_bool() != Some(true));
    Some(Instance {
        id,
        title: v["subject"].as_str().unwrap_or_default().to_owned(),
        notes,
        place,
        organizer,
        join,
        web: v["webLink"].as_str().map(str::to_owned),
        day,
        end_day,
        start,
        end,
        change: v["changeKey"].as_str().unwrap_or_default().to_owned(),
        answer: if v["isOrganizer"].as_bool() == Some(true) {
            Some("organizer".into())
        } else {
            answer
        },
        private: matches!(v["sensitivity"].as_str(), Some("private" | "confidential")),
        tx: v["transactionId"].as_str().map(str::to_owned),
        series: v["seriesMasterId"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
    })
}

/// `e` with what `i` shows in its place: the event as it is in the account now.
fn as_there(e: &crate::work::Event, i: Instance) -> crate::work::Event {
    let mut was = e.clone();
    was.title = i.title;
    was.notes = i.notes;
    was.day = i.day;
    was.end_day = i.end_day;
    was.start = i.start;
    was.end = i.end;
    was.private = i.private;
    was.place.clear();
    if let Some(o) = was.outside.as_mut() {
        o.place = i.place;
    }
    was
}

/// The fields of `new` that `old` has not the same; `together` go all when one of them differs.
fn differing(
    new: serde_json::Value,
    old: &serde_json::Value,
    together: &[&str],
) -> serde_json::Map<String, serde_json::Value> {
    let serde_json::Value::Object(new) = new else {
        return Default::default();
    };
    let moved = together.iter().any(|k| new.get(*k) != old.get(*k));
    new.into_iter()
        .filter(|(k, v)| {
            if together.contains(&k.as_str()) {
                moved
            } else {
                old.get(k) != Some(v)
            }
        })
        .collect()
}

/// 22/12/2026 (audit): what Cleis changed of an event of an account, `now` being that event as
/// Graph has it: only these fields are sent. All of them were: moving a meeting in Cleis put
/// the 255 characters Cleis reads of its text in place of the whole of it, took its Teams
/// link away (Graph: "Inadvertently removing the meeting blob from the body would disable
/// meeting online") and turned its reminder off.
pub fn graph_change(
    now: &serde_json::Value,
    e: &crate::work::Event,
    local: ToLocal,
    to_utc: ToUtc,
) -> serde_json::Value {
    let Some(i) = from_graph(now, local) else {
        return serde_json::json!({});
    };
    let was = as_there(e, i);
    let old = to_graph(&was, to_utc, false);
    let mut v = differing(
        to_graph(e, to_utc, false),
        &old,
        &["start", "end", "isAllDay"],
    );
    // A place emptied in Cleis.
    if e.place.is_empty()
        && e.outside.as_ref().is_none_or(|o| o.place.is_none())
        && old.get("location").is_some()
    {
        v.insert("location".into(), serde_json::json!({ "displayName": "" }));
    }
    if v.contains_key("body") {
        v.insert("body".into(), graph_body(now, &e.notes));
    }
    serde_json::Value::Object(v)
}

/// The text typed in Cleis, with what Cleis does not show of the one there: the block that
/// joins the online meeting, or the rest of a long text (Cleis reads its first 255 characters).
fn graph_body(now: &serde_json::Value, notes: &str) -> serde_json::Value {
    let html = now["body"]["content"].as_str().unwrap_or_default();
    let is_html = now["body"]["contentType"].as_str() != Some("text");
    let online = now["isOnlineMeeting"].as_bool() == Some(true)
        || now["onlineMeeting"].is_object()
        || now["onlineMeetingUrl"]
            .as_str()
            .is_some_and(|u| !u.is_empty());
    let long = now["bodyPreview"]
        .as_str()
        .is_some_and(|p| p.chars().count() >= 250);
    if !is_html || html.trim().is_empty() || !(online || long) {
        return serde_json::json!({ "contentType": "text", "content": notes });
    }
    // Outlook's own line before the block of a meeting.
    const LINE: &str = "____________________";
    let kept = html
        .find(LINE)
        .filter(|_| !long)
        .map(|at| {
            let from = html[..at].rfind("<div").unwrap_or(at);
            &html[from..]
        })
        .unwrap_or(html);
    let mine = notes.find(LINE).map_or(notes, |at| &notes[..at]);
    let mut text = String::new();
    for c in mine.trim_end().chars() {
        match c {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '\n' => text.push_str("<br>"),
            '\r' => {}
            c => text.push(c),
        }
    }
    serde_json::json!({ "contentType": "html", "content": format!("<div>{text}</div><br>{kept}") })
}

/// [`graph_change`] for Google Calendar.
pub fn google_change(
    now: &serde_json::Value,
    e: &crate::work::Event,
    local: ToLocal,
    to_utc: ToUtc,
) -> serde_json::Value {
    let Some(i) = from_google(now, local) else {
        return serde_json::json!({});
    };
    let was = as_there(e, i);
    let old = to_google(&was, to_utc, false);
    let mut v = differing(to_google(e, to_utc, false), &old, &["start", "end"]);
    if e.place.is_empty()
        && e.outside.as_ref().is_none_or(|o| o.place.is_none())
        && old.get("location").is_some()
    {
        v.insert("location".into(), "".into());
    }
    serde_json::Value::Object(v)
}

/// An event written for Graph (a new one, or the fields changed of one): times in UTC.
pub fn to_graph(e: &crate::work::Event, to_utc: ToUtc, teams: bool) -> serde_json::Value {
    let iso = |unix: i64| {
        let d = unix.div_euclid(86_400);
        let s = unix.rem_euclid(86_400);
        format!(
            "{}T{:02}:{:02}:00",
            crate::work::iso(d),
            s / 3600,
            (s / 60) % 60
        )
    };
    let (start, end, all_day) = match (e.start, e.end) {
        (Some(a), b) => {
            let b = b.unwrap_or(a.saturating_add(60).min(1439));
            (
                iso(to_utc(e.day, a)),
                iso(to_utc(e.end_day.max(e.day), b)),
                false,
            )
        }
        (None, _) => (
            format!("{}T00:00:00", crate::work::iso(e.day)),
            format!("{}T00:00:00", crate::work::iso(e.end_day.max(e.day) + 1)),
            true,
        ),
    };
    let mut v = serde_json::json!({
        "subject": e.title,
        "body": { "contentType": "text", "content": e.notes },
        "start": { "dateTime": start, "timeZone": "UTC" },
        "end": { "dateTime": end, "timeZone": "UTC" },
        "isAllDay": all_day,
        "isReminderOn": e.reminder.is_some(),
        "reminderMinutesBeforeStart": e.reminder.unwrap_or(15),
        "sensitivity": if e.private { "private" } else { "normal" },
    });
    if let Some(p) = e
        .outside
        .as_ref()
        .and_then(|o| o.place.clone())
        .or_else(|| (!e.place.is_empty()).then(|| e.place.clone()))
    {
        v["location"] = serde_json::json!({ "displayName": p });
    }
    if e.free {
        v["showAs"] = serde_json::Value::String("free".into());
    }
    if teams {
        v["isOnlineMeeting"] = serde_json::Value::Bool(true);
        v["onlineMeetingProvider"] = serde_json::Value::String("teamsForBusiness".into());
    }
    v
}

// ---------------------------------------------------------------- Google Calendar (D-165)

/// An RFC 3339 time (`2026-12-03T10:00:00+01:00`, `…Z`, with or without seconds' fractions) in
/// Unix seconds.
pub fn rfc3339(s: &str) -> Option<i64> {
    let day = crate::work::parse_iso(s.get(0..10)?)?;
    if s.as_bytes()
        .get(10)
        .is_none_or(|c| *c != b'T' && *c != b't')
    {
        return None;
    }
    let h: i64 = s.get(11..13)?.parse().ok()?;
    let m: i64 = s.get(14..16)?.parse().ok()?;
    let mut rest = s.get(16..)?;
    let mut sec = 0;
    if let Some(r) = rest.strip_prefix(':') {
        sec = r.get(0..2)?.parse().ok()?;
        rest = &r[2..];
        if let Some(r) = rest.strip_prefix('.') {
            rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
        }
    }
    let offset = match rest {
        "Z" | "z" | "" => 0,
        o => {
            let sign = match o.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let oh: i64 = o.get(1..3)?.parse().ok()?;
            let om: i64 = o.get(4..6).or(o.get(3..5))?.parse().ok()?;
            sign * (oh * 3600 + om * 60)
        }
    };
    Some(day * 86_400 + h * 3600 + m * 60 + sec - offset)
}

/// One event of Google's `events.list` (`singleEvents=true`) in this computer's time; `None` for
/// a cancelled one.
pub fn from_google(v: &serde_json::Value, local: ToLocal) -> Option<Instance> {
    if v["status"].as_str() == Some("cancelled") {
        return None;
    }
    let id = v["id"].as_str()?.to_owned();
    let (day, start, end_day, end) = match (v["start"]["date"].as_str(), v["end"]["date"].as_str())
    {
        // All day: its dates, the end one excluded.
        (Some(a), b) => {
            let d0 = crate::work::parse_iso(a)?;
            let d1 = b
                .and_then(crate::work::parse_iso)
                .map_or(d0, |d| (d - 1).max(d0));
            (d0, None, d1, None)
        }
        (None, _) => {
            let a = rfc3339(v["start"]["dateTime"].as_str()?)?;
            let b = v["end"]["dateTime"]
                .as_str()
                .and_then(rfc3339)
                .unwrap_or(a + 3600);
            let (d0, m0) = local(a);
            let (mut d1, mut m1) = local(b);
            if m1 == 0 && d1 > d0 {
                d1 -= 1;
                m1 = 1439;
            }
            (d0, Some(m0), d1, Some(m1))
        }
    };
    let notes = v["description"].as_str().unwrap_or_default().to_owned();
    let place = v["location"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned);
    let join = v["hangoutLink"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            v["conferenceData"]["entryPoints"]
                .as_array()?
                .iter()
                .find(|p| p["entryPointType"] == "video")?["uri"]
                .as_str()
                .map(str::to_owned)
        })
        .or_else(|| meeting_link(&notes))
        .or_else(|| place.as_deref().and_then(meeting_link));
    let organizer_me = v["organizer"]["self"].as_bool() == Some(true);
    let organizer = v["organizer"]["displayName"]
        .as_str()
        .or(v["organizer"]["email"].as_str())
        .map(str::to_owned);
    let mine = v["attendees"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["self"].as_bool() == Some(true)));
    let answer = if organizer_me {
        Some("organizer".to_owned())
    } else {
        mine.and_then(|m| m["responseStatus"].as_str())
            .map(|r| match r {
                "needsAction" => "none".to_owned(),
                o => o.to_owned(),
            })
    };
    let tx = tx_of_google_id(&id);
    Some(Instance {
        id,
        title: v["summary"].as_str().unwrap_or_default().to_owned(),
        notes,
        place,
        organizer,
        join,
        web: v["htmlLink"].as_str().map(str::to_owned),
        day,
        end_day,
        start,
        end,
        change: v["etag"].as_str().unwrap_or_default().to_owned(),
        answer,
        private: matches!(v["visibility"].as_str(), Some("private" | "confidential")),
        tx,
        series: v["recurringEventId"].as_str().map(str::to_owned),
    })
}

/// 21/12/2026: the id Cleis gives an event or a task's copy it makes in Google Calendar, from
/// its `transactionId` (`cleis-event-<uuid>`, `cleis-task-<uuid>`): Google makes it once
/// (409 "duplicate" the second time) and another computer knows it for Cleis's.
pub fn google_id(tx: &str) -> Option<String> {
    let (tag, id) = if let Some(x) = tx.strip_prefix("cleis-task-") {
        ("t", x)
    } else {
        ("e", tx.strip_prefix("cleis-event-")?)
    };
    let u = uuid::Uuid::parse_str(id).ok()?;
    Some(format!("cleis{tag}{}", u.simple()))
}

/// The `transactionId` a Google event made by Cleis stands for (an instance of a series
/// included: `<id>_<date>`).
pub fn tx_of_google_id(id: &str) -> Option<String> {
    let base = id.split('_').next()?;
    let rest = base.strip_prefix("cleis")?;
    let (tag, hex) = rest.split_at_checked(1)?;
    let u = uuid::Uuid::parse_str(hex).ok()?;
    match tag {
        "t" => Some(format!("cleis-task-{u}")),
        "e" => Some(format!("cleis-event-{u}")),
        _ => None,
    }
}

/// An event written for Google (a new one, or the fields changed of one): times in UTC; `meet`:
/// a Google Meet made with it (sent with `conferenceDataVersion=1`).
pub fn to_google(e: &crate::work::Event, to_utc: ToUtc, meet: bool) -> serde_json::Value {
    let iso = |unix: i64| {
        let d = unix.div_euclid(86_400);
        let s = unix.rem_euclid(86_400);
        format!(
            "{}T{:02}:{:02}:00Z",
            crate::work::iso(d),
            s / 3600,
            (s / 60) % 60
        )
    };
    let (start, end) = match (e.start, e.end) {
        (Some(a), b) => {
            let b = b.unwrap_or(a.saturating_add(60).min(1439));
            (
                serde_json::json!({ "dateTime": iso(to_utc(e.day, a)) }),
                serde_json::json!({ "dateTime": iso(to_utc(e.end_day.max(e.day), b)) }),
            )
        }
        (None, _) => (
            serde_json::json!({ "date": crate::work::iso(e.day) }),
            serde_json::json!({ "date": crate::work::iso(e.end_day.max(e.day) + 1) }),
        ),
    };
    let mut v = serde_json::json!({
        "summary": e.title,
        "description": e.notes,
        "start": start,
        "end": end,
        "visibility": if e.private { "private" } else { "default" },
        "reminders": match e.reminder {
            Some(m) => serde_json::json!({
                "useDefault": false,
                "overrides": [{ "method": "popup", "minutes": m }],
            }),
            None => serde_json::json!({ "useDefault": true }),
        },
    });
    if let Some(p) = e
        .outside
        .as_ref()
        .and_then(|o| o.place.clone())
        .or_else(|| (!e.place.is_empty()).then(|| e.place.clone()))
    {
        v["location"] = serde_json::Value::String(p);
    }
    if e.free {
        v["transparency"] = serde_json::Value::String("transparent".into());
    }
    if meet {
        v["conferenceData"] = serde_json::json!({
            "createRequest": {
                "requestId": e.id.to_string(),
                "conferenceSolutionKey": { "type": "hangoutsMeet" },
            }
        });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paris: UTC+1 in winter, UTC+2 in summer (as a Windows computer in France).
    fn paris(unix: i64) -> (i64, u16) {
        let (y, _, _) = crate::work::ymd(unix.div_euclid(86_400));
        // Last Sunday of March / October at 01:00 UTC.
        let last_sunday = |m: u32| {
            let last = crate::work::days(y, m, crate::work::month_len(y, m));
            last - (crate::work::weekday(last) as i64 + 1) % 7
        };
        let on = last_sunday(3) * 86_400 + 3600;
        let off = last_sunday(10) * 86_400 + 3600;
        let off_min = if unix >= on && unix < off { 120 } else { 60 };
        let t = unix + off_min * 60;
        (t.div_euclid(86_400), (t.rem_euclid(86_400) / 60) as u16)
    }

    const OUTLOOK: &str = "BEGIN:VCALENDAR\r\nMETHOD:PUBLISH\r\nPRODID:Microsoft Exchange Server 2010\r\nVERSION:2.0\r\nX-WR-CALNAME:Calendar\r\nBEGIN:VTIMEZONE\r\nTZID:Romance Standard Time\r\nBEGIN:STANDARD\r\nDTSTART:16010101T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10\r\nEND:STANDARD\r\nBEGIN:DAYLIGHT\r\nDTSTART:16010101T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:040000008200E00074C5B7101A82E00800000000\r\nSUMMARY:Weekly review\r\nDTSTART;TZID=Romance Standard Time:20261102T093000\r\nDTEND;TZID=Romance Standard Time:20261102T103000\r\nRRULE:FREQ=WEEKLY;UNTIL=20261231T083000Z;INTERVAL=1;BYDAY=MO;WKST=MO\r\nEXDATE;TZID=Romance Standard Time:20261116T093000\r\nDESCRIPTION:Join: https://teams.microsoft.com/l/meetup-join/19%3ameeting_x\r\n  rest of the line\r\nLOCATION:Studio\\, room 2\r\nORGANIZER;CN=Camille Martin:mailto:camille@example-studio.com\r\nSEQUENCE:2\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:040000008200E00074C5B7101A82E00800000000\r\nRECURRENCE-ID;TZID=Romance Standard Time:20261123T093000\r\nSUMMARY:Weekly review (moved)\r\nDTSTART;TZID=Romance Standard Time:20261124T140000\r\nDTEND;TZID=Romance Standard Time:20261124T150000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:holiday-1\r\nSUMMARY:Bank holiday\r\nDTSTART;VALUE=DATE:20261225\r\nDTEND;VALUE=DATE:20261226\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:summer\r\nSUMMARY:Summer call\r\nDTSTART:20260715T070000Z\r\nDURATION:PT45M\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    /// D-313: each repeat of Cleis as an account takes it: the rule falls on the days Cleis
    /// shows, over three years (short months, 29 February).
    #[test]
    fn repeats_as_series() {
        use crate::work::{Event, Repeat, days, occurs};
        let to = days(2030, 3, 31);
        for first in [
            days(2027, 1, 31),
            days(2027, 1, 30),
            days(2027, 1, 29),
            days(2027, 1, 15),
            days(2028, 2, 29),
            days(2027, 5, 7),
        ] {
            for r in Repeat::ALL.into_iter().filter(|r| *r != Repeat::Never) {
                let e = Event {
                    day: first,
                    end_day: first,
                    start: Some(570),
                    end: Some(630),
                    repeat: r,
                    ..Default::default()
                };
                let d0 = series_start(&e);
                let rule = Rule::parse(&rule_of(r, d0)).unwrap();
                let want: Vec<i64> = (first..=to).filter(|d| occurs(first, r, *d)).collect();
                assert_eq!(
                    rule.expand(d0, d0, to),
                    want,
                    "{r:?} {}",
                    crate::work::iso(first)
                );
            }
        }
        // A Saturday, every weekday: from the Monday.
        let mut e = Event {
            day: days(2026, 12, 26),
            end_day: days(2026, 12, 26),
            start: Some(570),
            end: Some(630),
            repeat: Repeat::Weekdays,
            ..Default::default()
        };
        let g = graph_series(&e, "Europe/Paris");
        assert_eq!(g["start"]["dateTime"], "2026-12-28T09:30:00");
        assert_eq!(g["start"]["timeZone"], "Europe/Paris");
        assert_eq!(g["recurrence"]["range"]["startDate"], "2026-12-28");
        assert_eq!(g["recurrence"]["pattern"]["daysOfWeek"][4], "friday");
        e.repeat = Repeat::Monthly;
        e.day = days(2027, 1, 31);
        e.end_day = e.day + 1;
        (e.start, e.end) = (None, None);
        let g = graph_series(&e, "Europe/Paris");
        assert_eq!(g["recurrence"]["pattern"]["dayOfMonth"], 31);
        assert_eq!(g["end"]["dateTime"], "2027-02-02T00:00:00");
        let g = google_series(&e, "Europe/Paris");
        assert_eq!(g["start"], serde_json::json!({ "date": "2027-01-31" }));
        assert_eq!(g["end"], serde_json::json!({ "date": "2027-02-02" }));
        assert_eq!(
            g["recurrence"][0],
            "RRULE:FREQ=MONTHLY;BYMONTHDAY=28,29,30,31;BYSETPOS=-1"
        );
        e.repeat = Repeat::Never;
        assert!(graph_series(&e, "UTC")["recurrence"].is_null());
        assert_eq!(
            google_series(&e, "UTC")["recurrence"],
            serde_json::json!([])
        );
    }

    #[test]
    fn reads_outlook_publish() {
        let from = crate::work::days(2026, 1, 1);
        let to = crate::work::days(2026, 12, 31);
        let all = read(OUTLOOK, from, to, &paris).unwrap();
        let reviews: Vec<&Instance> = all
            .iter()
            .filter(|i| i.title.starts_with("Weekly"))
            .collect();
        // Nov 2, 9, (16 excluded), 23 moved to 24, 30; Dec 7, 14, 21, 28.
        let days: Vec<(u32, u32)> = reviews
            .iter()
            .map(|i| {
                let (_, m, d) = crate::work::ymd(i.day);
                (m, d)
            })
            .collect();
        assert_eq!(
            days,
            vec![
                (11, 2),
                (11, 9),
                (11, 24),
                (11, 30),
                (12, 7),
                (12, 14),
                (12, 21),
                (12, 28)
            ]
        );
        // 09:30 Paris stays 09:30 here; the moved one is at 14:00.
        assert_eq!(reviews[0].start, Some(9 * 60 + 30));
        assert_eq!(reviews[0].end, Some(10 * 60 + 30));
        assert_eq!(reviews[2].start, Some(14 * 60));
        assert_eq!(reviews[2].title, "Weekly review (moved)");
        assert!(
            reviews[0]
                .join
                .as_deref()
                .unwrap()
                .starts_with("https://teams.microsoft.com/l/meetup-join/")
        );
        assert_eq!(reviews[0].place.as_deref(), Some("Studio, room 2"));
        assert_eq!(reviews[0].organizer.as_deref(), Some("Camille Martin"));
        assert_ne!(reviews[0].id, reviews[1].id);
        // A whole day; a UTC time in summer (07:00Z = 09:00 Paris), 45 minutes.
        let h = all.iter().find(|i| i.title == "Bank holiday").unwrap();
        assert_eq!((h.start, h.day, h.end_day), (None, h.day, h.day));
        let s = all.iter().find(|i| i.title == "Summer call").unwrap();
        assert_eq!((s.start, s.end), (Some(9 * 60), Some(9 * 60 + 45)));
        assert_eq!(calendar_name(OUTLOOK).as_deref(), Some("Calendar"));
    }

    #[test]
    fn zone_changes_in_summer() {
        // The same 09:30 Paris on a summer Monday: still 09:30 for a computer in Paris.
        let text = OUTLOOK
            .replace("20261102T093000", "20260706T093000")
            .replace("20261102T103000", "20260706T103000");
        let from = crate::work::days(2026, 7, 6);
        let all = read(&text, from, from, &paris).unwrap();
        let r = all.iter().find(|i| i.title == "Weekly review").unwrap();
        assert_eq!(r.start, Some(9 * 60 + 30));
    }

    #[test]
    fn monthly_rules() {
        let first = crate::work::days(2026, 1, 30);
        // Second Tuesday, the last Friday, the 31st (skipped in short months).
        let r = Rule::parse("FREQ=MONTHLY;BYDAY=2TU;COUNT=3").unwrap();
        let ds: Vec<_> = r
            .expand(crate::work::days(2026, 1, 13), first - 30, first + 400)
            .into_iter()
            .map(crate::work::ymd)
            .collect();
        assert_eq!(ds, vec![(2026, 1, 13), (2026, 2, 10), (2026, 3, 10)]);
        let r = Rule::parse("FREQ=MONTHLY;BYDAY=FR;BYSETPOS=-1;COUNT=2").unwrap();
        let ds: Vec<_> = r
            .expand(first, first, first + 400)
            .into_iter()
            .map(crate::work::ymd)
            .collect();
        assert_eq!(ds, vec![(2026, 1, 30), (2026, 2, 27)]);
        let r = Rule::parse("FREQ=MONTHLY;COUNT=3").unwrap();
        let d31 = crate::work::days(2026, 1, 31);
        let ds: Vec<_> = r
            .expand(d31, d31, d31 + 400)
            .into_iter()
            .map(crate::work::ymd)
            .collect();
        assert_eq!(ds, vec![(2026, 1, 31), (2026, 3, 31), (2026, 5, 31)]);
        let r = Rule::parse("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29").unwrap();
        let d = crate::work::days(2024, 2, 29);
        let ds: Vec<_> = r
            .expand(d, d, crate::work::days(2032, 12, 31))
            .into_iter()
            .map(crate::work::ymd)
            .collect();
        assert_eq!(ds, vec![(2024, 2, 29), (2028, 2, 29), (2032, 2, 29)]);
    }

    #[test]
    fn writes_and_reads_back() {
        let to_utc = |d: i64, m: u16| d * 86_400 + i64::from(m) * 60 - 3600;
        let local = |u: i64| {
            let t = u + 3600;
            (t.div_euclid(86_400), (t.rem_euclid(86_400) / 60) as u16)
        };
        let day = crate::work::days(2026, 12, 1);
        let long = "A long note, with commas; semicolons \\ and a line\nbreak ".repeat(4);
        let text = write(
            "Camille · Cleis",
            &[
                Out {
                    uid: "a@cleis".into(),
                    title: "Shoot, day 1".into(),
                    notes: long.clone(),
                    day,
                    end_day: day,
                    start: Some(9 * 60),
                    end: Some(17 * 60 + 30),
                    rule: rule_of(crate::work::Repeat::Weekly, day),
                    ..Default::default()
                },
                Out {
                    uid: "b@cleis".into(),
                    title: "Off".into(),
                    day,
                    end_day: day + 2,
                    busy_only: true,
                    ..Default::default()
                },
            ],
            &to_utc,
            0,
        );
        assert!(text.lines().all(|l| l.len() <= 76));
        assert!(text.contains("\r\n"));
        let back = read(&text, day, day + 7, &local).unwrap();
        let a: Vec<&Instance> = back.iter().filter(|i| i.title == "Shoot, day 1").collect();
        assert_eq!(a.len(), 2);
        assert_eq!((a[0].start, a[0].end), (Some(9 * 60), Some(17 * 60 + 30)));
        assert_eq!(a[0].notes, long);
        let b = back.iter().find(|i| i.title == "Busy").unwrap();
        assert_eq!((b.day, b.end_day, b.start), (day, day + 2, None));
    }

    #[test]
    fn links_and_tokens() {
        assert_eq!(
            link_address(" webcal://calendar.example-school.com/term.ics ").unwrap(),
            "https://calendar.example-school.com/term.ics"
        );
        assert!(link_address("http://example-school.com/a.ics").is_err());
        assert!(link_address("calendar.example-school.com").is_err());
        assert_eq!(
            name_from_url("https://calendar.example-school.com/school-holidays.ics"),
            "School holidays"
        );
        assert_eq!(
            name_from_url("https://www.example-club.com/feed/123.ics"),
            "example-club.com"
        );
        let (a, b) = (new_token(), new_token());
        assert_ne!(a, b);
        assert_eq!(a.len(), 26);
        assert_eq!(
            meeting_link("Join (https://teams.microsoft.com/l/meetup-join/abc)."),
            Some("https://teams.microsoft.com/l/meetup-join/abc".into())
        );
        assert_eq!(meeting_link("see https://example-studio.com/x"), None);
    }

    #[test]
    fn graph_events() {
        let local = |u: i64| {
            let t = u + 3600;
            (t.div_euclid(86_400), (t.rem_euclid(86_400) / 60) as u16)
        };
        let v = serde_json::json!({
            "id": "AAMk-1", "changeKey": "ck1", "subject": "Client call", "sensitivity": "private",
            "start": {"dateTime": "2026-12-01T08:00:00.0000000", "timeZone": "UTC"},
            "end": {"dateTime": "2026-12-01T09:00:00.0000000", "timeZone": "UTC"},
            "isAllDay": false, "isOrganizer": false, "type": "singleInstance",
            "bodyPreview": "Agenda", "location": {"displayName": "Teams"},
            "organizer": {"emailAddress": {"name": "Léa Bernard", "address": "lea@example-client.com"}},
            "onlineMeeting": {"joinUrl": "https://teams.microsoft.com/l/meetup-join/xyz"},
            "responseStatus": {"response": "tentativelyAccepted"},
            "webLink": "https://outlook.office365.com/owa/?itemid=1"
        });
        let i = from_graph(&v, &local).unwrap();
        assert_eq!((i.start, i.end), (Some(9 * 60), Some(10 * 60)));
        assert_eq!(i.answer.as_deref(), Some("tentative"));
        assert!(i.private, "private there, private here");
        assert_eq!(
            i.join.as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/xyz")
        );
        let mut master = v.clone();
        master["type"] = "seriesMaster".into();
        assert!(from_graph(&master, &local).is_none());
        let e = crate::work::Event {
            title: "Shoot".into(),
            day: crate::work::days(2026, 12, 2),
            end_day: crate::work::days(2026, 12, 2),
            start: Some(9 * 60),
            end: Some(10 * 60),
            ..Default::default()
        };
        let to_utc = |d: i64, m: u16| d * 86_400 + i64::from(m) * 60 - 3600;
        let g = to_graph(&e, &to_utc, true);
        assert_eq!(g["start"]["dateTime"], "2026-12-02T08:00:00");
        assert_eq!(g["onlineMeetingProvider"], "teamsForBusiness");
    }

    #[test]
    fn google_events() {
        assert_eq!(
            rfc3339("2026-12-01T09:00:00+01:00"),
            rfc3339("2026-12-01T08:00:00Z")
        );
        assert_eq!(
            rfc3339("2026-12-01T08:00:00.123Z"),
            Some(crate::work::days(2026, 12, 1) * 86_400 + 8 * 3600)
        );
        assert_eq!(
            rfc3339("2026-12-01T03:30:00-04:30"),
            rfc3339("2026-12-01T08:00:00Z")
        );
        let local = |u: i64| {
            let t = u + 3600;
            (t.div_euclid(86_400), (t.rem_euclid(86_400) / 60) as u16)
        };
        let v = serde_json::json!({
            "id": "g1", "etag": "\"3\"", "status": "confirmed", "summary": "Client call", "visibility": "private",
            "start": {"dateTime": "2026-12-01T09:00:00+01:00", "timeZone": "Europe/Paris"},
            "end": {"dateTime": "2026-12-01T10:00:00+01:00"},
            "description": "Agenda", "htmlLink": "https://calendar.google.com/event?eid=1",
            "hangoutLink": "https://meet.google.com/abc-defg-hij",
            "organizer": {"email": "lea@example-client.com", "displayName": "Léa Bernard"},
            "attendees": [
                {"email": "lea@example-client.com", "organizer": true, "responseStatus": "accepted"},
                {"email": "camille@example-studio.com", "self": true, "responseStatus": "tentative"}
            ]
        });
        let i = from_google(&v, &local).unwrap();
        assert_eq!((i.start, i.end), (Some(9 * 60), Some(10 * 60)));
        assert_eq!(i.answer.as_deref(), Some("tentative"));
        assert!(i.private);
        assert_eq!(
            i.join.as_deref(),
            Some("https://meet.google.com/abc-defg-hij")
        );
        assert_eq!(i.organizer.as_deref(), Some("Léa Bernard"));
        let all_day = serde_json::json!({
            "id": "g2", "summary": "Holidays",
            "start": {"date": "2026-12-21"}, "end": {"date": "2026-12-24"},
            "organizer": {"email": "me@example-studio.com", "self": true}
        });
        let i = from_google(&all_day, &local).unwrap();
        assert_eq!(i.day, crate::work::days(2026, 12, 21));
        assert_eq!(i.end_day, crate::work::days(2026, 12, 23));
        assert_eq!(i.start, None);
        assert_eq!(i.answer.as_deref(), Some("organizer"));
        let mut gone = v.clone();
        gone["status"] = "cancelled".into();
        assert!(from_google(&gone, &local).is_none());
        let e = crate::work::Event {
            title: "Shoot".into(),
            day: crate::work::days(2026, 12, 2),
            end_day: crate::work::days(2026, 12, 2),
            start: Some(9 * 60),
            end: Some(10 * 60),
            ..Default::default()
        };
        let to_utc = |d: i64, m: u16| d * 86_400 + i64::from(m) * 60 - 3600;
        let g = to_google(&e, &to_utc, true);
        assert_eq!(g["start"]["dateTime"], "2026-12-02T08:00:00Z");
        assert_eq!(
            g["conferenceData"]["createRequest"]["conferenceSolutionKey"]["type"],
            "hangoutsMeet"
        );
        let mut whole = e.clone();
        whole.start = None;
        whole.end = None;
        let g = to_google(&whole, &to_utc, false);
        assert_eq!(g["end"]["date"], "2026-12-03");
        assert!(g.get("conferenceData").is_none());
    }
}

#[cfg(test)]
mod google_id_tests {
    use super::*;

    #[test]
    fn google_ids_of_cleis_copies() {
        let u = uuid::Uuid::parse_str("01a26046-f1fc-7161-937a-5f2d158db445").unwrap();
        let task = format!("cleis-task-{u}");
        let event = format!("cleis-event-{u}");
        let gt = google_id(&task).unwrap();
        assert_eq!(gt, "cleist01a26046f1fc7161937a5f2d158db445");
        // Google's rule: base32hex (0-9, a-v), 5 to 1024 characters.
        assert!(
            gt.chars()
                .all(|c| c.is_ascii_digit() || ('a'..='v').contains(&c))
        );
        assert_eq!(tx_of_google_id(&gt).as_deref(), Some(task.as_str()));
        let ge = google_id(&event).unwrap();
        assert_eq!(
            tx_of_google_id(&format!("{ge}_20261221T090000Z")),
            Some(event)
        );
        assert_eq!(tx_of_google_id("abc123"), None);
        assert_eq!(google_id("other"), None);
    }

    /// Audit of 22/12/2026: a meeting moved in Cleis keeps its text, its Teams block, its
    /// reminder; a note typed keeps the block.
    #[test]
    fn only_what_changed_is_sent() {
        // UTC+1.
        let local = &|u: i64| {
            let t = u + 3600;
            (t.div_euclid(86_400), (t.rem_euclid(86_400) / 60) as u16)
        };
        let utc = &|d: i64, m: u16| d * 86_400 + i64::from(m) * 60 - 3600;
        let html = "<html><body><div>Agenda</div><div>________________________________</div>\
                    <div>Join: https://teams.microsoft.com/l/meetup-join/x</div></body></html>";
        let now = serde_json::json!({
            "id": "1", "subject": "Review", "isOrganizer": true, "isOnlineMeeting": true,
            "bodyPreview": "Agenda", "body": { "contentType": "html", "content": html },
            "start": { "dateTime": "2026-12-22T09:00:00", "timeZone": "UTC" },
            "end": { "dateTime": "2026-12-22T10:00:00", "timeZone": "UTC" },
            "location": { "displayName": "Studio" }, "sensitivity": "normal",
            "isReminderOn": true, "reminderMinutesBeforeStart": 15,
        });
        let i = from_graph(&now, local).unwrap();
        let mut e = crate::work::Event {
            title: i.title.clone(),
            notes: i.notes.clone(),
            day: i.day,
            end_day: i.end_day,
            start: i.start,
            end: i.end,
            outside: Some(crate::outside::OutsideRef {
                place: i.place.clone(),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(graph_change(&now, &e, local, utc), serde_json::json!({}));
        e.start = Some(14 * 60);
        e.end = Some(15 * 60);
        let v = graph_change(&now, &e, local, utc);
        let mut keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["end", "isAllDay", "start"]);
        e.notes = "Agenda <new>".into();
        let v = graph_change(&now, &e, local, utc);
        let body = v["body"]["content"].as_str().unwrap();
        assert!(body.starts_with("<div>Agenda &lt;new&gt;</div>"), "{body}");
        assert!(body.contains("meetup-join/x"));
        assert_eq!(body.matches("Agenda").count(), 1);

        let now = serde_json::json!({
            "id": "1", "summary": "Review", "description": "Agenda", "location": "Studio",
            "start": { "dateTime": "2026-12-22T10:00:00+01:00" },
            "end": { "dateTime": "2026-12-22T11:00:00+01:00" }, "visibility": "default",
        });
        let mut e2 = e.clone();
        (e2.start, e2.end, e2.notes) = (Some(600), Some(660), "Agenda".into());
        assert_eq!(google_change(&now, &e2, local, utc), serde_json::json!({}));
        e2.title = "Review 2".into();
        e2.outside.as_mut().unwrap().place = None;
        assert_eq!(
            google_change(&now, &e2, local, utc),
            serde_json::json!({ "summary": "Review 2", "location": "" })
        );
    }
}
