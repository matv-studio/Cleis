//! Calendars from outside Cleis (D-163): the Outlook calendars of a Microsoft account, read and
//! written through Microsoft Graph, and calendars published as an `.ics` link, read on a
//! schedule. Their events are kept in the vault as ordinary events carrying an [`OutsideRef`], so
//! the calendar draws them offline; Cleis' own calendar can in turn be published as a link.

use crate::ids::Timestamp;
use crate::work::Colour;
use serde::{Deserialize, Serialize};

/// Where an outside calendar comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "lowercase")]
pub enum Source {
    /// An Outlook calendar (Outlook.com, Microsoft 365: Teams meetings included).
    Outlook {
        /// The account's address, as Microsoft gives it.
        account: String,
        /// Graph's id of the calendar.
        calendar: String,
        /// Graph's `canEdit`: an event of it can be changed from Cleis.
        can_edit: bool,
        /// The account's default calendar (where Teams puts its meetings).
        #[serde(default)]
        default: bool,
        /// A work or school account: Teams meetings can be made from Cleis (Graph ignores
        /// `isOnlineMeeting` for a personal account).
        #[serde(default)]
        work: bool,
    },
    /// A calendar published as a link (`https://`, `webcal://`): read only.
    Link { url: String },
}

/// One outside calendar, as listed in Settings › Calendar and the calendar's sidebar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideCal {
    /// Stable key: `ms:<account>:<calendar id>` or `ics:<random>`; events point to it.
    pub key: String,
    pub source: Source,
    pub name: String,
    pub colour: Colour,
    /// Ticked in the sidebar (drawn in the grid).
    #[serde(default = "yes")]
    pub shown: bool,
    /// Minutes between two readings of a link (Outlook: read by changes, every few minutes).
    #[serde(default = "hourly")]
    pub every: u32,
    /// Last reading that worked, and the last error since (shown in the row's tooltip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn yes() -> bool {
    true
}

fn hourly() -> u32 {
    60
}

impl OutsideCal {
    pub fn is_outlook(&self) -> bool {
        matches!(self.source, Source::Outlook { .. })
    }

    /// An event of this calendar can be changed in Cleis (written back to Outlook).
    pub fn writable(&self) -> bool {
        matches!(self.source, Source::Outlook { can_edit: true, .. })
    }

    pub fn account(&self) -> Option<&str> {
        match &self.source {
            Source::Outlook { account, .. } => Some(account),
            Source::Link { .. } => None,
        }
    }

    /// The host of a link, shown under its name (`calendar.example-school.com`).
    pub fn host(&self) -> Option<String> {
        match &self.source {
            Source::Link { url } => {
                let rest = url.split_once("://").map_or(url.as_str(), |(_, r)| r);
                Some(
                    rest.split(['/', '?', '#'])
                        .next()
                        .unwrap_or(rest)
                        .to_owned(),
                )
            }
            Source::Outlook { .. } => None,
        }
    }
}

/// What an event read from outside keeps of its origin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutsideRef {
    /// The calendar's [`OutsideCal::key`].
    pub calendar: String,
    /// Graph's event id, or the link's `UID` (with `RECURRENCE-ID` for one occurrence).
    pub id: String,
    /// Graph's `changeKey` (sent back with a change: a change made meanwhile in Outlook wins and
    /// is read again), or the link's `SEQUENCE` / `LAST-MODIFIED`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub change: String,
    /// The Teams (or other online meeting) address to join.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    /// The event in Outlook on the web.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web: Option<String>,
    /// Who organizes it, and where it takes place, as Outlook says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub organizer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// My answer to it (`accepted`, `tentative`, `declined`, `none`, `organizer`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// What it showed when last read or sent (title, notes, times): differing, Cleis changed it
    /// and sends it at the next reading.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub seen: String,
    /// A Teams meeting asked when it was made in Cleis (a work or school account).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub teams: bool,
}

/// How much of my calendar a published link shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Details {
    /// "Busy" at the times, nothing else.
    #[default]
    Busy,
    /// Titles and times.
    Titles,
    /// Titles, times, notes and places.
    Everything,
}

/// My calendar published as a link (D-163): served by the organization's server at
/// `/cal/<token>.ics`, read by Outlook, Google Calendar or Apple Calendar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Publish {
    pub on: bool,
    pub details: Details,
    /// The secret part of the link; a new one makes the old link stop working.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub token: String,
    /// Private events left out whatever the details (they always are).
    pub tasks: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_of_a_link() {
        let c = OutsideCal {
            key: "ics:1".into(),
            source: Source::Link {
                url: "webcal://calendar.example-school.com/feeds/term.ics?k=1".into(),
            },
            name: "School".into(),
            colour: Colour::Teal,
            shown: true,
            every: 60,
            read: None,
            error: None,
        };
        assert_eq!(c.host().as_deref(), Some("calendar.example-school.com"));
        assert!(!c.writable());
        let back: OutsideCal = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
