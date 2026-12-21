//! Mockup 97 (21/12/2026): this computer's log, read in Settings › Logs. Every message of the
//! bar at the bottom of the window, and what a sync or the server refused, with its time and
//! details. The same message coming back is one line with its count. Kept 30 days in
//! `logs.json` of this computer's folder, never in the vault file; the demo and the tests keep
//! it in memory only.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How long a line is kept, and how many lines at most.
const KEEP_SECS: i64 = 30 * 86_400;
const MAX_LINES: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
    Info,
    Done,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Error => "Error",
            Level::Warning => "Warning",
            Level::Info => "Info",
            Level::Done => "Done",
        }
    }

    /// The server's word for it (`ServerLogLine::level`).
    pub fn of(word: &str) -> Level {
        match word {
            "error" => Level::Error,
            "warning" => Level::Warning,
            "done" => Level::Done,
            _ => Level::Info,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogLine {
    pub first: i64,
    pub last: i64,
    pub count: u32,
    pub level: Level,
    pub source: String,
    pub message: String,
    #[serde(default)]
    pub detail: String,
    /// The organization it is about (its name), empty for this computer.
    #[serde(default)]
    pub org: String,
    /// Reviewed (Ignore): no longer counted; it comes back if it happens again.
    #[serde(default)]
    pub ignored: bool,
}

impl LogLine {
    /// What makes two messages one line.
    pub fn key(&self) -> String {
        format!("{}\u{1}{}\u{1}{}", self.source, self.org, self.message)
    }
}

#[derive(Default)]
pub struct ClientLog {
    /// Newest first.
    pub lines: Vec<LogLine>,
    path: Option<PathBuf>,
}

impl ClientLog {
    /// The log kept on this computer (`None`: in memory only, the demo and the tests).
    pub fn open(path: Option<PathBuf>) -> ClientLog {
        let lines = path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<Vec<LogLine>>(&b).ok())
            .unwrap_or_default();
        let mut l = ClientLog { lines, path };
        l.tidy(cleis_core::now());
        l
    }

    fn tidy(&mut self, now: i64) {
        self.lines.retain(|l| l.last >= now - KEEP_SECS);
        self.lines.sort_by_key(|a| std::cmp::Reverse(a.last));
        self.lines.truncate(MAX_LINES);
    }

    /// A message: a line, or one more time of the same line.
    pub fn add(&mut self, level: Level, source: &str, message: &str, detail: &str, org: &str) {
        self.add_at(cleis_core::now(), level, source, message, detail, org);
    }

    pub fn add_at(
        &mut self,
        now: i64,
        level: Level,
        source: &str,
        message: &str,
        detail: &str,
        org: &str,
    ) {
        let message = message.trim();
        if message.is_empty() {
            return;
        }
        let found = self
            .lines
            .iter()
            .position(|l| l.source == source && l.org == org && l.message == message);
        match found {
            Some(i) => {
                let mut l = self.lines.remove(i);
                l.count += 1;
                l.last = now;
                l.level = level;
                l.ignored = false;
                if !detail.is_empty() {
                    l.detail = detail.to_owned();
                }
                self.lines.insert(0, l);
            }
            None => self.lines.insert(
                0,
                LogLine {
                    first: now,
                    last: now,
                    count: 1,
                    level,
                    source: source.to_owned(),
                    message: message.to_owned(),
                    detail: detail.to_owned(),
                    org: org.to_owned(),
                    ignored: false,
                },
            ),
        }
        self.tidy(now);
        self.save();
    }

    /// Ignore (mockup 97): reviewed lines no longer count.
    pub fn ignore(&mut self, keys: &[String]) {
        for l in self.lines.iter_mut().filter(|l| keys.contains(&l.key())) {
            l.ignored = true;
        }
        self.save();
    }

    /// Errors of the last 24 hours not reviewed (the badge of Logs).
    pub fn unseen_errors(&self, now: i64) -> usize {
        self.lines
            .iter()
            .filter(|l| l.level == Level::Error && !l.ignored && l.last >= now - 86_400)
            .count()
    }

    /// The line a message of the bar at the bottom of the window became.
    pub fn line_of(&self, message: &str) -> Option<&LogLine> {
        self.lines.iter().find(|l| l.message == message.trim())
    }

    fn save(&self) {
        let Some(p) = &self.path else { return };
        if let Ok(b) = serde_json::to_vec(&self.lines) {
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, p);
            }
        }
    }
}

/// What a message of the bar is, from its words (English or French): its level and source.
pub fn classify(message: &str, tone: Option<bool>) -> (Level, &'static str) {
    let m = message.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| m.contains(x));
    let level = match tone {
        Some(true) => Level::Done,
        Some(false) => Level::Error,
        None if has(&[
            "fail",
            "échou",
            "error",
            "erreur",
            "refus",
            "not taken",
            "non prise",
            "cannot",
            "impossible",
            "not reached",
            "injoignable",
            "denied",
            "not saved",
            "not synced",
            "non enregistr",
            "not deleted",
        ]) =>
        {
            Level::Error
        }
        None if has(&["not ", "pas ", "n'", "no longer", "plus "]) => Level::Warning,
        None => Level::Info,
    };
    let source = if has(&["sync", "synchro"]) {
        "Sync"
    } else if has(&["backup", "backed up", "sauvegard"]) {
        "Backup"
    } else if has(&[
        "outlook",
        "google",
        "microsoft",
        "calendar",
        "calendrier",
        "account",
        "compte",
    ]) {
        "Accounts"
    } else if has(&["update", "version", "mise à jour"]) {
        "Updates"
    } else if has(&["server", "serveur", "organization", "organisation"]) {
        "Organization"
    } else if has(&["contact"]) {
        "Contacts"
    } else if has(&["page", "stack", "file", "fichier"]) {
        "Stack"
    } else {
        "Cleis"
    };
    (level, source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_message_one_line_and_ignore() {
        let mut l = ClientLog::open(None);
        l.add_at(
            100,
            Level::Error,
            "Sync",
            "Not synced",
            "a",
            "Example Studio",
        );
        l.add_at(200, Level::Info, "Backup", "Backed up", "", "");
        l.add_at(
            300,
            Level::Error,
            "Sync",
            "Not synced",
            "b",
            "Example Studio",
        );
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.lines[0].count, 2);
        assert_eq!((l.lines[0].first, l.lines[0].last), (100, 300));
        assert_eq!(l.lines[0].detail, "b");
        assert_eq!(l.unseen_errors(300), 1);
        let k = l.lines[0].key();
        l.ignore(&[k]);
        assert_eq!(l.unseen_errors(300), 0);
        l.add_at(
            400,
            Level::Error,
            "Sync",
            "Not synced",
            "",
            "Example Studio",
        );
        assert_eq!(l.unseen_errors(400), 1, "back when it happens again");
    }

    #[test]
    fn classified_from_its_words() {
        assert_eq!(
            classify("Not synced: example.com not reached", Some(false)),
            (Level::Error, "Sync")
        );
        assert_eq!(
            classify("1 modification non prise par le serveur (boîte mail)", None).0,
            Level::Error
        );
        assert_eq!(classify("Backed up", None), (Level::Info, "Backup"));
    }
}
