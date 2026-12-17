//! The Calendar tab (mockups 78c and 78j, validated 15/12/2026): Day (the week on top, the day's
//! events and tasks below), Week (the days listed), Month (dots for the days, the day tapped
//! listed under it), in one switch; an event, a task; My tasks (by when: overdue, today, later,
//! no date; ticked with a tap). The calendars shown come from the place button, tasks and
//! weekends from Filters (78f). Team (who is busy) waits for the organizations on the phone.
//! A sideways swipe over the week or the month goes to the next or the previous one.

use crate::app::{MobileApp, Session, icon, round_button, sheet_line, sheet_title};
use crate::i18n::tr;
use crate::theme::*;
use crate::work_form::FormKind;
use cleis_core::work::{self, Colour, Event, Repeat, Task};
use cleis_core::{EventId, TaskId};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Hsla, SharedString, TestSupportExt, div, px};
use std::collections::BTreeSet;

/// The key of My calendar (the vault's own events); an account's or a link's is its
/// `OutsideCal::key`.
pub const MINE: &str = "mine";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalView {
    Day,
    Week,
    Month,
    /// Who is busy (78j), with an organization.
    Team,
}

impl CalView {
    pub const ALL: [CalView; 4] = [CalView::Day, CalView::Week, CalView::Month, CalView::Team];

    pub fn label(self) -> &'static str {
        match self {
            CalView::Day => "Day",
            CalView::Week => "Week",
            CalView::Month => "Month",
            CalView::Team => "Team",
        }
    }
}

/// What My tasks lists (78j).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskSpan {
    Today,
    Week,
    All,
}

impl TaskSpan {
    pub const ALL: [TaskSpan; 3] = [TaskSpan::Today, TaskSpan::Week, TaskSpan::All];

    pub fn label(self) -> &'static str {
        match self {
            TaskSpan::Today => "Today",
            TaskSpan::Week => "Week",
            TaskSpan::All => "All",
        }
    }
}

/// An event (on the day it was tapped) or a task, open over the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opened {
    Event(EventId, i64),
    Task(TaskId),
}

/// The Calendar tab's state.
#[derive(Clone, Debug, PartialEq)]
pub struct CalUi {
    pub view: CalView,
    /// The day chosen (tapped in the week or the month).
    pub day: i64,
    /// Calendars not shown (`MINE` or an outside calendar's key).
    pub hidden: BTreeSet<String>,
    /// Tasks shown with the events (Filters).
    pub tasks: bool,
    /// Saturdays and Sundays shown (Filters).
    pub weekends: bool,
    pub open: Option<Opened>,
    /// My tasks open, and what it lists.
    pub my_tasks: Option<TaskSpan>,
    /// Pointer x where a press on the week or the month started (a swipe to the next one).
    pub drag: Option<f32>,
    /// The month the date sheet shows when it moves a task (a day in it).
    pub pick_month: Option<i64>,
    /// Team (78j): a group shown (`None`: everyone), people left out, a person's day tapped.
    pub team: Option<cleis_core::GroupId>,
    pub team_hidden: BTreeSet<cleis_core::MemberId>,
    pub team_day: Option<(cleis_core::MemberId, i64)>,
}

impl CalUi {
    /// As the computer shows it: its hidden calendars and its Tasks filter.
    pub fn new(today: i64, prefs: &cleis_core::settings::Preferences) -> Self {
        Self {
            view: CalView::Day,
            day: today,
            hidden: prefs
                .calendar
                .outside
                .iter()
                .filter(|c| !c.shown)
                .map(|c| c.key.clone())
                .collect(),
            tasks: !prefs.calendar.no_tasks,
            weekends: true,
            open: None,
            my_tasks: None,
            drag: None,
            pick_month: None,
            team: None,
            team_hidden: BTreeSet::new(),
            team_day: None,
        }
    }

    /// The count shown on the Filters button.
    pub fn filters(&self) -> usize {
        if self.view == CalView::Team {
            return self.team_hidden.len();
        }
        usize::from(!self.tasks) + usize::from(!self.weekends)
    }
}

/// A calendar the phone shows.
pub struct Cal {
    pub key: String,
    pub name: String,
    pub colour: Hsla,
}

/// Today, here.
pub fn local_today() -> i64 {
    use chrono::Datelike;
    let d = chrono::Local::now().date_naive();
    work::days(i64::from(d.year()), d.month(), d.day())
}

fn colour_hex(c: Colour) -> Option<u32> {
    Some(match c {
        Colour::None | Colour::Accent => return None,
        Colour::Teal => 0x4fc3d1,
        Colour::Purple => 0xa684ff,
        Colour::Blue => 0x7fb0ff,
        Colour::Green => 0x7fd6a3,
        Colour::Orange => 0xf3aa55,
        Colour::Pink => 0xe98bb5,
    })
}

fn hue(t: &Tokens, c: Colour) -> Option<Hsla> {
    match c {
        Colour::None => None,
        Colour::Accent => Some(t.accent),
        c => colour_hex(c).map(|v| gpui_kit::rgb(v).into()),
    }
}

/// My calendar (unless the vault has none, D-214) and the accounts' and links' calendars used
/// in Cleis, as the computer lists them.
pub fn calendars(s: &Session, t: &Tokens) -> Vec<Cal> {
    let mut v = Vec::new();
    if !s.prefs.calendar.no_local || s.events.iter().any(|e| cal_key(s, e) == MINE) {
        v.push(Cal {
            key: MINE.into(),
            name: tr("My calendar").into(),
            colour: t.accent,
        });
    }
    for c in s.prefs.calendar.outside.iter().filter(|c| c.used) {
        v.push(Cal {
            key: c.key.clone(),
            name: c.rename.clone().unwrap_or_else(|| c.name.clone()),
            colour: c
                .own
                .as_deref()
                .and_then(parse_hex)
                .or_else(|| hue(t, c.colour))
                .unwrap_or(t.muted),
        });
    }
    // The organizations' calendars (D-149): the team's events and those one is in.
    for (space, name, _) in &s.org_cals {
        v.push(Cal {
            key: org_key(*space),
            name: name.clone(),
            colour: gpui_kit::rgb(0x7fb0ff).into(),
        });
    }
    v
}

fn org_key(space: cleis_core::SpaceId) -> String {
    format!("org:{space}")
}

/// The calendar an event belongs to: an account's or a link's, an organization's, or mine.
pub fn cal_key(s: &Session, e: &Event) -> String {
    if let Some(o) = &e.outside {
        return o.calendar.clone();
    }
    if s.org_cals.iter().any(|(sp, _, _)| *sp == e.space) {
        return org_key(e.space);
    }
    MINE.into()
}

/// Whether an event of an organization's calendar is on this member's: the team's, or one
/// they are in (always true elsewhere).
fn for_me(s: &Session, e: &Event) -> bool {
    match s.org_cals.iter().find(|(sp, _, _)| *sp == e.space) {
        Some((_, _, me)) => e.team || e.involves(*me),
        None => true,
    }
}

/// Whether a task is this member's: an organization's assigned to them (or theirs with no
/// one assigned), or any of the vault's own.
pub fn my_task(s: &Session, t: &Task) -> bool {
    match s.org_cals.iter().find(|(sp, _, _)| *sp == t.space) {
        Some((_, _, me)) => {
            t.assignees.contains(&work::Person::Member(*me))
                || t.assignees.is_empty() && t.author == Some(*me)
        }
        None => true,
    }
}

/// An event's colour: its own, else its calendar's.
pub fn event_colour(s: &Session, cals: &[Cal], t: &Tokens, e: &Event) -> Hsla {
    let k = cal_key(s, e);
    hue(t, e.colour)
        .or_else(|| cals.iter().find(|c| c.key == k).map(|c| c.colour))
        .unwrap_or(t.accent)
}

/// The events of a day in the calendars shown: the whole-day ones first, then by start.
pub fn day_events<'a>(s: &'a Session, cals: &[Cal], day: i64) -> Vec<&'a Event> {
    let mut v: Vec<&Event> = s
        .events
        .iter()
        .filter(|e| e.on(day) && for_me(s, e))
        .filter(|e| {
            let k = cal_key(s, e);
            !s.cal.hidden.contains(&k) && cals.iter().any(|c| c.key == k)
        })
        .collect();
    v.sort_by_key(|e| (e.start.is_some(), e.start, e.title.clone()));
    v
}

/// The tasks of a day, when tasks are shown.
pub fn day_tasks(s: &Session, day: i64) -> Vec<&Task> {
    if !s.cal.tasks {
        return Vec::new();
    }
    let mut v: Vec<&Task> = s
        .tasks
        .iter()
        .filter(|t| t.on(day) && my_task(s, t))
        .collect();
    v.sort_by_key(|t| (t.done.is_some(), t.time.is_none(), t.time, t.title.clone()));
    v
}

/// The days of the week holding `day`, weekends left out when they are hidden.
pub fn week_days(s: &Session, day: i64) -> Vec<i64> {
    let monday = work::week_start(day);
    (0..7)
        .map(|k| monday + k)
        .filter(|d| s.cal.weekends || work::weekday(*d) < 5)
        .collect()
}

/// `Monday 15 December`.
pub fn day_long(day: i64) -> String {
    let (_, m, d) = work::ymd(day);
    format!(
        "{} {d} {}",
        crate::i18n::weekday_long(work::weekday(day)),
        crate::i18n::month_in(m)
    )
}

/// `Mon 15 Dec`.
pub fn day_short(day: i64) -> String {
    let (_, m, d) = work::ymd(day);
    format!(
        "{} {d} {}",
        crate::i18n::weekday(work::weekday(day)),
        crate::i18n::month_abbr(m)
    )
}

/// `Mon 15 Dec · 11:30 – 12:00`, `Mon 15 Dec · All day`, `Mon 15 – Wed 17 Dec`.
pub fn when_line(e: &Event) -> String {
    let times = match (e.start, e.end) {
        (Some(a), Some(b)) => format!("{} – {}", work::clock(a), work::clock(b)),
        (Some(a), None) => work::clock(a),
        _ => tr("All day").into(),
    };
    if e.spans() {
        let first = match e.start {
            Some(a) => format!("{} {}", day_short(e.day), work::clock(a)),
            None => day_short(e.day),
        };
        let last = match e.end {
            Some(b) => format!("{} {}", day_short(e.end_day), work::clock(b)),
            None => day_short(e.end_day),
        };
        return format!("{first} – {last}");
    }
    format!("{} · {times}", day_short(e.day))
}

/// The title: the month of the day chosen (and its year when it is not this one).
fn month_title(s: &Session) -> String {
    let (y, m, _) = work::ymd(s.cal.day);
    let (ty, _, _) = work::ymd(s.today);
    if y == ty {
        crate::i18n::month(m)
    } else {
        format!("{} {y}", crate::i18n::month(m))
    }
}

/// The same day of the month `by` months away (the last day of a shorter month).
fn add_months(day: i64, by: i64) -> i64 {
    let (y, m, d) = work::ymd(day);
    let n = y * 12 + i64::from(m) - 1 + by;
    let (y, m) = (n.div_euclid(12), n.rem_euclid(12) as u32 + 1);
    work::days(y, m, d.min(work::month_len(y, m)))
}

/// Names of the people of an event, from the vault's contacts.
fn people_names(s: &Session, e: &Event) -> Vec<String> {
    e.people
        .iter()
        .filter_map(|p| match p {
            work::Person::Contact(id) => s
                .contacts
                .iter()
                .find(|c| c.id == *id)
                .map(|c| c.display_name()),
            work::Person::Member(m) => s
                .orgs
                .iter()
                .flat_map(|o| o.members.iter())
                .find(|(id, _)| id == m)
                .map(|(_, n)| n.clone()),
        })
        .collect()
}

/// Where an event takes place: typed on it, else as its account says.
pub fn place_of(e: &Event) -> Option<String> {
    Some(e.place.clone())
        .filter(|p| !p.trim().is_empty())
        .or_else(|| e.outside.as_ref().and_then(|o| o.place.clone()))
        .filter(|p| !p.trim().is_empty())
}

/// `15 min before`, `1h before`, `At the start`.
fn reminder_label(mins: u16) -> String {
    match mins {
        0 => tr("At the start").into(),
        m => crate::trf!("{} before", work::duration(u32::from(m))),
    }
}

impl MobileApp {
    pub fn cal(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut CalUi)) {
        self.set(cx, |s| f(&mut s.cal));
    }

    /// The next or the previous week (Day, Week) or month.
    pub fn cal_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        self.cal(cx, |c| {
            let by = if forward { 1 } else { -1 };
            c.day = match c.view {
                CalView::Month => add_months(c.day, by),
                _ => c.day + 7 * by,
            };
        });
    }

    /// A press on the week or the month lifted: far enough sideways, the next or previous one.
    pub fn cal_drag_end(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(from) = s.cal.drag.take() else {
            return;
        };
        let dx = x - from;
        if dx.abs() > 60. {
            self.cal_step(dx < 0., cx);
        }
    }

    fn save_task(&mut self, mut task: Task, said: Option<&str>, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        task.updated = cleis_core::now();
        let saved = s.vault.put_task(&task);
        s.dirty = true;
        if saved.is_ok() {
            match s.tasks.iter_mut().find(|t| t.id == task.id) {
                Some(t) => *t = task,
                None => s.tasks.push(task),
            }
        }
        let msg = match (saved, said) {
            (Err(_), _) => Some("Not saved"),
            (Ok(()), m) => m,
        };
        if let Some(m) = msg {
            self.say(m, cx);
        }
        cx.notify();
    }

    /// A task ticked, or unticked.
    pub fn task_done(&mut self, id: TaskId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(mut task) = s.tasks.iter().find(|t| t.id == id).cloned() else {
            return;
        };
        task.done = match task.done {
            Some(_) => None,
            None => Some(cleis_core::now()),
        };
        self.save_task(task, None, cx);
    }

    /// A task moved to tomorrow (its span kept).
    pub fn task_tomorrow(&mut self, id: TaskId, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let tomorrow = s.today + 1;
        let Some(mut task) = s.tasks.iter().find(|t| t.id == id).cloned() else {
            return;
        };
        let span = task.span();
        task.day = Some(tomorrow);
        task.end_day = (span > 0).then_some(tomorrow + span);
        self.save_task(task, Some("Moved to tomorrow"), cx);
    }

    /// A subtask ticked, or unticked.
    pub fn subtask_done(&mut self, id: TaskId, n: usize, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(mut task) = s.tasks.iter().find(|t| t.id == id).cloned() else {
            return;
        };
        if let Some(st) = task.subtasks.get_mut(n) {
            st.done = !st.done;
            self.save_task(task, None, cx);
        }
    }
}

/// The tab, or what is open over it.
pub fn calendar_screen(
    s: &Session,
    t: &Tokens,
    window: &mut gpui_kit::Window,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    let width = f32::from(window.viewport_size().width);
    match s.cal.open {
        Some(Opened::Event(id, day)) => {
            if let Some(e) = s.events.iter().find(|e| e.id == id) {
                return event_screen(s, e, day, t, cx).into_any_element();
            }
        }
        Some(Opened::Task(id)) => {
            if let Some(task) = s.tasks.iter().find(|x| x.id == id) {
                return task_screen(s, task, t, cx).into_any_element();
            }
        }
        None => {}
    }
    if let Some(span) = s.cal.my_tasks {
        return my_tasks_screen(s, span, width, t, cx).into_any_element();
    }
    let cals = calendars(s, t);
    let body = match s.cal.view {
        CalView::Day => day_view(s, &cals, width, t, cx),
        CalView::Week => week_view(s, &cals, t, cx),
        CalView::Month => month_view(s, &cals, width, t, cx),
        CalView::Team => crate::team::team_view(s, t, cx),
    };
    let views: Vec<CalView> = CalView::ALL
        .into_iter()
        .filter(|v| *v != CalView::Team || crate::team::has_team(s))
        .collect();
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(header(
            &if s.cal.view == CalView::Team {
                "Team".to_owned()
            } else {
                month_title(s)
            },
            "m-cal-title",
            s,
            t,
            cx,
        ))
        .child(switch(
            views.iter().map(|v| (tr(v.label()), s.cal.view == *v)),
            "m-cal-view",
            |n| {
                let v = views[n];
                move |this: &mut MobileApp, cx: &mut Context<MobileApp>| {
                    this.cal(cx, |c| c.view = v)
                }
            },
            t,
            cx,
        ))
        .child(body)
        .into_any_element()
}

/// The big title and, on the right, My tasks.
fn header(
    title: &str,
    id: &str,
    s: &Session,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let open = s.tasks.iter().filter(|x| x.done.is_none()).count();
    div()
        .px(px(18.))
        .pt(px(14.))
        .pb(px(6.))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .id(SharedString::from(id.to_owned()))
                .text_size(TITLE)
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(title.to_owned())
                .test_support(),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .when(s.cal.my_tasks.is_none(), |d| {
                    d.child(
                        div()
                            .id("m-my-tasks")
                            .h(px(34.))
                            .px(px(12.))
                            .rounded(px(17.))
                            .bg(t.raised)
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(TEXT_SM)
                            .cursor_pointer()
                            .active(|d| d.bg(t.hover))
                            .child(icon("checkbox", 14., t.text))
                            .child(tr("My tasks"))
                            .when(open > 0, |d| {
                                d.child(div().text_color(t.faint).child(open.to_string()))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cal(cx, |c| c.my_tasks = Some(TaskSpan::Today))
                            }))
                            .test_support(),
                    )
                })
                .child(
                    div()
                        .id("m-cal-new")
                        .size(px(34.))
                        .rounded(px(17.))
                        .bg(t.raised)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .active(|d| d.bg(t.hover))
                        .child(icon("plus", 16., t.text))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let task = this.session().is_some_and(|s| s.cal.my_tasks.is_some());
                            let kind = if task {
                                FormKind::Task
                            } else {
                                FormKind::Event
                            };
                            this.open_form(kind, None, None, window, cx)
                        }))
                        .test_support(),
                ),
        )
}

/// One choice among a few, the one chosen on a raised pill (78j).
fn switch<'a, F, A>(
    options: impl Iterator<Item = (&'a str, bool)>,
    id: &str,
    act: F,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement
where
    F: Fn(usize) -> A,
    A: Fn(&mut MobileApp, &mut Context<MobileApp>) + 'static,
{
    let mut row = div()
        .mx(px(14.))
        .mb(px(8.))
        .h(px(34.))
        .p(px(2.))
        .flex()
        .gap(px(2.));
    for (n, (label, on)) in options.enumerate() {
        let a = act(n);
        row = row.child(
            div()
                .id(SharedString::from(format!("{id}-{}", label.to_lowercase())))
                .flex_1()
                .rounded(px(9.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(TEXT_SM)
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(t.raised)
                        .text_color(t.text)
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.text_color(t.muted))
                .child(label.to_owned())
                .on_click(cx.listener(move |this, _, _, cx| a(this, cx)))
                .test_support(),
        );
    }
    row
}

/// The week, a day tapped chosen (Day).
fn week_strip(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> impl IntoElement {
    let mut heads = div().flex();
    let mut nums = div().flex();
    for day in week_days(s, s.cal.day) {
        let (_, _, d) = work::ymd(day);
        let chosen = day == s.cal.day;
        let today = day == s.today;
        heads = heads.child(
            div()
                .flex_1()
                .flex()
                .justify_center()
                .text_size(px(11.))
                .text_color(t.faint)
                .child(crate::i18n::weekday_letter(work::weekday(day))),
        );
        nums = nums.child(
            div()
                .id(SharedString::from(format!("m-day-{day}")))
                .flex_1()
                .flex()
                .justify_center()
                .cursor_pointer()
                .child(
                    div()
                        .size(px(32.))
                        .rounded(px(16.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(chosen, |d| {
                            d.bg(t.accent)
                                .text_color(gpui_kit::white())
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        })
                        .when(today && !chosen, |d| {
                            d.border_1().border_color(t.accent).text_color(t.text)
                        })
                        .child(d.to_string()),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.cal(cx, |c| c.day = day)))
                .test_support(),
        );
    }
    swiped(
        div()
            .id("m-week")
            .px(px(10.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(heads)
            .child(nums),
        cx,
    )
}

/// A press here can swipe to the next or previous week or month.
fn swiped(el: gpui_kit::Stateful<Div>, cx: &mut Context<MobileApp>) -> impl IntoElement {
    el.on_mouse_down(
        gpui_kit::MouseButton::Left,
        cx.listener(|this, ev: &gpui_kit::MouseDownEvent, _, _| {
            if let Some(s) = this.session() {
                s.cal.drag = Some(f32::from(ev.position.x));
            }
        }),
    )
    .test_support()
}

/// The week on top, the day chosen below: its events, then its tasks (78c).
fn day_view(
    s: &Session,
    cals: &[Cal],
    width: f32,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    let day = s.cal.day;
    let events = day_events(s, cals, day);
    let tasks = day_tasks(s, day);
    let mut list = div()
        .id("m-day-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .child(label_line(&day_long(day), t));
    if events.is_empty() && tasks.is_empty() {
        list = list.child(
            div()
                .id("m-day-empty")
                .px(px(18.))
                .py(px(16.))
                .text_color(t.faint)
                .child(tr("Nothing planned"))
                .test_support(),
        );
    }
    for e in events {
        list = list.child(timed_card(s, cals, e, day, t, cx));
    }
    if !tasks.is_empty() {
        list = list.child(label_line(tr("Tasks"), t));
        for task in tasks {
            list = list.child(task_row(s, task, width, t, cx));
        }
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(week_strip(s, t, cx))
        .child(list)
        .into_any_element()
}

fn label_line(text: &str, t: &Tokens) -> Div {
    let text = &*crate::i18n::tr_owned(text);
    div()
        .px(px(18.))
        .pt(px(12.))
        .pb(px(6.))
        .text_size(TEXT_SM)
        .text_color(t.faint)
        .child(text.to_owned())
}

/// An event with its time on the left (Day, Month).
fn timed_card(
    s: &Session,
    cals: &[Cal],
    e: &Event,
    day: i64,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let time = match e.start {
        Some(a) if e.day == day || !e.spans() => work::clock(a),
        _ => tr("All day").into(),
    };
    div()
        .px(px(14.))
        .py(px(4.))
        .flex()
        .gap(px(10.))
        .child(
            div()
                .w(px(44.))
                .pt(px(8.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(time),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(event_card(s, cals, e, day, t, cx)),
        )
}

/// An event's card: its colour on the edge, its title, where and with whom.
fn event_card(
    s: &Session,
    cals: &[Cal],
    e: &Event,
    day: i64,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let colour = event_colour(s, cals, t, e);
    let mut sub: Vec<String> = Vec::new();
    if let Some(p) = place_of(e) {
        sub.push(p);
    }
    let people = people_names(s, e);
    if !people.is_empty() {
        sub.push(people.join(", "));
    }
    if sub.is_empty() {
        sub.push(
            cals.iter()
                .find(|c| c.key == cal_key(s, e))
                .map(|c| c.name.clone())
                .unwrap_or_default(),
        );
    }
    let id = e.id;
    div()
        .id(SharedString::from(format!("m-event-{id}")))
        .rounded(px(10.))
        .bg(colour.opacity(0.16))
        .border_l_2()
        .border_color(colour)
        .px(px(12.))
        .py(px(8.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .cursor_pointer()
        .active(|d| d.bg(colour.opacity(0.26)))
        .child(
            div()
                .truncate()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(e.title.clone()),
        )
        .child(
            div()
                .truncate()
                .text_size(TEXT_SM)
                .text_color(t.muted)
                .child(sub.join(" · ")),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.cal(cx, |c| c.open = Some(Opened::Event(id, day)))
        }))
        .test_support()
}

/// A task: its box ticked with a tap, its title, when and its subtasks; it swipes (78n).
fn task_row(
    s: &Session,
    task: &Task,
    width: f32,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let id = task.id;
    let done = task.done.is_some();
    let overdue = task.overdue(s.today);
    let mut sub: Vec<String> = Vec::new();
    if (overdue || s.cal.my_tasks.is_some())
        && let Some(d) = task.day.filter(|d| *d != s.today)
    {
        sub.push(day_short(d));
    }
    if !task.subtasks.is_empty() {
        sub.push(crate::trf!(
            "{}/{} subtasks",
            task.subtasks_done(),
            task.subtasks.len()
        ));
    }
    let meta = task.meta();
    let front = div()
        .id(SharedString::from(format!("m-task-{id}")))
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .id(SharedString::from(format!("m-tick-{id}")))
                .size(px(30.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                // The box ticks; the row under it opens the task.
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                .child(icon(
                    if done { "checkboxOn" } else { "checkbox" },
                    18.,
                    if done { t.accent } else { t.muted },
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.task_done(id, cx)))
                .test_support(),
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
                        .when(done, |d| d.line_through().text_color(t.faint))
                        .child(task.title.clone()),
                )
                .when(!sub.is_empty(), |d| {
                    d.child(
                        div()
                            .truncate()
                            .text_size(TEXT_SM)
                            .text_color(if overdue { t.danger } else { t.faint })
                            .child(sub.join(" · ")),
                    )
                }),
        )
        .when(!meta.is_empty(), |d| {
            d.child(div().text_size(TEXT_SM).text_color(t.faint).child(meta))
        });
    crate::swipe::row(s, crate::swipe::RowId::Task(id), front, width, t, cx)
}

/// The days of the week listed, each with its events and tasks (78j: the week with hours is
/// too narrow for a phone).
fn week_view(s: &Session, cals: &[Cal], t: &Tokens, cx: &mut Context<MobileApp>) -> AnyElement {
    let mut list = div()
        .id("m-week-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .pb(px(12.));
    for day in week_days(s, s.cal.day) {
        let events = day_events(s, cals, day);
        let tasks = day_tasks(s, day);
        let (_, _, d) = work::ymd(day);
        let today = day == s.today;
        let mut block = div()
            .id(SharedString::from(format!("m-wday-{day}")))
            .px(px(14.))
            .py(px(8.))
            .flex()
            .gap(px(12.))
            .border_b_1()
            .border_color(t.line)
            .child(
                div()
                    .w(px(38.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if today { t.text } else { t.faint })
                            .child(crate::i18n::weekday(work::weekday(day))),
                    )
                    .child(
                        div()
                            .size(px(30.))
                            .rounded(px(15.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(TEXT_LG)
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .when(today, |d| d.bg(t.accent).text_color(gpui_kit::white()))
                            .child(d.to_string()),
                    ),
            );
        let mut col = div().flex_1().min_w_0().flex().flex_col().gap(px(6.));
        if events.is_empty() && tasks.is_empty() {
            col = col.child(div().pt(px(8.)).text_color(t.faint).child("—"));
        }
        for e in events {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(event_card(s, cals, e, day, t, cx))
                    .child(
                        div()
                            .pl(px(2.))
                            .text_size(px(11.))
                            .text_color(t.faint)
                            .child(e.meta()),
                    ),
            );
        }
        for task in tasks {
            let id = task.id;
            let done = task.done.is_some();
            col = col.child(
                div()
                    .id(SharedString::from(format!("m-wtask-{id}")))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .child(icon(
                        if done { "checkboxOn" } else { "checkbox" },
                        15.,
                        if done { t.accent } else { t.muted },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(TEXT_SM)
                            .when(done, |d| d.line_through().text_color(t.faint))
                            .child(task.title.clone()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.cal(cx, |c| c.open = Some(Opened::Task(id)))
                    }))
                    .test_support(),
            );
        }
        block = block.child(col);
        list = list.child(block);
    }
    swiped(
        div()
            .id("m-week-area")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(list),
        cx,
    )
    .into_any_element()
}

/// The month: dots for the days, the day tapped listed under it (78j).
fn month_view(
    s: &Session,
    cals: &[Cal],
    width: f32,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    let (y, m, _) = work::ymd(s.cal.day);
    let first = work::days(y, m, 1);
    let last = first + i64::from(work::month_len(y, m)) - 1;
    let start = work::week_start(first);
    let end = work::week_start(last) + 6;
    let cols: Vec<u32> = (0..7).filter(|w| s.cal.weekends || *w < 5).collect();
    let mut grid = div().px(px(10.)).flex().flex_col();
    let mut heads = div().flex().pb(px(4.));
    for w in &cols {
        heads = heads.child(
            div()
                .flex_1()
                .flex()
                .justify_center()
                .text_size(px(11.))
                .text_color(t.faint)
                .child(crate::i18n::weekday_letter(*w)),
        );
    }
    grid = grid.child(heads);
    let mut week = start;
    while week <= end {
        let mut row = div().flex().border_t_1().border_color(t.line);
        for w in &cols {
            let day = week + i64::from(*w);
            let (_, dm, dd) = work::ymd(day);
            let inside = dm == m;
            let chosen = day == s.cal.day;
            let today = day == s.today;
            let mut dots: Vec<Hsla> = day_events(s, cals, day)
                .iter()
                .map(|e| event_colour(s, cals, t, e))
                .collect();
            if !day_tasks(s, day).is_empty() {
                dots.push(t.muted);
            }
            dots.dedup();
            dots.truncate(3);
            row = row.child(
                div()
                    .id(SharedString::from(format!("m-mday-{day}")))
                    .flex_1()
                    .h(px(50.))
                    .pt(px(5.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(3.))
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(26.))
                            .rounded(px(13.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(TEXT_SM)
                            .when(!inside, |d| d.text_color(t.faint.opacity(0.6)))
                            .when(today && !chosen, |d| {
                                d.border_1().border_color(t.accent).text_color(t.text)
                            })
                            .when(chosen, |d| {
                                d.bg(t.accent)
                                    .text_color(gpui_kit::white())
                                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            })
                            .child(dd.to_string()),
                    )
                    .child(
                        div().flex().gap(px(3.)).children(
                            dots.into_iter()
                                .map(|c| div().size(px(5.)).rounded(px(3.)).bg(c)),
                        ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.cal(cx, |c| c.day = day)))
                    .test_support(),
            );
        }
        grid = grid.child(row);
        week += 7;
    }
    let day = s.cal.day;
    let mut list = div()
        .id("m-month-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .child(label_line(&day_long(day).to_uppercase(), t));
    let events = day_events(s, cals, day);
    let tasks = day_tasks(s, day);
    if events.is_empty() && tasks.is_empty() {
        list = list.child(
            div()
                .px(px(18.))
                .py(px(8.))
                .text_color(t.faint)
                .child(tr("Nothing planned")),
        );
    }
    for e in events {
        list = list.child(timed_card(s, cals, e, day, t, cx));
    }
    for task in tasks {
        list = list.child(task_row(s, task, width, t, cx));
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(swiped(div().id("m-month").child(grid), cx))
        .child(list)
        .into_any_element()
}

/// The bar of a screen opened over the calendar: back, and what it goes back to.
fn back_bar(
    id: &str,
    to: &str,
    edit: Opened,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    div()
        .h(px(48.))
        .px(px(8.))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .id(SharedString::from(id.to_owned()))
                .h(px(36.))
                .pr(px(10.))
                .flex()
                .items_center()
                .gap(px(2.))
                .cursor_pointer()
                .child(round_button(format!("{id}-icon"), "chevronL", t))
                .child(to.to_owned())
                .on_click(cx.listener(|this, _, _, cx| this.cal(cx, |c| c.open = None)))
                .test_support(),
        )
        .child(
            div()
                .id("m-edit")
                .px(px(10.))
                .h(px(36.))
                .flex()
                .items_center()
                .cursor_pointer()
                .child(tr("Edit"))
                .on_click(cx.listener(move |this, _, window, cx| match edit {
                    Opened::Event(id, _) => {
                        this.open_form(FormKind::Event, Some(id), None, window, cx)
                    }
                    Opened::Task(id) => this.open_form(FormKind::Task, None, Some(id), window, cx),
                }))
                .test_support(),
        )
}

/// An event (78j): its calendar, title and time; join the call, its place, people, reminder,
/// repeat; its notes.
fn event_screen(
    s: &Session,
    e: &Event,
    day: i64,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let cals = calendars(s, t);
    let cal = cals.iter().find(|c| c.key == cal_key(s, e));
    let colour = event_colour(s, &cals, t, e);
    let mut group = div()
        .mx(px(14.))
        .mt(px(14.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .flex_col();
    let mut rows = 0;
    let link: Hsla = gpui_kit::rgb(LINK).into();
    let line = |id: &str, ic: &str, text: String, accent: bool| {
        div()
            .id(SharedString::from(id.to_owned()))
            .min_h(px(50.))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(t.line)
            .child(icon(ic, 15., if accent { link } else { t.muted }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(accent, |d| d.text_color(link))
                    .child(text),
            )
    };
    if let Some(join) = e.outside.as_ref().and_then(|o| o.join.clone()) {
        let label = if join.contains("teams.microsoft") {
            tr("Join on Teams")
        } else {
            tr("Join the call")
        };
        group = group.child(
            line("m-ev-join", "external", label.into(), true)
                .cursor_pointer()
                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&join)))
                .test_support(),
        );
        rows += 1;
    }
    if let Some(place) = place_of(e) {
        let url = format!("geo:0,0?q={}", crate::contacts::encode(&place));
        group = group.child(
            line("m-ev-place", "map", place, false)
                .cursor_pointer()
                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
                .test_support(),
        );
        rows += 1;
    }
    let people = people_names(s, e);
    if !people.is_empty() {
        group = group.child(line("m-ev-people", "users", people.join(", "), false).test_support());
        rows += 1;
    }
    if let Some(r) = e.reminder {
        group = group.child(line("m-ev-reminder", "bell", reminder_label(r), false).test_support());
        rows += 1;
    }
    if e.repeat != Repeat::Never {
        group = group.child(
            line("m-ev-repeat", "repeat", tr(e.repeat.label()).into(), false).test_support(),
        );
        rows += 1;
    }
    div()
        .id("m-event-screen")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .pb(px(18.))
        .child(back_bar(
            "m-event-back",
            "Calendar",
            Opened::Event(e.id, day),
            t,
            cx,
        ))
        .child(
            div()
                .px(px(18.))
                .pt(px(4.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(TEXT_SM)
                        .text_color(t.muted)
                        .child(div().size(px(10.)).rounded(px(3.)).bg(colour))
                        .child(cal.map(|c| c.name.clone()).unwrap_or_default()),
                )
                .child(
                    div()
                        .id("m-event-title")
                        .text_size(px(22.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(e.title.clone())
                        .test_support(),
                )
                .child(
                    div()
                        .id("m-event-when")
                        .text_color(t.muted)
                        .child(when_line(e))
                        .test_support(),
                ),
        )
        .children(crate::team::answers(s, e, t, cx))
        .when(rows > 0, |d| d.child(group))
        .when(!e.notes.trim().is_empty(), |d| {
            d.child(
                div()
                    .id("m-event-notes")
                    .px(px(18.))
                    .pt(px(16.))
                    .text_color(t.muted)
                    .child(e.notes.clone())
                    .test_support(),
            )
        })
}

/// A task: ticked with a tap, when, its subtasks (ticked too), its notes.
fn task_screen(
    s: &Session,
    task: &Task,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let id = task.id;
    let done = task.done.is_some();
    let back_to = if s.cal.my_tasks.is_some() {
        tr("My tasks")
    } else {
        tr("Calendar")
    };
    let when = match task.day {
        Some(d) => {
            let mut w = day_short(d);
            if task.span() > 0 {
                w = format!("{w} – {}", day_short(d + task.span()));
            }
            let meta = task.meta();
            if meta.is_empty() {
                w
            } else {
                format!("{w} · {meta}")
            }
        }
        None => tr("No date").into(),
    };
    let mut subs = div()
        .mx(px(14.))
        .mt(px(14.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .flex_col();
    for (n, st) in task.subtasks.iter().enumerate() {
        subs = subs.child(
            div()
                .id(SharedString::from(format!("m-subtask-{n}")))
                .min_h(px(46.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(12.))
                .border_b_1()
                .border_color(t.line)
                .cursor_pointer()
                .child(icon(
                    if st.done { "checkboxOn" } else { "checkbox" },
                    16.,
                    if st.done { t.accent } else { t.muted },
                ))
                .child(
                    div()
                        .flex_1()
                        .when(st.done, |d| d.line_through().text_color(t.faint))
                        .child(st.title.clone()),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.subtask_done(id, n, cx)))
                .test_support(),
        );
    }
    div()
        .id("m-task-screen")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .pb(px(18.))
        .child(back_bar("m-task-back", back_to, Opened::Task(id), t, cx))
        .child(
            div()
                .px(px(14.))
                .pt(px(4.))
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .id("m-task-tick")
                        .size(px(36.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .child(icon(
                            if done { "checkboxOn" } else { "checkbox" },
                            22.,
                            if done { t.accent } else { t.muted },
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| this.task_done(id, cx)))
                        .test_support(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .id("m-task-title")
                                .text_size(px(22.))
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .when(done, |d| d.line_through().text_color(t.faint))
                                .child(task.title.clone())
                                .test_support(),
                        )
                        .child(
                            div()
                                .id("m-task-when")
                                .text_color(if task.overdue(s.today) {
                                    t.danger
                                } else {
                                    t.muted
                                })
                                .child(when)
                                .test_support(),
                        ),
                ),
        )
        .when(!task.subtasks.is_empty(), |d| d.child(subs))
        .when(!task.notes.trim().is_empty(), |d| {
            d.child(
                div()
                    .px(px(18.))
                    .pt(px(16.))
                    .text_color(t.muted)
                    .child(task.notes.clone()),
            )
        })
}

/// The groups of My tasks: (key, label, tasks); overdue first, no date last.
pub fn task_groups<'a>(s: &'a Session, span: TaskSpan) -> Vec<(String, String, Vec<&'a Task>)> {
    let today = s.today;
    let mut groups: Vec<(String, String, Vec<&'a Task>)> = Vec::new();
    let mut push = |key: String, label: String, v: Vec<&'a Task>| {
        if !v.is_empty() {
            groups.push((key, label, v));
        }
    };
    let mut all: Vec<&Task> = s.tasks.iter().filter(|t| my_task(s, t)).collect();
    all.sort_by_key(|t| (t.day, t.time.is_none(), t.time, t.title.clone()));
    push(
        "overdue".into(),
        tr("Overdue").into(),
        all.iter().copied().filter(|t| t.overdue(today)).collect(),
    );
    let last = match span {
        TaskSpan::Today => today,
        TaskSpan::Week => today + 6,
        TaskSpan::All => i64::MAX,
    };
    let mut days: Vec<i64> = all
        .iter()
        .filter_map(|t| t.day)
        .filter(|d| *d >= today && *d <= last)
        .collect();
    if span != TaskSpan::Today {
        // A repeated task falls on each of the days it repeats.
        for d in today..=last.min(today + 6) {
            if all.iter().any(|t| t.repeat != Repeat::Never && t.on(d)) {
                days.push(d);
            }
        }
    }
    days.push(today);
    days.sort_unstable();
    days.dedup();
    for d in days {
        let label = if d == today {
            "Today".to_owned()
        } else if d == today + 1 {
            "Tomorrow".to_owned()
        } else {
            day_short(d)
        };
        push(
            format!("day-{d}"),
            label,
            all.iter()
                .copied()
                .filter(|t| !t.overdue(today) && t.on(d))
                .collect(),
        );
    }
    push(
        "none".into(),
        tr("No date").into(),
        all.iter().copied().filter(|t| t.day.is_none()).collect(),
    );
    groups
}

/// My tasks (78j): by when, ticked with a tap; Today, Week or All.
fn my_tasks_screen(
    s: &Session,
    span: TaskSpan,
    width: f32,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let mut list = div()
        .id("m-tasks-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col();
    let groups = task_groups(s, span);
    if groups.is_empty() {
        list = list.child(
            div()
                .px(px(18.))
                .py(px(16.))
                .text_color(t.faint)
                .child(tr("No tasks")),
        );
    }
    for (key, label, tasks) in groups {
        list = list.child(
            div()
                .id(SharedString::from(format!("m-tgroup-{key}")))
                .px(px(18.))
                .pt(px(14.))
                .pb(px(4.))
                .text_size(TEXT_SM)
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(if key == "overdue" { t.danger } else { t.faint })
                .child(format!("{} · {}", label.to_uppercase(), tasks.len()))
                .test_support(),
        );
        for task in tasks {
            list = list.child(task_row(s, task, width, t, cx));
        }
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div().h(px(40.)).px(px(8.)).flex().items_center().child(
                div()
                    .id("m-tasks-back")
                    .h(px(36.))
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .cursor_pointer()
                    .child(round_button("m-tasks-back-icon".into(), "chevronL", t))
                    .child(tr("Calendar"))
                    .on_click(cx.listener(|this, _, _, cx| this.cal(cx, |c| c.my_tasks = None)))
                    .test_support(),
            ),
        )
        .child(header("My tasks", "m-tasks-title", s, t, cx))
        .child(switch(
            TaskSpan::ALL.iter().map(|v| (tr(v.label()), span == *v)),
            "m-tasks-span",
            |n| {
                let v = TaskSpan::ALL[n];
                move |this: &mut MobileApp, cx: &mut Context<MobileApp>| {
                    this.cal(cx, |c| c.my_tasks = Some(v))
                }
            },
            t,
            cx,
        ))
        .child(list)
}

/// The label of the place button: all calendars, one, or how many.
pub fn place_label(s: &Session, t: &Tokens) -> String {
    if s.cal.view == CalView::Team {
        return crate::team::place_label(s);
    }
    let cals = calendars(s, t);
    let shown: Vec<&Cal> = cals
        .iter()
        .filter(|c| !s.cal.hidden.contains(&c.key))
        .collect();
    match shown.len() {
        1 => shown[0].name.clone(),
        n => crate::i18n::plural(n, "calendar", "calendars"),
    }
}

/// The calendars shown, ticked; the sheet stays open (several at once).
pub fn place_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    if s.cal.view == CalView::Team {
        return crate::team::place_sheet(s, t, cx);
    }
    let cals = calendars(s, t);
    let all = cals.iter().all(|c| !s.cal.hidden.contains(&c.key));
    let mut d = div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Calendars"), t))
        .child(
            sheet_line("m-calp-all".into(), tr("All calendars").into(), all, t)
                .on_click(cx.listener(|this, _, _, cx| this.cal(cx, |c| c.hidden.clear())))
                .test_support(),
        );
    for c in cals {
        let key = c.key.clone();
        let on = !s.cal.hidden.contains(&key);
        d = d.child(
            div()
                .id(SharedString::from(format!("m-calp-{}", c.key)))
                .h(px(46.))
                .mx(px(10.))
                .px(px(12.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .active(|d| d.bg(t.hover))
                .child(
                    div()
                        .size(px(16.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(c.colour)
                        .when(on, |d| d.bg(c.colour))
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |d| d.child(icon("check", 11., t.bg))),
                )
                .child(div().flex_1().truncate().child(c.name.clone()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let k = key.clone();
                    this.cal(cx, |c| {
                        if !c.hidden.remove(&k) {
                            c.hidden.insert(k);
                        }
                    })
                }))
                .test_support(),
        );
    }
    d
}

/// Tasks and weekends shown or not.
pub fn filters_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    if s.cal.view == CalView::Team {
        return crate::team::people_sheet(s, t, cx);
    }
    let line = |id: &str, label: &str, on: bool| sheet_line(id.to_owned(), label.to_owned(), on, t);
    div()
        .flex()
        .flex_col()
        .child(sheet_title(tr("Show"), t))
        .child(
            line("m-calf-tasks", tr("Tasks"), s.cal.tasks)
                .on_click(cx.listener(|this, _, _, cx| this.cal(cx, |c| c.tasks = !c.tasks)))
                .test_support(),
        )
        .child(
            line("m-calf-weekends", "Weekends", s.cal.weekends)
                .on_click(cx.listener(|this, _, _, cx| this.cal(cx, |c| c.weekends = !c.weekends)))
                .test_support(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_added_keep_the_day_or_the_last_one() {
        let jan31 = work::days(2026, 1, 31);
        assert_eq!(work::ymd(add_months(jan31, 1)), (2026, 2, 28));
        assert_eq!(work::ymd(add_months(jan31, -2)), (2025, 11, 30));
        let dec15 = work::days(2026, 12, 15);
        assert_eq!(work::ymd(add_months(dec15, 1)), (2027, 1, 15));
    }

    #[test]
    fn when_lines() {
        let e = Event {
            day: work::days(2026, 12, 15),
            end_day: work::days(2026, 12, 15),
            start: Some(690),
            end: Some(720),
            ..Event::default()
        };
        assert_eq!(when_line(&e), "Tue 15 Dec · 11:30 – 12:00");
        let all = Event {
            end_day: e.day + 2,
            start: None,
            end: None,
            ..e.clone()
        };
        assert_eq!(when_line(&all), "Tue 15 Dec – Thu 17 Dec");
        assert_eq!(day_long(e.day), "Tuesday 15 December");
    }
}
