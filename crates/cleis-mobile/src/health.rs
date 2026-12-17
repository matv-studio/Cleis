//! Health on a phone (mockups 78d, 77a-c): four tiles two by two (Leaked, Reused, Weak, Over a
//! year), the chosen one outlined; its items under them (a password shared by several items on
//! one line), each opened in the Vault by a tap. Leaks are asked of Have I Been Pwned by the
//! start of the password's SHA-1 only (k-anonymity), when the check is on (`leak_check`, the
//! computer's setting), kept in memory as on the computer. Problems ignored on the computer
//! (`health_ignored`, D-259) stay ignored here.

use crate::app::{MobileApp, Session, Tab};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui;
use cleis_core::health::{self, Finding, Issue, Policy};
use cleis_core::{Entry, EntryId};
use gpui_kit::prelude::*;
use gpui_kit::{AppContext, Context, Div, SharedString, TestSupportExt, div, px};
use std::collections::HashMap;
use std::time::Duration;

/// The tile chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Leaked,
    Reused,
    Weak,
    Old,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Leaked, Kind::Reused, Kind::Weak, Kind::Old];

    fn key(self) -> &'static str {
        match self {
            Kind::Leaked => "leaked",
            Kind::Reused => "reused",
            Kind::Weak => "weak",
            Kind::Old => "old",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Kind::Leaked => "Leaked",
            Kind::Reused => "Reused",
            Kind::Weak => "Weak",
            Kind::Old => "Over a year",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Kind::Leaked => "drop",
            Kind::Reused => "repeat",
            Kind::Weak => "warn",
            Kind::Old => "clock",
        }
    }

    fn of(i: &Issue) -> Option<Kind> {
        match i {
            Issue::Leaked { .. } => Some(Kind::Leaked),
            Issue::Reused { .. } => Some(Kind::Reused),
            Issue::Weak => Some(Kind::Weak),
            Issue::Old => Some(Kind::Old),
            Issue::NoTwoFactor => None,
        }
    }
}

/// What is known of leaks: each item's count with the SHA-256 of the password it was for.
#[derive(Default)]
pub struct Leaks {
    pub seen: HashMap<EntryId, ([u8; 32], u64)>,
    pub running: bool,
    pub at: Option<i64>,
    /// The tests' stand-in (full SHA-1 → count): never the network then.
    pub stand_in: Option<std::collections::BTreeMap<String, u64>>,
}

/// How often an item's password was seen in leaks (`None`: not checked).
pub fn leak_count(s: &Session, e: &Entry) -> Option<u64> {
    if s.prefs.leak_check != Some(true) {
        return None;
    }
    let (h, n) = s.leaks.seen.get(&e.id)?;
    (*h == seamline_crypto::sha256(e.password.as_bytes())).then_some(*n)
}

/// The problems of the vault, those ignored on the computer left out.
pub fn findings(s: &Session) -> Vec<Finding> {
    let policy = Policy::default();
    let (mut f, _) = health::scan_with(
        &s.entries,
        |_| &policy,
        cleis_core::now(),
        |e| leak_count(s, e),
    );
    for x in &mut f {
        let Some(e) = s.entries.iter().find(|e| e.id == x.entry) else {
            continue;
        };
        let ignored = s.prefs.health_ignored.get(&e.id.to_string());
        x.issues.retain(|i| {
            Kind::of(i)
                .is_some_and(|k| !ignored.is_some_and(|g| g.covers(k.key(), e.password_changed)))
        });
    }
    f.retain(|x| !x.issues.is_empty());
    f
}

fn issue_words(issues: &[Issue]) -> String {
    let mut words = vec![];
    for i in issues {
        match i {
            Issue::Leaked { count } => words.insert(0, crate::trf!("Seen {} times", group(*count))),
            Issue::Reused { .. } => words.push(tr("reused").into()),
            Issue::Weak => words.push(tr("weak").into()),
            Issue::Old => words.push(tr("over a year").into()),
            Issue::NoTwoFactor => {}
        }
    }
    let mut s = words.join(" · ");
    if let Some(c) = s.get_mut(0..1) {
        c.make_ascii_uppercase();
    }
    s
}

/// `3 842`.
fn group(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// What the item's page says of its health (78a: "Seen 3 842 times in data leaks · Change"),
/// and whether it is a leak (red) rather than a weakness (amber).
pub fn issue_line(s: &Session, e: &Entry) -> Option<(String, bool)> {
    let f = findings(s).into_iter().find(|f| f.entry == e.id)?;
    let leaked = f.issues.iter().any(|i| matches!(i, Issue::Leaked { .. }));
    let words = issue_words(&f.issues);
    Some((
        if leaked {
            format!("{words} in data leaks · Change it")
        } else {
            words
        },
        leaked,
    ))
}

fn range(
    prefix: &str,
    stand_in: Option<&std::collections::BTreeMap<String, u64>>,
) -> Result<String, String> {
    if let Some(map) = stand_in {
        return Ok(map
            .iter()
            .filter_map(|(h, n)| h.strip_prefix(prefix).map(|s| format!("{s}:{n}\r\n")))
            .collect());
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("Cleis phone")
        .build()
        .new_agent();
    agent
        .get(format!("{}{prefix}", cleis_core::pwned::RANGE))
        .header("Add-Padding", "true")
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

impl MobileApp {
    /// The passwords not asked yet asked of Have I Been Pwned, away from the interface; only
    /// with the check on.
    pub fn check_leaks(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        if s.prefs.leak_check != Some(true) || s.leaks.running {
            return;
        }
        let stand_in = s.leaks.stand_in.clone();
        let mut asks = vec![];
        for e in s
            .entries
            .iter()
            .filter(|e| e.uses_password() && !e.password.is_empty())
        {
            let h = seamline_crypto::sha256(e.password.as_bytes());
            if s.leaks.seen.get(&e.id).is_some_and(|(x, _)| *x == h) {
                continue;
            }
            let (p, suffix) = cleis_core::pwned::split(&e.password);
            asks.push((e.id, h, p, suffix));
        }
        if asks.is_empty() {
            return;
        }
        s.leaks.running = true;
        cx.notify();
        let task = cx.background_spawn(async move {
            let mut bodies: HashMap<String, Option<String>> = HashMap::new();
            let mut out = vec![];
            for (id, h, prefix, suffix) in asks {
                let body = bodies
                    .entry(prefix.clone())
                    .or_insert_with(|| range(&prefix, stand_in.as_ref()).ok());
                if let Some(b) = body {
                    out.push((id, h, cleis_core::pwned::count_in(b, &suffix)));
                }
            }
            out
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    s.leaks.running = false;
                    if !found.is_empty() {
                        s.leaks.at = Some(cleis_core::now());
                    }
                    for (id, h, n) in found {
                        s.leaks.seen.insert(id, (h, n));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// An item of Health opened in the Vault.
    pub fn open_from_health(&mut self, id: EntryId, cx: &mut Context<Self>) {
        self.set(cx, |s| {
            s.tab = Tab::Vault;
            s.page = None;
            s.open = Some(id);
            s.revealed = false;
        });
    }
}

fn clock(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|d| d.format("%H:%M").to_string())
        .unwrap_or_default()
}

/// More › Health (78d).
pub fn health_screen(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let all = findings(s);
    let count = |k: Kind| {
        all.iter()
            .filter(|f| f.issues.iter().any(|i| Kind::of(i) == Some(k)))
            .count()
    };
    let check = match (s.prefs.leak_check, s.leaks.at, s.leaks.running) {
        (Some(true), _, true) => tr("Checking leaks…").to_owned(),
        (Some(true), Some(at), _) => crate::trf!("Checked today {} · Leak check on", clock(at)),
        (Some(true), None, _) => tr("Leak check on").to_owned(),
        _ => tr("Leak check off (Settings on the computer)").to_owned(),
    };
    // Until a tile is chosen, the first that has something (leaks first).
    let kind = s
        .health_kind
        .or_else(|| Kind::ALL.into_iter().find(|k| count(*k) > 0))
        .unwrap_or_default();
    let mut tiles = div()
        .mx(px(14.))
        .mt(px(10.))
        .flex()
        .flex_wrap()
        .gap(px(10.));
    for k in Kind::ALL {
        let on = kind == k;
        let n = count(k);
        let red = k == Kind::Leaked && n > 0;
        tiles = tiles.child(
            div()
                .id(SharedString::from(format!("m-health-{}", k.key())))
                .w(gpui_kit::relative(0.47))
                .h(px(66.))
                .px(px(12.))
                .py(px(9.))
                .rounded(RADIUS)
                .bg(t.surface)
                .border_1()
                .border_color(if on { t.accent } else { t.line })
                .flex()
                .flex_col()
                .justify_between()
                .cursor_pointer()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(TEXT_SM)
                        .text_color(t.muted)
                        .child(crate::app::icon(
                            k.icon(),
                            12.,
                            if red { t.danger } else { t.muted },
                        ))
                        .child(tr(k.label())),
                )
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(n.to_string()),
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.set(cx, |s| s.health_kind = Some(k))),
                )
                .test_support(),
        );
    }
    let chosen: Vec<&Finding> = all
        .iter()
        .filter(|f| f.issues.iter().any(|i| Kind::of(i) == Some(kind)))
        .collect();
    let mut list = div().id("m-health-list").flex().flex_col();
    let mut done: Vec<EntryId> = vec![];
    for f in &chosen {
        if done.contains(&f.entry) {
            continue;
        }
        let Some(e) = s.entries.iter().find(|e| e.id == f.entry) else {
            continue;
        };
        // A password shared by several items: one line (78d "One password, 3 items").
        let (title, opens) = if kind == Kind::Reused {
            let same: Vec<&Entry> = health::using_password(&s.entries, &e.password);
            done.extend(same.iter().map(|x| x.id));
            if same.len() > 1 {
                (crate::trf!("One password, {} items", same.len()), e.id)
            } else {
                (e.name.clone(), e.id)
            }
        } else {
            done.push(e.id);
            (e.name.clone(), e.id)
        };
        let leaked = f.issues.iter().any(|i| matches!(i, Issue::Leaked { .. }));
        list = list.child(
            div()
                .id(SharedString::from(format!("m-health-item-{}", e.id)))
                .px(px(16.))
                .py(px(10.))
                .flex()
                .items_center()
                .gap(px(12.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
                .active(|d| d.bg(t.hover))
                .child(crate::item::avatar(&e.name, 34., t))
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
                                .child(title),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(TEXT_SM)
                                .text_color(if leaked { t.danger } else { t.faint })
                                .child(issue_words(&f.issues)),
                        ),
                )
                .child(crate::app::icon("chevronR", 13., t.faint))
                .on_click(cx.listener(move |this, _, _, cx| this.open_from_health(opens, cx)))
                .test_support(),
        );
    }
    if chosen.is_empty() {
        list = list.child(
            div()
                .py(px(30.))
                .flex()
                .justify_center()
                .text_color(t.faint)
                .child(tr("Nothing to fix")),
        );
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-health-back", tr("More"), t, cx, |this, cx| {
            this.set(cx, |s| s.page = None)
        }))
        .child(ui::title(tr("Health"), t))
        .child(
            div()
                .id("m-health-check")
                .px(px(18.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(check)
                .test_support(),
        )
        .child(
            div()
                .id("m-health-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
        .restrict_scroll_to_axis()
                .child(tiles)
                .child(ui::section(tr(kind.label()), t))
                .child(list)
                .child(
                    div()
                        .px(px(18.))
                        .py(px(12.))
                        .text_size(TEXT_SM)
                        .text_color(t.faint)
                        .child(tr("Leaks: Have I Been Pwned · only the start of a fingerprint leaves the phone")),
                ),
        )
}
