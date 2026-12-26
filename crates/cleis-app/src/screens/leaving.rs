//! Mockup 99 (B), 22/12/2026: an organization kept on its server only (S-13) lives in memory
//! here: what was changed and not sent yet went with Cleis when it quit, or when the whole of
//! it was locked. Cleis now sends what waits before it closes; when the server does not
//! answer, it says what would be lost and asks.
//!
//! After inactivity nobody is there to answer: the vault is locked as usual, its keys kept in
//! memory by the sending alone ([`Held`]) until the server has taken what waited. The computer
//! shutting down: one last send, without a question.

use crate::app::{CleisApp, Phase, Session};
use crate::i18n::tr;
use crate::org::Conn;
use crate::theme::Tokens;
use crate::theme::*;
use crate::ui::{BtnKind, W_MEDIUM, button, dialog_box, icon, scrim};
use cleis_core::org::{Changes, PushReply};
use cleis_store::{Vault, Waiting};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AnyWindowHandle, Context, FocusHandle, TestSupportExt, Window, div, px,
};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::search_all::Target;

/// What is done once everything is sent.
#[derive(Clone, Copy, Debug)]
pub enum Leave {
    Quit,
    /// The new version installed (its installer closes Cleis).
    Update,
    /// The vault moved to another folder: Cleis starts again.
    MoveVault,
    /// The vault kept on this computer, out of a synchronized folder (D-314).
    KeepHere,
    Lock(AnyWindowHandle),
}

/// Leaving, while something waits to be sent.
pub struct Parting {
    pub what: Leave,
    /// The organizations it waits for.
    names: String,
    pub count: usize,
    pub lines: Vec<Line>,
    /// The dialog is drawn (after a second of sending, or once it failed).
    pub shown: bool,
    /// Not sent: the question is asked.
    pub failed: bool,
    /// Why, when the server did answer.
    why: Option<String>,
    focus: FocusHandle,
    /// This sending (Try again starts another).
    round: u64,
    /// Syncs asked again in it, what waited unchanged.
    again: usize,
    held_from: u64,
}

/// A change that waits, as the dialog lists it.
pub struct Line {
    icon: &'static str,
    pub title: String,
    place: &'static str,
    at: String,
    target: Option<Target>,
}

/// What waits of a vault locked since.
#[derive(Default)]
pub struct Held {
    pub left: AtomicUsize,
    rounds: AtomicU64,
    names: String,
    now: Mutex<bool>,
    wake: Condvar,
}

/// Between two tries of what a locked vault still has to send.
const HELD_EVERY: Duration = Duration::from_secs(15);
/// Lines shown, then "+N".
const LINES: usize = 5;

/// What the organizations kept in memory only still have to send: key, name, changes.
pub fn waiting(s: &Session) -> Vec<(String, String, Vec<Waiting>)> {
    s.all_orgs()
        .filter(|o| s.vault.is_volatile_org(&o.m.key()))
        .filter_map(|o| {
            let key = o.m.key();
            let list = told(s.vault.org_waiting(&key).unwrap_or_default());
            (!list.is_empty()).then(|| (key, o.m.name.clone(), list))
        })
        .collect()
}

/// What counts as a change to someone: not my calendar's copy for the members (made again at
/// each start); a file's pieces are the file.
fn told(list: Vec<Waiting>) -> Vec<Waiting> {
    let mut out: Vec<Waiting> = vec![];
    for mut w in list.into_iter().filter(|w| w.kind != "mirror") {
        if w.kind == "blob" {
            w.kind = "page".into();
            w.id = w.id.split('.').next().unwrap_or_default().to_owned();
        }
        match out.iter_mut().find(|x| x.kind == w.kind && x.id == w.id) {
            Some(x) => x.changed = x.changed.max(w.changed),
            None => out.push(w),
        }
    }
    out
}

/// The changes of `org` to push now (16 MiB at most).
fn changes_of(vault: &Vault, org: &str) -> Changes {
    let rows = vault.org_dirty(org).unwrap_or_default();
    Changes {
        again: vault.org_again(&rows).unwrap_or_default(),
        rows,
        purged: vault.org_unsent_purges(org).unwrap_or_default(),
        ..Default::default()
    }
}

/// Everything `org` waits for, sent.
fn push_all(vault: &Vault, org: &str, conn: &mut Conn) -> Result<(), String> {
    for _ in 0..1000 {
        let c = changes_of(vault, org);
        if c.rows.is_empty() && c.purged.is_empty() {
            break;
        }
        let r: PushReply = conn.call("/v1/push", &c).map_err(|e| e.to_string())?;
        if !r.refused.is_empty() {
            cleis_autofill::log(&format!(
                "sent after locking: {} refused by the server",
                r.refused.len()
            ));
        }
        vault
            .org_pushed(&c.rows, &c.purged)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A locked vault kept until its organizations' changes are sent, then dropped (its keys
/// wiped). `first`: what it does before (the places).
pub fn hold(
    vault: Vault,
    mut jobs: Vec<(String, String, Conn)>,
    first: impl FnOnce(&mut Vault) + Send + 'static,
) -> Arc<Held> {
    let count = |v: &Vault, jobs: &[(String, String, Conn)]| -> usize {
        jobs.iter()
            .map(|(k, ..)| told(v.org_waiting(k).unwrap_or_default()).len())
            .sum()
    };
    let held = Arc::new(Held {
        left: AtomicUsize::new(count(&vault, &jobs)),
        names: names(jobs.iter().map(|j| j.1.as_str())),
        ..Default::default()
    });
    let h = held.clone();
    std::thread::spawn(move || {
        let mut vault = vault;
        let mut first = Some(first);
        loop {
            jobs.retain_mut(|(org, _, conn)| match push_all(&vault, org, conn) {
                Ok(()) => false,
                Err(e) => {
                    cleis_autofill::log(&format!("not sent after locking: {e}"));
                    true
                }
            });
            h.left.store(count(&vault, &jobs), Ordering::SeqCst);
            h.rounds.fetch_add(1, Ordering::SeqCst);
            if let Some(f) = first.take() {
                f(&mut vault);
            }
            if jobs.is_empty() {
                h.left.store(0, Ordering::SeqCst);
                return;
            }
            let Ok(now) = h.now.lock() else { return };
            let Ok((mut now, _)) = h.wake.wait_timeout_while(now, HELD_EVERY, |n| !*n) else {
                return;
            };
            *now = false;
        }
    });
    held
}

fn names<'a>(all: impl Iterator<Item = &'a str>) -> String {
    let mut v: Vec<&str> = vec![];
    for n in all {
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v.join(", ")
}

fn line_of(s: &Session, w: &Waiting) -> Line {
    let (day, min) = crate::outlook::to_local(w.changed / 1000);
    let mut l = Line {
        icon: "clock",
        title: String::new(),
        place: "",
        at: if day == super::agenda::today() {
            cleis_core::work::clock(min)
        } else {
            crate::format::when(w.changed / 1000, cleis_core::now())
        },
        target: None,
    };
    let id = &w.id;
    match w.kind.as_str() {
        "entry" => {
            (l.icon, l.place) = ("key", "Vault");
            let all = s.entries.iter().chain(&s.trash);
            if let Some(e) = all.clone().find(|e| e.id.to_string() == *id) {
                l.title = e.name.clone();
                l.target = Some(Target::Entry(e.id));
            }
        }
        "contact" => {
            (l.icon, l.place) = ("user", "Contacts");
            if let Some(c) = s
                .contacts
                .iter()
                .chain(&s.contact_trash)
                .find(|c| c.id.to_string() == *id)
            {
                l.title = c.display_name();
                l.target = Some(Target::Contact(c.id));
            }
        }
        "event" => {
            (l.icon, l.place) = ("calendar", "Calendar");
            if let Some(e) = s.agenda.events.iter().find(|e| e.id.to_string() == *id) {
                l.title = e.title.clone();
                l.target = Some(Target::Event(e.day, e.id));
            }
        }
        "task" => {
            (l.icon, l.place) = ("checkboxOn", "Calendar");
            if let Some(k) = s.agenda.tasks.iter().find(|k| k.id.to_string() == *id) {
                l.title = k.title.clone();
                l.target = k.day.map(|d| Target::Task(d, k.id));
            }
        }
        "page" => {
            (l.icon, l.place) = ("file", "Library");
            if let Some((p, n)) = s.library.nodes.iter().find(|(p, _)| p.to_string() == *id) {
                l.title = n.meta.title.clone();
                l.target = Some(Target::Page(*p));
            }
        }
        k if k.starts_with('b') => (l.icon, l.place) = ("receipt", "Billing"),
        "reply" | "group" | "osub" => (l.icon, l.place) = ("calendar", "Calendar"),
        "clabel" | "mbox" => (l.icon, l.place) = ("user", "Contacts"),
        _ => {}
    }
    if w.erased {
        l.icon = "trash";
        l.target = None;
    }
    if l.title.trim().is_empty() {
        l.title = if w.erased {
            tr("Deleted for good").to_owned()
        } else {
            tr(crate::org::refused_kind(&w.kind)).to_owned()
        };
    }
    l
}

impl CleisApp {
    /// How many changes would be lost if Cleis quit now.
    pub fn unsent(&self) -> usize {
        self.unsent_here()
            + self
                .held
                .iter()
                .map(|h| h.left.load(Ordering::SeqCst))
                .sum::<usize>()
    }

    /// Those of the vault that is open.
    pub fn unsent_here(&self) -> usize {
        match &self.phase {
            Phase::Main(s) => waiting(s).iter().map(|w| w.2.len()).sum(),
            _ => 0,
        }
    }

    /// Quits, installs, moves or locks once what waits is sent.
    pub fn leave(&mut self, what: Leave, cx: &mut Context<Self>) {
        self.flush_edits(cx);
        self.held.retain(|h| h.left.load(Ordering::SeqCst) > 0);
        let left = match what {
            Leave::Lock(_) => self.unsent_here(),
            _ => self.unsent(),
        };
        if self.demo || left == 0 {
            self.part(what, cx);
            return;
        }
        if let Some(p) = self.parting.as_mut() {
            // Asked already (Quit chosen again in the menu): the question in front.
            p.what = what;
            p.shown = true;
            self.show_main(cx);
            cx.notify();
            return;
        }
        self.parting = Some(Parting {
            what,
            names: String::new(),
            count: left,
            lines: vec![],
            shown: false,
            failed: false,
            why: None,
            focus: cx.focus_handle(),
            round: 0,
            again: 0,
            held_from: 0,
        });
        self.parting_send(cx);
    }

    /// Sends what waits, and follows it.
    pub fn parting_send(&mut self, cx: &mut Context<Self>) {
        let held_from = self.held_rounds();
        let Some(p) = self.parting.as_mut() else {
            return;
        };
        p.round += 1;
        p.again = 0;
        p.failed = false;
        p.why = None;
        p.held_from = held_from;
        let round = p.round;
        for h in &self.held {
            if let Ok(mut n) = h.now.lock() {
                *n = true;
            }
            h.wake.notify_all();
        }
        for (key, ..) in self.session().map(|s| waiting(s)).unwrap_or_default() {
            self.in_org(&key, |a| {
                if let Some(o) = a.session().and_then(|s| s.org.as_mut()) {
                    if o.busy {
                        return;
                    }
                    o.error = None;
                }
                a.org_sync(None, cx);
            });
        }
        self.parting_said();
        cx.spawn(async move |this, cx| {
            for n in 1u64.. {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let on = this.update(cx, |a, cx| a.parting_step(round, n, cx));
                if !matches!(on, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn held_rounds(&self) -> u64 {
        self.held
            .iter()
            .map(|h| h.rounds.load(Ordering::SeqCst))
            .sum()
    }

    /// The count, the names and the lines as they are now.
    fn parting_said(&mut self) {
        let held: Vec<(String, usize)> = self
            .held
            .iter()
            .map(|h| (h.names.clone(), h.left.load(Ordering::SeqCst)))
            .filter(|h| h.1 > 0)
            .collect();
        let (mut all, mut lines) = (vec![], vec![]);
        if let Phase::Main(s) = &self.phase {
            for (_, name, list) in waiting(s) {
                all.push((name, list.len()));
                lines.extend(list.iter().map(|w| (w.changed, line_of(s, w))));
            }
        }
        lines.sort_by_key(|l| l.0);
        let Some(p) = self.parting.as_mut() else {
            return;
        };
        if !matches!(p.what, Leave::Lock(_)) {
            all.extend(held);
        }
        p.count = all.iter().map(|x| x.1).sum();
        p.names = names(all.iter().map(|x| x.0.as_str()));
        p.lines = lines.into_iter().map(|l| l.1).collect();
    }

    /// Ten times a second while leaving; `false`: over. Once the question is asked it goes on:
    /// a server that answers at last closes Cleis by itself.
    fn parting_step(&mut self, round: u64, n: u64, cx: &mut Context<Self>) -> bool {
        let Some(p) = self.parting.as_ref().filter(|p| p.round == round) else {
            return false;
        };
        let (what, asked, held_from) = (p.what, p.failed, p.held_from);
        let locking = matches!(what, Leave::Lock(_));
        if asked && !n.is_multiple_of(10) {
            return true;
        }
        let left = if locking {
            self.unsent_here()
        } else {
            self.unsent()
        };
        if left == 0 {
            self.parting = None;
            self.part(what, cx);
            return false;
        }
        if asked {
            let before = self.parting.as_ref().map(|p| p.count);
            self.parting_said();
            if before != Some(left) {
                cx.notify();
            }
            return true;
        }
        let (mut pending, mut why, mut sync) = (false, None, vec![]);
        if let Phase::Main(s) = &self.phase {
            for (key, name, _) in waiting(s) {
                let Some(o) = s.all_orgs().find(|o| o.m.key() == key) else {
                    continue;
                };
                if o.busy {
                    pending = true;
                } else if o.code.is_some() || o.pin.is_some() {
                    why = Some(crate::trf!("{} asks you to sign in again first.", name));
                } else if let Some(e) = &o.error {
                    if !unreached(e) {
                        why = Some(crate::trf!(
                            "The server of {} did not take them ({}).",
                            name,
                            crate::i18n::tr_dynamic(e)
                        ));
                    }
                } else {
                    sync.push(key);
                }
            }
        }
        if !locking
            && self.held.iter().any(|h| h.left.load(Ordering::SeqCst) > 0)
            && self.held_rounds() <= held_from
        {
            pending = true;
        }
        if !sync.is_empty()
            && let Some(p) = self.parting.as_mut()
        {
            // Sent in several parts, or changed meanwhile: again, not for ever.
            p.again += 1;
            if p.again <= 100 {
                pending = true;
                for key in sync {
                    self.in_org(&key, |a| a.org_sync(None, cx));
                }
            }
        }
        let over = !pending || n >= 300;
        let show = over || n >= 10;
        let hidden = self.parting.as_ref().is_some_and(|p| !p.shown);
        if over || show && hidden {
            self.parting_said();
            if let Some(p) = self.parting.as_mut() {
                p.shown = true;
                p.failed = over;
                p.why = why;
            }
            if hidden {
                // Cleis may be closed to its icon.
                self.show_main(cx);
            }
            cx.notify();
        }
        true
    }

    pub fn parting_stay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.parting = None;
        if let Some(f) = self.session().map(|s| s.main_focus.clone()) {
            window.focus(&f, cx);
        }
        cx.notify();
    }

    /// Quit anyway, Lock anyway: what waits is given up.
    pub fn parting_anyway(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.parting.take() else { return };
        self.let_go = true;
        self.part(p.what, cx);
        cx.notify();
    }

    fn part(&mut self, what: Leave, cx: &mut Context<Self>) {
        match what {
            Leave::Quit => {
                self.parted = true;
                // A test's application goes on.
                if !self.no_shortcuts {
                    cx.quit();
                }
            }
            Leave::Update => self.install_update_now(cx),
            Leave::MoveVault => self.move_vault_now(cx),
            Leave::KeepHere => self.keep_here_now(cx),
            Leave::Lock(w) => {
                let this = cx.entity();
                cx.defer(move |cx| {
                    let _ = cx.update_window(w, |_, window, cx| {
                        this.update(cx, |a, cx| a.lock(window, cx))
                    });
                });
            }
        }
    }

    /// What the vault about to be locked still has to send, with what sends it.
    pub fn to_hold(&mut self) -> Vec<(String, String, Conn)> {
        if std::mem::take(&mut self.let_go) || self.demo {
            return vec![];
        }
        let list = self.session().map(|s| waiting(s)).unwrap_or_default();
        list.into_iter()
            .filter_map(|(key, name, _)| {
                let conn = self.in_org(&key, |a| a.org_conn()).flatten()?;
                Some((key, name, conn))
            })
            .collect()
    }

    /// Cleis stops (the computer shuts down): one last send, three seconds at most.
    pub fn last_send(&mut self) {
        if self.no_shortcuts {
            return;
        }
        let jobs = self.to_hold();
        let Phase::Main(s) = &self.phase else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        let mut n = 0;
        for (key, _, mut conn) in jobs {
            let c = changes_of(&s.vault, &key);
            conn.client.timeout = Duration::from_secs(3);
            let tx = tx.clone();
            n += 1;
            std::thread::spawn(move || {
                let _ = tx.send(conn.call::<_, PushReply>("/v1/push", &c).is_ok());
            });
        }
        let until = std::time::Instant::now() + Duration::from_secs(3);
        for _ in 0..n {
            let left = until.saturating_duration_since(std::time::Instant::now());
            if rx.recv_timeout(left).is_err() {
                break;
            }
        }
    }
}

/// Whether a sync failed because the server could not be reached.
fn unreached(e: &str) -> bool {
    let e = e.to_lowercase();
    e.contains("reached") || e.contains("timed out") || e.contains("connection")
}

/// The dialog (99a while it is sent, 99c when it is not), over any screen.
pub fn dialog(
    app: &CleisApp,
    t: &Tokens,
    window: &mut Window,
    cx: &mut Context<CleisApp>,
) -> Option<AnyElement> {
    let p = app.parting.as_ref().filter(|p| p.shown)?;
    // Stay open holds the focus: Enter and Escape stay.
    if !p.focus.is_focused(window) {
        window.focus(&p.focus, cx);
    }
    let stay = button("leave-stay", t, BtnKind::Default, false)
        .border_2()
        .border_color(t.focus)
        .child(tr("Stay open"))
        .on_click(cx.listener(|this, _, w, cx| this.parting_stay(w, cx)))
        .test_support();
    let card = if p.failed {
        let locking = matches!(p.what, Leave::Lock(_));
        let why = p
            .why
            .clone()
            .unwrap_or_else(|| crate::trf!("The server of {} does not answer.", p.names));
        let lost = if locking {
            tr("Locking now loses them.")
        } else {
            tr("Quitting now loses them.")
        };
        let mut list = div()
            .border_1()
            .border_color(t.line)
            .rounded(RADIUS_MD)
            .overflow_hidden()
            .bg(t.surface)
            .flex()
            .flex_col();
        for (i, l) in p.lines.iter().take(LINES).enumerate() {
            let target = l.target.clone();
            list = list.child(
                div()
                    .id(gpui_kit::SharedString::from(format!("leave-line-{i}")))
                    .h(px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .when(i > 0, |d| d.border_t_1().border_color(t.line))
                    .child(icon(l.icon, 14., t.text_muted))
                    .child(div().truncate().child(l.title.clone()))
                    .child(
                        div()
                            .flex_none()
                            .text_size(TEXT_SM)
                            .text_color(t.text_muted)
                            .child(tr(l.place)),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .text_size(TEXT_SM)
                            .text_color(t.text_muted)
                            .child(l.at.clone()),
                    )
                    .when_some(target, |d, target| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(t.surface_raised))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.parting_stay(w, cx);
                                this.open_target(target.clone(), w, cx);
                            }))
                    })
                    .test_support(),
            );
        }
        if p.lines.len() > LINES {
            list = list.child(
                div()
                    .h(px(28.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(t.line)
                    .text_size(TEXT_SM)
                    .text_color(t.text_muted)
                    .child(format!("+{}", p.lines.len() - LINES)),
            );
        }
        dialog_box(t)
            .w(px(500.))
            .child(
                div()
                    .text_size(TEXT_LG)
                    .line_height(px(20.))
                    .font_weight(W_MEDIUM)
                    .child(crate::i18n::plural(
                        p.count,
                        "{} change is not sent yet",
                        "{} changes are not sent yet",
                    )),
            )
            .child(
                div()
                    .text_color(t.text_muted)
                    .child(format!("{why} {lost}")),
            )
            .when(!p.lines.is_empty(), |d| d.child(list))
            .child(
                div()
                    .pt(px(8.))
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(stay)
                    .child(
                        button("leave-again", t, BtnKind::Default, false)
                            .child(icon("sync", 14., t.text))
                            .child(tr("Try again"))
                            .on_click(cx.listener(|this, _, _, cx| this.parting_send(cx)))
                            .test_support(),
                    )
                    .child(
                        button("leave-anyway", t, BtnKind::Danger, false)
                            .child(if locking {
                                tr("Lock anyway")
                            } else {
                                tr("Quit anyway")
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.parting_anyway(cx)))
                            .test_support(),
                    ),
            )
    } else {
        dialog_box(t).w(px(470.)).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(icon("sync", 16., t.accent_text))
                .child(div().flex_1().min_w_0().child(if p.count == 1 {
                    crate::trf!("Sending {} change to {}…", p.count, p.names)
                } else {
                    crate::trf!("Sending {} changes to {}…", p.count, p.names)
                }))
                .child(stay),
        )
    };
    Some(
        scrim(t)
            .child(
                div()
                    .id("leave-dialog")
                    .occlude()
                    .track_focus(&p.focus)
                    .on_key_down(
                        cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                            if matches!(ev.keystroke.key.as_str(), "escape" | "enter") {
                                this.parting_stay(window, cx);
                                cx.stop_propagation();
                            }
                        }),
                    )
                    .child(card)
                    .test_support(),
            )
            .into_any_element(),
    )
}

/// The demo's dialog (captures): `leave`, `leave-lock`, `leave-sending`.
pub fn demo(app: &mut CleisApp, which: &str, window: &Window, cx: &mut Context<CleisApp>) {
    let focus = cx.focus_handle();
    let Some(s) = app.session() else { return };
    let now = cleis_core::now() * 1000;
    let w = |kind: &str, id: String, ago: i64| Waiting {
        kind: kind.into(),
        id,
        changed: now - ago * 60_000,
        erased: false,
    };
    let mut list = vec![];
    if let Some(c) = s.contacts.first() {
        list.push(w("contact", c.id.to_string(), 9));
    }
    if let Some(e) = s.agenda.events.iter().find(|e| e.outside.is_none()) {
        list.push(w("event", e.id.to_string(), 6));
    }
    if let Some((id, _)) = s.library.nodes.iter().find(|(_, n)| {
        n.meta.kind == cleis_core::library::NodeKind::Page && n.meta.trashed.is_none()
    }) {
        list.push(w("page", id.to_string(), 2));
    }
    let lines: Vec<Line> = list.iter().map(|w| line_of(s, w)).collect();
    app.parting = Some(Parting {
        what: if which == "leave-lock" {
            Leave::Lock(window.window_handle())
        } else {
            Leave::Quit
        },
        names: "Example Studio".into(),
        count: lines.len(),
        lines,
        shown: true,
        failed: which != "leave-sending",
        why: None,
        focus,
        round: 0,
        again: 0,
        held_from: 0,
    });
}
