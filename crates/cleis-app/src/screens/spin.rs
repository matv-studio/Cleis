//! Time and duration boxes that turn like a timer (29/11/2026, request on the first build): two
//! boxes, hours and minutes; the mouse wheel, the arrows shown on hover or ↑ ↓ change them, the
//! minutes by 5; digits typed set them.

use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FocusHandle, SharedString, Window, div, px};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum SpinField {
    Start,
    End,
    Time,
    Duration,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Part {
    H,
    M,
}

/// The boxes' keyboard and what is being typed in one.
#[derive(Default)]
pub struct Spins {
    pub focus: BTreeMap<(SpinField, Part), FocusHandle>,
    pub typed: Option<((SpinField, Part), String)>,
    /// Wheel distance not yet turned into a step (trackpads send small moves).
    pub wheel: f32,
}

impl Spins {
    pub fn new(cx: &mut Context<CleisApp>) -> Self {
        let mut focus = BTreeMap::new();
        for f in [
            SpinField::Start,
            SpinField::End,
            SpinField::Time,
            SpinField::Duration,
        ] {
            for p in [Part::H, Part::M] {
                focus.insert((f, p), cx.focus_handle());
            }
        }
        Self {
            focus,
            typed: None,
            wheel: 0.,
        }
    }
}

fn field_id(f: SpinField) -> &'static str {
    match f {
        SpinField::Start => "start",
        SpinField::End => "end",
        SpinField::Time => "time",
        SpinField::Duration => "duration",
    }
}

/// The minutes a box shows.
pub fn value_of(s: &Session, f: SpinField) -> u32 {
    let Some(w) = s.agenda.form.as_ref() else {
        return 0;
    };
    match f {
        SpinField::Start => u32::from(w.start),
        SpinField::End => u32::from(w.end),
        SpinField::Time => u32::from(w.time.unwrap_or(9 * 60)),
        SpinField::Duration => w.duration,
    }
}

/// One step of a part: hours by one, minutes to the next multiple of 5 (each part turns on its
/// own, like a timer's wheels).
pub fn step(value: u32, part: Part, up: bool, max_h: u32) -> u32 {
    let (h, m) = (value / 60, value % 60);
    match part {
        Part::H => {
            let h = if up {
                if h >= max_h { 0 } else { h + 1 }
            } else if h == 0 {
                max_h
            } else {
                h - 1
            };
            h * 60 + m
        }
        Part::M => {
            let m = if up {
                (m / 5 + 1) * 5 % 60
            } else if m % 5 != 0 {
                m / 5 * 5
            } else {
                (m + 55) % 60
            };
            h * 60 + m
        }
    }
}

fn max_hours(f: SpinField) -> u32 {
    if f == SpinField::Duration { 24 } else { 23 }
}

/// A box pair: `HH : MM`, or `H h MM` for a duration.
pub fn spin(
    s: &Session,
    f: SpinField,
    window: &Window,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Div {
    let v = value_of(s, f);
    let duration = f == SpinField::Duration;
    let typed = s
        .agenda
        .form
        .as_ref()
        .and_then(|w| w.spins.typed.as_ref())
        .cloned();
    let part = |p: Part, cx: &mut Context<CleisApp>| {
        let focus = s
            .agenda
            .form
            .as_ref()
            .and_then(|w| w.spins.focus.get(&(f, p)).cloned());
        let focused = focus.as_ref().is_some_and(|h| h.is_focused(window));
        let shown = match (&typed, p) {
            (Some(((tf, tp), text)), _) if *tf == f && *tp == p => text.clone(),
            (_, Part::H) if duration => (v / 60).to_string(),
            (_, Part::H) => format!("{:02}", v / 60),
            (_, Part::M) => format!("{:02}", v % 60),
        };
        let id = format!(
            "spin-{}-{}",
            field_id(f),
            if p == Part::H { "h" } else { "m" }
        );
        let group = SharedString::from(format!("{id}-g"));
        let arrow = |up: bool, cx: &mut Context<CleisApp>| {
            div()
                .id(SharedString::from(format!(
                    "{id}-{}",
                    if up { "up" } else { "down" }
                )))
                .absolute()
                .left_0()
                .right_0()
                .when(up, |d| d.top(px(-1.)))
                .when(!up, |d| d.bottom(px(-1.)))
                .h(px(9.))
                .flex()
                .justify_center()
                .invisible()
                .group_hover(group.clone(), |d| d.visible())
                .cursor_pointer()
                .child(
                    gpui_kit::svg()
                        .path("icons/chevron.svg")
                        .size(px(9.))
                        .text_color(t.text_muted)
                        .when(up, |d| {
                            d.with_transformation(gpui_kit::Transformation::rotate(
                                gpui_kit::radians(std::f32::consts::PI),
                            ))
                        }),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.spin_step(f, p, up, window, cx)
                }))
                .test_support()
        };
        let mut b = div()
            .id(SharedString::from(id.clone()))
            .group(group.clone())
            .relative()
            .w(px(if duration && p == Part::H { 30. } else { 32. }))
            .h(CONTROL_MD)
            .flex()
            .items_center()
            .justify_center()
            .rounded(RADIUS_MD)
            .border_1()
            .border_color(if focused { t.focus } else { t.line_strong })
            .bg(t.bg)
            .cursor_ns_resize()
            .hover(|d| d.bg(t.surface_hover))
            .font_family(FONT_MONO)
            .text_size(TEXT_MD)
            .child(shown)
            .child(arrow(true, cx))
            .child(arrow(false, cx))
            .on_scroll(
                cx.listener(move |this, ev: &gpui_kit::ScrollEvent, window, cx| {
                    cx.stop_propagation();
                    // A mouse wheel's notch is one step, however many lines the system scrolls
                    // for it; a trackpad's pixels add up to a step every 24.
                    match ev.delta {
                        gpui_kit::ScrollDelta::Lines(l) => {
                            if l.y != 0. {
                                this.spin_step(f, p, l.y > 0., window, cx)
                            }
                        }
                        gpui_kit::ScrollDelta::Pixels(d) => {
                            this.spin_wheel(f, p, f32::from(d.y), window, cx)
                        }
                    }
                }),
            )
            .on_click(cx.listener(move |this, _, window, cx| this.spin_focus(f, p, window, cx)));
        if let Some(h) = focus {
            b = b.track_focus(&h).on_key_down(cx.listener(
                move |this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    if this.spin_key(f, p, &ev.keystroke.key, window, cx) {
                        cx.stop_propagation();
                    }
                },
            ));
        }
        b.test_support()
    };
    let unit = |text: &'static str| {
        div()
            .text_size(TEXT_SM)
            .text_color(t.text_muted)
            .child(tr(text))
    };
    let mut d = div().flex().items_center().gap(px(3.));
    d = d.child(part(Part::H, cx));
    d = if duration {
        d.child(unit("h"))
            .child(part(Part::M, cx))
            .child(unit("min"))
    } else {
        d.child(div().text_color(t.text_muted).child(":"))
            .child(part(Part::M, cx))
    };
    d
}

impl CleisApp {
    /// Writes a box's new value; a new start moves the end with it (the length is kept).
    fn spin_set(&mut self, f: SpinField, v: u32, cx: &mut Context<Self>) {
        let Some(w) = self.session().and_then(|s| s.agenda.form.as_mut()) else {
            return;
        };
        match f {
            SpinField::Start => {
                let len = i32::from(w.end) - i32::from(w.start);
                w.start = v as u16;
                w.end = (v as i32 + len).clamp(0, 23 * 60 + 55) as u16;
            }
            SpinField::End => w.end = v as u16,
            SpinField::Time => w.time = Some(v as u16),
            // At most a day.
            SpinField::Duration => w.duration = v.min(24 * 60),
        }
        w.error = None;
        cx.notify();
    }

    pub fn spin_step(
        &mut self,
        f: SpinField,
        p: Part,
        up: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.session() else { return };
        let v = value_of(s, f);
        if let Some(w) = s.agenda.form.as_mut() {
            w.spins.typed = None;
            if let Some(h) = w.spins.focus.get(&(f, p)).cloned() {
                window.focus(&h, cx);
            }
        }
        self.spin_set(f, step(v, p, up, max_hours(f)), cx);
    }

    fn spin_wheel(
        &mut self,
        f: SpinField,
        p: Part,
        dy: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(w) = self.session().and_then(|s| s.agenda.form.as_mut()) else {
            return;
        };
        w.spins.wheel += dy;
        let n = (w.spins.wheel / 24.).trunc();
        if n == 0. {
            return;
        }
        w.spins.wheel -= n * 24.;
        // Fingers moving up show the next value, as a mouse wheel turned away from oneself.
        let up = n > 0.;
        for _ in 0..(n.abs() as u32).min(3) {
            self.spin_step(f, p, up, window, cx);
        }
    }

    fn spin_focus(&mut self, f: SpinField, p: Part, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(w) = self.session().and_then(|s| s.agenda.form.as_mut()) {
            w.spins.typed = None;
            w.menu = None;
            if let Some(h) = w.spins.focus.get(&(f, p)).cloned() {
                window.focus(&h, cx);
            }
        }
        cx.notify();
    }

    /// ↑ ↓ step, digits type (two make the value, then the minutes box takes the keyboard),
    /// Backspace starts again, Enter saves.
    fn spin_key(
        &mut self,
        f: SpinField,
        p: Part,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key {
            "up" => {
                self.spin_step(f, p, true, window, cx);
                true
            }
            "down" => {
                self.spin_step(f, p, false, window, cx);
                true
            }
            "enter" => {
                self.save_form(window, cx);
                true
            }
            "backspace" => {
                if let Some(w) = self.session().and_then(|s| s.agenda.form.as_mut()) {
                    w.spins.typed = Some(((f, p), String::new()));
                }
                cx.notify();
                true
            }
            k if k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()) => {
                let Some(s) = self.session() else { return true };
                let v = value_of(s, f);
                let Some(w) = s.agenda.form.as_mut() else {
                    return true;
                };
                let mut text = match &w.spins.typed {
                    Some((at, t)) if *at == (f, p) => t.clone(),
                    _ => String::new(),
                };
                text.push_str(k);
                let n: u32 = text.parse().unwrap_or(0);
                let limit = if p == Part::M { 59 } else { max_hours(f) };
                let n = n.min(limit);
                let new = match p {
                    Part::H => n * 60 + v % 60,
                    Part::M => v / 60 * 60 + n,
                };
                let full = text.len() >= 2 || (p == Part::H && n * 10 > limit);
                w.spins.typed = (!full).then_some(((f, p), text));
                let next = (full && p == Part::H)
                    .then(|| w.spins.focus.get(&(f, Part::M)).cloned())
                    .flatten();
                self.spin_set(f, new, cx);
                if let Some(h) = next {
                    window.focus(&h, cx);
                }
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_like_a_timer() {
        // Minutes by five, wrapping in their hour; hours wrapping in the day.
        assert_eq!(step(14 * 60 + 55, Part::M, true, 23), 14 * 60);
        assert_eq!(step(14 * 60 + 7, Part::M, true, 23), 14 * 60 + 10);
        assert_eq!(step(14 * 60 + 7, Part::M, false, 23), 14 * 60 + 5);
        assert_eq!(step(14 * 60, Part::M, false, 23), 14 * 60 + 55);
        assert_eq!(step(23 * 60 + 30, Part::H, true, 23), 30);
        assert_eq!(step(30, Part::H, false, 23), 23 * 60 + 30);
        assert_eq!(step(0, Part::H, false, 24), 24 * 60);
    }
}
