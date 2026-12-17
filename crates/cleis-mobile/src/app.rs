//! The phone app (D-282): the vault opened by its password, five tabs at the bottom, the place
//! and the filters in two thin buttons under them (mockup 78f, validated 13/12 21:31), each
//! opening a sheet that rises from the bottom; a list, an item. The same code runs in a desktop
//! window while it is developed and tested, and on a phone through GPUI's platform there.

use crate::i18n::tr;
use crate::theme::*;
use cleis_core::work::{Event, Task};
use cleis_core::{Contact, ContactId, Entry, EntryId, SpaceId};
use cleis_store::{LockedVault, Vault};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AnimationExt, component::Sizable};
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Div, Entity, SharedString, Subscription, TestSupportExt,
    Window, div, px, svg,
};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Vault,
    Contacts,
    Calendar,
    Library,
    More,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Vault,
        Tab::Contacts,
        Tab::Calendar,
        Tab::Library,
        Tab::More,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Vault => "Vault",
            Tab::Contacts => "Contacts",
            Tab::Calendar => "Calendar",
            Tab::Library => "Library",
            Tab::More => "More",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Tab::Vault => "lock",
            Tab::Contacts => "user",
            Tab::Calendar => "calendar",
            Tab::Library => "book",
            Tab::More => "more",
        }
    }
}

/// The sheet risen from the bottom (mockup 78f).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    /// An item's 2FA key read by the camera (78b, D-295).
    ScanTotp,
    Place,
    Filters,
    /// Settings › Swipe actions: an action for a slot of the side shown (`None`: added).
    SwipePick(Option<usize>),
    /// A choice of the event or task form (day, hours, calendar…), or a task's new date.
    Pick(crate::work_form::Pick),
    /// A verification code or the PIN an organization asks (its rank in `Session::orgs`).
    OrgAsk(usize),
    /// The menu of a long press on a row (78g), over a veil.
    Hold(crate::swipe::RowId),
    /// The spaces an item may move to.
    MoveTo(EntryId),
    /// The item form's generator, where the item goes, the fields it may add (78b, 78g).
    Generator,
    Where,
    AddField,
    /// A choice of the phone's own settings (78k).
    Phone(crate::phone::Choose),
    /// The Library's "+" (78i "Insert"); a page with pages under it, to the trash.
    Insert,
    LibTrash(cleis_core::PageId),
    /// A member of an organization (rank, member): remove them (78h).
    Member(usize, cleis_core::MemberId),
    /// An item shared with a member (78h "Share").
    Share(EntryId),
}

/// What the Vault shows, chosen in the filters' sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    pub favorites: bool,
    pub with_2fa: bool,
    /// Most recently changed first, else by name.
    pub recent: bool,
}

impl Filters {
    pub fn count(&self) -> usize {
        usize::from(self.favorites) + usize::from(self.with_2fa)
    }
}

/// What the Contacts show, chosen in their filters' sheet (78c).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ContactFilters {
    pub favorites: bool,
    pub with_phone: bool,
    /// One label (where you stand with them), or none.
    pub label: Option<String>,
}

impl ContactFilters {
    pub fn count(&self) -> usize {
        usize::from(self.favorites)
            + usize::from(self.with_phone)
            + usize::from(self.label.is_some())
    }
}

pub struct Unlock {
    pub password: Entity<InputState>,
    pub error: Option<SharedString>,
    pub busy: bool,
    /// Where the vault just came from (the first launch, 78d).
    pub note: Option<SharedString>,
    /// A vault with no password, its key here: it opens with nothing to type (D-96).
    pub key: bool,
    /// The recovery key typed rather than the password.
    pub recovery: bool,
    /// This phone's PIN asked rather than the password (85a).
    pub pin: bool,
    /// Open with › Fingerprint is on (`<vault>.bio`, D-295), and it was asked already.
    pub bio: bool,
    pub bio_asked: bool,
}

impl Unlock {
    /// The password's box (Enter unlocks), and where the vault came from.
    pub(crate) fn new(
        note: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<MobileApp>,
    ) -> (Self, Subscription) {
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(tr("Password"))
        });
        let sub = cx.subscribe_in(&password, window, |this, _, ev, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.unlock(window, cx);
            }
        });
        (
            Self {
                password,
                error: None,
                busy: false,
                note,
                key: false,
                recovery: false,
                pin: false,
                bio: false,
                bio_asked: false,
            },
            sub,
        )
    }

    /// The PIN asked (or the password again).
    pub fn set_pin(&mut self, pin: bool, window: &mut Window, cx: &mut Context<MobileApp>) {
        self.pin = pin;
        self.recovery = false;
        self.password.update(cx, |i, cx| {
            i.set_value("", window, cx);
            i.set_masked(true, window, cx);
            i.set_placeholder(if pin { tr("PIN") } else { tr("Password") }, window, cx);
        });
    }
}

pub struct Session {
    pub vault: Vault,
    pub entries: Vec<Entry>,
    /// The spaces of the vault (its personal ones; an organization's later), by name.
    pub spaces: Vec<(SpaceId, String)>,
    pub tab: Tab,
    /// `None`: all spaces.
    pub place: Option<SpaceId>,
    pub filters: Filters,
    pub search: Entity<InputState>,
    pub sheet: Option<Sheet>,
    /// The item open over the list.
    pub open: Option<EntryId>,
    pub revealed: bool,
    pub toast: Option<SharedString>,
    pub swipe: Option<crate::swipe::Swipe>,
    /// The vault's preferences (the swipe actions, 78n), synced (D-225).
    pub prefs: cleis_core::settings::Preferences,
    /// The Contacts tab (78c): the vault's contacts, their spaces, place, filters, search and
    /// the contact open.
    pub contacts: Vec<Contact>,
    pub contact_spaces: Vec<(SpaceId, String)>,
    pub contact_place: Option<SpaceId>,
    pub contact_filters: ContactFilters,
    pub contact_search: Entity<InputState>,
    pub contact_open: Option<ContactId>,
    /// A page opened from More (Settings › Swipe actions, 78n).
    pub page: Option<crate::settings::Page>,
    /// The Calendar tab (78c, 78j): the vault's events and tasks, today, what is shown.
    pub events: Vec<Event>,
    pub tasks: Vec<Task>,
    pub today: i64,
    pub cal: crate::calendar::CalUi,
    /// The event or task form, open over the calendar (78c).
    pub form: Option<crate::work_form::WorkForm>,
    /// Where the vault is kept and synced (78d, 78k), a sync under way, a change not sent yet.
    pub kept_at: Option<crate::places::Place>,
    pub syncing: bool,
    pub dirty: bool,
    /// The organizations of the vault (78e, 78h), synced with their servers.
    pub orgs: Vec<crate::org::OrgLink>,
    /// Their calendars: (space, organization's name, this member).
    pub org_cals: Vec<(SpaceId, String, cleis_core::MemberId)>,
    /// Each organization's spaces, with its name (where an item lives, 78a).
    pub space_orgs: Vec<(SpaceId, String)>,
    /// The vault's columns (its own ones are offered by "Add a field", 78g).
    pub columns: Vec<cleis_core::column::ColumnDef>,
    /// The item form, open over the Vault (78b, 78g), and the item's history shown.
    pub edit: Option<crate::edit::ItemForm>,
    pub history: bool,
    /// What is known of leaks, and the Health tile chosen (78d).
    pub leaks: crate::health::Leaks,
    pub health_kind: Option<crate::health::Kind>,
    /// Counts the presses on rows, so a long press is told from a later one (78g).
    pub presses: u32,
    /// The organizations' calendars: answers to invitations, groups, members' published
    /// calendars (78j Team).
    pub replies: Vec<cleis_core::work::Reply>,
    pub groups: Vec<cleis_core::work::Group>,
    pub mirrors: Vec<cleis_core::work::Mirror>,
    /// The Library tab (78d, 78i).
    pub lib: crate::library::LibUi,
    /// Fields changed on two devices (78k), the question open, the values ticked.
    pub conflicts: Vec<crate::conflict::Conflict>,
    pub conflict_open: bool,
    pub conflict_pick: std::collections::BTreeMap<String, bool>,
    /// "Join an organization" from More (78d).
    pub join: Option<crate::join::JoinForm>,
    /// An organization's activity, as last asked (its rank, the events).
    pub activity: Option<(usize, Vec<cleis_core::org::Event>)>,
    /// The member an item is being shared with (their organization's rank, the member).
    pub share_with: Option<(usize, cleis_core::MemberId)>,
}

pub enum Phase {
    /// The first launch: a vault opened from its place (78d).
    Welcome(crate::places::Welcome),
    Unlock(Unlock),
    /// Just added from a computer (85a): how it opens, to choose.
    Added(Box<crate::pairing::Added>),
    Main(Box<Session>),
}

pub struct MobileApp {
    pub path: PathBuf,
    pub phase: Phase,
    pub tokens: Tokens,
    pub(crate) _subs: Vec<Subscription>,
    /// Microsoft's and Google's addresses (a stand-in in the tests).
    pub hosts: cleis_places::cloud::CloudHosts,
    /// The sign-in of the place the vault just came from, kept in it once it is open.
    pub pending_secret: Option<crate::places::Secret>,
    /// This phone's own settings (78k), and since when Cleis has been in the background.
    pub phone: crate::phone::PhoneSettings,
    pub away: Option<std::time::Instant>,
    /// The safe area last drawn (the keyboard changes it).
    pub area: (f32, f32),
    /// The once-a-second ticker runs (started once, kept through locks).
    ticker: bool,
    /// Keeps the keyboard's keys when no field has them: Android's back (escape) goes back.
    pub focus: gpui_kit::FocusHandle,
    /// Where the computers' beacons are listened for (Add this phone, 85a; another in the tests).
    pub pair_port: u16,
    /// A test's camera for "Add this phone" (D-294; the real one on Android).
    pub camera_stand_in: Option<crate::scan::StandIn>,
    /// The cost of this phone's PIN (cheap in the tests).
    pub pin_kdf: seamline_crypto::KdfParams,
    /// The app's Java on Android (D-295; a test's own in the tests).
    pub java: crate::native::JavaRef,
    /// The fingerprint prompt open, and what for.
    pub bio_wait: Option<crate::bio::BioWait>,
    /// What the phone's system says (Security, D-295).
    pub native: crate::phone::NativeState,
    /// The camera, while a screen wants it (D-294, D-295).
    pub scan: Option<Box<crate::scan::Scan>>,
}

impl MobileApp {
    pub fn new(path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let phone = crate::phone::load(&path);
        crate::phone::apply_secure(phone.secure);
        crate::i18n::set_language(&phone.lang);
        // The first launch (78d): no vault yet on this phone.
        let (phase, mut subs) = if path.exists() {
            let (mut u, sub) = Unlock::new(None, window, cx);
            u.key = crate::places::opens_with_key(&path);
            u.set_pin(crate::pairing::pin_path(&path).exists(), window, cx);
            u.bio = crate::bio::is_on(&path);
            (Phase::Unlock(u), vec![sub])
        } else {
            (Phase::Welcome(crate::places::Welcome::default()), vec![])
        };
        // Cleis leaving the screen locks it after the phone's delay (78k); the phone's theme
        // followed when "As the phone" is chosen.
        subs.push(
            cx.observe_window_activation(window, |this, window, cx| this.activation(window, cx)),
        );
        subs.push(cx.observe_window_appearance(window, |this, window, cx| {
            this.apply_look(window, cx);
            cx.notify();
        }));
        let mut me = Self {
            path,
            phase,
            tokens: Tokens::dark(None),
            _subs: subs,
            hosts: cleis_places::cloud::CloudHosts::default(),
            pending_secret: None,
            phone,
            away: None,
            area: (0., 0.),
            ticker: false,
            focus: cx.focus_handle(),
            pair_port: cleis_places::pair::BEACON_PORT,
            camera_stand_in: None,
            pin_kdf: seamline_crypto::KdfParams::default(),
            java: crate::native::platform(),
            bio_wait: None,
            native: Default::default(),
            scan: None,
        };
        me.apply_look(window, cx);
        me
    }

    pub fn session(&mut self) -> Option<&mut Session> {
        match &mut self.phase {
            Phase::Main(s) => Some(s),
            Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => None,
        }
    }

    /// The password tried (Argon2id away from the interface thread).
    pub fn unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Unlock(u) = &mut self.phase else {
            return;
        };
        if u.busy {
            return;
        }
        let pw = u.password.read(cx).value().to_string();
        let (key, recovery, pin) = (u.key, u.recovery, u.pin && !u.key);
        u.busy = true;
        u.error = None;
        let path = self.path.clone();
        cx.notify();
        if pin {
            let java = self.java.clone();
            let task =
                cx.background_spawn(async move { crate::pairing::open_pin(&path, &pw, &*java) });
            cx.spawn_in(window, async move |this, cx| {
                let result = task.await;
                this.update_in(cx, |this, window, cx| this.pin_tried(result, window, cx))
                    .ok();
            })
            .detach();
            return;
        }
        let task = cx.background_spawn(async move {
            if key {
                return crate::places::open_with_key(&path)
                    .map_err(|_| cleis_store::StoreError::WrongPassword);
            }
            let l = LockedVault::open(&path)?;
            if recovery {
                l.unlock_recovery(&pw)
            } else {
                l.unlock(&pw)
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(v) => this.enter(v, window, cx),
                Err(_) => {
                    if let Phase::Unlock(u) = &mut this.phase {
                        u.busy = false;
                        u.error = Some(if u.recovery {
                            tr("Wrong recovery key").into()
                        } else if u.key {
                            tr("This phone's key no longer opens the vault").into()
                        } else {
                            tr("Wrong password").into()
                        });
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The vault opened: its items and spaces read, the Vault tab shown.
    pub fn enter(&mut self, vault: Vault, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries = vault.entries().unwrap_or_default();
        entries.sort_by_key(|e| cleis_core::text::fold(&e.name));
        let all_spaces = vault.spaces().unwrap_or_default();
        let spaces = all_spaces
            .iter()
            .filter(|s| !s.for_contacts && !s.calendar)
            .map(|s| (s.id, s.name.clone()))
            .collect();
        let contact_spaces = all_spaces
            .iter()
            .filter(|s| s.for_contacts)
            .map(|s| (s.id, s.name.clone()))
            .collect();
        let mut contacts = vault.contacts().unwrap_or_default();
        contacts.sort_by_key(|c| cleis_core::text::fold(&c.display_name()));
        let prefs = vault.preferences().unwrap_or_default();
        let events = vault.events().unwrap_or_default();
        let tasks = vault.tasks().unwrap_or_default();
        let today = crate::calendar::local_today();
        let cal = crate::calendar::CalUi::new(today, &prefs);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search")));
        let contact_search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search")));
        let lib_search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search pages")));
        for input in [&search, &contact_search, &lib_search] {
            let sub = cx.subscribe_in(input, window, |_, _, ev, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            });
            self._subs.push(sub);
        }
        self.phase = Phase::Main(Box::new(Session {
            vault,
            entries,
            spaces,
            tab: Tab::Vault,
            place: None,
            filters: Filters::default(),
            search,
            sheet: None,
            open: None,
            revealed: false,
            toast: None,
            swipe: None,
            prefs,
            contacts,
            contact_spaces,
            contact_place: None,
            contact_filters: ContactFilters::default(),
            contact_search,
            contact_open: None,
            page: None,
            events,
            tasks,
            today,
            cal,
            form: None,
            kept_at: None,
            syncing: false,
            dirty: false,
            orgs: vec![],
            org_cals: vec![],
            space_orgs: vec![],
            columns: vec![],
            edit: None,
            history: false,
            leaks: Default::default(),
            health_kind: Default::default(),
            presses: 0,
            replies: vec![],
            groups: vec![],
            mirrors: vec![],
            lib: Default::default(),
            conflicts: vec![],
            conflict_open: false,
            conflict_pick: Default::default(),
            join: None,
            activity: None,
            share_with: None,
        }));
        let device = crate::org::phone_device(&self.path);
        if let Some(s) = self.session() {
            s.lib.search = Some(lib_search);
            reload(s);
            s.conflicts = crate::conflict::conflicts(s, &device);
        }
        self.apply_look(window, cx);
        if self.phone.added.is_none() {
            self.phone.added = Some(cleis_core::now());
            crate::phone::save(&self.path, &self.phone);
        }
        self.load_orgs();
        self.place_opened(cx);
        self.sync_ticker(cx);
        if !self.ticker {
            self.ticker = true;
            self.second_ticker(cx);
        }
        self.check_leaks(cx);
        self.keep_lists();
        cx.notify();
    }

    /// Once a second, the screens that show time moving (an item's 2FA code and its ring), and
    /// the keyboard shown or hidden (the screen kept above it).
    fn second_ticker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this
                    .update(cx, |this, cx| {
                        let area = safe_area();
                        if area != this.area {
                            this.area = area;
                            cx.notify();
                        }
                        let Phase::Main(s) = &this.phase else {
                            return true;
                        };
                        let ticking = s.tab == Tab::Vault
                            && s.edit.is_none()
                            && s.open
                                .and_then(|id| s.entries.iter().find(|e| e.id == id))
                                .is_some_and(|e| e.totp.is_some());
                        if ticking {
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = Self::new(self.path.clone(), window, cx);
        self.phase = me.phase;
        self._subs = me._subs;
        self.tokens = me.tokens;
        cx.notify();
    }

    /// A secret copied, cleared from the clipboard after the phone's delay (78k) if it is still
    /// there.
    pub fn copy(&mut self, text: String, what: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        let clear = self.phone.clear_after.map(Duration::from_secs);
        if let Some(s) = self.session() {
            s.toast = Some(match clear {
                Some(d) => format!(
                    "{what} copied · cleared in {}",
                    crate::phone::clear_text(Some(d.as_secs()))
                )
                .into(),
                None => format!("{what} copied").into(),
            });
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2200))
                .await;
            this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    s.toast = None;
                }
                cx.notify();
            })
            .ok();
            let Some(clear) = clear else { return };
            cx.background_executor()
                .timer(clear.saturating_sub(Duration::from_millis(2200)))
                .await;
            cx.update(|cx| {
                let now = cx.read_from_clipboard().and_then(|c| c.text());
                // Android 10 and later refuse to read the clipboard in the background: the
                // secret is cleared all the same (what cannot be read is taken to be it).
                let unread = cfg!(target_os = "android") && now.is_none();
                if unread || now.as_deref() == Some(&text) {
                    cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                }
            });
        })
        .detach();
    }

    /// A plain value copied (a number, an e-mail): said briefly, left on the clipboard.
    pub fn copy_plain(&mut self, text: String, what: &str, cx: &mut Context<Self>) {
        let what = &*crate::i18n::tr_owned(what);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if let Some(s) = self.session() {
            s.toast = Some(crate::trf!("{} copied", what).into());
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2200))
                .await;
            this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    s.toast = None;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// A short message over the tabs, gone after two seconds.
    pub fn say(&mut self, msg: &str, cx: &mut Context<Self>) {
        let msg = &*crate::i18n::tr_owned(msg);
        if let Some(s) = self.session() {
            s.toast = Some(msg.to_owned().into());
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2200))
                .await;
            this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    s.toast = None;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Back (Android's gesture or button): the sheet open, else the screen over the list, else
    /// the Vault. Whether it went somewhere.
    pub fn go_back(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        match &mut self.phase {
            Phase::Welcome(w) => {
                if w.join.take().is_some() || w.pair.take().is_some() {
                    cx.notify();
                    return true;
                }
                if w.browse.is_some() {
                    self.browse_to(None, cx);
                    return true;
                }
                return false;
            }
            Phase::Unlock(_) | Phase::Added(_) => return false,
            Phase::Main(_) => {}
        }
        let Some(s) = self.session() else {
            return false;
        };
        if s.sheet.take().is_some() {
            cx.notify();
            return true;
        }
        match s.tab {
            Tab::Vault => {
                if s.edit.is_some() {
                    self.close_edit(cx);
                    return true;
                }
                if s.conflict_open {
                    s.conflict_open = false;
                } else if s.history {
                    s.history = false;
                } else if s.open.is_some() {
                    s.open = None;
                } else {
                    return false;
                }
            }
            Tab::Contacts => {
                if s.contact_open.take().is_none() {
                    s.tab = Tab::Vault;
                }
            }
            Tab::Calendar => {
                if s.form.is_some() {
                    self.close_form(cx);
                    return true;
                }
                if s.cal.open.take().is_none() && s.cal.my_tasks.take().is_none() {
                    s.tab = Tab::Vault;
                }
            }
            Tab::Library => {
                if s.lib.editing.is_some() {
                    self.commit_block(cx);
                    return true;
                }
                if s.lib.path.is_empty() {
                    s.tab = Tab::Vault;
                } else {
                    self.lib_back(cx);
                    return true;
                }
            }
            Tab::More => {
                if s.join.take().is_some() {
                } else {
                    match s.page {
                        Some(crate::settings::Page::Admin(i, _)) => {
                            s.page = Some(crate::settings::Page::Org(i))
                        }
                        Some(crate::settings::Page::SwipeTab { .. }) => {
                            s.page = Some(crate::settings::Page::Swipe)
                        }
                        Some(_) => s.page = None,
                        None => s.tab = Tab::Vault,
                    }
                }
            }
        }
        cx.notify();
        true
    }

    pub(crate) fn set(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Session)) {
        if let Some(s) = self.session() {
            f(s);
        }
        cx.notify();
    }
}

/// The vault read again after a sync brought changes from another device.
pub fn reload(s: &mut Session) {
    if let Ok(mut entries) = s.vault.entries() {
        entries.sort_by_key(|e| cleis_core::text::fold(&e.name));
        s.entries = entries;
    }
    if let Ok(mut contacts) = s.vault.contacts() {
        contacts.sort_by_key(|c| cleis_core::text::fold(&c.display_name()));
        s.contacts = contacts;
    }
    if let Ok(events) = s.vault.events() {
        s.events = events;
    }
    if let Ok(tasks) = s.vault.tasks() {
        s.tasks = tasks;
    }
    // D-225: the settings changed here and those changed elsewhere, both kept.
    if let Ok(theirs) = s.vault.preferences() {
        let merged = cleis_core::settings::Preferences::merged(&s.prefs, &theirs);
        if merged != theirs {
            let _ = s.vault.put_preferences(&merged);
        }
        s.prefs = merged;
    }
    // The organizations' calendars, and the spaces never listed (theirs, the admins', Billing,
    // another app's).
    s.org_cals = crate::org::memberships(&s.vault)
        .into_iter()
        .flat_map(|m| {
            let spaces = s.vault.org_spaces(&m.key()).unwrap_or_default();
            spaces
                .into_iter()
                .map(move |(id, _)| (id, m.name.clone(), m.member))
        })
        .collect();
    s.space_orgs = crate::org::memberships(&s.vault)
        .into_iter()
        .flat_map(|m| {
            let spaces = s.vault.org_spaces(&m.key()).unwrap_or_default();
            spaces.into_iter().map(move |(id, _)| (id, m.name.clone()))
        })
        .collect();
    if let Ok(cols) = s.vault.vault_columns() {
        s.columns = cols;
    }
    crate::library::load(s);
    s.replies = s.vault.replies().unwrap_or_default();
    s.groups = s.vault.groups().unwrap_or_default();
    s.mirrors = s.vault.mirrors().unwrap_or_default();
    if let Ok(all) = s.vault.spaces() {
        let cals: Vec<SpaceId> = all.iter().filter(|x| x.calendar).map(|x| x.id).collect();
        s.org_cals.retain(|(id, _, _)| cals.contains(id));
        s.spaces = all
            .iter()
            .filter(|x| !x.for_contacts && !x.calendar && !x.admin && !x.billing && x.app.is_none())
            .map(|x| (x.id, x.name.clone()))
            .collect();
        s.contact_spaces = all
            .iter()
            .filter(|x| x.for_contacts && !x.admin && x.app.is_none())
            .map(|x| (x.id, x.name.clone()))
            .collect();
    }
}

/// The items shown: the place, the filters, the search.
pub fn shown(s: &Session, query: &str) -> Vec<Entry> {
    let q = cleis_core::text::fold(query.trim());
    let mut v: Vec<Entry> = s
        .entries
        .iter()
        .filter(|e| s.place.is_none_or(|p| e.space == p))
        .filter(|e| !s.filters.favorites || e.favorite)
        .filter(|e| !s.filters.with_2fa || e.totp.is_some())
        .filter(|e| {
            q.is_empty()
                || cleis_core::text::fold(&e.name).contains(&q)
                || cleis_core::text::fold(&e.username).contains(&q)
                || e.urls
                    .iter()
                    .any(|u| cleis_core::text::fold(u).contains(&q))
        })
        .cloned()
        .collect();
    if s.filters.recent {
        v.sort_by_key(|e| std::cmp::Reverse(e.updated));
    }
    v
}

pub(crate) fn icon(name: &str, size: f32, color: gpui_kit::Hsla) -> impl IntoElement {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// What the system bars and the cutout cover (top, bottom), in logical pixels: the screens keep
/// out of it. Nothing on the desktop window.
pub fn safe_area() -> (f32, f32) {
    #[cfg(target_os = "android")]
    {
        // The keyboard shown: the screen stays above it (its bar and the field written).
        let (top, bottom, _, _) = cleis_android::android::jni_entry::safe_area();
        let keyboard = cleis_android::android::jni_entry::keyboard_height();
        (top, bottom.max(keyboard))
    }
    #[cfg(not(target_os = "android"))]
    {
        (0., 0.)
    }
}

impl Render for MobileApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(Sheet::OrgAsk(i)) = self.session().and_then(|s| s.sheet) {
            self.ensure_org_field(i, window, cx);
        }
        self.follow_scan(window, cx);
        self.follow_bio(window, cx);
        let t = self.tokens.clone();
        let (top, bottom) = safe_area();
        if window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        let root = div()
            .id("m-root")
            .track_focus(&self.focus)
            .capture_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    // Android's back (its button or gesture) arrives as escape.
                    if ev.keystroke.key == "escape" && this.go_back(window, cx) {
                        cx.stop_propagation();
                    }
                }),
            )
            .size_full()
            .pt(px(top))
            .pb(px(bottom))
            .flex()
            .flex_col()
            .bg(t.bg)
            .font_family(FONT)
            .text_size(TEXT_MD)
            .text_color(t.text)
            .relative()
            .on_mouse_move(
                cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, window, cx| {
                    if ev.pressed_button == Some(gpui_kit::MouseButton::Left) {
                        let w = f32::from(window.viewport_size().width);
                        this.swipe_move(f32::from(ev.position.x), w, cx);
                    }
                }),
            )
            .on_mouse_up(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, ev: &gpui_kit::MouseUpEvent, window, cx| {
                    let w = f32::from(window.viewport_size().width);
                    this.swipe_end(w, cx);
                    this.cal_drag_end(f32::from(ev.position.x), cx);
                }),
            );
        match &self.phase {
            Phase::Welcome(w) => root.child(crate::places::welcome_screen(
                w,
                self.scan.as_deref(),
                &t,
                cx,
            )),
            Phase::Unlock(u) => root.child(unlock_screen(u, &t, cx)),
            Phase::Added(a) => root.child(crate::pairing::added_screen(a, &t, cx)),
            Phase::Main(s) => root.child(main_screen(
                s,
                &self.phone,
                &self.native,
                self.scan.as_deref(),
                &t,
                window,
                cx,
            )),
        }
    }
}

fn unlock_screen(u: &Unlock, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(14.))
        .px(px(28.))
        .child(
            div()
                .size(px(64.))
                .rounded(px(16.))
                .bg(t.text)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(30.))
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(t.bg)
                .child("C"),
        )
        .child(
            div()
                .text_size(px(20.))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child("Cleis"),
        )
        .when_some(u.note.clone(), |d, n| {
            d.child(
                div()
                    .id("m-unlock-note")
                    .text_size(TEXT_SM)
                    .text_color(t.muted)
                    .child(n)
                    .test_support(),
            )
        })
        .when(!u.key, |d| {
            d.child(
                div()
                    .w_full()
                    .mt(px(28.))
                    .child(Input::new(&u.password).id("m-password").large()),
            )
        })
        .when(u.key, |d| d.child(div().h(px(28.))))
        .when_some(u.error.clone(), |d, e| {
            d.child(div().text_size(TEXT_SM).text_color(t.danger).child(e))
        })
        .child(
            div()
                .id("m-unlock")
                .w_full()
                .h(px(46.))
                .rounded(RADIUS)
                .bg(t.accent)
                .flex()
                .items_center()
                .justify_center()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(gpui_kit::white())
                .cursor_pointer()
                .child(if u.busy {
                    "…"
                } else if u.key {
                    tr("Open")
                } else {
                    tr("Unlock")
                })
                .on_click(cx.listener(|this, _, window, cx| this.unlock(window, cx)))
                .test_support(),
        )
        .when(u.bio && !u.key, |d| {
            d.child(
                div()
                    .id("m-bio")
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(6.))
                    .text_size(TEXT_SM)
                    .text_color(t.muted)
                    .cursor_pointer()
                    .child(icon("fingerprint", 18., t.muted))
                    .child(tr("Fingerprint"))
                    .on_click(cx.listener(|this, _, window, cx| this.bio_open(window, cx)))
                    .test_support(),
            )
        })
        .when(u.pin && !u.key, |d| {
            d.child(
                div()
                    .id("m-use-password")
                    .py(px(6.))
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .cursor_pointer()
                    .child(tr("Use the password"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Phase::Unlock(u) = &mut this.phase {
                            u.error = None;
                            u.set_pin(false, window, cx);
                        }
                        cx.notify();
                    }))
                    .test_support(),
            )
        })
        .when(!u.key && !u.pin, |d| {
            d.child(
                div()
                    .id("m-use-recovery")
                    .py(px(6.))
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .cursor_pointer()
                    .child(if u.recovery {
                        tr("Use the password")
                    } else {
                        tr("Use the recovery key")
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Phase::Unlock(u) = &mut this.phase {
                            u.recovery = !u.recovery;
                            u.error = None;
                            let (input, rec) = (u.password.clone(), u.recovery);
                            input.update(cx, |i, cx| {
                                i.set_value("", window, cx);
                                i.set_masked(!rec, window, cx);
                                i.set_placeholder(
                                    if rec {
                                        tr("Recovery key")
                                    } else {
                                        tr("Password")
                                    },
                                    window,
                                    cx,
                                );
                            });
                        }
                        cx.notify();
                    }))
                    .test_support(),
            )
        })
}

fn main_screen(
    s: &Session,
    phone: &crate::phone::PhoneSettings,
    native: &crate::phone::NativeState,
    scan: Option<&crate::scan::Scan>,
    t: &Tokens,
    window: &mut Window,
    cx: &mut Context<MobileApp>,
) -> Div {
    let item_open = s.open.and_then(|id| s.entries.iter().find(|e| e.id == id));
    let contact_open = s
        .contact_open
        .and_then(|id| s.contacts.iter().find(|c| c.id == id));
    // The thin buttons belong to lists; an item has none, and the bar shrinks (remark of
    // 15/12/2026, 12:52).
    let thin = match s.tab {
        Tab::Vault => item_open.is_none() && s.edit.is_none(),
        Tab::Contacts => contact_open.is_none(),
        Tab::Calendar => s.cal.open.is_none() && s.cal.my_tasks.is_none() && s.form.is_none(),
        Tab::Library => s
            .lib
            .shown()
            .and_then(|id| s.lib.nodes.get(&id))
            .is_some_and(|n| n.meta.kind == cleis_core::library::NodeKind::Table),
        _ => false,
    };
    // A tablet (78l): three columns as the computer: places, list, item.
    let wide = f32::from(window.viewport_size().width) >= TABLET;
    let tablet = wide
        && matches!(s.tab, Tab::Vault | Tab::Contacts)
        && s.edit.is_none()
        && !s.history
        && !s.conflict_open;
    let body: AnyElement = match (s.tab, item_open) {
        _ if tablet => tablet_body(s, item_open, contact_open, t, window, cx).into_any_element(),
        (Tab::Vault, _) if s.edit.is_some() => match &s.edit {
            Some(f) => crate::edit::edit_screen(s, f, t, cx).into_any_element(),
            None => div().into_any_element(),
        },
        (Tab::Vault, Some(e)) if s.conflict_open => {
            crate::conflict::conflict_screen(s, e, t, cx).into_any_element()
        }
        (Tab::Vault, Some(e)) if s.history => {
            crate::item::history_screen(e, t, cx).into_any_element()
        }
        (Tab::Vault, Some(e)) => crate::item::item_screen(s, e, t, cx).into_any_element(),
        (Tab::Vault, None) => vault_screen(s, t, window, cx).into_any_element(),
        (Tab::Contacts, _) => match contact_open {
            Some(c) => crate::contacts::contact_screen(s, c, t, cx).into_any_element(),
            None => crate::contacts::contacts_screen(s, t, window, cx).into_any_element(),
        },
        (Tab::Calendar, _) => match &s.form {
            Some(f) => crate::work_form::form_screen(s, f, t, cx),
            None => crate::calendar::calendar_screen(s, t, window, cx),
        },
        (Tab::More, _) if s.join.is_some() => match &s.join {
            Some(f) => crate::join::join_screen(f, t, cx).into_any_element(),
            None => div().into_any_element(),
        },
        (Tab::More, _) => match s.page {
            Some(crate::settings::Page::Swipe) => {
                crate::settings::swipe_screen(s, t, cx).into_any_element()
            }
            Some(crate::settings::Page::SwipeTab { tab, right }) => {
                crate::settings::swipe_tab_screen(s, tab, right, t, cx).into_any_element()
            }
            Some(crate::settings::Page::Sync) => {
                crate::places::sync_screen(s, t, cx).into_any_element()
            }
            Some(crate::settings::Page::Org(i)) => {
                crate::org::org_screen(s, i, t, cx).into_any_element()
            }
            Some(crate::settings::Page::Health) => {
                crate::health::health_screen(s, t, cx).into_any_element()
            }
            Some(crate::settings::Page::Security) => {
                crate::phone::security_screen(phone, native, t, cx).into_any_element()
            }
            Some(crate::settings::Page::Admin(i, p)) => {
                crate::admin::admin_screen(s, i, p, t, cx).into_any_element()
            }
            Some(crate::settings::Page::Language) => {
                crate::phone::language_screen(phone, t, cx).into_any_element()
            }
            Some(crate::settings::Page::Appearance) => {
                crate::phone::appearance_screen(phone, t, cx).into_any_element()
            }
            None => more_screen(s, phone, t, cx).into_any_element(),
        },
        (Tab::Library, _) => crate::library::library_screen(s, t, window, cx),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(div().flex_1().min_h_0().flex().flex_col().child(body))
        .child(bottom(s, thin, t, cx))
        .when(s.tab == Tab::Library, |d| {
            d.children(crate::library::picture_layer(s, t, cx))
        })
        .when_some(s.sheet, |d, sheet| match sheet {
            Sheet::Hold(row) => d.child(crate::item::hold_layer(s, row, t, cx)),
            _ => d.child(sheet_layer(s, phone, native, scan, sheet, t, cx)),
        })
        .when_some(s.toast.clone(), |d, msg| {
            d.child(
                div()
                    .absolute()
                    .left(px(16.))
                    .right(px(16.))
                    .bottom(TAB_BAR + THIN_BAR + px(14.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id("m-toast")
                            .px(px(14.))
                            .py(px(9.))
                            .rounded(px(20.))
                            .bg(t.raised)
                            .border_1()
                            .border_color(t.line_strong)
                            .text_size(TEXT_SM)
                            .child(msg)
                            .test_support(),
                    ),
            )
        })
}

fn vault_screen(s: &Session, t: &Tokens, window: &mut Window, cx: &mut Context<MobileApp>) -> Div {
    let width = f32::from(window.viewport_size().width);
    let query = s.search.read(cx).value().to_string();
    let items = shown(s, &query);
    let total = s.entries.len();
    let subtitle = if items.len() == total {
        crate::trf!("{} items", total)
    } else {
        crate::trf!("{} of {} items", items.len(), total)
    };
    let mut list = div()
        .id("m-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col();
    // One search for items and contacts (78a "Search everywhere", 71f): the contacts found
    // follow the items.
    let contacts_found = if query.trim().is_empty() {
        vec![]
    } else {
        crate::contacts::shown_contacts_all(s, &query)
    };
    let pages_found = if query.trim().is_empty() {
        vec![]
    } else {
        crate::library::found(s, &query)
    };
    if items.is_empty() && contacts_found.is_empty() && pages_found.is_empty() {
        list = list.child(nothing_found(s, t, cx));
    }
    for e in items {
        let id = e.id;
        let letter: String = e
            .name
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();
        let front = div()
            .id(SharedString::from(format!("m-item-{id}")))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .size(px(36.))
                    .flex_none()
                    .rounded(px(9.))
                    .bg(t.raised)
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(letter),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .child(e.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(TEXT_SM)
                            .text_color(t.faint)
                            .child(e.username.clone()),
                    ),
            )
            .when(e.favorite, |d| d.child(icon("star", 14., t.faint)));
        list = list.child(crate::swipe::row(
            s,
            crate::swipe::RowId::Entry(id),
            front,
            width,
            t,
            cx,
        ));
    }
    if !pages_found.is_empty() {
        list = list.child(crate::ui::section("Library", t));
        for id in pages_found.into_iter().take(20) {
            let Some(n) = s.lib.nodes.get(&id) else {
                continue;
            };
            list = list.child(
                div()
                    .id(SharedString::from(format!("m-found-page-{id}")))
                    .h(px(50.))
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .cursor_pointer()
                    .active(|d| d.bg(t.hover))
                    .child(icon("note", 16., t.muted))
                    .child(div().flex_1().truncate().child(n.meta.title.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set(cx, |s| {
                            s.tab = Tab::Library;
                            s.lib.path = vec![id];
                        })
                    }))
                    .test_support(),
            );
        }
    }
    if !contacts_found.is_empty() {
        list = list.child(crate::ui::section("Contacts", t));
        for c in contacts_found.into_iter().take(20) {
            let id = c.id;
            list = list.child(
                div()
                    .id(SharedString::from(format!("m-found-contact-{id}")))
                    .h(ROW)
                    .px(px(16.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .cursor_pointer()
                    .active(|d| d.bg(t.hover))
                    .child(crate::item::avatar(&c.display_name(), 36., t))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().truncate().child(c.display_name()))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(TEXT_SM)
                                    .text_color(t.faint)
                                    .child(crate::contacts::subtitle(&c)),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set(cx, |s| {
                            s.tab = Tab::Contacts;
                            s.contact_open = Some(id);
                        })
                    }))
                    .test_support(),
            );
        }
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(18.))
                .pt(px(14.))
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .text_size(TITLE)
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(tr("Vault")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .id("m-count")
                                .text_size(TEXT_SM)
                                .text_color(t.faint)
                                .child(subtitle)
                                .test_support(),
                        )
                        .child(
                            round_button("m-new-item".into(), "plus", t)
                                .bg(t.surface)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_edit(None, window, cx)
                                }))
                                .test_support(),
                        ),
                ),
        )
        .when(
            s.kept_at.as_ref().is_some_and(|p| p.last_error.is_some()) && !s.syncing,
            |d| {
                d.child(
                    div()
                        .id("m-offline")
                        .mx(px(14.))
                        .mt(px(8.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(RADIUS)
                        .bg(t.warn_bg)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(TEXT_SM)
                        .text_color(t.warn_text)
                        .cursor_pointer()
                        .child(icon("cloud", 14., t.warn_text))
                        .child(tr("Not synced · changes kept on this phone"))
                        .on_click(cx.listener(|this, _, _, cx| this.sync_now(cx)))
                        .test_support(),
                )
            },
        )
        .child(
            div().px(px(14.)).py(px(10.)).child(
                Input::new(&s.search)
                    .id("m-search")
                    .prefix(icon("search", 15., t.faint)),
            ),
        )
        .child(list)
}

/// Nothing to show: says which filter empties the list and takes it off in one tap (78f).
fn nothing_found(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let blocking = if s.filters.favorites {
        Some("Favorites")
    } else if s.filters.with_2fa {
        Some("With 2FA")
    } else {
        None
    };
    div()
        .py(px(40.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.))
        .text_color(t.faint)
        .child(tr("No item"))
        .when_some(blocking, |d, name| {
            d.child(
                div()
                    .id("m-drop-filter")
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(14.))
                    .border_1()
                    .border_color(t.line_strong)
                    .text_color(t.text)
                    .cursor_pointer()
                    .child(format!("Remove “{name}”"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set(cx, |s| s.filters = Filters::default())
                    }))
                    .test_support(),
            )
        })
}

pub(crate) fn field_row(
    id: &str,
    label: &str,
    value: impl IntoElement,
    action: Option<AnyElement>,
    t: &Tokens,
) -> impl IntoElement {
    let label = &*crate::i18n::tr_owned(label);
    div()
        .id(SharedString::from(id.to_owned()))
        .min_h(px(54.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(t.line)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child(label.to_owned()),
                )
                .child(div().truncate().child(value)),
        )
        .children(action)
        .test_support()
}

pub(crate) fn round_button(id: String, name: &str, t: &Tokens) -> gpui_kit::Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .size(px(36.))
        .flex_none()
        .rounded(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .active(|d| d.bg(t.hover))
        .child(icon(name, 17., t.text))
}

fn more_screen(
    s: &Session,
    phone: &crate::phone::PhoneSettings,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    use crate::settings::Page;
    use crate::ui;
    let sync_value = s.kept_at.as_ref().map_or_else(
        || tr("Off").to_owned(),
        |p| {
            if p.last_error.is_some() {
                "Not synced".to_owned()
            } else {
                p.cloud.storage().to_owned()
            }
        },
    );
    let mut orgs = ui::group(t);
    for (i, o) in s.orgs.iter().enumerate() {
        orgs = orgs.child(
            ui::line(
                &format!("m-more-org-{i}"),
                "building",
                &o.m.name,
                Some(crate::org::line_label(o).to_string()),
                true,
                t,
            )
            .on_click(go_page(Page::Org(i), cx))
            .test_support(),
        );
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(18.))
                .pt(px(14.))
                .pb(px(2.))
                .text_size(TITLE)
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(tr("More")),
        )
        .child(
            div()
                .id("m-more-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .pb(px(14.))
                .child(
                    ui::group(t).child(
                        ui::line("m-more-health", "shield", tr("Health"), None, true, t)
                            .border_b_0()
                            .on_click(go_page(Page::Health, cx))
                            .test_support(),
                    ),
                )
                .child(
                    ui::group(t)
                        .child(
                            ui::line(
                                "m-more-security",
                                "lock",
                                tr("Security"),
                                Some(crate::phone::lock_text(phone.lock_after)),
                                true,
                                t,
                            )
                            .on_click(go_page(Page::Security, cx))
                            .test_support(),
                        )
                        .child(
                            ui::line("m-more-sync", "sync", tr("Sync"), Some(sync_value), true, t)
                                .on_click(go_page(Page::Sync, cx))
                                .test_support(),
                        )
                        .child(
                            ui::line(
                                "m-more-appearance",
                                "palette",
                                tr("Appearance"),
                                Some(tr(phone.look.label()).to_owned()),
                                true,
                                t,
                            )
                            .on_click(go_page(Page::Appearance, cx))
                            .test_support(),
                        )
                        .child(
                            ui::line(
                                "m-more-language",
                                "globe",
                                tr("Language"),
                                Some(
                                    crate::i18n::LANGUAGES
                                        .iter()
                                        .find(|(k, _)| *k == phone.lang)
                                        .map_or("English", |(_, n)| *n)
                                        .to_owned(),
                                ),
                                true,
                                t,
                            )
                            .on_click(go_page(Page::Language, cx))
                            .test_support(),
                        )
                        .child(
                            ui::line("m-more-swipe", "arrowR", tr("Swipe actions"), None, true, t)
                                .border_b_0()
                                .on_click(go_page(Page::Swipe, cx))
                                .test_support(),
                        ),
                )
                .child(
                    orgs.child(
                        ui::line(
                            "m-more-join",
                            "plus",
                            tr("Join an organization"),
                            None,
                            true,
                            t,
                        )
                        .border_b_0()
                        .on_click(cx.listener(|this, _, window, cx| this.open_join(window, cx)))
                        .test_support(),
                    ),
                )
                .child(
                    ui::group(t).child(
                        div()
                            .id("m-lock")
                            .h(px(50.))
                            .px(px(14.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .cursor_pointer()
                            .text_color(t.danger)
                            .child(icon("lock", 16., t.danger))
                            .child(tr("Lock Cleis"))
                            .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx)))
                            .test_support(),
                    ),
                ),
        )
}

/// A page of More opened (Health asks the leaks not known yet).
fn go_page(
    p: crate::settings::Page,
    cx: &mut Context<MobileApp>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        this.set(cx, |s| s.page = Some(p));
        if p == crate::settings::Page::Security {
            this.refresh_native();
        }
        if p == crate::settings::Page::Health {
            this.check_leaks(cx);
        }
    })
}

/// The tab bar, then (on a list) the two thin buttons: the place and the filters (78f).
fn bottom(s: &Session, thin: bool, t: &Tokens, cx: &mut Context<MobileApp>) -> impl IntoElement {
    let mut tabs = div().h(TAB_BAR).flex().items_center().justify_around();
    for tab in Tab::ALL {
        let on = s.tab == tab;
        let colour = if on { t.text } else { t.faint };
        tabs = tabs.child(
            div()
                .id(SharedString::from(format!("m-tab-{}", tab.label())))
                .w(px(64.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(3.))
                .cursor_pointer()
                .child(icon(tab.icon(), 20., colour))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(colour)
                        .child(tr(tab.label())),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set(cx, |s| {
                        // The tab shown tapped again: back to its first screen.
                        if s.tab == tab && s.edit.is_none() && s.form.is_none() {
                            match tab {
                                Tab::Vault => {
                                    s.open = None;
                                    s.history = false;
                                }
                                Tab::Contacts => s.contact_open = None,
                                Tab::Calendar => {
                                    s.cal.open = None;
                                    s.cal.my_tasks = None;
                                }
                                Tab::More => s.page = None,
                                Tab::Library => s.lib.path.clear(),
                            }
                        }
                        s.tab = tab;
                        s.sheet = None;
                    })
                }))
                .test_support(),
        );
    }
    let (place, spaces, all) = if s.tab == Tab::Contacts {
        (s.contact_place, &s.contact_spaces, "All contacts")
    } else {
        (s.place, &s.spaces, "All items")
    };
    let place_name = match place {
        _ if s.tab == Tab::Calendar => crate::calendar::place_label(s, t),
        _ if s.tab == Tab::Library => s
            .lib
            .shown()
            .map(|id| crate::library::show_label(s, id))
            .unwrap_or_default(),
        None => tr(all).to_owned(),
        Some(p) => spaces
            .iter()
            .find(|(id, _)| *id == p)
            .map(|(_, n)| crate::i18n::space(n))
            .unwrap_or_default(),
    };
    let n = match s.tab {
        Tab::Contacts => s.contact_filters.count(),
        Tab::Calendar => s.cal.filters(),
        Tab::Library => s
            .lib
            .shown()
            .map_or(0, |id| crate::library::filter_count(s, id)),
        _ => s.filters.count(),
    };
    let place_icon = match s.tab {
        Tab::Calendar => "calendar",
        Tab::Library => "cards",
        _ => "folder",
    };
    let thin_bar = div()
        .h(THIN_BAR)
        .px(px(22.))
        .pb(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .id("m-place")
                .flex_1()
                .min_w_0()
                .h(px(26.))
                .px(px(11.))
                .rounded(px(13.))
                .bg(t.raised)
                .border_1()
                .border_color(t.line_strong)
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(TEXT_SM)
                .cursor_pointer()
                .child(icon(place_icon, 12., t.muted))
                .child(div().flex_1().min_w_0().truncate().child(place_name))
                .child(icon("chevronU", 10., t.faint))
                .on_click(
                    cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = Some(Sheet::Place))),
                )
                .test_support(),
        )
        .child(
            div()
                .id("m-filters")
                .h(px(26.))
                .px(px(11.))
                .rounded(px(13.))
                .bg(t.raised)
                .border_1()
                .border_color(if n > 0 { t.accent } else { t.line_strong })
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(TEXT_SM)
                .cursor_pointer()
                .child(icon("filter", 12., if n > 0 { t.accent } else { t.muted }))
                .child(tr("Filters"))
                .when(n > 0, |d| {
                    d.child(
                        div()
                            .min_w(px(15.))
                            .h(px(15.))
                            .px(px(4.))
                            .rounded(px(8.))
                            .bg(t.accent)
                            .text_size(px(9.5))
                            .text_color(gpui_kit::white())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(n.to_string()),
                    )
                })
                .on_click(
                    cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = Some(Sheet::Filters))),
                )
                .test_support(),
        );
    div()
        .flex_none()
        .border_t_1()
        .border_color(t.line)
        .bg(t.surface)
        .child(tabs)
        // The thin bar grows in on a list; on an item the bar shrinks back to the tabs (remark
        // of 12:52), its buttons gone at once.
        .child(div().overflow_hidden().child(if thin {
            thin_bar
                .with_animation(
                    "m-thin-in",
                    gpui_kit::Animation::new(Duration::from_millis(220))
                        .with_easing(gpui_kit::ease_out_quint()),
                    |d, v| d.h(THIN_BAR * v).opacity(v),
                )
                .into_any_element()
        } else {
            div()
                .with_animation(
                    "m-thin-out",
                    gpui_kit::Animation::new(Duration::from_millis(220))
                        .with_easing(gpui_kit::ease_out_quint()),
                    |d, v| d.h(THIN_BAR * (1. - v)),
                )
                .into_any_element()
        }))
}

fn sheet_layer(
    s: &Session,
    phone: &crate::phone::PhoneSettings,
    native: &crate::phone::NativeState,
    scan: Option<&crate::scan::Scan>,
    sheet: Sheet,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let contacts = s.tab == Tab::Contacts;
    let calendar = s.tab == Tab::Calendar;
    let table = (s.tab == Tab::Library).then(|| s.lib.shown()).flatten();
    let body: AnyElement = match sheet {
        Sheet::Place if table.is_some() => {
            crate::library::show_sheet(s, table.unwrap_or_default(), t, cx).into_any_element()
        }
        Sheet::Filters if table.is_some() => {
            crate::library::filter_sheet(s, table.unwrap_or_default(), t, cx).into_any_element()
        }
        Sheet::Place if calendar => crate::calendar::place_sheet(s, t, cx).into_any_element(),
        Sheet::Filters if calendar => crate::calendar::filters_sheet(s, t, cx).into_any_element(),
        Sheet::Place if contacts => crate::contacts::place_sheet(s, t, cx).into_any_element(),
        Sheet::Filters if contacts => crate::contacts::filters_sheet(s, t, cx).into_any_element(),
        Sheet::Place => place_sheet(s, t, cx).into_any_element(),
        Sheet::Filters => filters_sheet(s, t, cx).into_any_element(),
        Sheet::SwipePick(slot) => crate::settings::pick_sheet(s, slot, t, cx).into_any_element(),
        Sheet::Pick(p) => crate::work_form::pick_sheet(s, p, t, cx),
        Sheet::OrgAsk(i) => crate::org::ask_sheet(s, i, t, cx).into_any_element(),
        Sheet::MoveTo(id) => crate::item::move_sheet(s, id, t, cx).into_any_element(),
        Sheet::Generator => match &s.edit {
            Some(f) => crate::edit::generator_sheet(f, t, cx).into_any_element(),
            None => div().into_any_element(),
        },
        Sheet::Where => match &s.edit {
            Some(f) => crate::edit::where_sheet(s, f, t, cx).into_any_element(),
            None => div().into_any_element(),
        },
        Sheet::AddField => match &s.edit {
            Some(f) => crate::edit::add_field_sheet(s, f, t, cx).into_any_element(),
            None => div().into_any_element(),
        },
        Sheet::Hold(_) => div().into_any_element(),
        Sheet::Phone(c) => crate::phone::choose_sheet(phone, native, c, t, cx).into_any_element(),
        Sheet::Insert => crate::library::insert_sheet(s, t, cx).into_any_element(),
        Sheet::ScanTotp => crate::edit::scan_sheet(scan, t, cx).into_any_element(),
        Sheet::LibTrash(id) => crate::library::trash_sheet(s, id, t, cx).into_any_element(),
        Sheet::Member(i, m) => crate::admin::member_sheet(s, i, m, t, cx).into_any_element(),
        Sheet::Share(id) => crate::admin::share_sheet(s, id, t, cx).into_any_element(),
    };
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .id("m-scrim")
                .absolute()
                .inset_0()
                .bg(t.scrim)
                // A tap on the veil closes the sheet only, never the row under it.
                .occlude()
                .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = None)))
                .test_support(),
        )
        .child(
            div().absolute().left_0().right_0().bottom_0().child(
                div()
                    .id(SharedString::from(match sheet {
                        Sheet::Place => "m-sheet-place",
                        Sheet::Filters => "m-sheet-filters",
                        Sheet::SwipePick(_) => "m-sheet-pick",
                        Sheet::Pick(_) => "m-sheet-form",
                        Sheet::OrgAsk(_) => "m-sheet-org",
                        Sheet::MoveTo(_) => "m-sheet-move",
                        Sheet::Generator => "m-sheet-generator",
                        Sheet::Where => "m-sheet-where",
                        Sheet::AddField => "m-sheet-add-field",
                        Sheet::Hold(_) => "m-sheet-hold",
                        Sheet::Phone(_) => "m-sheet-phone",
                        Sheet::Insert => "m-sheet-insert",
                        Sheet::LibTrash(_) => "m-sheet-libtrash",
                        Sheet::Member(..) => "m-sheet-member",
                        Sheet::Share(_) => "m-sheet-share",
                        Sheet::ScanTotp => "m-sheet-scan",
                    }))
                    .occlude()
                    .rounded_t(px(22.))
                    .bg(t.raised)
                    .pb(px(24.))
                    .child(
                        div()
                            .w(px(38.))
                            .h(px(5.))
                            .rounded(px(3.))
                            .bg(t.line_strong)
                            .mx_auto()
                            .mt(px(8.))
                            .mb(px(10.)),
                    )
                    .child(body)
                    .test_support()
                    // Rises from below with a spring (78f).
                    .with_animation(
                        SharedString::from(format!("m-rise-{sheet:?}")),
                        gpui_kit::Animation::new(Duration::from_millis(320))
                            .with_easing(gpui_kit::ease_out_quint()),
                        |d, v| d.mb(px((v - 1.) * 360.)),
                    ),
            ),
        )
}

pub(crate) fn sheet_line(
    id: String,
    label: String,
    on: bool,
    t: &Tokens,
) -> gpui_kit::Stateful<Div> {
    let label = crate::i18n::tr_owned(&label);
    div()
        .id(SharedString::from(id))
        .h(px(46.))
        .mx(px(10.))
        .px(px(12.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .cursor_pointer()
        .when(on, |d| d.bg(t.accent_soft))
        .active(|d| d.bg(t.hover))
        .child(div().flex_1().child(label))
        .when(on, |d| d.child(icon("check", 15., t.text)))
}

pub(crate) fn sheet_title(title: &str, t: &Tokens) -> Div {
    let title = &*crate::i18n::tr_owned(title);
    div()
        .px(px(22.))
        .pb(px(8.))
        .text_size(TEXT_SM)
        .text_color(t.faint)
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .child(title.to_owned())
}

/// From this width the phone's screens become the computer's three columns (78l).
pub const TABLET: f32 = 700.;

/// The tablet's Vault or Contacts (78l): the places on the left, the list, the item or contact.
fn tablet_body(
    s: &Session,
    item: Option<&Entry>,
    contact: Option<&Contact>,
    t: &Tokens,
    window: &mut Window,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let side = div()
        .id("m-tablet-side")
        .w(px(230.))
        .flex_none()
        .h_full()
        .pt(px(14.))
        .bg(t.surface)
        .border_r_1()
        .border_color(t.line)
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .child(if s.tab == Tab::Contacts {
            crate::contacts::place_sheet(s, t, cx)
        } else {
            place_sheet(s, t, cx)
        })
        .test_support();
    let (list, detail): (AnyElement, AnyElement) = if s.tab == Tab::Contacts {
        (
            crate::contacts::contacts_screen(s, t, window, cx).into_any_element(),
            match contact {
                Some(c) => crate::contacts::contact_screen(s, c, t, cx).into_any_element(),
                None => tablet_empty("Choose a contact", t).into_any_element(),
            },
        )
    } else {
        (
            vault_screen(s, t, window, cx).into_any_element(),
            match item {
                Some(e) => crate::item::item_screen(s, e, t, cx).into_any_element(),
                None => tablet_empty("Choose an item", t).into_any_element(),
            },
        )
    };
    div()
        .id("m-tablet")
        .flex_1()
        .min_h_0()
        .flex()
        .child(side)
        .child(
            div()
                .w(px(360.))
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .border_r_1()
                .border_color(t.line)
                .child(list),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .child(detail),
        )
        .test_support()
}

fn tablet_empty(text: &str, t: &Tokens) -> Div {
    div()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .text_color(t.faint)
        .child(text.to_owned())
}

fn place_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut d = div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Show"), t))
        .child(
            sheet_line(
                "m-place-all".into(),
                tr("All items").into(),
                s.place.is_none(),
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.set(cx, |s| {
                    s.place = None;
                    s.sheet = None;
                })
            }))
            .test_support(),
        );
    for (id, name) in &s.spaces {
        let id = *id;
        d = d.child(
            sheet_line(
                format!("m-place-{id}"),
                crate::i18n::space(name),
                s.place == Some(id),
                t,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set(cx, |s| {
                    s.place = Some(id);
                    s.sheet = None;
                })
            }))
            .test_support(),
        );
    }
    d
}

fn filters_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let count = |f: &dyn Fn(&Entry) -> bool| s.entries.iter().filter(|e| f(e)).count();
    let fav = count(&|e| e.favorite);
    let tfa = count(&|e| e.totp.is_some());
    let f = s.filters.clone();
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(22.))
                .pb(px(6.))
                .flex()
                .justify_between()
                .child(
                    div()
                        .id("m-filters-clear")
                        .text_size(TEXT_SM)
                        .text_color(t.muted)
                        .cursor_pointer()
                        .child(tr("Clear"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set(cx, |s| s.filters = Filters::default())
                        }))
                        .test_support(),
                )
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child(tr("Filters")),
                ),
        )
        .child(sheet_title(tr("Show"), t))
        .child(
            sheet_line(
                "m-filter-fav".into(),
                format!("Favorites · {fav}"),
                f.favorites,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.set(cx, |s| s.filters.favorites = !s.filters.favorites)
            }))
            .test_support(),
        )
        .child(
            sheet_line(
                "m-filter-2fa".into(),
                format!("With 2FA · {tfa}"),
                f.with_2fa,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.set(cx, |s| s.filters.with_2fa = !s.filters.with_2fa)
            }))
            .test_support(),
        )
        .child(sheet_title(tr("Sort"), t).pt(px(8.)))
        .child(
            sheet_line("m-sort-name".into(), tr("Name").into(), !f.recent, t)
                .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.filters.recent = false)))
                .test_support(),
        )
        .child(
            sheet_line(
                "m-sort-recent".into(),
                tr("Recently changed").into(),
                f.recent,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.filters.recent = true)))
            .test_support(),
        )
}
