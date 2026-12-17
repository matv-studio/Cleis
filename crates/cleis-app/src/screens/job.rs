//! The log of a long job done on a machine (17/12/2026, user's request: « pour toute
//! installation et transfert, la même fenêtre de log que la mise à jour de Seamline »): a
//! server installed by SSH, an organization moved. The panel is the one of the server's update
//! (mockup 67b): its steps on the left, every line said on the right, Copy at the top.

use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, div, px};

/// A job running or ended, shown at the bottom of the window.
#[derive(Clone, Debug, Default)]
pub struct Job {
    /// What it does ("Installing Seamline Server on 192.0.2.5").
    pub title: String,
    /// Its steps in order (English, translated when shown).
    pub steps: Vec<&'static str>,
    /// The step now (index in `steps`).
    pub at: usize,
    /// Each line with its time.
    pub lines: Vec<String>,
    pub done: bool,
    pub error: Option<String>,
    /// Hidden by the person while it runs (shown again from the step's line).
    pub hidden: bool,
}

impl Job {
    pub fn new(title: impl Into<String>, steps: &[&'static str]) -> Job {
        Job {
            title: title.into(),
            steps: steps.to_vec(),
            ..Default::default()
        }
    }

    /// A line, with the time.
    pub fn note(&mut self, line: &str) {
        let at = chrono::Local::now().format("%H:%M:%S");
        for l in line.lines().filter(|l| !l.trim().is_empty()) {
            self.lines.push(format!("{at}  {}", l.trim_end()));
        }
    }

    /// A step reached: noted, and the steps before it done.
    pub fn step(&mut self, s: &str) {
        if let Some(i) = self.steps.iter().position(|x| *x == s) {
            self.at = self.at.max(i);
        }
        self.note(s);
    }

    pub fn end(&mut self, r: Result<(), String>) {
        match r {
            Ok(()) => {
                self.done = true;
                self.at = self.steps.len();
                self.note("done");
            }
            Err(e) => {
                self.note(&format!("stopped: {e}"));
                self.error = Some(e.lines().next().unwrap_or_default().to_owned());
            }
        }
        self.hidden = false;
    }

    pub fn running(&self) -> bool {
        !self.done && self.error.is_none()
    }
}

/// What a job sends from its thread to the window.
pub enum JobEvent {
    Step(&'static str),
    Line(String),
}

impl CleisApp {
    pub fn job_close(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.session() {
            match s.job.as_mut() {
                Some(j) if j.running() => j.hidden = true,
                _ => s.job = None,
            }
        }
        cx.notify();
    }

    pub fn job_show(&mut self, cx: &mut Context<Self>) {
        if let Some(j) = self.session().and_then(|s| s.job.as_mut()) {
            j.hidden = false;
        }
        cx.notify();
    }

    /// What a job's thread sent, applied.
    pub fn job_event(&mut self, ev: JobEvent, cx: &mut Context<Self>) {
        if let Some(j) = self.session().and_then(|s| s.job.as_mut()) {
            match ev {
                JobEvent::Step(s) => j.step(s),
                JobEvent::Line(l) => j.note(&l),
            }
        }
        cx.notify();
    }
}

/// The panel at the bottom of the window (mockup 67b's), while a job is shown.
pub fn panel(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<gpui_kit::AnyElement> {
    let j = s.job.as_ref()?;
    if j.hidden {
        return None;
    }
    let failed = j.error.is_some();
    let steps =
        j.steps
            .iter()
            .enumerate()
            .fold(div().flex().flex_col().gap(px(4.)), |d, (i, label)| {
                let ok = j.done || i < j.at;
                let now = !j.done && i == j.at;
                let mark = if ok {
                    icon("check", 13., t.success_text).into_any_element()
                } else if now && failed {
                    icon("x", 13., t.danger_text).into_any_element()
                } else if now {
                    icon("refresh", 13., t.accent_text).into_any_element()
                } else {
                    div()
                        .size(px(11.))
                        .mx(px(1.))
                        .rounded_full()
                        .border_1()
                        .border_color(t.text_faint)
                        .into_any_element()
                };
                d.child(
                    div()
                        .min_h(px(26.))
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .text_color(if ok || now { t.text } else { t.text_faint })
                        .child(mark)
                        .child(div().flex_1().min_w_0().child(tr(label))),
                )
            });
    let log = j.lines.iter().fold(div().flex().flex_col(), |d, l| {
        let bad = l.contains("stopped:") || l.contains("failed");
        d.child(
            div()
                .font_family(FONT_MONO)
                .text_size(TEXT_XS)
                .line_height(px(20.))
                .text_color(if bad { t.danger_text } else { t.text_muted })
                .child(l.clone()),
        )
    });
    let head_icon = if j.done {
        icon("check", 15., t.success_text)
    } else if failed {
        icon("warn", 15., t.danger_text)
    } else {
        icon("refresh", 15., t.accent_text)
    };
    let title: SharedString = match &j.error {
        Some(e) => format!("{}: {}", j.title, e).into(),
        None => j.title.clone().into(),
    };
    let all = j.lines.join("\n");
    let ended = !j.running();
    let head = div()
        .h(px(46.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(20.))
        .border_b_1()
        .border_color(t.line)
        .child(head_icon)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .font_weight(W_MEDIUM)
                .child(title),
        )
        .child(
            button("job-copy", t, BtnKind::Ghost, false)
                .child(icon("copy", 13., t.text_muted))
                .child(tr("Copy"))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(all.clone()))
                }))
                .test_support(),
        )
        .child(
            button(
                "job-close",
                t,
                if j.done {
                    BtnKind::Primary
                } else {
                    BtnKind::Default
                },
                false,
            )
            .child(tr(if ended { "Close" } else { "Hide" }))
            .on_click(cx.listener(|this, _, _, cx| this.job_close(cx)))
            .test_support(),
        );
    Some(
        div()
            .id("job-panel")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(330.))
            .flex()
            .flex_col()
            .bg(t.surface)
            .border_t_1()
            .border_color(t.line_strong)
            .shadow_lg()
            .occlude()
            .child(head)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .w(px(300.))
                            .flex_none()
                            .px(px(20.))
                            .py(px(12.))
                            .border_r_1()
                            .border_color(t.line)
                            .child(steps),
                    )
                    .child(
                        div()
                            .id("job-log")
                            .flex_1()
                            .min_w_0()
                            .px(px(20.))
                            .py(px(12.))
                            .overflow_y_scroll()
                            .restrict_scroll_to_axis()
                            .child(log),
                    ),
            )
            .test_support()
            .into_any_element(),
    )
}
