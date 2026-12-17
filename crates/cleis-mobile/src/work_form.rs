//! New event, new task, and their editing (mockup 78c, "New event": the computer's form in one
//! column): title; day and hours (or the whole day); calendar; people; reminder; repeat;
//! notes. Each choice opens a sheet from the bottom (78f): a month to tap a day in, hours and
//! minutes, the calendars one can write to, the contacts, the reminders. A task has a day (or
//! none), a time, a duration. The date sheet also moves a task to a date (swipe action, 78n).

use crate::app::{MobileApp, Session, Sheet, icon, sheet_line, sheet_title};
use crate::calendar::{MINE, calendars, day_short};
use crate::i18n::tr;
use crate::theme::*;
use cleis_core::outside::OutsideRef;
use cleis_core::work::{self, Event, Person, Repeat, Task};
use cleis_core::{EventId, TaskId};
use gpui_kit::component::Sizable;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, Entity, SharedString, TestSupportExt, Window, div, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormKind {
    Event,
    Task,
}

/// What a sheet of the form chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Date,
    Start,
    End,
    Calendar,
    People,
    Reminder,
    Repeat,
    Duration,
    /// A task moved to a date (its swipe action).
    TaskDate(TaskId),
}

/// The form open over the calendar.
pub struct WorkForm {
    pub kind: FormKind,
    pub event: Option<EventId>,
    pub task: Option<TaskId>,
    pub title: Entity<InputState>,
    pub notes: Entity<TextareaState>,
    pub people_search: Entity<InputState>,
    /// `None`: a task with no date.
    pub day: Option<i64>,
    /// Days after the first (an event over several days keeps them).
    pub span: i64,
    pub all_day: bool,
    pub start: u16,
    pub end: u16,
    /// A task's time (`None`: anytime that day).
    pub time: Option<u16>,
    pub duration: Option<u32>,
    pub cal: String,
    pub people: Vec<Person>,
    pub reminder: Option<u16>,
    pub repeat: Repeat,
    /// The month the date sheet shows (a day in it).
    pub month: i64,
}

impl WorkForm {
    /// The calendar can change for a new event only (an account's event stays in its own).
    pub fn cal_fixed(&self) -> bool {
        self.event.is_some()
    }
}

/// Minutes now, here.
fn now_minutes() -> u16 {
    use chrono::Timelike;
    let t = chrono::Local::now();
    (t.hour() * 60 + t.minute()) as u16
}

/// Where a new event can go: My calendar, then the accounts' calendars one can write to.
pub fn writable(s: &Session, t: &Tokens) -> Vec<crate::calendar::Cal> {
    calendars(s, t)
        .into_iter()
        .filter(|c| {
            c.key == MINE
                || s.prefs
                    .calendar
                    .outside
                    .iter()
                    .any(|o| o.key == c.key && o.writable())
        })
        .collect()
}

pub const REMINDERS: [Option<u16>; 8] = [
    None,
    Some(0),
    Some(5),
    Some(10),
    Some(15),
    Some(30),
    Some(60),
    Some(1440),
];

pub fn reminder_text(r: Option<u16>) -> String {
    match r {
        None => tr("None").into(),
        Some(0) => tr("At the start").into(),
        Some(1440) => tr("1 day before").into(),
        Some(m) => crate::trf!("{} before", work::duration(u32::from(m))),
    }
}

pub const DURATIONS: [Option<u32>; 7] = [
    None,
    Some(15),
    Some(30),
    Some(60),
    Some(120),
    Some(240),
    Some(480),
];

impl MobileApp {
    fn form(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut WorkForm)) {
        self.set(cx, |s| {
            if let Some(form) = s.form.as_mut() {
                f(form);
            }
        });
    }

    /// A new event on the day shown, or a new task (My tasks: today), or one to edit.
    pub fn open_form(
        &mut self,
        kind: FormKind,
        event: Option<EventId>,
        task: Option<TaskId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tokens = self.tokens.clone();
        let title = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Title")));
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 12)
                .placeholder(tr("Notes"))
        });
        let people_search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search")));
        let sub = cx.subscribe_in(
            &people_search,
            window,
            |_, _, _ev: &gpui_kit::component::input::InputEvent, _, cx| cx.notify(),
        );
        self._subs.push(sub);
        let sub = cx.subscribe_in(
            &title,
            window,
            |_, _, _ev: &gpui_kit::component::input::InputEvent, _, cx| cx.notify(),
        );
        self._subs.push(sub);
        let Some(s) = self.session() else { return };
        let title_text;
        let notes_text;
        let mut f = WorkForm {
            kind,
            event,
            task,
            title: title.clone(),
            notes: notes.clone(),
            people_search,
            day: Some(s.cal.day),
            span: 0,
            all_day: false,
            start: 540,
            end: 600,
            time: None,
            duration: None,
            cal: writable(s, &tokens)
                .first()
                .map_or(MINE.to_owned(), |c| c.key.clone()),
            people: Vec::new(),
            reminder: None,
            repeat: Repeat::Never,
            month: s.cal.day,
        };
        if let Some(e) = event.and_then(|id| s.events.iter().find(|e| e.id == id)) {
            title_text = e.title.clone();
            notes_text = e.notes.clone();
            f.day = Some(e.day);
            f.span = (e.end_day - e.day).max(0);
            f.all_day = e.start.is_none();
            f.start = e.start.unwrap_or(540);
            f.end = e.end.unwrap_or(f.start + 60);
            f.cal = crate::calendar::cal_key(s, e);
            f.people = e.people.clone();
            f.reminder = e.reminder;
            f.repeat = e.repeat;
            f.month = e.day;
        } else if let Some(x) = task.and_then(|id| s.tasks.iter().find(|x| x.id == id)) {
            title_text = x.title.clone();
            notes_text = x.notes.clone();
            f.day = x.day;
            f.span = x.span();
            f.time = x.time;
            f.duration = x.duration;
            f.reminder = x.reminder;
            f.repeat = x.repeat;
            f.month = x.day.unwrap_or(s.today);
        } else {
            title_text = String::new();
            notes_text = String::new();
            if kind == FormKind::Task && s.cal.my_tasks.is_some() {
                f.day = Some(s.today);
            }
            if f.day == Some(s.today) {
                // The next whole hour, as the computer does (late in the evening, the day's
                // default stays: an hour that would end after midnight is not offered).
                let next = (now_minutes() / 60 + 1) * 60;
                if next + 60 < 24 * 60 {
                    f.start = next;
                    f.end = next + 60;
                }
            }
        }
        title.update(cx, |i, cx| i.set_value(title_text, window, cx));
        notes.update(cx, |i, cx| i.set_value(notes_text, window, cx));
        let focus = f.title.clone();
        if let Some(s) = self.session() {
            s.form = Some(f);
            s.sheet = None;
        }
        if event.is_none() && task.is_none() {
            focus.update(cx, |i, cx| i.focus(window, cx));
        }
        cx.notify();
    }

    pub fn close_form(&mut self, cx: &mut Context<Self>) {
        self.set(cx, |s| {
            s.form = None;
            s.sheet = None;
        });
    }

    /// The form saved: a new event or task, or the one edited.
    pub fn save_form(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(f) = s.form.as_ref() else { return };
        let title = f.title.read(cx).value().trim().to_owned();
        if title.is_empty() {
            return;
        }
        let notes = f.notes.read(cx).value().to_string();
        let home = s.vault.home_space();
        let now = cleis_core::now();
        s.dirty = true;
        let saved = match f.kind {
            FormKind::Event => {
                let mut e = f
                    .event
                    .and_then(|id| s.events.iter().find(|e| e.id == id).cloned())
                    .unwrap_or_else(|| Event {
                        space: home,
                        outside: (f.cal != MINE).then(|| OutsideRef {
                            calendar: f.cal.clone(),
                            ..OutsideRef::default()
                        }),
                        ..Event::default()
                    });
                let day = f.day.unwrap_or(s.cal.day);
                e.title = title;
                e.notes = notes;
                e.day = day;
                e.end_day = day + f.span;
                (e.start, e.end) = if f.all_day {
                    (None, None)
                } else {
                    (Some(f.start), Some(f.end.max(f.start)))
                };
                e.people = f.people.clone();
                e.reminder = f.reminder;
                e.repeat = f.repeat;
                e.updated = now;
                let r = s.vault.put_event(&e);
                if r.is_ok() {
                    match s.events.iter_mut().find(|x| x.id == e.id) {
                        Some(x) => *x = e,
                        None => s.events.push(e),
                    }
                }
                r
            }
            FormKind::Task => {
                let mut x = f
                    .task
                    .and_then(|id| s.tasks.iter().find(|x| x.id == id).cloned())
                    .unwrap_or_else(|| Task {
                        space: home,
                        ..Task::default()
                    });
                x.title = title;
                x.notes = notes;
                x.day = f.day;
                x.end_day = f.day.filter(|_| f.span > 0).map(|d| d + f.span);
                x.time = f.time.filter(|_| f.day.is_some());
                x.duration = f.duration;
                x.reminder = f.reminder;
                x.repeat = f.repeat;
                x.updated = now;
                let r = s.vault.put_task(&x);
                if r.is_ok() {
                    match s.tasks.iter_mut().find(|y| y.id == x.id) {
                        Some(y) => *y = x,
                        None => s.tasks.push(x),
                    }
                }
                r
            }
        };
        match saved {
            Ok(()) => {
                s.form = None;
                s.sheet = None;
                cx.notify();
            }
            Err(_) => self.say(tr("Not saved"), cx),
        }
    }

    /// The event or task edited, deleted. An event an account already knows waits in the trash
    /// until the computer has deleted it there (D-166); anything else is erased.
    pub fn delete_form(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(f) = s.form.take() else { return };
        s.dirty = true;
        let gone = if let Some(id) = f.event {
            let known = s
                .events
                .iter()
                .find(|e| e.id == id)
                .and_then(|e| e.outside.as_ref())
                .is_some_and(|o| !o.id.is_empty());
            s.events.retain(|e| e.id != id);
            if known {
                s.vault.delete_event(id).map(|_| ())
            } else {
                s.vault.purge_event(id).map(|_| ())
            }
        } else if let Some(id) = f.task {
            s.tasks.retain(|x| x.id != id);
            s.vault.purge_task(id).map(|_| ())
        } else {
            Ok(())
        };
        s.cal.open = None;
        s.sheet = None;
        let msg = if gone.is_ok() {
            tr("Deleted")
        } else {
            tr("Not saved")
        };
        self.say(msg, cx);
    }

    /// A day tapped in the date sheet: the form's day, or a task moved there.
    pub fn pick_day(&mut self, pick: Pick, day: Option<i64>, cx: &mut Context<Self>) {
        if let Pick::TaskDate(id) = pick {
            let Some(s) = self.session() else { return };
            s.sheet = None;
            if let (Some(mut x), Some(day)) = (s.tasks.iter().find(|x| x.id == id).cloned(), day) {
                let span = x.span();
                x.day = Some(day);
                x.end_day = (span > 0).then_some(day + span);
                x.updated = cleis_core::now();
                s.dirty = true;
                if s.vault.put_task(&x).is_ok() {
                    if let Some(y) = s.tasks.iter_mut().find(|y| y.id == id) {
                        *y = x;
                    }
                    let msg = crate::trf!("Moved to {}", day_short(day));
                    self.say(&msg, cx);
                    return;
                }
                self.say(tr("Not saved"), cx);
            }
            cx.notify();
            return;
        }
        self.set(cx, |s| {
            if let Some(f) = s.form.as_mut() {
                f.day = day;
            }
            s.sheet = None;
        });
    }
}

/// A row of the form: a label, its value on the right, a chevron when it opens a sheet.
fn row(id: &str, label: &str, value: impl IntoElement, t: &Tokens) -> gpui_kit::Stateful<Div> {
    div()
        .id(SharedString::from(id.to_owned()))
        .min_h(px(50.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(t.line)
        .child(div().flex_none().child(label.to_owned()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_end()
                .items_center()
                .gap(px(6.))
                .text_color(t.muted)
                .child(value),
        )
}

fn chip(id: &str, text: String, t: &Tokens) -> gpui_kit::Stateful<Div> {
    div()
        .id(SharedString::from(id.to_owned()))
        .h(px(30.))
        .px(px(12.))
        .rounded(px(15.))
        .border_1()
        .border_color(t.line_strong)
        .flex()
        .items_center()
        .text_size(TEXT_SM)
        .text_color(t.text)
        .cursor_pointer()
        .active(|d| d.bg(t.hover))
        .child(text)
}

fn group(t: &Tokens) -> Div {
    div()
        .mx(px(14.))
        .mt(px(12.))
        .rounded(RADIUS)
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .flex()
        .flex_col()
        .overflow_hidden()
}

fn opens(
    pick: Pick,
    cx: &mut Context<MobileApp>,
) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        // A chip in a row (the hours in the day's row) opens its own sheet, not the row's.
        cx.stop_propagation();
        this.set(cx, |s| s.sheet = Some(Sheet::Pick(pick)))
    })
}

/// The form (78c): Cancel, its name, Add (or Done when editing).
pub fn form_screen(
    s: &Session,
    f: &WorkForm,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> AnyElement {
    let editing = f.event.is_some() || f.task.is_some();
    let can_save = !f.title.read(cx).value().trim().is_empty();
    let name = match (f.kind, editing) {
        (FormKind::Event, false) => tr("New event"),
        (FormKind::Task, false) => tr("New task"),
        (FormKind::Event, true) => tr("Edit event"),
        (FormKind::Task, true) => tr("Edit task"),
    };
    let bar = div()
        .h(px(48.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .id("m-form-cancel")
                .w(px(70.))
                .cursor_pointer()
                .child(tr("Cancel"))
                .on_click(cx.listener(|this, _, _, cx| this.close_form(cx)))
                .test_support(),
        )
        .child(
            div()
                .id("m-form-name")
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(name)
                .test_support(),
        )
        .child(
            div()
                .id("m-form-save")
                .w(px(70.))
                .flex()
                .justify_end()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(if can_save { t.accent_text } else { t.faint })
                .when(can_save, |d| d.cursor_pointer())
                .child(if editing { tr("Done") } else { tr("Add") })
                .on_click(cx.listener(|this, _, _, cx| this.save_form(cx)))
                .test_support(),
        );
    let title = div().mx(px(14.)).mt(px(4.)).child(
        Input::new(&f.title)
            .id("m-form-title")
            .large()
            .appearance(true),
    );
    let mut when = group(t);
    match f.kind {
        FormKind::Event => {
            let day = f.day.unwrap_or(s.cal.day);
            when = when
                .child(
                    row(
                        "m-form-day",
                        &day_short(day),
                        div().flex().gap(px(6.)).when(!f.all_day, |d| {
                            d.child(
                                chip("m-form-start", work::clock(f.start), t)
                                    .on_click(opens(Pick::Start, cx))
                                    .test_support(),
                            )
                            .child(
                                chip("m-form-end", work::clock(f.end), t)
                                    .on_click(opens(Pick::End, cx))
                                    .test_support(),
                            )
                        }),
                        t,
                    )
                    .cursor_pointer()
                    .on_click(opens(Pick::Date, cx))
                    .test_support(),
                )
                .child(
                    row("m-form-allday", tr("All day"), switch(f.all_day, t), t)
                        .cursor_pointer()
                        .on_click(
                            cx.listener(|this, _, _, cx| this.form(cx, |f| f.all_day = !f.all_day)),
                        )
                        .test_support(),
                );
        }
        FormKind::Task => {
            let day_text = f.day.map_or("No date".to_owned(), day_short);
            when = when
                .child(
                    row(
                        "m-form-day",
                        tr("Day"),
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(day_text)
                            .child(icon("chevronR", 12., t.faint)),
                        t,
                    )
                    .cursor_pointer()
                    .on_click(opens(Pick::Date, cx))
                    .test_support(),
                )
                .when(f.day.is_some(), |d| {
                    d.child(
                        row(
                            "m-form-time",
                            tr("Time"),
                            chip(
                                "m-form-start",
                                f.time.map_or("Anytime".to_owned(), work::clock),
                                t,
                            )
                            .on_click(opens(Pick::Start, cx))
                            .test_support(),
                            t,
                        )
                        .test_support(),
                    )
                })
                .child(
                    row(
                        "m-form-duration",
                        tr("Duration"),
                        value(f.duration.map_or("None".to_owned(), work::duration), t),
                        t,
                    )
                    .cursor_pointer()
                    .on_click(opens(Pick::Duration, cx))
                    .test_support(),
                );
        }
    }
    let mut more = group(t);
    if f.kind == FormKind::Event {
        let cals = calendars(s, t);
        let cal = cals.iter().find(|c| c.key == f.cal);
        more = more.child(
            row(
                "m-form-cal",
                tr("Calendar"),
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .size(px(9.))
                            .rounded(px(5.))
                            .bg(cal.map_or(t.accent, |c| c.colour)),
                    )
                    .child(cal.map(|c| c.name.clone()).unwrap_or_default())
                    .when(!f.cal_fixed(), |d| d.child(icon("chevronR", 12., t.faint))),
                t,
            )
            .when(!f.cal_fixed(), |d| {
                d.cursor_pointer().on_click(opens(Pick::Calendar, cx))
            })
            .test_support(),
        );
        let names: Vec<String> = f
            .people
            .iter()
            .filter_map(|p| match p {
                Person::Contact(id) => s
                    .contacts
                    .iter()
                    .find(|c| c.id == *id)
                    .map(|c| c.display_name()),
                Person::Member(_) => None,
            })
            .collect();
        more = more.child(
            row(
                "m-form-people",
                tr("People"),
                value(
                    if names.is_empty() {
                        "None".to_owned()
                    } else {
                        names.join(", ")
                    },
                    t,
                ),
                t,
            )
            .cursor_pointer()
            .on_click(opens(Pick::People, cx))
            .test_support(),
        );
    }
    more = more
        .child(
            row(
                "m-form-reminder",
                tr("Reminder"),
                value(reminder_text(f.reminder), t),
                t,
            )
            .cursor_pointer()
            .on_click(opens(Pick::Reminder, cx))
            .test_support(),
        )
        .child(
            row(
                "m-form-repeat",
                tr("Repeat"),
                value(tr(f.repeat.label()).to_owned(), t),
                t,
            )
            .cursor_pointer()
            .on_click(opens(Pick::Repeat, cx))
            .test_support(),
        );
    let notes = div()
        .mx(px(14.))
        .mt(px(12.))
        .child(div().id("m-form-notes").child(Textarea::new(&f.notes)));
    div()
        .id("m-form")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .pb(px(24.))
        .child(bar)
        .child(title)
        .child(when)
        .child(more)
        .child(notes)
        .when(editing, |d| {
            d.child(
                div()
                    .id("m-form-delete")
                    .mx(px(14.))
                    .mt(px(18.))
                    .h(px(46.))
                    .rounded(RADIUS)
                    .bg(t.surface)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(t.danger)
                    .cursor_pointer()
                    .active(|d| d.bg(t.hover))
                    .child(match f.kind {
                        FormKind::Event => tr("Delete event"),
                        FormKind::Task => tr("Delete task"),
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.delete_form(cx)))
                    .test_support(),
            )
        })
        .into_any_element()
}

fn value(text: String, t: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .min_w_0()
        .child(div().truncate().child(text))
        .child(icon("chevronR", 12., t.faint))
}

fn switch(on: bool, t: &Tokens) -> impl IntoElement {
    div()
        .w(px(42.))
        .h(px(26.))
        .rounded(px(13.))
        .p(px(3.))
        .bg(if on { t.accent } else { t.line_strong })
        .flex()
        .when(on, |d| d.justify_end())
        .child(div().size(px(20.)).rounded(px(10.)).bg(gpui_kit::white()))
}

/// The sheet of a choice.
pub fn pick_sheet(s: &Session, pick: Pick, t: &Tokens, cx: &mut Context<MobileApp>) -> AnyElement {
    match pick {
        Pick::Date | Pick::TaskDate(_) => date_sheet(s, pick, t, cx).into_any_element(),
        Pick::Start | Pick::End => time_sheet(s, pick, t, cx).into_any_element(),
        Pick::Calendar => {
            let mut d = div()
                .flex()
                .flex_col()
                .child(sheet_title(tr("Calendar"), t));
            let on = s.form.as_ref().map(|f| f.cal.clone()).unwrap_or_default();
            for c in writable(s, t) {
                let key = c.key.clone();
                d = d.child(
                    sheet_line(
                        format!("m-pick-cal-{}", c.key),
                        c.name.clone(),
                        on == c.key,
                        t,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let k = key.clone();
                        this.form(cx, |f| f.cal = k);
                        this.set(cx, |s| s.sheet = None);
                    }))
                    .test_support(),
                );
            }
            d.into_any_element()
        }
        Pick::People => people_sheet(s, t, cx).into_any_element(),
        Pick::Reminder => {
            let on = s.form.as_ref().and_then(|f| f.reminder);
            let mut d = div()
                .flex()
                .flex_col()
                .child(sheet_title(tr("Reminder"), t));
            for (n, r) in REMINDERS.into_iter().enumerate() {
                d = d.child(
                    sheet_line(format!("m-pick-rem-{n}"), reminder_text(r), on == r, t)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.form(cx, |f| f.reminder = r);
                            this.set(cx, |s| s.sheet = None);
                        }))
                        .test_support(),
                );
            }
            d.into_any_element()
        }
        Pick::Repeat => {
            let on = s.form.as_ref().map(|f| f.repeat);
            let mut d = div().flex().flex_col().child(sheet_title(tr("Repeat"), t));
            for (n, r) in Repeat::ALL.into_iter().enumerate() {
                d = d.child(
                    sheet_line(
                        format!("m-pick-rep-{n}"),
                        tr(r.label()).into(),
                        on == Some(r),
                        t,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.form(cx, |f| f.repeat = r);
                        this.set(cx, |s| s.sheet = None);
                    }))
                    .test_support(),
                );
            }
            d.into_any_element()
        }
        Pick::Duration => {
            let on = s.form.as_ref().and_then(|f| f.duration);
            let mut d = div()
                .flex()
                .flex_col()
                .child(sheet_title(tr("Duration"), t));
            for (n, m) in DURATIONS.into_iter().enumerate() {
                d = d.child(
                    sheet_line(
                        format!("m-pick-dur-{n}"),
                        m.map_or("None".to_owned(), work::duration),
                        on == m,
                        t,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.form(cx, |f| f.duration = m);
                        this.set(cx, |s| s.sheet = None);
                    }))
                    .test_support(),
                );
            }
            d.into_any_element()
        }
    }
}

/// A month to tap a day in; a task can also have none.
fn date_sheet(
    s: &Session,
    pick: Pick,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let task_date = matches!(pick, Pick::TaskDate(_));
    let (month, chosen) = match (s.form.as_ref(), pick) {
        (_, Pick::TaskDate(id)) => {
            let day = s.tasks.iter().find(|x| x.id == id).and_then(|x| x.day);
            (s.cal.pick_month.unwrap_or(day.unwrap_or(s.today)), day)
        }
        (Some(f), _) => (f.month, f.day),
        (None, _) => (s.today, None),
    };
    let (y, m, _) = work::ymd(month);
    let first = work::days(y, m, 1);
    let last = first + i64::from(work::month_len(y, m)) - 1;
    let step = move |by: i64| {
        move |this: &mut MobileApp, cx: &mut Context<MobileApp>| {
            this.set(cx, |s| {
                let (y, m, _) = work::ymd(month);
                let n = y * 12 + i64::from(m) - 1 + by;
                let day = work::days(n.div_euclid(12), n.rem_euclid(12) as u32 + 1, 1);
                match s.form.as_mut() {
                    Some(f) if !task_date => f.month = day,
                    _ => s.cal.pick_month = Some(day),
                }
            })
        }
    };
    let back = step(-1);
    let next = step(1);
    let mut grid = div().px(px(14.)).flex().flex_col();
    let mut heads = div().flex();
    for w in 0..7u32 {
        heads = heads.child(
            div()
                .flex_1()
                .flex()
                .justify_center()
                .text_size(px(11.))
                .text_color(t.faint)
                .child(crate::i18n::weekday_letter(w)),
        );
    }
    grid = grid.child(heads);
    let mut week = work::week_start(first);
    while week <= last {
        let mut r = div().flex();
        for k in 0..7 {
            let day = week + k;
            let inside = (first..=last).contains(&day);
            r = r.child(
                div()
                    .id(SharedString::from(format!("m-pick-day-{day}")))
                    .flex_1()
                    .h(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(inside, |d| {
                        d.cursor_pointer().on_click(
                            cx.listener(move |this, _, _, cx| this.pick_day(pick, Some(day), cx)),
                        )
                    })
                    .child(
                        div()
                            .size(px(34.))
                            .rounded(px(17.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(!inside, |d| {
                                d.text_color(gpui_kit::Hsla::transparent_black())
                            })
                            .when(inside && day == s.today && chosen != Some(day), |d| {
                                d.border_1().border_color(t.accent)
                            })
                            .when(inside && chosen == Some(day), |d| {
                                d.bg(t.accent).text_color(gpui_kit::white())
                            })
                            .child(work::ymd(day).2.to_string()),
                    )
                    .test_support(),
            );
        }
        grid = grid.child(r);
        week += 7;
    }
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(14.))
                .pb(px(6.))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    crate::app::round_button("m-pick-prev".into(), "chevronL", t)
                        .on_click(cx.listener(move |this, _, _, cx| back(this, cx)))
                        .test_support(),
                )
                .child(
                    div()
                        .id("m-pick-month")
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(format!("{} {y}", crate::i18n::month(m)))
                        .test_support(),
                )
                .child(
                    crate::app::round_button("m-pick-next".into(), "chevronR", t)
                        .on_click(cx.listener(move |this, _, _, cx| next(this, cx)))
                        .test_support(),
                ),
        )
        .child(grid)
        .when(
            s.form.as_ref().is_some_and(|f| f.kind == FormKind::Task) && !task_date,
            |d| {
                d.child(
                    div().pt(px(6.)).child(
                        sheet_line(
                            "m-pick-noday".into(),
                            tr("No date").into(),
                            chosen.is_none(),
                            t,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_day(pick, None, cx)))
                        .test_support(),
                    ),
                )
            },
        )
}

/// Hours and minutes in two grids; the end follows the start (same length).
fn time_sheet(
    s: &Session,
    pick: Pick,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let Some(f) = s.form.as_ref() else {
        return div();
    };
    let task = f.kind == FormKind::Task;
    let current = match (pick, task) {
        (_, true) => f.time,
        (Pick::End, _) => Some(f.end),
        _ => Some(f.start),
    };
    let set = move |this: &mut MobileApp, cx: &mut Context<MobileApp>, mins: u16| {
        this.form(cx, |f| match (pick, f.kind) {
            (_, FormKind::Task) => f.time = Some(mins),
            (Pick::End, _) => f.end = mins.max(f.start),
            _ => {
                let length = f.end.saturating_sub(f.start);
                f.start = mins;
                f.end = (mins + length).min(23 * 60 + 59);
            }
        })
    };
    let hour = current.map(|m| m / 60);
    let minute = current.map(|m| m % 60);
    let cell = |id: String, text: String, on: bool| {
        div()
            .id(SharedString::from(id))
            .h(px(38.))
            .flex_1()
            .rounded(px(10.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(on, |d| d.bg(t.accent).text_color(gpui_kit::white()))
            .when(!on, |d| d.active(|d| d.bg(t.hover)))
            .child(text)
    };
    let mut hours = div().px(px(14.)).flex().flex_col().gap(px(4.));
    for r in 0..4u16 {
        let mut line = div().flex().gap(px(4.));
        for c in 0..6u16 {
            let h = r * 6 + c;
            line = line.child(
                cell(format!("m-pick-h-{h}"), format!("{h:02}"), hour == Some(h))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        set(this, cx, h * 60 + minute.unwrap_or(0))
                    }))
                    .test_support(),
            );
        }
        hours = hours.child(line);
    }
    let mut mins = div().px(px(14.)).flex().flex_col().gap(px(4.));
    for r in 0..2u16 {
        let mut line = div().flex().gap(px(4.));
        for c in 0..6u16 {
            let m = (r * 6 + c) * 5;
            line = line.child(
                cell(
                    format!("m-pick-m-{m}"),
                    format!(":{m:02}"),
                    minute == Some(m),
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| set(this, cx, hour.unwrap_or(9) * 60 + m)),
                )
                .test_support(),
            );
        }
        mins = mins.child(line);
    }
    let title = match (pick, task) {
        (_, true) => tr("Time"),
        (Pick::End, _) => tr("Ends"),
        _ => tr("Starts"),
    };
    div()
        .flex()
        .flex_col()
        .child(sheet_title(title, t))
        .child(hours)
        .child(div().h(px(10.)))
        .child(mins)
        .child(
            div()
                .flex()
                .px(px(14.))
                .pt(px(12.))
                .gap(px(8.))
                .when(task, |d| {
                    d.child(
                        chip("m-pick-anytime", tr("Anytime").into(), t)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.form(cx, |f| f.time = None);
                                this.set(cx, |s| s.sheet = None);
                            }))
                            .test_support(),
                    )
                })
                .child(div().flex_1())
                .child(
                    chip("m-pick-done", tr("Done").into(), t)
                        .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = None)))
                        .test_support(),
                ),
        )
}

/// The contacts, ticked; a search on top. The sheet stays open.
fn people_sheet(s: &Session, t: &Tokens, cx: &mut Context<MobileApp>) -> impl IntoElement {
    let Some(f) = s.form.as_ref() else {
        return div();
    };
    let q = cleis_core::text::fold(f.people_search.read(cx).value().trim());
    let mut list = div()
        .id("m-pick-people")
        .max_h(px(360.))
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col();
    for c in s
        .contacts
        .iter()
        .filter(|c| q.is_empty() || cleis_core::text::fold(&c.display_name()).contains(&q))
    {
        let p = Person::Contact(c.id);
        let on = f.people.contains(&p);
        list = list.child(
            sheet_line(format!("m-pick-person-{}", c.id), c.display_name(), on, t)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.form(cx, |f| {
                        if let Some(n) = f.people.iter().position(|x| *x == p) {
                            f.people.remove(n);
                        } else {
                            f.people.push(p);
                        }
                    })
                }))
                .test_support(),
        );
    }
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .pr(px(14.))
                .flex()
                .items_start()
                .justify_between()
                .child(sheet_title(tr("People"), t))
                .child(
                    chip("m-pick-people-done", tr("Done").into(), t)
                        .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.sheet = None)))
                        .test_support(),
                ),
        )
        .child(
            div()
                .px(px(14.))
                .pb(px(8.))
                .child(Input::new(&f.people_search).id("m-pick-people-search")),
        )
        .child(list)
}
