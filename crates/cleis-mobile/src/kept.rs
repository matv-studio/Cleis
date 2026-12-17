//! What the phone's screens without the app read (D-295), handed to the Java at each unlock and
//! sync and kept there sealed by the keystore (`Store`): the names of the 2FA favourites for the
//! widget (no key: the code is made after the fingerprint, `native_calls`), the contacts'
//! numbers with their names for the caller names (78l), and the reminders of the coming two
//! weeks (78c). "Forget this phone" erases them (`forgetKept`).

use crate::app::{MobileApp, Session};
use chrono::TimeZone;
use cleis_core::work;
use serde_json::{Map, Value, json};

/// The widget shows four favourites at most.
const CODES: usize = 4;
const DAYS: i64 = 14;

/// The last nine digits of a number (as `CallScreen.digits`): the same number with or without
/// its country code.
pub fn digits(number: &str) -> String {
    let d: String = number.chars().filter(char::is_ascii_digit).collect();
    if d.len() > 9 {
        d[d.len() - 9..].to_owned()
    } else {
        d
    }
}

/// When a reminder rings: the day's local time, minus the reminder.
fn ring_at(day: i64, minute: u16, before: u16) -> Option<i64> {
    let (y, m, d) = work::ymd(day);
    let date = chrono::NaiveDate::from_ymd_opt(i32::try_from(y).ok()?, m, d)?;
    let at = date.and_hms_opt(u32::from(minute / 60), u32::from(minute % 60), 0)?;
    let local = chrono::Local.from_local_datetime(&at).earliest()?;
    Some(local.timestamp_millis() - i64::from(before) * 60_000)
}

fn when_text(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub fn lists(s: &Session, today: i64, now_ms: i64) -> Value {
    let codes: Vec<Value> = s
        .entries
        .iter()
        .filter(|e| e.favorite && e.totp.is_some())
        .take(CODES)
        .map(|e| json!({"id": e.id.to_string(), "name": e.name}))
        .collect();
    let mut calls = Map::new();
    for c in &s.contacts {
        let name = c.display_name();
        let label = if c.company.is_empty() || name == c.company {
            name
        } else {
            format!("{name} · {}", c.company)
        };
        for p in &c.phones {
            let k = digits(&p.value);
            if k.len() >= 6 {
                calls
                    .entry(k)
                    .or_insert_with(|| Value::String(label.clone()));
            }
        }
    }
    let mut reminders = vec![];
    for e in &s.events {
        let (Some(before), Some(start)) = (e.reminder, e.start) else {
            continue;
        };
        for day in today..today + DAYS {
            if work::occurs(e.day, e.repeat, day)
                && let Some(at) = ring_at(day, start, before)
                && at > now_ms
            {
                reminders.push(json!({"at": at, "title": e.title, "when": when_text(start)}));
            }
        }
    }
    for t in &s.tasks {
        let (Some(before), Some(time), Some(first)) = (t.reminder, t.time, t.day) else {
            continue;
        };
        if t.done.is_some() {
            continue;
        }
        for day in today..today + DAYS {
            if work::occurs(first, t.repeat, day)
                && let Some(at) = ring_at(day, time, before)
                && at > now_ms
            {
                reminders.push(json!({"at": at, "title": t.title, "when": when_text(time)}));
            }
        }
    }
    reminders.sort_by_key(|r| r["at"].as_i64().unwrap_or(0));
    json!({"codes": codes, "calls": Value::Object(calls), "reminders": reminders})
}

impl MobileApp {
    /// The lists handed to the Java (nothing happens off Android).
    pub fn keep_lists(&mut self) {
        let java = self.java.clone();
        let Some(s) = self.session() else { return };
        let v = lists(s, crate::calendar::local_today(), cleis_core::now() * 1000);
        let has_reminders = v["reminders"].as_array().is_some_and(|r| !r.is_empty());
        java.call("keep", &[&v.to_string()]);
        // Reminders ring only with the leave to notify (asked once, Android 13 and up).
        if has_reminders
            && !self.phone.asked_notify
            && java
                .call("permission", &["android.permission.POST_NOTIFICATIONS"])
                .as_deref()
                == Some("asked")
        {
            self.phone.asked_notify = true;
            crate::phone::save(&self.path, &self.phone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_keep_the_last_nine() {
        assert_eq!(digits("+33 6 99 00 12 34"), "699001234");
        assert_eq!(digits("06 99 00 12 34"), "699001234");
        assert_eq!(digits("1234"), "1234");
    }

    #[test]
    fn reminder_rings_before_the_start() {
        let day = work::days(2026, 12, 18);
        let at = ring_at(day, 9 * 60, 15).unwrap();
        let local = chrono::Local.timestamp_millis_opt(at).unwrap();
        assert_eq!(local.format("%H:%M").to_string(), "08:45");
    }
}
