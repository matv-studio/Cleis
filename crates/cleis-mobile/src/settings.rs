//! More › Swipe actions (mockup 78n, validated 15/12/2026): one line per tab with its actions
//! at each side, full swipe and vibration as two switches; a tab's actions with a preview of a
//! row swiped, left and right in a switch, three actions at most per side (the first done by a
//! full swipe), chosen in a sheet; Reset goes back to the defaults. Kept with the vault's
//! preferences (synced, D-225).

use crate::app::{MobileApp, Session, Sheet, icon, round_button, sheet_title};
use crate::i18n::tr;
use crate::swipe::{Act, TABS, catalog, chosen};
use crate::theme::*;
use cleis_core::settings::{SWIPE_MAX, SwipePrefs};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, TestSupportExt, div, px};

/// A page opened from More.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The tabs and their actions.
    Swipe,
    /// One tab's actions, one side (`right`: those uncovered by a swipe right).
    SwipeTab {
        tab: &'static str,
        right: bool,
    },
    /// More › Sync: where the vault is kept (78d).
    Sync,
    /// More › an organization (its rank in `Session::orgs`).
    Org(usize),
    /// More › Health (78d).
    Health,
    /// More › Security, Appearance (78k, 78d): this phone's own settings.
    Security,
    Appearance,
    Language,
    /// An organization's members, spaces, activity, requests (78h), by its rank.
    Admin(usize, crate::admin::AdminPage),
}

impl MobileApp {
    /// The swipe actions changed and saved with the preferences.
    pub fn swipe_prefs(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut SwipePrefs)) {
        let Some(s) = self.session() else { return };
        f(&mut s.prefs.swipe);
        s.dirty = true;
        if s.vault.set_preferences(&mut s.prefs).is_err() {
            s.toast = Some(tr("Not saved").into());
        }
        cx.notify();
    }

    /// An action put at `slot` of the side shown (`None`: added last); taken from wherever else
    /// it was on the tab. `key` `None` clears the slot.
    pub fn swipe_pick(
        &mut self,
        slot: Option<usize>,
        key: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.session() else { return };
        let Some(crate::settings::Page::SwipeTab { tab, right }) = s.page else {
            return;
        };
        s.sheet = None;
        self.swipe_prefs(cx, |p| {
            let sides = p.tab_mut(tab);
            let at = slot.unwrap_or(usize::MAX);
            let side = if right {
                &mut sides.right
            } else {
                &mut sides.left
            };
            let old = side.get(at).cloned();
            match key {
                None => {
                    if at < side.len() {
                        side.remove(at);
                    }
                }
                Some(k) => {
                    sides.left.retain(|x| x != k || old.as_deref() == Some(k));
                    sides.right.retain(|x| x != k || old.as_deref() == Some(k));
                    let side = if right {
                        &mut sides.right
                    } else {
                        &mut sides.left
                    };
                    if at < side.len() {
                        side[at] = k.to_owned();
                    } else if side.len() < SWIPE_MAX {
                        side.push(k.to_owned());
                    }
                }
            }
        });
    }
}

fn back_bar(t: &Tokens, cx: &mut Context<MobileApp>, to: Option<Page>) -> Div {
    div().h(px(48.)).px(px(8.)).flex().items_center().child(
        round_button("m-page-back".into(), "chevronL", t)
            .on_click(cx.listener(move |this, _, _, cx| this.set(cx, |s| s.page = to)))
            .test_support(),
    )
}

fn page_title(title: &str, t: &Tokens) -> Div {
    div()
        .px(px(18.))
        .pb(px(12.))
        .text_size(px(24.))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(t.text)
        .child(title.to_owned())
}

fn card(t: &Tokens) -> Div {
    div()
        .mx(px(14.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .overflow_hidden()
        .flex()
        .flex_col()
}

/// A small coloured square with an action's icon.
fn chip(a: &Act, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .rounded(px(size * 0.28))
        .bg(gpui_kit::rgb(a.colour))
        .flex()
        .items_center()
        .justify_center()
        .child(icon(a.icon, size * 0.55, gpui_kit::white()))
}

fn switch(id: &str, on: bool, t: &Tokens) -> gpui_kit::Stateful<Div> {
    div()
        .id(SharedString::from(id.to_owned()))
        .w(px(44.))
        .h(px(26.))
        .flex_none()
        .rounded(px(13.))
        .p(px(3.))
        .bg(if on { t.accent } else { t.line_strong })
        .flex()
        .when(on, |d| d.justify_end())
        .cursor_pointer()
        .child(div().size(px(20.)).rounded(px(10.)).bg(gpui_kit::white()))
}

/// The tabs and their actions; the two switches (78n, first screen).
pub fn swipe_screen(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> impl IntoElement {
    let p = &s.prefs.swipe;
    let mut lines = card(t);
    for (n, (tab, name)) in TABS.into_iter().enumerate() {
        let (left, right) = chosen(p, tab);
        let icons = |acts: Vec<&'static Act>| {
            let mut d = div().flex().gap(px(4.));
            for a in acts {
                d = d.child(chip(a, 22.));
            }
            d
        };
        lines = lines.child(
            div()
                .id(SharedString::from(format!("m-swipe-tab-{tab}")))
                .h(px(54.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(8.))
                .when(n > 0, |d| d.border_t_1().border_color(t.line))
                .cursor_pointer()
                .active(|d| d.bg(t.hover))
                .child(div().flex_1().min_w_0().child(name))
                .child(div().text_color(t.faint).child("←"))
                .child(icons(left))
                .child(div().pl(px(6.)).text_color(t.faint).child("→"))
                .child(icons(right))
                .child(icon("chevronR", 13., t.faint))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set(cx, |s| s.page = Some(Page::SwipeTab { tab, right: false }))
                }))
                .test_support(),
        );
    }
    let toggle = |id: &'static str, label: &'static str, on: bool, first: bool| {
        div()
            .h(px(54.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .when(!first, |d| d.border_t_1().border_color(t.line))
            .child(div().flex_1().child(label))
            .child(switch(id, on, t).test_support())
    };
    let full = p.full;
    let vibrate = p.vibrate;
    div()
        .id("m-swipe-page")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .child(back_bar(t, cx, None))
        .child(page_title("Swipe actions", t))
        .child(lines)
        .child(
            card(t)
                .mt(px(14.))
                .child(
                    toggle(
                        "m-swipe-full",
                        "Full swipe does the first action",
                        full,
                        true,
                    )
                    .id("m-swipe-full-line")
                    .on_click(
                        cx.listener(|this, _, _, cx| this.swipe_prefs(cx, |p| p.full = !p.full)),
                    ),
                )
                .child(
                    toggle(
                        "m-swipe-vibrate",
                        "Vibrate at the threshold",
                        vibrate,
                        false,
                    )
                    .id("m-swipe-vibrate-line")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.swipe_prefs(cx, |p| p.vibrate = !p.vibrate)
                    })),
                ),
        )
        .child(
            div()
                .mx(px(18.))
                .mt(px(10.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(tr(
                    "Kept with the vault's preferences: the same on this phone and the tablet.",
                )),
        )
}

/// A sample row for the preview: the tab's first item or contact, else a made-up line.
fn sample(s: &Session, tab: &str) -> (String, String, String) {
    match tab {
        "vault" => s
            .entries
            .first()
            .map(|e| {
                (
                    e.name.chars().next().map(String::from).unwrap_or_default(),
                    e.name.clone(),
                    e.username.clone(),
                )
            })
            .unwrap_or_default(),
        "contacts" => s
            .contacts
            .first()
            .map(|c| (c.initials(), c.display_name(), crate::contacts::subtitle(c)))
            .unwrap_or_default(),
        "tasks" => (
            "✓".into(),
            "Send the revised quote".into(),
            tr("Today").into(),
        ),
        _ => ("P".into(), "Spring campaign".into(), tr("Page").into()),
    }
}

/// One tab's actions (78n, second screen): the preview, the side, the actions in order.
pub fn swipe_tab_screen(
    s: &Session,
    tab: &'static str,
    right: bool,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let name = TABS.iter().find(|(k, _)| *k == tab).map_or("", |(_, n)| *n);
    let (left, right_acts) = chosen(&s.prefs.swipe, tab);
    let acts = if right { right_acts } else { left };
    // The preview: a row swiped to its actions on the side shown.
    let (mark, title, sub) = sample(s, tab);
    let room = SWIPE_W * acts.len() as f32;
    let mut under = div()
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(room))
        .flex()
        .map(|d| if right { d.left_0() } else { d.right_0() });
    for a in &acts {
        under = under.child(
            div()
                .flex_1()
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
                .child(tr(a.short)),
        );
    }
    let preview = div()
        .id("m-swipe-preview")
        .mx(px(14.))
        .relative()
        .h(ROW)
        .rounded(RADIUS)
        .overflow_hidden()
        .border_1()
        .border_color(t.line)
        .child(under)
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                // The row's room beside its actions, its content kept whole.
                .left(px(if right { room } else { 0. }))
                .right(px(if right { 0. } else { room }))
                .bg(t.surface)
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .size(px(34.))
                        .flex_none()
                        .rounded(px(9.))
                        .bg(t.raised)
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(mark),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().truncate().child(title))
                        .child(
                            div()
                                .truncate()
                                .text_size(TEXT_SM)
                                .text_color(t.faint)
                                .child(sub),
                        ),
                ),
        )
        .test_support();
    let side = |id: &'static str, label: &'static str, on: bool, to_right: bool| {
        div()
            .id(id)
            .flex_1()
            .h(px(30.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(TEXT_SM)
            .cursor_pointer()
            .when(on, |d| d.bg(t.raised).text_color(t.text))
            .when(!on, |d| d.text_color(t.muted))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set(cx, |s| {
                    s.page = Some(Page::SwipeTab {
                        tab,
                        right: to_right,
                    })
                })
            }))
            .test_support()
    };
    let sides = div()
        .mx(px(14.))
        .mt(px(14.))
        .p(px(3.))
        .rounded(px(10.))
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .gap(px(3.))
        .child(side("m-side-left", "Swipe left", !right, false))
        .child(side("m-side-right", "Swipe right", right, true));
    let full = s.prefs.swipe.full;
    let mut list = card(t).mt(px(14.));
    let n_acts = acts.len();
    for (n, a) in acts.into_iter().enumerate() {
        let key = a.key;
        list = list.child(
            div()
                .id(SharedString::from(format!("m-act-line-{key}")))
                .h(px(54.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(n > 0, |d| d.border_t_1().border_color(t.line))
                .child(
                    div()
                        .w(px(14.))
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child((n + 1).to_string()),
                )
                .child(chip(a, 26.))
                .child(
                    div()
                        .id(SharedString::from(format!("m-act-pick-{n}")))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .cursor_pointer()
                        .child(div().truncate().child(tr(a.long)))
                        .when(n == 0 && full, |d| {
                            d.child(
                                div()
                                    .text_size(TEXT_SM)
                                    .text_color(t.faint)
                                    .child(tr("full swipe")),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set(cx, |s| s.sheet = Some(Sheet::SwipePick(Some(n))))
                        }))
                        .test_support(),
                )
                .when(n > 0, |d| {
                    d.child(
                        round_button(format!("m-act-up-{key}"), "chevronU", t)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.swipe_prefs(cx, |p| {
                                    let sides = p.tab_mut(tab);
                                    let side = if right {
                                        &mut sides.right
                                    } else {
                                        &mut sides.left
                                    };
                                    if let Some(i) = side.iter().position(|k| k == key)
                                        && i > 0
                                    {
                                        side.swap(i, i - 1);
                                    }
                                })
                            }))
                            .test_support(),
                    )
                })
                .child(
                    round_button(format!("m-act-remove-{key}"), "x", t)
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.swipe_pick(Some(n), None, cx)),
                        )
                        .test_support(),
                )
                .test_support(),
        );
    }
    if n_acts < SWIPE_MAX {
        list = list.child(
            div()
                .id("m-act-add")
                .h(px(50.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(n_acts > 0, |d| d.border_t_1().border_color(t.line))
                .cursor_pointer()
                .active(|d| d.bg(t.hover))
                .text_color(t.accent)
                .child(icon("plus", 15., t.accent))
                .child(div().flex_1().child(tr("Add an action")))
                .child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child(format!("up to {SWIPE_MAX}")),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set(cx, |s| s.sheet = Some(Sheet::SwipePick(None)))
                }))
                .test_support(),
        );
    }
    div()
        .id("m-swipe-tab-page")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .child(
            back_bar(t, cx, Some(Page::Swipe)).justify_between().child(
                div()
                    .id("m-swipe-reset")
                    .px(px(10.))
                    .text_size(TEXT_SM)
                    .text_color(t.muted)
                    .cursor_pointer()
                    .child(tr("Reset"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.swipe_prefs(cx, |p| {
                            *p.tab_mut(tab) = SwipePrefs::default().tab(tab).clone()
                        })
                    }))
                    .test_support(),
            ),
        )
        .child(page_title(name, t))
        .child(preview)
        .child(sides)
        .child(list)
}

/// The tab's actions to choose from (78n, third screen): each with its colour, where it is
/// used already; None empties the slot.
pub fn pick_sheet(
    s: &Session,
    slot: Option<usize>,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    let Some(Page::SwipeTab { tab, right }) = s.page else {
        return div();
    };
    let sides = s.prefs.swipe.tab(tab);
    let title = match slot {
        Some(0) => tr("First action"),
        Some(1) => tr("Second action"),
        Some(_) => tr("Third action"),
        None => tr("New action"),
    };
    let mut d = div()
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
                        .id("m-pick-cancel")
                        .text_size(TEXT_SM)
                        .text_color(t.muted)
                        .cursor_pointer()
                        .child(tr("Cancel"))
                        .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = None)))
                        .test_support(),
                )
                .child(div().text_size(TEXT_SM).text_color(t.faint).child(title)),
        )
        .child(sheet_title(
            if right {
                tr("Swipe right")
            } else {
                tr("Swipe left")
            },
            t,
        ));
    for a in catalog(tab) {
        let key = a.key;
        let used = sides
            .left
            .iter()
            .position(|k| k == key)
            .map(|i| crate::trf!("left · {}", i + 1))
            .or_else(|| {
                sides
                    .right
                    .iter()
                    .position(|k| k == key)
                    .map(|i| crate::trf!("right · {}", i + 1))
            });
        d = d.child(
            div()
                .id(SharedString::from(format!("m-pick-{key}")))
                .h(px(46.))
                .mx(px(10.))
                .px(px(12.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .active(|d| d.bg(t.hover))
                .child(chip(a, 24.))
                .child(div().flex_1().child(tr(a.long)))
                .children(used.map(|u| div().text_size(TEXT_SM).text_color(t.faint).child(u)))
                .on_click(cx.listener(move |this, _, _, cx| this.swipe_pick(slot, Some(key), cx)))
                .test_support(),
        );
    }
    if slot.is_some() {
        d = d.child(
            div()
                .id("m-pick-none")
                .h(px(46.))
                .mx(px(10.))
                .px(px(12.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .cursor_pointer()
                .text_color(t.muted)
                .child(tr("None"))
                .on_click(cx.listener(move |this, _, _, cx| this.swipe_pick(slot, None, cx)))
                .test_support(),
        );
    }
    d
}
