//! Swipe actions (mockups 78g, 78n): a row of the Vault or the Contacts swiped uncovers the
//! actions chosen for its tab in Settings › Swipe actions (`Preferences::swipe`, synced, D-225);
//! it rests on them past half their room, or does the first one swiped most of the way (full
//! swipe, a setting); a light vibration marks that threshold (a setting).

use crate::app::{MobileApp, Session, Tab, icon};
use crate::i18n::tr;
use crate::theme::*;
use cleis_core::settings::SwipePrefs;
use cleis_core::{Contact, ContactId, Entry, EntryId, TaskId};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, TestSupportExt, div, px};
use std::time::Duration;

/// How long a finger stays still on a row for its menu (78g).
pub const HOLD: Duration = Duration::from_millis(500);

/// The row being swiped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowId {
    Entry(EntryId),
    Contact(ContactId),
    /// A task of the Calendar's day or of My tasks (78n: "My tasks").
    Task(TaskId),
    /// A page of the Library's tree (78n: "Library").
    Page(cleis_core::PageId),
}

impl RowId {
    /// The id written in element ids (`m-swipe-<action>-<id>`).
    pub fn key(self) -> String {
        match self {
            RowId::Entry(id) => id.to_string(),
            RowId::Contact(id) => id.to_string(),
            RowId::Task(id) => id.to_string(),
            RowId::Page(id) => id.to_string(),
        }
    }
}

/// A row being swiped, or left open on its actions (78g).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swipe {
    pub id: RowId,
    /// Pointer x where the press started, while the finger is down.
    pub from: Option<f32>,
    /// Offset of the row when the press started.
    pub base: f32,
    /// Offset of the row: negative shows the actions on the right (swiped left).
    pub dx: f32,
    pub moved: bool,
    /// The full-swipe threshold crossed (vibrated once).
    pub past: bool,
}

/// An action a swipe can do: its key (kept in the preferences), its short name (under the
/// row), its long name (in Settings), its icon and colour.
#[derive(Debug, PartialEq, Eq)]
pub struct Act {
    pub key: &'static str,
    pub short: &'static str,
    pub long: &'static str,
    pub icon: &'static str,
    pub colour: u32,
}

const fn act(
    key: &'static str,
    short: &'static str,
    long: &'static str,
    icon: &'static str,
    colour: u32,
) -> Act {
    Act {
        key,
        short,
        long,
        icon,
        colour,
    }
}

const VAULT: &[Act] = &[
    act(
        "username",
        "Username",
        "Copy username",
        "user",
        SWIPE_USERNAME,
    ),
    act(
        "password",
        "Password",
        "Copy password",
        "copy",
        SWIPE_PASSWORD,
    ),
    act("code", "Code", "Copy 2FA code", "clock", SWIPE_CODE),
    act("website", "Website", "Open website", "globe", SWIPE_WEBSITE),
    act("favorite", "Favorite", "Favorite", "star", SWIPE_FAVORITE),
];
const CONTACTS: &[Act] = &[
    act("call", "Call", "Call", "phone", SWIPE_FAVORITE),
    act("message", "Message", "Message", "message", SWIPE_PASSWORD),
    act("mail", "Mail", "Mail", "mail", SWIPE_WEBSITE),
    act("map", "Map", "Map", "map", SWIPE_CODE),
    act("favorite", "Favorite", "Favorite", "star", SWIPE_USERNAME),
];
const TASKS: &[Act] = &[
    act("done", "Done", "Done", "check", SWIPE_FAVORITE),
    act(
        "tomorrow",
        "Tomorrow",
        "Move to tomorrow",
        "clock",
        SWIPE_CODE,
    ),
    act(
        "date",
        "Date…",
        "Move to a date",
        "calendar",
        SWIPE_PASSWORD,
    ),
];
const LIBRARY: &[Act] = &[
    act("favorite", "Favorite", "Favorite", "star", SWIPE_CODE),
    act("trash", "Trash", "Move to trash", "trash", SWIPE_TRASH),
];

/// The tabs that have swipe actions, by key and name (78n), in Settings' order.
pub const TABS: [(&str, &str); 4] = [
    ("vault", "Vault"),
    ("contacts", "Contacts"),
    ("tasks", "My tasks"),
    ("library", "Library"),
];

/// The actions a tab offers.
pub fn catalog(tab: &str) -> &'static [Act] {
    match tab {
        "contacts" => CONTACTS,
        "tasks" => TASKS,
        "library" => LIBRARY,
        _ => VAULT,
    }
}

/// An action of a tab by its key.
pub fn find(tab: &str, key: &str) -> Option<&'static Act> {
    catalog(tab).iter().find(|a| a.key == key)
}

/// The actions chosen for a tab, each side (unknown keys left out).
pub fn chosen(p: &SwipePrefs, tab: &str) -> (Vec<&'static Act>, Vec<&'static Act>) {
    let sides = p.tab(tab);
    let pick = |keys: &[String]| keys.iter().filter_map(|k| find(tab, k)).collect();
    (pick(&sides.left), pick(&sides.right))
}

pub(crate) fn entry_can(e: &Entry, key: &str) -> bool {
    match key {
        "username" => !e.username.is_empty(),
        "password" => !e.password.is_empty(),
        "code" => e.totp.is_some(),
        "website" => !e.urls.is_empty(),
        _ => true,
    }
}

pub(crate) fn contact_can(c: &Contact, key: &str) -> bool {
    use crate::contacts::{Reach, link};
    match key {
        "call" => link(c, Reach::Call).is_some(),
        "message" => link(c, Reach::Message).is_some(),
        "mail" => link(c, Reach::Mail).is_some(),
        "map" => link(c, Reach::Map).is_some(),
        _ => true,
    }
}

/// The actions under a row, each side: an item or contact without one (no 2FA key, no number)
/// shows the next (78n).
pub fn row_actions(s: &Session, row: RowId) -> (Vec<&'static Act>, Vec<&'static Act>) {
    match row {
        RowId::Entry(id) => {
            let Some(e) = s.entries.iter().find(|e| e.id == id) else {
                return (vec![], vec![]);
            };
            let (l, r) = chosen(&s.prefs.swipe, "vault");
            let keep =
                |v: Vec<&'static Act>| v.into_iter().filter(|a| entry_can(e, a.key)).collect();
            (keep(l), keep(r))
        }
        RowId::Contact(id) => {
            let Some(c) = s.contacts.iter().find(|c| c.id == id) else {
                return (vec![], vec![]);
            };
            let (l, r) = chosen(&s.prefs.swipe, "contacts");
            let keep =
                |v: Vec<&'static Act>| v.into_iter().filter(|a| contact_can(c, a.key)).collect();
            (keep(l), keep(r))
        }
        RowId::Task(_) => {
            let (l, r) = chosen(&s.prefs.swipe, "tasks");
            (l, r)
        }
        RowId::Page(_) => chosen(&s.prefs.swipe, "library"),
    }
}

/// A short vibration (the full-swipe threshold), on a phone.
fn buzz() {
    #[cfg(target_os = "android")]
    cleis_android::android::intent::haptic();
}

impl MobileApp {
    /// A press on a row: the start of a swipe (or of a tap). Another row left open closes.
    pub fn swipe_start(&mut self, id: RowId, x: f32, cx: &mut Context<Self>) {
        let mut press = 0;
        self.set(cx, |s| {
            let base = s.swipe.filter(|w| w.id == id).map_or(0., |w| w.dx);
            s.presses = s.presses.wrapping_add(1);
            press = s.presses;
            s.swipe = Some(Swipe {
                id,
                from: Some(x),
                base,
                dx: base,
                moved: false,
                past: false,
            });
        });
        // Held still for half a second: the menu of a long press (78g).
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            this.update(cx, |this, cx| {
                let Some(s) = this.session() else { return };
                let still = s.presses == press
                    && s.swipe.is_some_and(|w| {
                        w.id == id && w.from.is_some() && !w.moved && w.base == 0.
                    });
                if still {
                    buzz();
                    this.hold(id, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The finger moved: the row follows, as far as it has actions on that side.
    pub fn swipe_move(&mut self, x: f32, width: f32, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(w) = s.swipe else { return };
        let Some(from) = w.from else { return };
        let (left, right) = row_actions(s, w.id);
        let mut dx = w.base + x - from;
        let moved = w.moved || (x - from).abs() > 6.;
        dx = dx.clamp(
            if left.is_empty() { 0. } else { -width },
            if right.is_empty() { 0. } else { width },
        );
        let past = s.prefs.swipe.full && dx.abs() >= width * 0.6;
        if past && !w.past && s.prefs.swipe.vibrate {
            buzz();
        }
        s.swipe = Some(Swipe {
            dx,
            moved,
            past,
            ..w
        });
        cx.notify();
    }

    /// The finger lifted: a tap opens the item or contact (or closes a row left open); a swipe
    /// rests on its actions, or does the first one when it went most of the way (full swipe).
    pub fn swipe_end(&mut self, width: f32, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(w) = s.swipe else { return };
        if w.from.is_none() {
            return;
        }
        if !w.moved {
            s.swipe = None;
            if w.base == 0. {
                match w.id {
                    RowId::Entry(id) => {
                        s.open = Some(id);
                        s.revealed = false;
                    }
                    RowId::Contact(id) => s.contact_open = Some(id),
                    RowId::Task(id) => {
                        s.cal.open = Some(crate::calendar::Opened::Task(id));
                    }
                    RowId::Page(id) => {
                        cx.notify();
                        self.lib_open(id, cx);
                        return;
                    }
                }
            }
            cx.notify();
            return;
        }
        let (left, right) = row_actions(s, w.id);
        let full = s.prefs.swipe.full;
        let threshold = width * 0.6;
        let open_l = SWIPE_W * left.len() as f32;
        let open_r = SWIPE_W * right.len() as f32;
        let (rest, act) = if full && w.dx <= -threshold {
            (0., left.first().copied())
        } else if full && w.dx >= threshold {
            (0., right.first().copied())
        } else if w.dx < -open_l / 2. {
            (-open_l, None)
        } else if w.dx > open_r / 2. {
            (open_r, None)
        } else {
            (0., None)
        };
        s.swipe = (rest != 0.).then_some(Swipe {
            from: None,
            base: rest,
            dx: rest,
            moved: false,
            past: false,
            ..w
        });
        cx.notify();
        if let Some(a) = act {
            self.swipe_do(w.id, a.key, cx);
        }
    }

    /// A swipe action done (its button tapped, or a full swipe); the row closes.
    pub fn swipe_do(&mut self, row: RowId, key: &str, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        s.swipe = None;
        match row {
            RowId::Entry(id) => {
                let Some(e) = s.entries.iter().find(|e| e.id == id).cloned() else {
                    return;
                };
                match key {
                    "username" => self.copy_plain(e.username.clone(), "Username", cx),
                    "password" => self.copy(e.password.clone(), "Password", cx),
                    "code" => {
                        if let Some(code) = e.totp.as_ref().map(|t| t.code_at(cleis_core::now())) {
                            self.copy(code, "2FA code", cx);
                        }
                    }
                    "website" => {
                        if let Some(u) = e.urls.first() {
                            cx.open_url(&crate::item::site_url(u));
                        }
                    }
                    "favorite" => self.favorite(row, cx),
                    _ => {}
                }
            }
            RowId::Contact(id) => {
                use crate::contacts::{Reach, link};
                let Some(c) = s.contacts.iter().find(|c| c.id == id).cloned() else {
                    return;
                };
                let reach = match key {
                    "call" => Some(Reach::Call),
                    "message" => Some(Reach::Message),
                    "mail" => Some(Reach::Mail),
                    "map" => Some(Reach::Map),
                    _ => None,
                };
                match reach {
                    Some(r) => {
                        if let Some(url) = link(&c, r) {
                            cx.open_url(&url);
                        }
                    }
                    None if key == "favorite" => self.favorite(row, cx),
                    None => {}
                }
            }
            RowId::Page(id) => match key {
                "favorite" => self.lib_favorite(id, cx),
                "trash" => self.lib_trash_asked(id, cx),
                _ => {}
            },
            RowId::Task(id) => match key {
                "done" => self.task_done(id, cx),
                "tomorrow" => self.task_tomorrow(id, cx),
                "date" => self.set(cx, |s| {
                    s.cal.pick_month = None;
                    s.sheet = Some(crate::app::Sheet::Pick(crate::work_form::Pick::TaskDate(
                        id,
                    )));
                }),
                _ => {}
            },
        }
        cx.notify();
    }

    /// An item or contact made a favorite, or no longer; saved, said briefly.
    fn favorite(&mut self, row: RowId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let (saved, on) = match row {
            RowId::Entry(id) => {
                let Some(e) = s.entries.iter_mut().find(|e| e.id == id) else {
                    return;
                };
                e.favorite = !e.favorite;
                e.touch(None);
                (s.vault.put_entry(e), e.favorite)
            }
            RowId::Contact(id) => {
                let Some(c) = s.contacts.iter_mut().find(|c| c.id == id) else {
                    return;
                };
                c.favorite = !c.favorite;
                c.updated = cleis_core::now();
                (s.vault.put_contact(c), c.favorite)
            }
            RowId::Task(_) | RowId::Page(_) => return,
        };
        s.dirty = true;
        s.toast = Some(match (saved, on) {
            (Err(_), _) => tr("Not saved").into(),
            (Ok(()), true) => tr("Added to favorites").into(),
            (Ok(()), false) => tr("Removed from favorites").into(),
        });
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
}

/// A row that swipes: `front` (its content, with the row's id) slides over the actions of the
/// side it uncovers; the actions share the room it left, the first takes it all past a full
/// swipe.
pub fn row(
    s: &Session,
    row: RowId,
    front: gpui_kit::Stateful<Div>,
    width: f32,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let dx = s.swipe.filter(|w| w.id == row).map_or(0., |w| w.dx);
    let threshold = width * 0.6;
    let (left_acts, right_acts) = row_actions(s, row);
    let front = front
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(dx))
        .w_full()
        .bg(t.bg)
        .cursor_pointer()
        .active(|d| d.bg(t.hover))
        .on_mouse_down(
            gpui_kit::MouseButton::Left,
            cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                this.swipe_start(row, f32::from(ev.position.x), cx)
            }),
        )
        .on_mouse_down(
            gpui_kit::MouseButton::Right,
            cx.listener(move |this, _, _, cx| this.hold(row, cx)),
        )
        .test_support();
    let (acts, right_side) = if dx < 0. {
        (left_acts, true)
    } else {
        (right_acts, false)
    };
    let past = s.prefs.swipe.full && dx.abs() >= threshold;
    let mut under = div()
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(dx.abs()))
        .flex()
        .overflow_hidden()
        .map(|d| if right_side { d.right_0() } else { d.left_0() });
    let key = row.key();
    for (n, a) in acts.into_iter().enumerate() {
        if past && n > 0 {
            continue;
        }
        under = under.child(
            div()
                .id(SharedString::from(format!("m-swipe-{}-{key}", a.key)))
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(gpui_kit::rgb(a.colour))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(3.))
                .text_size(px(10.5))
                .text_color(gpui_kit::white())
                .child(icon(a.icon, 17., gpui_kit::white()))
                .child(tr(a.short))
                .on_click(cx.listener(move |this, _, _, cx| this.swipe_do(row, a.key, cx)))
                .test_support(),
        );
    }
    div()
        .id(SharedString::from(format!("m-row-{key}")))
        .relative()
        .h(ROW)
        .flex_none()
        .overflow_hidden()
        .border_b_1()
        .border_color(t.line)
        .when(dx != 0., |d| d.child(under))
        .child(front)
}

/// Whether a tab's list rows swipe (the tabs built so far).
pub fn swipes(tab: Tab) -> bool {
    matches!(tab, Tab::Vault | Tab::Contacts)
}
