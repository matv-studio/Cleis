//! User preferences (screens 06, 15, 16, 19) and organisation policy (screens 08, 18).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

/// Default accent colour (D-178, 01/12/2026): the violet the user gave (D-99), for new vaults.
/// Its filled parts (primary buttons) keep it; lines and accent text are lifted to 3.6:1 on the
/// page (`with_accent`). Before: bronze `#977327` (D-81), kept for vaults that have it.
fn yes() -> bool {
    true
}

pub const DEFAULT_ACCENT: &str = "#494a6a";

/// The default before D-81: a vault that still has it (never chosen, only defaulted) moves to the
/// new one.
pub const OLD_DEFAULT_ACCENT: &str = "#e0a93b";

/// Accent colours offered in Preferences, after "None": muted, as the bronze (D-99, 27/11/2026,
/// the violet given by the user, `#494A6A`; the others at its saturation and lightness).
pub const ACCENTS: [(&str, &str); 6] = [
    ("#494a6a", "Violet"),
    ("#977327", "Bronze"),
    ("#3f5a75", "Blue"),
    ("#48664f", "Green"),
    ("#3f6766", "Teal"),
    ("#7a4646", "Red"),
];

/// The bright colours offered before D-99, and the muted one each became.
pub const OLD_ACCENTS: [(&str, &str); 5] = [
    ("#3b82f6", "#3f5a75"),
    ("#8b5cf6", "#494a6a"),
    ("#10b981", "#48664f"),
    ("#14b8a6", "#3f6766"),
    ("#ef4444", "#7a4646"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccentScope {
    Minimal,
    Standard,
    /// Cleis default (D-48).
    #[default]
    Extended,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tabs {
    /// Calendar and tasks (0.3.0, D-138): after Vault by default.
    pub calendar: bool,
    /// Pages and tables (0.3.0, D-133): after Calendar.
    pub library: bool,
    pub contacts: bool,
    pub health: bool,
    pub activity: bool,
    /// Lot 70 (D-245): off by default; shown to the Billing space's members only.
    pub billing: bool,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            calendar: true,
            library: true,
            contacts: true,
            // Off until asked for (30/11/2026): Settings › Preferences shows it.
            health: false,
            activity: true,
            billing: false,
        }
    }
}

/// Shortcuts shown until changed: All items and Favorites; Renew soon is off (27/11/2026).
pub const DEFAULT_SHORTCUTS: [bool; 3] = [true, true, false];

/// The sidebar's shortcuts (All items, Favorites, Renew soon) of each vault: `"personal"`, an
/// organization's key, or `"all"` (the single Vault tab, or every vault when `same`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarShortcuts {
    /// Vaults in their own tabs: one set for every tab.
    pub same: bool,
    /// The single Vault tab (mockups 37i, 37j, 27/11/2026): each vault has its own shortcuts,
    /// under its name. Off by default: one set at the top, as before.
    pub split: bool,
    pub sets: std::collections::BTreeMap<String, [bool; 3]>,
}

impl SidebarShortcuts {
    /// Whether each vault has its own set, with vaults in their own tabs or not.
    pub fn per_vault(&self, vault_tabs: bool) -> bool {
        if vault_tabs { !self.same } else { self.split }
    }

    /// The key of the set `vault` uses.
    pub fn key_for(&self, vault: &str, vault_tabs: bool) -> String {
        if self.per_vault(vault_tabs) {
            vault.to_owned()
        } else {
            "all".to_owned()
        }
    }

    /// The shortcuts of the set `key` (`DEFAULT_SHORTCUTS` until changed).
    pub fn of(&self, key: &str) -> [bool; 3] {
        self.sets.get(key).copied().unwrap_or(DEFAULT_SHORTCUTS)
    }

    pub fn toggle(&mut self, key: &str, which: usize) {
        let mut v = self.of(key);
        v[which] = !v[which];
        self.sets.insert(key.to_owned(), v);
    }

    /// "Same for every vault" switched, in the mode shown.
    pub fn toggle_same(&mut self, vault_tabs: bool) {
        if vault_tabs {
            self.same = !self.same;
        } else {
            self.split = !self.split;
        }
    }
}

/// Shortcuts inside Cleis (mockup 38, 27/11/2026): `(id, label, default)`. Changed ones are
/// kept in `Preferences::app_keys`; written like the global ones (`Ctrl+Shift+C`, `Ctrl` is ⌘ on
/// macOS), a bare key allowed only for `Del`, `Backspace` and F1-F24.
pub const APP_KEYS: [(&str, &str, &str); 10] = [
    ("lock", "Lock", "Ctrl+L"),
    ("new", "New item", "Ctrl+N"),
    ("search", "Search", "Ctrl+F"),
    ("everywhere", "Search everywhere", "Ctrl+K"),
    // Mockup 83a-A (15/12/2026): Settings left the tabs for a gear at the top right.
    ("settings", "Settings", "Ctrl+,"),
    ("copy_user", "Copy username", "Ctrl+C"),
    ("copy_pass", "Copy password", "Ctrl+Shift+C"),
    ("copy_totp", "Copy 2FA code", "Ctrl+Alt+C"),
    ("duplicate", "Duplicate", "Ctrl+D"),
    ("trash", "Move to trash", "Del"),
];

/// A shortcut written `Ctrl+Alt+Shift+K`, read for comparing: modifiers and the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct KeyCombo<'a> {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Lower case: `k`, `del`, `f5`, `space`.
    pub key: &'a str,
}

/// Reads `Ctrl+Shift+C`; `None` for an empty text.
pub fn parse_keys(s: &str) -> Option<KeyCombo<'_>> {
    let mut c = KeyCombo::default();
    let mut key = None;
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "cmd" | "⌘" => c.ctrl = true,
            "alt" | "option" | "⌥" => c.alt = true,
            "shift" | "⇧" => c.shift = true,
            _ => key = Some(part),
        }
    }
    c.key = key?;
    Some(c)
}

/// Two shortcuts are the same keys, written any way.
pub fn same_keys(a: &str, b: &str) -> bool {
    match (parse_keys(a), parse_keys(b)) {
        (Some(x), Some(y)) => {
            x.ctrl == y.ctrl
                && x.alt == y.alt
                && x.shift == y.shift
                && x.key.eq_ignore_ascii_case(y.key)
        }
        _ => false,
    }
}

/// How the vault list is sorted (26/11/2026); `Manual` follows `Preferences::item_order`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    #[default]
    Name,
    Edited,
    Price,
    Renewal,
    Manual,
}

/// A list sorted by one of its columns, by a click on its heading (03/12/2026); a second click
/// reverses it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnSort {
    /// The column's id (`ColumnId`).
    pub column: String,
    pub desc: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub enabled: bool,
    /// e.g. `"Ctrl+Shift+Space"`; on macOS `Ctrl` reads as `Cmd`.
    pub keys: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FillMethod {
    /// Accessibility interface first, typing as a fallback.
    #[default]
    Automatic,
    Type,
    Paste,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TypingSpeed {
    Slow,
    #[default]
    Normal,
    Fast,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Autofill {
    pub enabled: bool,
    pub quick_access: Shortcut,
    pub fill_best_match: Shortcut,
    pub method: FillMethod,
    pub fill_totp_after: bool,
    pub press_enter: bool,
    pub typing_speed: TypingSpeed,
    pub match_browser_urls: bool,
    pub ask_unlinked: bool,
    /// Mac (03/12/2026): Autofill was turned off by Cleis because Accessibility did not work;
    /// it comes back on by itself once the permission works.
    pub ax_off: bool,
}

impl Default for Autofill {
    fn default() -> Self {
        Self {
            // A Mac fills only once Accessibility is allowed: off until then (28/11/2026).
            enabled: !cfg!(target_os = "macos"),
            quick_access: Shortcut {
                enabled: true,
                keys: "Ctrl+Shift+Space".into(),
            },
            fill_best_match: Shortcut {
                enabled: true,
                keys: "Ctrl+Alt+A".into(),
            },
            method: FillMethod::Automatic,
            fill_totp_after: true,
            press_enter: false,
            typing_speed: TypingSpeed::Normal,
            match_browser_urls: true,
            ask_unlinked: true,
            ax_off: false,
        }
    }
}

/// The person's own profile (D-101).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub email: String,
    /// `data:image/jpeg;base64,…`, 96 px square.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
}

impl Profile {
    /// Initials of the name: "Lea Martin" → "LM"; one word → its first letter.
    pub fn initials(&self) -> String {
        self.name
            .split_whitespace()
            .filter_map(|w| w.chars().next())
            .take(2)
            .flat_map(char::to_uppercase)
            .collect()
    }
}

/// D-259 (mockup 79d): the problems of an item accepted in Health.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthIgnored {
    /// The problems by name (`leaked`, `weak`, `reused`, `old`), or `all`.
    pub kinds: Vec<String>,
    /// The item's `password_changed` when they were ignored.
    pub password_at: i64,
}

impl HealthIgnored {
    /// The problem `kind` of an item whose password dates from `password_at` stays ignored.
    pub fn covers(&self, kind: &str, password_at: i64) -> bool {
        self.password_at == password_at && self.kinds.iter().any(|k| k == kind || k == "all")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// When each setting was last changed here (ms since 1970, by its name), so that two
    /// computers that changed different settings keep both after a sync (07/12/2026; before,
    /// the whole set written last won). Set by the store when it saves; see [`Self::merged`].
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub stamps: std::collections::BTreeMap<String, i64>,
    pub theme: Theme,
    /// `None` = no accent, or a `#rrggbb` colour. Cleis default: bronze `#977327` (D-81).
    pub accent: Option<String>,
    pub accent_scope: AccentScope,
    /// BCP 47 tag: `en`, `fr`.
    pub language: String,
    /// ISO 4217.
    pub currency: String,
    pub tabs: Tabs,
    pub autofill: Autofill,
    /// Clipboard cleared after this many seconds; `None` = never.
    pub clipboard_clear_secs: Option<u32>,
    /// D-177: a copied secret goes away just after its first paste.
    #[serde(default)]
    pub clipboard_after_paste: bool,
    /// D-179: a notification two weeks before a yearly subscription renews.
    #[serde(default = "yes")]
    pub renewal_notice: bool,
    /// 02/12/2026: the calendar's reminders of the day (birthdays, renewals, dated rows) in the
    /// notifications too.
    #[serde(default = "yes")]
    pub reminder_notice: bool,
    pub open_at_login: bool,
    /// Mockup 77c: passwords checked against Have I Been Pwned at each start and each scan;
    /// `None` until the question is answered.
    #[serde(default)]
    pub leak_check: Option<bool>,
    /// View shown after unlocking: `all`, `favorites` or `contacts`.
    pub start_in: String,
    /// Verification code asked when Cleis opens (Security › Opening the app).
    pub open_code: Option<crate::open_code::OpenCode>,
    /// Lock after this many minutes without use; `None` = never (personal vault; an
    /// organisation's policy decides for its members, D-02).
    pub lock_after_mins: Option<u32>,
    /// Mockup 63 (D-201): locking closes only `locked_parts` ("vault", "library", "contacts",
    /// "calendar": the personal ones); the rest of Cleis stays open. False: all of Cleis.
    pub lock_parts: bool,
    pub locked_parts: Vec<String>,
    /// The lock button (and its shortcut) locks all of Cleis even in parts mode.
    pub lock_button_all: bool,
    /// When the master password was last changed (seconds since 1970).
    pub password_changed: Option<i64>,
    /// Contact pairs marked "Not a duplicate" in *Merge & fix*.
    /// Merge & fix › E-mail addresses: the ones ignored (lower case, mockup 59f).
    #[serde(default)]
    pub ignored_emails: std::collections::BTreeSet<String>,
    /// Settings › Members: the columns shown beyond the usual ones (`export`, `last`,
    /// 04/12/2026: hidden until asked for).
    #[serde(default)]
    pub member_columns: std::collections::BTreeSet<String>,
    pub not_duplicates: std::collections::BTreeSet<(crate::ContactId, crate::ContactId)>,
    /// When the organization's backup key was saved to a file (screen 13).
    pub org_backup_key_saved: Option<i64>,
    /// The personal vault in its own tab, beside one tab per organization (D-69).
    pub vault_tabs: bool,
    /// Updates (D-74): pre-releases offered too (every 0.x version is one).
    pub update_prereleases: bool,
    /// The dark version of the logo in the app (26/11/2026: the light one by default, both themes).
    pub dark_logo: bool,
    /// Sidebar shortcuts per vault (26/11/2026).
    pub shortcuts: SidebarShortcuts,
    /// Contacts' shortcuts (27/11/2026): All contacts, Favorites, Birthdays soon, Uncategorized.
    pub contact_shortcuts: [bool; 4],
    /// Tabs whose sidebar is hidden (D-161: "vault", "contacts"; the Library and the Calendar
    /// keep theirs in their own preferences).
    pub hidden_sidebars: std::collections::BTreeSet<String>,
    /// The tabs' order, dragged in the top bar (D-161): their ids (`tab-Calendar`…), the others
    /// in their place; Settings stays last.
    pub tab_order: Vec<String>,
    /// Who you are in Cleis (D-101, mockup 46c): shown at the top right and sent to every
    /// organization (its members list and activity log).
    pub profile: Profile,
    /// Shortcuts inside Cleis changed from `APP_KEYS` (mockup 38); `""`: none.
    pub app_keys: std::collections::BTreeMap<String, String>,
    /// Order of the folders and spaces in the sidebar (dragged); the others follow by name.
    pub space_order: Vec<crate::SpaceId>,
    pub sort_by: SortBy,
    /// The vault list sorted by a column's heading: before `sort_by` (which clears it).
    pub vault_sort: Option<ColumnSort>,
    /// The contacts list sorted by a column's heading; none: by name.
    pub contact_sort: Option<ColumnSort>,
    /// "My order" of the items (dragged).
    pub item_order: Vec<crate::EntryId>,
    /// A line with each folder's name before its items in All items, a vault, All contacts and
    /// My contacts (mockups 48a, 48d; Preferences › Lists, on by default).
    pub folder_lines: bool,
    /// The labels of signing in with another account (D-113); `None`: the presets.
    pub sign_in_labels: Option<Vec<crate::SignIn>>,
    /// The contacts' labels given a colour (mockup 71c): a name of the labels' palette
    /// (`blue`, `orange`…); a label not here takes its colour from its name.
    #[serde(default)]
    pub contact_label_colors: std::collections::BTreeMap<String, String>,
    /// D-259 (mockup 79d): Health's problems accepted, by item id: which ones, and the date of
    /// the password then (a password changed since makes them problems again).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub health_ignored: std::collections::BTreeMap<String, HealthIgnored>,
    /// The list's total cost per month rather than per year (a click on it, 28/11/2026).
    pub total_monthly: bool,
    /// Items of the same name in a folder on one line to unfold (D-123, mockups 53c–53e; on by
    /// default).
    pub group_names: bool,
    /// Ctrl+K opens one search over every tab (mockup 71f, D-239; on by default).
    pub search_all: bool,
    /// Its icon in the top bar, beside the bell (D-239; on by default).
    pub search_icon: bool,
    /// Mockup 78n (validated 15/12/2026): the phone's swipe actions, per tab and side; the same
    /// on the phone and the tablet.
    #[serde(default)]
    pub swipe: SwipePrefs,
    /// Mockup 73b: the hue of the greys (`#rrggbb`); `None`: grey. Each surface keeps its
    /// lightness.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// 18/12/2026 (user's request): the brightness of `background` (the wheel's bar) also
    /// makes the whole background lighter or darker; off for a preset hue and for a colour
    /// chosen before (hue only).
    pub background_shade: bool,
    /// Mockup 73b: a picture under the window, kept in the vault (setting `background_image`);
    /// when it was chosen (it changes the picture read on every computer).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_image: Option<i64>,
    /// Its opacity over the background colour, in percent.
    pub background_opacity: u8,
    /// Mockup 73g: the parts of the window where the picture shows — the frame (title bar,
    /// tabs, edges), the side panels (sidebars, inspectors), the center.
    pub background_frame: bool,
    pub background_side: bool,
    pub background_center: bool,
    /// Mockup 73g: each part where the picture shows keeps its own colour over it at this
    /// opacity, in percent.
    pub background_backing: u8,
    /// The groups left open (`<space>/<folded name>`), kept between sessions.
    pub open_groups: std::collections::BTreeSet<String>,
    /// Sections of the sidebars folded (My vault, an organization, a Library section; D-154).
    #[serde(default)]
    pub folded_sections: std::collections::BTreeSet<String>,
    /// Widths of the side panels dragged by their edge (30/11/2026): `contacts-side`,
    /// `contacts-inspector`, `library-side`, `library-file`.
    #[serde(default)]
    pub panel_widths: std::collections::BTreeMap<String, u16>,
    /// Calendar tab and Settings › Calendar (0.3.0).
    pub calendar: CalendarPrefs,
    /// Library tab (0.3.0, D-151).
    pub library: LibraryPrefs,
}

/// What the Library keeps between sessions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryPrefs {
    /// Pages pinned at the top of the sidebar.
    pub favorites: Vec<String>,
    /// Pages and sections unfolded in the sidebar.
    pub open: std::collections::BTreeSet<String>,
    /// The page last shown.
    pub last: Option<String>,
    /// Sidebar closed (Ctrl+\\).
    pub no_sidebar: bool,
    /// Emoji used lately (the picker's Recent).
    pub recent_emoji: Vec<String>,
    /// Skin tone of the people in the emoji picker (0: none, 1 light … 5 dark).
    pub skin_tone: u8,
    /// The view last shown of each table (`table id` → `view id`).
    pub views: std::collections::BTreeMap<String, String>,
    /// New top folders are Encrypted (Settings › Library files, D-138; Readable by default).
    pub encrypt_new: bool,
    /// The viewer's window resized by its edges (mockup 59k): kept for the next file.
    pub viewer_size: Option<(u32, u32)>,
    /// Long lines wrapped in the code view (mockup 64b).
    pub code_wrap: bool,
    /// How the next file put in a page shows (mockup 64j): "card" (default), "thumb",
    /// "preview": the last one chosen by right-click.
    pub file_show: String,
    /// How the next bookmark shows (mockup 64i): "card" (default), "text", "plain".
    pub link_show: String,
    /// The strip of files under the viewer hidden (07/12/2026; shown by default).
    pub no_strip: bool,
    /// Mockup 76a: the page menu reduced (a row of icons, option B); extended by default.
    pub menu_compact: bool,
}

impl LibraryPrefs {
    /// The protection of what is set nowhere above (D-138).
    pub fn protection_default(&self) -> crate::library::Protection {
        if self.encrypt_new {
            crate::library::Protection::Encrypted
        } else {
            crate::library::Protection::Readable
        }
    }
}

/// Mockup 84g: a Cleis calendar after the first (its events carry `Event::cal`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleisCal {
    pub id: String,
    pub name: String,
    pub colour: crate::work::Colour,
}

/// What the calendar shows (Settings › Calendar, the Calendar tab's sidebar).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarPrefs {
    /// Saturday and Sunday in the week and month grids (the switch above them).
    pub weekends: bool,
    /// `week`, `month` or `day`.
    pub span: String,
    /// `grid`, `team` or `tasks` (My Tasks), kept between tabs and sessions.
    pub view: String,
    /// The span of My Tasks (`day`, `week` or `month`), its own: the grid keeps `span`.
    pub tasks_span: String,
    /// My Tasks' side window open (29/11/2026: from the sidebar, no longer a view).
    pub tasks_panel: bool,
    /// Colleagues listed under People (D-131), and those of them unticked (listed, not shown).
    pub people: Vec<crate::MemberId>,
    pub hidden: std::collections::BTreeSet<crate::MemberId>,
    /// Groups listed under People, and those ticked (all their members shown).
    pub groups: Vec<crate::GroupId>,
    pub groups_on: std::collections::BTreeSet<crate::GroupId>,
    /// The organizations' Team calendars shown (D-131).
    pub team: bool,
    /// What the organizations' members see of my calendar.
    pub share: crate::work::Share,
    /// Notifications read up to this time; those dismissed or put off one by one.
    pub seen: i64,
    pub dismissed: std::collections::BTreeSet<String>,
    pub snoozed: std::collections::BTreeMap<String, i64>,
    /// From Cleis (D-133): dates the app already knows, drawn as thin lines in the grid.
    pub renewals: bool,
    pub birthdays: bool,
    /// Layers From Cleis turned off in Settings › Calendar (`renewals`, `birthdays`,
    /// `table:<id>`): not listed in the sidebar, not drawn (30/11/2026).
    pub off: std::collections::BTreeSet<String>,
    /// The Library's tables with dates ticked in the sidebar (`table:<id>`).
    pub tables: std::collections::BTreeSet<String>,
    /// The sidebar and the right panel shown.
    pub sidebar: bool,
    pub panel: bool,
    /// Week and Day with their hours (mockup 66b: the filter's Display hours; off by
    /// default, 07/12/2026).
    pub hours: bool,
    /// The tasks hidden from the days (the filter's Tasks unticked, 07/12/2026).
    pub no_tasks: bool,
    /// Mockup 84c: Split view, each person's (`person`) or each group's (`group`) calendar in
    /// a pane of its own, side by side; empty: one calendar.
    pub split: String,
    /// Mockup 84c: the hours' scale of 0.5.0 (30 by default then; no longer read).
    pub scale: u16,
    /// The hours' scale in minutes (15, 30 or 60; 0: 60), 60 by default (16/12/2026, 17:01);
    /// no longer read since mockup 95 (60 minutes always).
    pub time_scale: u16,
    /// Mockup 95: the hours taken by the cards shown fill the height (off: the 24 hours scroll).
    pub fit_hours: bool,
    /// Mockup 86: the order of the sidebar's categories (`cal`, `people`, `subs`), dragged by
    /// their heading; empty: that order.
    pub side_order: Vec<String>,
    /// Mockup 84g: the Cleis calendars after the first (kept in the vault, like an account's),
    /// the first one's name (empty: "Cleis calendar"), those unticked (`""`: the first), and
    /// whether My calendar's and Team planning's transfer is done (My calendar) or which
    /// organizations' events I made were moved.
    pub cleis: Vec<CleisCal>,
    pub cleis_name: String,
    pub cleis_off: std::collections::BTreeSet<String>,
    pub moved: bool,
    pub team_moved: std::collections::BTreeSet<String>,
    /// The events hidden from the days (the filter's Events unticked, 07/12/2026).
    #[serde(default)]
    pub no_events: bool,
    /// No local calendar (mockup 66a): My calendar not made yet, or deleted.
    pub no_local: bool,
    /// Outlook calendars and `.ics` links shown with mine (D-163).
    pub outside: Vec<crate::outside::OutsideCal>,
    /// Where a new event goes: `None` my calendar, `Some(key)` an Outlook calendar.
    pub new_in: Option<String>,
    /// My calendar published as a link (D-163).
    pub publish: crate::outside::Publish,
    /// What was made last, `event` or `task` (03/12/2026): a double click on a day makes it
    /// again.
    pub last_new: String,
    /// Where a new event or task was written last (mockup 59c): `None` my calendar,
    /// `Some(key)` an organization's calendar.
    pub new_org: Option<String>,
    /// The colour last chosen in the Event / Task form, given to the next new one (10/12/2026).
    pub last_colour: crate::work::Colour,
    /// 15/12/2026 (request of 17:12): the accounts connected before were turned to "Read and
    /// write" (My calendar copied to them, tasks written) once; set when done.
    #[serde(default)]
    pub write_on: bool,
}

impl Default for CalendarPrefs {
    fn default() -> Self {
        Self {
            weekends: false,
            span: "week".into(),
            view: "grid".into(),
            tasks_span: "day".into(),
            tasks_panel: false,
            people: Vec::new(),
            hidden: Default::default(),
            groups: Vec::new(),
            groups_on: Default::default(),
            team: true,
            share: Default::default(),
            seen: 0,
            dismissed: Default::default(),
            snoozed: Default::default(),
            renewals: true,
            birthdays: false,
            off: Default::default(),
            tables: Default::default(),
            sidebar: true,
            panel: true,
            hours: false,
            no_tasks: false,
            split: String::new(),
            scale: 30,
            time_scale: 60,
            fit_hours: false,
            side_order: Vec::new(),
            cleis: Vec::new(),
            cleis_name: String::new(),
            cleis_off: Default::default(),
            moved: false,
            team_moved: Default::default(),
            no_events: false,
            no_local: false,
            outside: Vec::new(),
            new_in: None,
            publish: Default::default(),
            last_new: "event".into(),
            new_org: None,
            last_colour: Default::default(),
            write_on: false,
        }
    }
}

impl Preferences {
    /// `self` saved over `before`: the settings that differ get `now` as their stamp, the others
    /// keep theirs.
    pub fn stamp_from(&mut self, before: &Preferences, now: i64) {
        let (a, b) = (fields(before), fields(self));
        let mut stamps = before.stamps.clone();
        for (k, v) in &b {
            if a.get(k).map(|x| stamp_view(k, x)) != Some(stamp_view(k, v)) {
                stamps.insert(k.clone(), now);
            }
        }
        // 21/12/2026: each account calendar's settings dated one by one (the Tasks switch came
        // back off when another computer changed anything else in the list, its whole list
        // winning).
        let (old, new) = (outside_of(&a), outside_of(&b));
        // A copy dated before 21/12/2026: what did not change keeps the list's date.
        let fine = before.has_outside_stamps();
        let base = before.stamp_of(OUTSIDE);
        for (key, cal) in &new {
            let was = old.iter().find(|(k, _)| k == key).map(|(_, c)| c);
            let names: std::collections::BTreeSet<&String> = cal
                .keys()
                .chain(was.into_iter().flat_map(|c| c.keys()))
                .collect();
            for f in names {
                if OUTSIDE_LOCAL.contains(&f.as_str()) {
                    continue;
                }
                let k = format!("{OUTSIDE}/{key}/{f}");
                if was.and_then(|c| c.get(f)) != cal.get(f) {
                    stamps.insert(k, now);
                } else if !fine && was.is_some() {
                    stamps.entry(k).or_insert(base);
                }
            }
        }
        for (key, _) in &old {
            if !new.iter().any(|(k, _)| k == key) {
                stamps.insert(format!("{OUTSIDE}/{key}/-"), now);
            }
        }
        self.stamps = stamps;
    }

    /// When a setting of an account calendar was last changed: its own stamp, else that of
    /// the list (stamps written before 21/12/2026).
    fn outside_stamp(&self, key: &str, field: &str) -> i64 {
        match self.stamps.get(&format!("{OUTSIDE}/{key}/{field}")) {
            Some(t) => *t,
            // Never set since the calendar was dated one setting at a time.
            None if self.has_outside_stamps() => i64::MIN,
            None => self.stamp_of(OUTSIDE),
        }
    }

    fn has_outside_stamps(&self) -> bool {
        let p = format!("{OUTSIDE}/");
        self.stamps.keys().any(|k| k.starts_with(&p))
    }

    /// When an account calendar was taken away here (`i64::MIN`: never, as far as these
    /// stamps say; a copy without any calendar stamp dates it by its list).
    fn outside_gone(&self, key: &str) -> i64 {
        match self.stamps.get(&format!("{OUTSIDE}/{key}/-")) {
            Some(t) => *t,
            None if self
                .stamps
                .keys()
                .any(|k| k.starts_with(&format!("{OUTSIDE}/"))) =>
            {
                i64::MIN
            }
            None => self.stamp_of(OUTSIDE),
        }
    }

    /// When a setting was last changed: its own stamp, or that of the group it belongs to
    /// (stamps written before 10/12/2026 dated a whole group such as `calendar`).
    fn stamp_of(&self, k: &str) -> i64 {
        self.stamps
            .get(k)
            .or_else(|| k.split_once('.').and_then(|(g, _)| self.stamps.get(g)))
            .copied()
            .unwrap_or(0)
    }

    /// The settings of two computers put together after a sync: each one from the side that
    /// changed it last (`theirs` on a tie: the copy the sync kept).
    pub fn merged(mine: &Preferences, theirs: &Preferences) -> Preferences {
        let (m, t) = (fields(mine), fields(theirs));
        let mut out = t.clone();
        let mut stamps = theirs.stamps.clone();
        for (k, v) in m {
            let sm = mine.stamp_of(&k);
            let st = theirs.stamp_of(&k);
            if sm > st {
                out.insert(k.clone(), v);
                stamps.insert(k, sm);
            }
        }
        // 21/12/2026: the account calendars merged one by one, setting by setting.
        out.insert(OUTSIDE.into(), merged_outside(mine, theirs));
        for (k, t) in &mine.stamps {
            if k.starts_with(&format!("{OUTSIDE}/")) {
                let e = stamps.entry(k.clone()).or_insert(*t);
                *e = (*e).max(*t);
            }
        }
        let mut p: Preferences = serde_json::from_value(serde_json::Value::Object(nest(out)))
            .unwrap_or_else(|_| theirs.clone());
        p.stamps = stamps;
        p
    }
}

/// A tab's swipe actions (mockup 78n): those uncovered by a swipe left (shown on the right),
/// then right, each three at most, by key (`password`, `code`, `call`…), the first done by a
/// full swipe. Keys stay in English; the phone shows their names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SwipeSides {
    pub left: Vec<String>,
    pub right: Vec<String>,
}

impl SwipeSides {
    fn of(left: &[&str], right: &[&str]) -> Self {
        Self {
            left: left.iter().map(|s| (*s).to_owned()).collect(),
            right: right.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

/// Mockup 78n: the swipe actions of the phone's tabs; a full swipe does the first action, a
/// light vibration marks the threshold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwipePrefs {
    pub vault: SwipeSides,
    pub contacts: SwipeSides,
    pub tasks: SwipeSides,
    pub library: SwipeSides,
    pub full: bool,
    pub vibrate: bool,
}

/// The most actions on one side of a row (mockup 78n).
pub const SWIPE_MAX: usize = 3;

impl Default for SwipePrefs {
    /// 78n: Vault ← password, 2FA code · → favorite; Contacts ← call, message · → favorite;
    /// My tasks ← tomorrow, a date · → done; Library ← favorite · → trash.
    fn default() -> Self {
        Self {
            vault: SwipeSides::of(&["password", "code"], &["favorite"]),
            contacts: SwipeSides::of(&["call", "message"], &["favorite"]),
            tasks: SwipeSides::of(&["tomorrow", "date"], &["done"]),
            library: SwipeSides::of(&["favorite"], &["trash"]),
            full: true,
            vibrate: true,
        }
    }
}

impl SwipePrefs {
    /// A tab's sides by its key (`vault`, `contacts`, `tasks`, `library`).
    pub fn tab(&self, tab: &str) -> &SwipeSides {
        match tab {
            "contacts" => &self.contacts,
            "tasks" => &self.tasks,
            "library" => &self.library,
            _ => &self.vault,
        }
    }

    pub fn tab_mut(&mut self, tab: &str) -> &mut SwipeSides {
        match tab {
            "contacts" => &mut self.contacts,
            "tasks" => &mut self.tasks,
            "library" => &mut self.library,
            _ => &mut self.vault,
        }
    }
}

/// Groups of settings merged one setting at a time (10/12/2026: the Calendar's view changed on
/// one computer took back the accounts or the sharing chosen on another, the whole group being
/// dated at once): `calendar.share`, `calendar.outside`…
const GROUPS: &[&str] = &[
    "calendar",
    "library",
    "autofill",
    "tabs",
    "profile",
    // 10/12/2026: a label's colour chosen on one computer no longer takes back another's.
    "contact_label_colors",
    // D-259: an item's problems ignored on one computer, another's on another.
    "health_ignored",
    // Mockup 78n: one tab's swipe actions changed on the phone keep another tab's from the
    // tablet.
    "swipe",
];

/// What dates a setting when it changes (17/12/2026): when an account's calendar was last
/// read, and its error, are this computer's own news, not a choice. Rewritten at every read
/// (every few minutes), they dated the whole list of calendars, so the computer that read last
/// took back the others' choices (an account's Tasks switched on elsewhere came back off).
const OUTSIDE: &str = "calendar.outside";
/// What each computer writes of an account calendar for itself (when read, the error).
const OUTSIDE_LOCAL: &[&str] = &["read", "error"];

/// The account calendars of a set of settings (`fields`), each by its key.
fn outside_of(
    f: &serde_json::Map<String, serde_json::Value>,
) -> Vec<(String, serde_json::Map<String, serde_json::Value>)> {
    match f.get(OUTSIDE) {
        Some(serde_json::Value::Array(list)) => list
            .iter()
            .filter_map(|c| match c {
                serde_json::Value::Object(o) => {
                    Some((o.get("key")?.as_str()?.to_owned(), o.clone()))
                }
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

/// Both lists of account calendars: a calendar on both sides takes each setting from the side
/// that changed it last (`theirs` on a tie), its read time and error from this computer; a
/// calendar on one side only stays unless the other took it away after its last change.
fn merged_outside(mine: &Preferences, theirs: &Preferences) -> serde_json::Value {
    let (m, t) = (outside_of(&fields(mine)), outside_of(&fields(theirs)));
    let last = |p: &Preferences, key: &str, c: &serde_json::Map<String, serde_json::Value>| {
        c.keys()
            .map(|f| p.outside_stamp(key, f))
            .max()
            .unwrap_or(i64::MIN)
    };
    let mut out = vec![];
    for (key, tc) in &t {
        match m.iter().find(|(k, _)| k == key) {
            Some((_, mc)) => {
                let mut c = tc.clone();
                let names: std::collections::BTreeSet<&String> =
                    mc.keys().chain(tc.keys()).collect();
                for f in names {
                    let take = if OUTSIDE_LOCAL.contains(&f.as_str()) {
                        true
                    } else {
                        mine.outside_stamp(key, f) > theirs.outside_stamp(key, f)
                    };
                    if take {
                        match mc.get(f) {
                            Some(v) => c.insert(f.clone(), v.clone()),
                            // Left out when false or empty: mine is the default.
                            None => c.remove(f),
                        };
                    }
                }
                out.push(serde_json::Value::Object(c));
            }
            None => {
                if last(theirs, key, tc) > mine.outside_gone(key) {
                    out.push(serde_json::Value::Object(tc.clone()));
                }
            }
        }
    }
    for (key, mc) in &m {
        if !t.iter().any(|(k, _)| k == key) && last(mine, key, mc) > theirs.outside_gone(key) {
            out.push(serde_json::Value::Object(mc.clone()));
        }
    }
    serde_json::Value::Array(out)
}

fn stamp_view(k: &str, v: &serde_json::Value) -> serde_json::Value {
    let mut v = v.clone();
    if k == "calendar.outside"
        && let serde_json::Value::Array(list) = &mut v
    {
        for c in list {
            if let serde_json::Value::Object(o) = c {
                o.remove("read");
                o.remove("error");
            }
        }
    }
    v
}

/// The settings by name, as saved (stamps left out); those of a group as `group.name`.
fn fields(p: &Preferences) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::to_value(p) {
        Ok(serde_json::Value::Object(mut m)) => {
            m.remove("stamps");
            for g in GROUPS {
                if let Some(serde_json::Value::Object(inner)) = m.remove(*g) {
                    for (k, v) in inner {
                        m.insert(format!("{g}.{k}"), v);
                    }
                }
            }
            m
        }
        _ => Default::default(),
    }
}

/// `fields` put back together.
fn nest(
    flat: serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    for (k, v) in flat {
        match k.split_once('.').filter(|(g, _)| GROUPS.contains(g)) {
            Some((g, name)) => {
                let entry = out
                    .entry(g.to_owned())
                    .or_insert_with(|| serde_json::Value::Object(Default::default()));
                if let serde_json::Value::Object(o) = entry {
                    o.insert(name.to_owned(), v);
                }
            }
            None => {
                out.insert(k, v);
            }
        }
    }
    out
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            stamps: Default::default(),
            theme: Theme::Dark,
            accent: Some(DEFAULT_ACCENT.into()),
            accent_scope: AccentScope::Extended,
            language: "en".into(),
            currency: "EUR".into(),
            tabs: Tabs::default(),
            autofill: Autofill::default(),
            clipboard_clear_secs: Some(30),
            // 07/12/2026: on by default (copying cleared after 30 s too).
            clipboard_after_paste: true,
            renewal_notice: true,
            reminder_notice: true,
            open_at_login: true,
            leak_check: None,
            not_duplicates: Default::default(),
            member_columns: Default::default(),
            ignored_emails: Default::default(),
            // The vault tab as it opens (shown as My vault in Start in, 07/12/2026).
            start_in: "all".into(),
            open_code: None,
            lock_after_mins: None,
            // 07/12/2026 (user's request): Tabs (some parts) by default.
            lock_parts: true,
            locked_parts: vec!["vault".into(), "library".into()],
            lock_button_all: false,
            password_changed: None,
            org_backup_key_saved: None,
            vault_tabs: false,
            update_prereleases: true,
            dark_logo: false,
            shortcuts: SidebarShortcuts::default(),
            contact_shortcuts: [true; 4],
            hidden_sidebars: Default::default(),
            tab_order: vec![],
            profile: Profile::default(),
            app_keys: Default::default(),
            space_order: Vec::new(),
            sort_by: SortBy::Name,
            vault_sort: None,
            contact_sort: None,
            item_order: Vec::new(),
            folder_lines: true,
            sign_in_labels: None,
            contact_label_colors: Default::default(),
            health_ignored: Default::default(),
            total_monthly: false,
            group_names: true,
            search_all: true,
            search_icon: true,
            swipe: SwipePrefs::default(),
            background: None,
            background_shade: false,
            background_image: None,
            background_opacity: 100,
            background_frame: true,
            background_side: true,
            background_center: false,
            background_backing: 85,
            open_groups: Default::default(),
            folded_sections: Default::default(),
            panel_widths: Default::default(),
            calendar: Default::default(),
            library: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LogDetail {
    AdminActions,
    Changes,
    #[default]
    Everything,
}

/// Organisation policy, set by administrators. A personal vault has none (no log, D-38).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub require_verification_code: bool,
    pub remember_device_days: u32,
    /// `None` = never lock on inactivity (default, D-02).
    pub lock_after_minutes: Option<u32>,
    pub offline_days: u32,
    pub min_password_length: usize,
    pub password_max_age_days: u32,
    pub record_activity: bool,
    pub log_detail: LogDetail,
    pub log_keep_days: u32,
    pub allow_fill_fields: bool,
    pub allow_type_keys: bool,
    pub allow_browser_extension: bool,
    pub allow_read_browser_urls: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            require_verification_code: true,
            remember_device_days: 30,
            lock_after_minutes: None,
            offline_days: 14,
            min_password_length: 12,
            password_max_age_days: 365,
            record_activity: true,
            log_detail: LogDetail::Everything,
            log_keep_days: 365,
            allow_fill_fields: true,
            allow_type_keys: true,
            // Paused (D-38).
            allow_browser_extension: false,
            allow_read_browser_urls: true,
        }
    }
}

impl Preferences {
    /// The keys of the shortcut `id` of `APP_KEYS` (its default until changed).
    pub fn app_key(&self, id: &str) -> String {
        self.app_keys.get(id).cloned().unwrap_or_else(|| {
            APP_KEYS
                .iter()
                .find(|(k, _, _)| *k == id)
                .map(|(_, _, d)| (*d).to_owned())
                .unwrap_or_default()
        })
    }

    /// Every shortcut's id and keys, in Cleis and system-wide (autofill), for finding clashes.
    pub fn all_keys(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = APP_KEYS
            .iter()
            .map(|(id, _, _)| ((*id).to_owned(), self.app_key(id)))
            .collect();
        if self.autofill.quick_access.enabled {
            v.push(("qa".into(), self.autofill.quick_access.keys.clone()));
        }
        if self.autofill.fill_best_match.enabled {
            v.push(("best".into(), self.autofill.fill_best_match.keys.clone()));
        }
        v
    }

    /// The other shortcut using the same keys as `id`, if any.
    pub fn clash(&self, id: &str) -> Option<String> {
        let all = self.all_keys();
        let mine = all.iter().find(|(k, _)| k == id)?.1.clone();
        if mine.is_empty() {
            return None;
        }
        all.into_iter()
            .find(|(k, keys)| k != id && same_keys(keys, &mine))
            .map(|(k, _)| k)
    }

    /// Brings preferences saved by an older Cleis up to date (D-81: the old default accent;
    /// D-99: a bright colour of the former list becomes its muted one).
    pub fn upgraded(mut self) -> Self {
        if self.accent.as_deref() == Some(OLD_DEFAULT_ACCENT) {
            self.accent = Some(DEFAULT_ACCENT.into());
        }
        if let Some(a) = &self.accent
            && let Some((_, new)) = OLD_ACCENTS
                .iter()
                .find(|(old, _)| old.eq_ignore_ascii_case(a))
        {
            self.accent = Some((*new).into());
        }
        self
    }

    /// What the user actually gets once the organisation policy is applied.
    pub fn effective_autofill(&self, policy: Option<&Policy>) -> Autofill {
        let mut a = self.autofill.clone();
        if let Some(p) = policy {
            a.match_browser_urls &= p.allow_read_browser_urls;
            if !p.allow_fill_fields && a.method == FillMethod::Automatic {
                a.method = FillMethod::Type;
            }
            if !p.allow_type_keys && !p.allow_fill_fields {
                a.method = FillMethod::Paste;
            }
        }
        if !a.enabled {
            a.quick_access.enabled = false;
            a.fill_best_match.enabled = false;
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bright_accents_become_muted() {
        // D-99: a colour of the former list moves to its muted one; one of the user's own stays.
        let p = Preferences {
            accent: Some("#8B5CF6".into()),
            ..Default::default()
        };
        assert_eq!(p.upgraded().accent.as_deref(), Some("#494a6a"));
        let own = Preferences {
            accent: Some("#e06b9a".into()),
            ..Default::default()
        };
        assert_eq!(own.upgraded().accent.as_deref(), Some("#e06b9a"));
    }

    /// 07/12/2026: one computer changes the theme, the other the start tab; both stay.
    #[test]
    fn settings_of_two_computers_merge() {
        let base = Preferences::default();
        let mut a = base.clone();
        a.lock_after_mins = Some(3);
        a.stamp_from(&base, 100);
        let mut b = base.clone();
        b.start_in = "calendar".into();
        b.stamp_from(&base, 200);
        // The sync kept b (written last); a's change comes back.
        let m = Preferences::merged(&a, &b);
        assert_eq!(m.lock_after_mins, Some(3));
        assert_eq!(m.start_in, "calendar");
        // A setting changed on both: the later wins.
        let mut c = m.clone();
        c.start_in = "library".into();
        c.stamp_from(&m, 300);
        assert_eq!(Preferences::merged(&m, &c).start_in, "library");
        assert_eq!(Preferences::merged(&c, &m).start_in, "library");
    }

    /// 10/12/2026: inside the Calendar's settings too, each computer keeps what it changed
    /// (the view switched on one, an account's sharing on the other); old whole-group stamps
    /// still count.
    #[test]
    fn calendar_settings_of_two_computers_merge() {
        let mut base = Preferences::default();
        base.stamps.insert("calendar".into(), 50);
        let mut a = base.clone();
        a.calendar.share = crate::work::Share::Busy;
        a.stamp_from(&base, 100);
        let mut b = base.clone();
        b.calendar.span = "month".into();
        b.stamp_from(&base, 200);
        let m = Preferences::merged(&a, &b);
        assert_eq!(m.calendar.share, crate::work::Share::Busy);
        assert_eq!(m.calendar.span, "month");
        let m2 = Preferences::merged(&b, &a);
        assert_eq!(m2.calendar.share, crate::work::Share::Busy);
        assert_eq!(m2.calendar.span, "month");
        // A computer with only the old stamp of the whole group gives way to a newer setting.
        let mut old = base.clone();
        old.calendar.span = "day".into();
        assert_eq!(Preferences::merged(&old, &b).calendar.span, "month");
    }

    /// 17/12/2026: one computer turns an account's Tasks on; another only reads the account
    /// afterwards (when, error): the Tasks choice stays on both.
    #[test]
    fn a_calendar_read_elsewhere_keeps_the_tasks_choice() {
        let mut base = Preferences::default();
        let cal: crate::outside::OutsideCal = serde_json::from_value(serde_json::json!({
            "key": "outlook:a@example-studio.com:1",
            "source": {"from": "link", "url": "https://example-studio.com/a.ics"},
            "name": "Calendar",
            "colour": "blue",
            "shown": true,
            "used": true,
            "every": 5
        }))
        .unwrap();
        base.calendar.outside = vec![cal];
        base.stamps.insert("calendar.outside".into(), 50);
        let mut a = base.clone();
        a.calendar.outside[0].tasks = true;
        a.stamp_from(&base, 100);
        let mut b = base.clone();
        b.calendar.outside[0].read = Some(crate::now());
        b.calendar.outside[0].error = Some("timeout".into());
        b.stamp_from(&base, 200);
        assert_eq!(b.stamp_of("calendar.outside"), 50, "a read dates nothing");
        for m in [Preferences::merged(&a, &b), Preferences::merged(&b, &a)] {
            assert!(m.calendar.outside[0].tasks);
        }
        let mut c = b.clone();
        c.calendar.outside[0].mine = true;
        c.stamp_from(&b, 300);
        assert_eq!(
            c.stamp_of("calendar.outside"),
            300,
            "a choice dates the list"
        );
    }

    /// 21/12/2026 (Tasks back off after a restart): one computer turns Tasks on, another later
    /// changes something else of the same calendar (its colour, shown): both kept, whatever
    /// the order; a calendar added on one side and one taken away on the other follow.
    #[test]
    fn account_calendars_merge_setting_by_setting() {
        let cal = |key: &str| -> crate::outside::OutsideCal {
            serde_json::from_value(serde_json::json!({
                "key": key,
                "source": {"from": "link", "url": "https://example-studio.com/a.ics"},
                "name": "Calendar",
                "colour": "blue",
                "used": true,
                "every": 5
            }))
            .unwrap()
        };
        let mut base = Preferences::default();
        base.calendar.outside = vec![cal("ms:a:1"), cal("ms:a:2")];
        base.stamps.insert("calendar.outside".into(), 50);
        let mut a = base.clone();
        a.calendar.outside[0].tasks = true;
        a.calendar.outside[0].mine = true;
        a.calendar.outside.push(cal("ms:a:3"));
        a.stamp_from(&base, 100);
        let mut b = base.clone();
        b.calendar.outside[0].shown = true;
        b.calendar.outside[0].name = "Calendrier".into();
        b.calendar.outside.remove(1);
        b.stamp_from(&base, 200);
        for m in [Preferences::merged(&a, &b), Preferences::merged(&b, &a)] {
            let keys: Vec<_> = m.calendar.outside.iter().map(|c| c.key.as_str()).collect();
            assert_eq!(keys.len(), 2, "{keys:?}");
            assert!(keys.contains(&"ms:a:1") && keys.contains(&"ms:a:3"));
            let c = m
                .calendar
                .outside
                .iter()
                .find(|c| c.key == "ms:a:1")
                .unwrap();
            assert!(c.tasks && c.mine, "Tasks kept");
            assert!(c.shown && c.name == "Calendrier", "the other's change kept");
        }
        // Tasks turned off later on the second computer: off everywhere.
        let mut m = Preferences::merged(&b, &a);
        let before = m.clone();
        m.calendar.outside.iter_mut().for_each(|c| c.tasks = false);
        m.stamp_from(&before, 300);
        let back = Preferences::merged(&a, &m);
        assert!(back.calendar.outside.iter().all(|c| !c.tasks));
    }

    /// Mockup 78n: the Vault's swipe actions changed on the phone, the Contacts' on the tablet:
    /// both kept; an older vault without them reads the defaults.
    #[test]
    fn swipe_actions_of_two_devices_merge() {
        let base = Preferences::default();
        assert_eq!(base.swipe.vault.left, ["password", "code"]);
        let mut a = base.clone();
        a.swipe.vault.left = vec!["username".into(), "password".into()];
        a.stamp_from(&base, 100);
        let mut b = base.clone();
        b.swipe.contacts.right = vec!["mail".into()];
        b.swipe.full = false;
        b.stamp_from(&base, 200);
        for m in [Preferences::merged(&a, &b), Preferences::merged(&b, &a)] {
            assert_eq!(m.swipe.vault.left, ["username", "password"]);
            assert_eq!(m.swipe.contacts.right, ["mail"]);
            assert!(!m.swipe.full);
        }
        let old: Preferences = serde_json::from_str("{}").unwrap();
        assert_eq!(old.swipe, SwipePrefs::default());
    }

    #[test]
    fn defaults_and_policy() {
        let mut p = Preferences::default();
        let pol = Policy {
            allow_fill_fields: false,
            allow_read_browser_urls: false,
            ..Policy::default()
        };
        let a = p.effective_autofill(Some(&pol));
        assert_eq!(a.method, FillMethod::Type);
        assert!(!a.match_browser_urls);
        p.autofill.enabled = false;
        assert!(!p.effective_autofill(None).quick_access.enabled);
        // Old files without new fields still load.
        let old: Preferences = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(old.theme, Theme::Light);
        assert_eq!(old.accent.as_deref(), Some(DEFAULT_ACCENT));
        // D-81: the ochre that was the default becomes the new default; another colour stays.
        let ochre: Preferences = serde_json::from_str(r##"{"accent":"#e0a93b"}"##).unwrap();
        assert_eq!(ochre.upgraded().accent.as_deref(), Some(DEFAULT_ACCENT));
        let pink: Preferences = serde_json::from_str(r##"{"accent":"#e06b9a"}"##).unwrap();
        assert_eq!(pink.upgraded().accent.as_deref(), Some("#e06b9a"));
        assert_eq!(DEFAULT_SHORTCUTS, [true, true, false]);
        // Mockup 38: defaults, a change, a clash found both ways, written any way.
        let mut k = Preferences::default();
        assert_eq!(k.app_key("copy_pass"), "Ctrl+Shift+C");
        assert!(k.clash("lock").is_none());
        k.app_keys.insert("copy_pass".into(), "ctrl+l".into());
        assert_eq!(k.clash("lock").as_deref(), Some("copy_pass"));
        assert_eq!(k.clash("copy_pass").as_deref(), Some("lock"));
        assert!(same_keys("Ctrl+Shift+C", "shift+ctrl+c"));
        assert!(!same_keys("Ctrl+C", "Ctrl+Shift+C"));
        assert_eq!(parse_keys("Del").unwrap().key, "Del");
        assert_eq!(
            SidebarShortcuts::default().of("personal"),
            [true, true, false]
        );
        assert_eq!(Preferences::default().accent_scope, AccentScope::Extended);
        assert_eq!(Preferences::default().theme, Theme::Dark);
        assert!(old.tabs.activity);
    }
}
