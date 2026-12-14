//! Calendars from outside Cleis (D-163, D-165): the calendars of a Microsoft account (Outlook,
//! through Microsoft Graph) or of a Google account (Google Calendar API), read and written, and
//! calendars published as an `.ics` link, read on a schedule. Their events are kept in the vault as ordinary events carrying an [`OutsideRef`], so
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
        /// D-249: another person's calendar shared with the account (Graph's `owner`): never
        /// shared to the organization's members, never shown as the account's. D-258: empty
        /// for a calendar the account added (`canShare` false) whose owner Graph does not
        /// give.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<String>,
    },
    /// A Google calendar (Gmail, Google Workspace: Meet links included).
    Google {
        /// The account's address.
        account: String,
        /// The Calendar API's id of the calendar (`primary` is never kept: its real id is).
        calendar: String,
        /// `accessRole` writer or owner: an event of it can be changed from Cleis.
        can_edit: bool,
        /// The account's primary calendar.
        #[serde(default)]
        default: bool,
        /// D-249: a calendar the account does not own (`accessRole` other than owner):
        /// another person's, or a public one (holidays).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<String>,
    },
    /// A calendar published as a link (`https://`, `webcal://`): read only.
    Link { url: String },
}

/// Whose account a calendar belongs to.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Microsoft,
    Google,
}

impl Provider {
    pub const ALL: [Provider; 2] = [Provider::Microsoft, Provider::Google];

    /// Shown in the interface: "Outlook" (Outlook.com and Microsoft 365) or "Google".
    pub fn label(self) -> &'static str {
        match self {
            Provider::Microsoft => "Outlook",
            Provider::Google => "Google",
        }
    }

    /// The meeting a new event can carry: Teams or Meet.
    pub fn meeting(self) -> &'static str {
        match self {
            Provider::Microsoft => "Teams meeting",
            Provider::Google => "Google Meet",
        }
    }
}

/// One outside calendar, as listed in Settings › Calendar and the calendar's sidebar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideCal {
    /// Stable key: `ms:<account>:<calendar id>` or `ics:<random>`; events point to it.
    pub key: String,
    pub source: Source,
    pub name: String,
    pub colour: Colour,
    /// One's own colour (`#rrggbb`, from the wheel), over `colour`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<String>,
    /// Ticked in the sidebar (drawn in the grid).
    #[serde(default = "yes")]
    pub shown: bool,
    /// Used in Cleis (Settings › Calendar's switch, 07/12/2026): off, it is not listed in the
    /// sidebar nor drawn.
    #[serde(default = "yes")]
    pub used: bool,
    /// Minutes between two readings of a link (Outlook: read by changes, every few minutes).
    #[serde(default = "hourly")]
    pub every: u32,
    /// Last reading that worked, and the last error since (shown in the row's tooltip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Its name in Cleis only (mockup 59i); the account keeps its own (`name`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rename: Option<String>,
    /// A link the organization subscribes everyone to (mockup 59h): its organization's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org: Option<String>,
    /// Mockup 66e: my tasks written there too, as events (off by default).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tasks: bool,
    /// Mockup 69e: the calendar of its account that My calendar is written to ("Read and
    /// write"); one per account at most.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mine: bool,
    /// Mockup 73a: what the organizations' members see of it; `None`: as My calendar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<crate::work::Share>,
    /// Mockup 74a, "Copy into Cleis calendar" (D-250): its events, kept in the vault and so on
    /// every computer of it, stay in My calendar when the account is disconnected.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep: bool,
}

fn yes() -> bool {
    true
}

fn hourly() -> u32 {
    60
}

impl OutsideCal {
    /// The name shown: one's own, else the account's.
    pub fn label(&self) -> &str {
        self.rename
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&self.name)
    }

    pub fn is_outlook(&self) -> bool {
        matches!(self.source, Source::Outlook { .. })
    }

    /// A calendar of an account (Outlook or Google), not a link.
    pub fn is_account(&self) -> bool {
        self.provider().is_some()
    }

    pub fn provider(&self) -> Option<Provider> {
        match &self.source {
            Source::Outlook { .. } => Some(Provider::Microsoft),
            Source::Google { .. } => Some(Provider::Google),
            Source::Link { .. } => None,
        }
    }

    /// An event of this calendar can be changed in Cleis (written back to its account).
    pub fn writable(&self) -> bool {
        matches!(
            self.source,
            Source::Outlook { can_edit: true, .. } | Source::Google { can_edit: true, .. }
        )
    }

    /// The account's default calendar (where new events and meetings go first).
    pub fn is_default(&self) -> bool {
        matches!(
            self.source,
            Source::Outlook { default: true, .. } | Source::Google { default: true, .. }
        )
    }

    /// The calendar's id at its provider.
    pub fn remote_id(&self) -> Option<&str> {
        match &self.source {
            Source::Outlook { calendar, .. } | Source::Google { calendar, .. } => Some(calendar),
            Source::Link { .. } => None,
        }
    }

    /// A meeting (Teams, Meet) can be made with a new event of it: Meet for any Google
    /// calendar one can write to, Teams for a work or school Microsoft account.
    pub fn meetings(&self) -> bool {
        match &self.source {
            Source::Outlook { work, can_edit, .. } => *work && *can_edit,
            Source::Google { can_edit, .. } => *can_edit,
            Source::Link { .. } => false,
        }
    }

    /// D-249: the owner of a calendar shared with the account (another person's), if any.
    pub fn owner(&self) -> Option<&str> {
        match &self.source {
            Source::Outlook { owner, .. } | Source::Google { owner, .. } => owner.as_deref(),
            Source::Link { .. } => None,
        }
    }

    pub fn account(&self) -> Option<&str> {
        match &self.source {
            Source::Outlook { account, .. } | Source::Google { account, .. } => Some(account),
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
            Source::Outlook { .. } | Source::Google { .. } => None,
        }
    }
}

/// What an event read from outside keeps of its origin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutsideRef {
    /// The calendar's [`OutsideCal::key`].
    pub calendar: String,
    /// Graph's or Google's event id, or the link's `UID` (with `RECURRENCE-ID` for one occurrence).
    pub id: String,
    /// Graph's `changeKey`, Google's `etag`, or the link's `SEQUENCE` / `LAST-MODIFIED`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub change: String,
    /// The Teams (or other online meeting) address to join.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    /// The event in Outlook on the web or Google Calendar.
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
    /// A meeting (Teams, Meet) asked when it was made in Cleis.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub teams: bool,
    /// Mockup 73f: an event of a shared mailbox's calendar, its line in the Team view
    /// (`equipe@… · Calendar`), the calendar's colour (`#rrggbb`) and whether Cleis writes back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane_colour: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lane_write: bool,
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
    /// The organization whose server serves the link (its key); empty: the first with a server.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub org: String,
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
            own: None,
            shown: true,
            used: true,
            every: 60,
            read: None,
            error: None,
            rename: None,
            org: None,
            tasks: false,
            mine: false,
            share: None,
            keep: false,
        };
        assert_eq!(c.host().as_deref(), Some("calendar.example-school.com"));
        assert!(!c.writable());
        let back: OutsideCal = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
