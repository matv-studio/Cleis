//! The phone app (D-282): the vault opened by its password, five tabs at the bottom, the place
//! and the filters in two thin buttons under them (mockup 78f, validated 13/12 21:31), each
//! opening a sheet that rises from the bottom; a list, an item. The same code runs in a desktop
//! window while it is developed and tested, and on a phone through GPUI's platform there.

use crate::theme::*;
use cleis_core::{Entry, EntryId, SpaceId};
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

/// How long a copied secret stays on the clipboard (mockup 78g: "cleared in 30 s").
pub const CLEAR_AFTER: Duration = Duration::from_secs(30);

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
    Place,
    Filters,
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

pub struct Unlock {
    pub password: Entity<InputState>,
    pub error: Option<SharedString>,
    pub busy: bool,
}

/// A row being swiped, or left open on its actions (78g).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swipe {
    pub id: EntryId,
    /// Pointer x where the press started, while the finger is down.
    pub from: Option<f32>,
    /// Offset of the row when the press started.
    pub base: f32,
    /// Offset of the row: negative shows the actions on the right (swiped left).
    pub dx: f32,
    pub moved: bool,
}

/// What a swipe can do on an item of the Vault (78n defaults: ← password, code · → favorite).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeAction {
    Password,
    Code,
    Favorite,
}

impl SwipeAction {
    fn label(self) -> &'static str {
        match self {
            Self::Password => "Password",
            Self::Code => "Code",
            Self::Favorite => "Favorite",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Password => "copy",
            Self::Code => "clock",
            Self::Favorite => "star",
        }
    }
    fn colour(self) -> u32 {
        match self {
            Self::Password => SWIPE_PASSWORD,
            Self::Code => SWIPE_CODE,
            Self::Favorite => SWIPE_FAVORITE,
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::Code => "code",
            Self::Favorite => "favorite",
        }
    }
}

/// The actions under a row: those shown when it is swiped left (on the right), then right. An
/// item without the action (no password, no 2FA) shows the next one (78n).
pub fn swipe_actions(e: &Entry) -> (Vec<SwipeAction>, Vec<SwipeAction>) {
    let mut left = Vec::new();
    if !e.password.is_empty() {
        left.push(SwipeAction::Password);
    }
    if e.totp.is_some() {
        left.push(SwipeAction::Code);
    }
    (left, vec![SwipeAction::Favorite])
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
    pub swipe: Option<Swipe>,
}

pub enum Phase {
    Unlock(Unlock),
    Main(Box<Session>),
}

pub struct MobileApp {
    pub path: PathBuf,
    pub phase: Phase,
    pub tokens: Tokens,
    _subs: Vec<Subscription>,
}

impl MobileApp {
    pub fn new(path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let password = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Password")
        });
        let sub = cx.subscribe_in(&password, window, |this, _, ev, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.unlock(window, cx);
            }
        });
        let tokens = Tokens::dark(None);
        apply(&tokens, cx);
        Self {
            path,
            phase: Phase::Unlock(Unlock {
                password,
                error: None,
                busy: false,
            }),
            tokens,
            _subs: vec![sub],
        }
    }

    pub fn session(&mut self) -> Option<&mut Session> {
        match &mut self.phase {
            Phase::Main(s) => Some(s),
            Phase::Unlock(_) => None,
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
        u.busy = true;
        u.error = None;
        let path = self.path.clone();
        cx.notify();
        let task = cx
            .background_spawn(async move { LockedVault::open(&path).and_then(|l| l.unlock(&pw)) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(v) => this.enter(v, window, cx),
                Err(_) => {
                    if let Phase::Unlock(u) = &mut this.phase {
                        u.busy = false;
                        u.error = Some("Wrong password".into());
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
        let spaces = vault
            .spaces()
            .unwrap_or_default()
            .into_iter()
            .filter(|s| !s.for_contacts && !s.calendar)
            .map(|s| (s.id, s.name))
            .collect();
        let accent = vault.preferences().ok().and_then(|p| p.accent);
        self.tokens = Tokens::dark(accent.as_deref());
        apply(&self.tokens, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let sub = cx.subscribe_in(&search, window, |_, _, ev, _, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        self._subs.push(sub);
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
        }));
        cx.notify();
    }

    pub fn lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = Self::new(self.path.clone(), window, cx);
        self.phase = me.phase;
        self._subs = me._subs;
        cx.notify();
    }

    /// A secret copied, cleared from the clipboard after [`CLEAR_AFTER`] if it is still there.
    pub fn copy(&mut self, text: String, what: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        if let Some(s) = self.session() {
            s.toast =
                Some(format!("{what} copied · cleared in {} s", CLEAR_AFTER.as_secs()).into());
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
            cx.background_executor()
                .timer(CLEAR_AFTER.saturating_sub(Duration::from_millis(2200)))
                .await;
            cx.update(|cx| {
                if cx.read_from_clipboard().and_then(|c| c.text()).as_deref() == Some(&text) {
                    cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                }
            });
        })
        .detach();
    }

    /// A press on a row: the start of a swipe (or of a tap). Another row left open closes.
    pub fn swipe_start(&mut self, id: EntryId, x: f32, cx: &mut Context<Self>) {
        self.set(cx, |s| {
            let base = s.swipe.filter(|w| w.id == id).map_or(0., |w| w.dx);
            s.swipe = Some(Swipe {
                id,
                from: Some(x),
                base,
                dx: base,
                moved: false,
            });
        });
    }

    /// The finger moved: the row follows, as far as it has actions on that side.
    pub fn swipe_move(&mut self, x: f32, width: f32, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(w) = s.swipe else { return };
        let Some(from) = w.from else { return };
        let Some(e) = s.entries.iter().find(|e| e.id == w.id) else {
            return;
        };
        let (left, right) = swipe_actions(e);
        let mut dx = w.base + x - from;
        let moved = w.moved || (x - from).abs() > 6.;
        dx = dx.clamp(
            if left.is_empty() { 0. } else { -width },
            if right.is_empty() { 0. } else { width },
        );
        s.swipe = Some(Swipe { dx, moved, ..w });
        cx.notify();
    }

    /// The finger lifted: a tap opens the item (or closes a row left open); a swipe rests on
    /// its actions, or does the first one when it went most of the way (full swipe).
    pub fn swipe_end(&mut self, width: f32, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(w) = s.swipe else { return };
        if w.from.is_none() {
            return;
        }
        let Some(e) = s.entries.iter().find(|e| e.id == w.id).cloned() else {
            s.swipe = None;
            return;
        };
        if !w.moved {
            if w.base != 0. {
                s.swipe = None;
            } else {
                s.swipe = None;
                s.open = Some(w.id);
                s.revealed = false;
            }
            cx.notify();
            return;
        }
        let (left, right) = swipe_actions(&e);
        let full = width * 0.6;
        let open_l = SWIPE_W * left.len() as f32;
        let open_r = SWIPE_W * right.len() as f32;
        let (rest, act) = if w.dx <= -full {
            (0., left.first().copied())
        } else if w.dx >= full {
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
            ..w
        });
        cx.notify();
        if let Some(a) = act {
            self.swipe_do(w.id, a, cx);
        }
    }

    /// A swipe action done (its button tapped, or a full swipe); the row closes.
    pub fn swipe_do(&mut self, id: EntryId, action: SwipeAction, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        s.swipe = None;
        let Some(i) = s.entries.iter().position(|e| e.id == id) else {
            return;
        };
        match action {
            SwipeAction::Password => {
                let pass = s.entries[i].password.clone();
                self.copy(pass, "Password", cx);
            }
            SwipeAction::Code => {
                if let Some(code) = s.entries[i]
                    .totp
                    .as_ref()
                    .map(|t| t.code_at(cleis_core::now()))
                {
                    self.copy(code, "2FA code", cx);
                }
            }
            SwipeAction::Favorite => {
                let e = &mut s.entries[i];
                e.favorite = !e.favorite;
                e.touch(None);
                let saved = s.vault.put_entry(e);
                s.toast = Some(match (saved, e.favorite) {
                    (Err(_), _) => "Not saved".into(),
                    (Ok(()), true) => "Added to favorites".into(),
                    (Ok(()), false) => "Removed from favorites".into(),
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
    }

    fn set(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Session)) {
        if let Some(s) = self.session() {
            f(s);
        }
        cx.notify();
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

fn icon(name: &str, size: f32, color: gpui_kit::Hsla) -> impl IntoElement {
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
        let (top, bottom, _, _) = cleis_android::android::jni_entry::safe_area();
        (top, bottom)
    }
    #[cfg(not(target_os = "android"))]
    {
        (0., 0.)
    }
}

impl Render for MobileApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.tokens.clone();
        let (top, bottom) = safe_area();
        let root = div()
            .id("m-root")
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
                cx.listener(|this, _, window, cx| {
                    let w = f32::from(window.viewport_size().width);
                    this.swipe_end(w, cx);
                }),
            );
        match &self.phase {
            Phase::Unlock(u) => root.child(unlock_screen(u, &t, cx)),
            Phase::Main(s) => root.child(main_screen(s, &t, window, cx)),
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
        .child(
            div()
                .w_full()
                .mt(px(28.))
                .child(Input::new(&u.password).id("m-password").large()),
        )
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
                .child(if u.busy { "…" } else { "Unlock" })
                .on_click(cx.listener(|this, _, window, cx| this.unlock(window, cx)))
                .test_support(),
        )
}

fn main_screen(s: &Session, t: &Tokens, window: &mut Window, cx: &mut Context<MobileApp>) -> Div {
    let item_open = s.open.and_then(|id| s.entries.iter().find(|e| e.id == id));
    // The thin buttons belong to lists; an item has none, and the bar shrinks (remark of
    // 15/12/2026, 12:52).
    let thin = item_open.is_none() && s.tab == Tab::Vault;
    let body: AnyElement = match (s.tab, item_open) {
        (Tab::Vault, Some(e)) => item_screen(s, e, t, cx).into_any_element(),
        (Tab::Vault, None) => vault_screen(s, t, window, cx).into_any_element(),
        (Tab::More, _) => more_screen(t, cx).into_any_element(),
        (tab, _) => empty_tab(tab, t).into_any_element(),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(div().flex_1().min_h_0().flex().flex_col().child(body))
        .child(bottom(s, thin, t, cx))
        .when_some(s.sheet, |d, sheet| d.child(sheet_layer(s, sheet, t, cx)))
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
        format!("{total} items")
    } else {
        format!("{} of {total} items", items.len())
    };
    let mut list = div()
        .id("m-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col();
    if items.is_empty() {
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
        let dx = s.swipe.filter(|w| w.id == id).map_or(0., |w| w.dx);
        let full = width * 0.6;
        let (left_acts, right_acts) = swipe_actions(&e);
        let front = div()
            .id(SharedString::from(format!("m-item-{id}")))
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(dx))
            .w_full()
            .bg(t.bg)
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(12.))
            .cursor_pointer()
            .active(|d| d.bg(t.hover))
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
            .when(e.favorite, |d| d.child(icon("star", 14., t.faint)))
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                    this.swipe_start(id, f32::from(ev.position.x), cx)
                }),
            )
            .test_support();
        // The side being uncovered: its actions share the room the row left, the first takes
        // it all past a full swipe.
        let (acts, right_side) = if dx < 0. {
            (left_acts, true)
        } else {
            (right_acts, false)
        };
        let past = dx.abs() >= full;
        let mut under = div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(dx.abs()))
            .flex()
            .overflow_hidden()
            .map(|d| if right_side { d.right_0() } else { d.left_0() });
        for (n, a) in acts.into_iter().enumerate() {
            if past && n > 0 {
                continue;
            }
            under = under.child(
                div()
                    .id(SharedString::from(format!("m-swipe-{}-{id}", a.key())))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(gpui_kit::rgb(a.colour()))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(3.))
                    .text_size(px(10.5))
                    .text_color(gpui_kit::white())
                    .child(icon(a.icon(), 17., gpui_kit::white()))
                    .child(a.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.swipe_do(id, a, cx)))
                    .test_support(),
            );
        }
        list = list.child(
            div()
                .id(SharedString::from(format!("m-row-{id}")))
                .relative()
                .h(ROW)
                .flex_none()
                .overflow_hidden()
                .border_b_1()
                .border_color(t.line)
                .when(dx != 0., |d| d.child(under))
                .child(front),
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
                .flex()
                .items_end()
                .justify_between()
                .child(
                    div()
                        .text_size(TITLE)
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child("Vault"),
                )
                .child(
                    div()
                        .id("m-count")
                        .pb(px(6.))
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child(subtitle)
                        .test_support(),
                ),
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
        .child("No item")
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

fn field_row(
    id: &str,
    label: &str,
    value: impl IntoElement,
    action: Option<AnyElement>,
    t: &Tokens,
) -> impl IntoElement {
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

fn round_button(id: String, name: &str, t: &Tokens) -> gpui_kit::Stateful<Div> {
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

fn item_screen(s: &Session, e: &Entry, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let now = cleis_core::now();
    let mut group = div()
        .mx(px(14.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .flex_col();
    if !e.username.is_empty() {
        let user = e.username.clone();
        group = group.child(field_row(
            "m-field-user",
            "Username",
            e.username.clone(),
            Some(
                round_button("m-copy-user".into(), "copy", t)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.copy(user.clone(), "Username", cx)),
                    )
                    .test_support()
                    .into_any_element(),
            ),
            t,
        ));
    }
    if !e.password.is_empty() {
        let pass = e.password.clone();
        let shown_pw = if s.revealed {
            e.password.clone()
        } else {
            "•".repeat(12)
        };
        group =
            group.child(field_row(
                "m-field-pass",
                "Password",
                div().font_family("Geist Mono").child(shown_pw),
                Some(
                    div()
                        .flex()
                        .child(
                            round_button(
                                "m-reveal".into(),
                                if s.revealed { "eyeOff" } else { "eye" },
                                t,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set(cx, |s| s.revealed = !s.revealed)
                            }))
                            .test_support(),
                        )
                        .child(
                            round_button("m-copy-pass".into(), "copy", t)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy(pass.clone(), "Password", cx)
                                }))
                                .test_support(),
                        )
                        .into_any_element(),
                ),
                t,
            ));
    }
    if let Some(totp) = &e.totp {
        let code = totp.code_at(now);
        let left = totp.remaining(now);
        let copy_code = code.clone();
        group = group.child(field_row(
            "m-field-2fa",
            &format!("2FA code · {left} s"),
            div()
                .font_family("Geist Mono")
                .text_size(TEXT_LG)
                .child(cleis_core::totp::Totp::display(&code)),
            Some(
                round_button("m-copy-2fa".into(), "copy", t)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy(copy_code.clone(), "2FA code", cx)
                    }))
                    .test_support()
                    .into_any_element(),
            ),
            t,
        ));
    }
    if let Some(url) = e.urls.first() {
        group = group.child(field_row("m-field-site", "Website", url.clone(), None, t));
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div().h(px(48.)).px(px(8.)).flex().items_center().child(
                round_button("m-back".into(), "chevronL", t)
                    .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.open = None)))
                    .test_support(),
            ),
        )
        .child(
            div()
                .px(px(18.))
                .pb(px(14.))
                .text_size(px(24.))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(e.name.clone()),
        )
        .child(group)
        .when(!e.notes.trim().is_empty(), |d| {
            d.child(
                div()
                    .mx(px(18.))
                    .mt(px(14.))
                    .text_size(TEXT_SM)
                    .text_color(t.muted)
                    .child(e.notes.clone()),
            )
        })
}

fn empty_tab(tab: Tab, t: &Tokens) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .child(icon(tab.icon(), 30., t.faint))
        .child(div().text_color(t.faint).child(tab.label()))
}

fn more_screen(t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(18.))
                .pt(px(14.))
                .pb(px(12.))
                .text_size(TITLE)
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child("More"),
        )
        .child(
            div()
                .id("m-lock")
                .mx(px(14.))
                .h(px(50.))
                .px(px(14.))
                .rounded(RADIUS)
                .bg(t.surface)
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .child(icon("lock", 16., t.text))
                .child("Lock Cleis")
                .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx)))
                .test_support(),
        )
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
                        .child(tab.label()),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set(cx, |s| {
                        s.tab = tab;
                        s.sheet = None;
                    })
                }))
                .test_support(),
        );
    }
    let place_name = match s.place {
        None => "All items".to_owned(),
        Some(p) => s
            .spaces
            .iter()
            .find(|(id, _)| *id == p)
            .map(|(_, n)| n.clone())
            .unwrap_or_default(),
    };
    let n = s.filters.count();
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
                .child(icon("folder", 12., t.muted))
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
                .child("Filters")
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
    sheet: Sheet,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let body: AnyElement = match sheet {
        Sheet::Place => place_sheet(s, t, cx).into_any_element(),
        Sheet::Filters => filters_sheet(s, t, cx).into_any_element(),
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
                .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = None)))
                .test_support(),
        )
        .child(
            div().absolute().left_0().right_0().bottom_0().child(
                div()
                    .id(SharedString::from(match sheet {
                        Sheet::Place => "m-sheet-place",
                        Sheet::Filters => "m-sheet-filters",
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

fn sheet_line(id: String, label: String, on: bool, t: &Tokens) -> gpui_kit::Stateful<Div> {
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

fn sheet_title(title: &str, t: &Tokens) -> Div {
    div()
        .px(px(22.))
        .pb(px(8.))
        .text_size(TEXT_SM)
        .text_color(t.faint)
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .child(title.to_owned())
}

fn place_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let mut d = div().flex().flex_col().child(sheet_title("Show", t)).child(
        sheet_line(
            "m-place-all".into(),
            "All items".into(),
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
                name.clone(),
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
                        .child("Clear")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set(cx, |s| s.filters = Filters::default())
                        }))
                        .test_support(),
                )
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child("Filters"),
                ),
        )
        .child(sheet_title("Show", t))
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
        .child(sheet_title("Sort", t).pt(px(8.)))
        .child(
            sheet_line("m-sort-name".into(), "Name".into(), !f.recent, t)
                .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.filters.recent = false)))
                .test_support(),
        )
        .child(
            sheet_line(
                "m-sort-recent".into(),
                "Recently changed".into(),
                f.recent,
                t,
            )
            .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.filters.recent = true)))
            .test_support(),
        )
}
