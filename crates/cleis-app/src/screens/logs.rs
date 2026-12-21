//! Mockup 97 (validated 21/12/2026): Settings › Logs, alone at the bottom of the settings'
//! sidebar. This computer: every message of the bar at the bottom of the window and what a
//! sync refused (`crate::client_log`). Server (admins): the server's own log (`GET /v1/logs`,
//! Seamline 0.5.8). Lines drawn only when in sight; a click opens the details; Shift+click
//! selects a run, Ctrl+click one more; Copy copies the selection, or every line shown; Ignore
//! takes a reviewed error out of the badge.

use crate::app::{CleisApp, Session};
use crate::client_log::{ClientLog, Level, LogLine};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Entity, SharedString, Subscription, TestSupportExt, Window,
    div, px,
};
use std::rc::Rc;

pub const PAGE: &str = "Logs";

#[derive(Default)]
pub struct LogsUi {
    /// The Server tab is shown.
    pub server: bool,
    /// Errors, Warnings or Info only.
    pub level: Option<Level>,
    /// 0: today, 1: 7 days, 2: 30 days.
    pub days: usize,
    pub search: Option<Entity<InputState>>,
    pub subs: Vec<Subscription>,
    /// The lines selected (their keys), and where a Shift+click starts.
    pub selected: Vec<String>,
    pub anchor: Option<String>,
    /// The line whose details are open.
    pub open: Option<String>,
    /// The server's log, as read last (grouped like this computer's).
    pub server_lines: Option<ClientLog>,
    pub server_busy: bool,
    pub server_error: Option<String>,
}

const DAYS: [&str; 3] = ["Today", "7 days", "30 days"];

/// The organization shown, when its member may read the server's log.
fn server_org(s: &Session) -> Option<&crate::org::OrgSession> {
    s.org
        .as_ref()
        .filter(|o| o.role().is_some_and(|r| r.is_admin()))
}

/// The lines of the tab shown, filters applied.
pub fn shown(s: &Session, query: &str) -> Vec<LogLine> {
    let ui = &s.logs;
    let lines = if ui.server {
        ui.server_lines.as_ref().map(|l| l.lines.as_slice())
    } else {
        Some(s.client_log.lines.as_slice())
    };
    let now = cleis_core::now();
    let since = match ui.days {
        0 => {
            let (y, m, d) = cleis_core::work::ymd(crate::screens::agenda::today());
            chrono::NaiveDate::from_ymd_opt(y as i32, m, d)
                .and_then(|x| x.and_hms_opt(0, 0, 0))
                .and_then(|x| x.and_local_timezone(chrono::Local).single())
                .map_or(now - 86_400, |x| x.timestamp())
        }
        1 => now - 7 * 86_400,
        _ => 0,
    };
    let q = cleis_core::text::fold(query.trim());
    lines
        .unwrap_or_default()
        .iter()
        .filter(|l| l.last >= since)
        .filter(|l| match ui.level {
            None => true,
            Some(Level::Info) => matches!(l.level, Level::Info | Level::Done),
            Some(x) => l.level == x,
        })
        .filter(|l| {
            q.is_empty()
                || cleis_core::text::fold(&format!(
                    "{} {} {} {}",
                    l.source, l.message, l.detail, l.org
                ))
                .contains(&q)
        })
        .cloned()
        .collect()
}

fn level_colour(t: &Tokens, l: Level) -> gpui_kit::Hsla {
    match l {
        Level::Error => t.danger_text,
        Level::Warning => t.warning_text,
        Level::Info => t.accent_text,
        Level::Done => t.success_text,
    }
}

fn time_of(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string()
        })
        .unwrap_or_default()
}

/// Date and second, the same in the page and in what is copied (read back by whoever helps).
fn when_of(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        })
        .unwrap_or_default()
}

/// The lines as text: for Copy and the file.
pub fn as_text(s: &Session, lines: &[LogLine]) -> String {
    let mut out = format!(
        "Cleis {} · {}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS
    );
    if let Some(o) = s.org.as_ref() {
        let v =
            o.ui.sending
                .as_ref()
                .and_then(|u| u.server_version.clone())
                .unwrap_or_default();
        out.push_str(&format!("{} · server {v} · {}\n", o.m.name, o.m.address));
    }
    for l in lines {
        out.push_str(&format!(
            "\n[{}] {} · {} · {}{}{}\n",
            l.level.label(),
            when_of(l.last),
            l.source,
            l.message,
            if l.org.is_empty() {
                String::new()
            } else {
                format!(" · {}", l.org)
            },
            if l.count > 1 {
                format!(" · ×{} since {}", l.count, when_of(l.first))
            } else {
                String::new()
            }
        ));
        for d in l.detail.lines().filter(|d| !d.trim().is_empty()) {
            out.push_str(&format!("    {d}\n"));
        }
    }
    out
}

fn chip_filter(
    id: &'static str,
    t: &Tokens,
    label: &str,
    n: Option<usize>,
    on: bool,
    pick: Option<Level>,
    cx: &mut Context<CleisApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(24.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(12.))
        .border_1()
        .border_color(if on { t.primary } else { t.line_strong })
        .when(on, |d| d.bg(t.accent_soft))
        .text_size(TEXT_SM)
        .font_weight(W_MEDIUM)
        .text_color(if on { t.accent_text } else { t.text_muted })
        .cursor_pointer()
        .hover(|d| d.bg(t.surface_hover))
        .child(crate::i18n::tr_owned(label))
        .when_some(n.filter(|n| *n > 0), |d, n| {
            d.child(
                div()
                    .px(px(5.))
                    .rounded(px(7.))
                    .text_size(TEXT_XS)
                    .bg(if pick == Some(Level::Error) {
                        t.danger_bg
                    } else {
                        t.surface_active
                    })
                    .text_color(if pick == Some(Level::Error) {
                        t.danger_text
                    } else {
                        t.text
                    })
                    .child(n.to_string()),
            )
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(s) = this.session() {
                s.logs.level = pick;
            }
            cx.notify();
        }))
        .test_support()
}

pub fn page(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> impl IntoElement {
    let ui = &s.logs;
    let query = ui
        .search
        .as_ref()
        .map(|i| i.read(cx).value().to_string())
        .unwrap_or_default();
    let lines = shown(s, &query);
    let all_of_tab = if ui.server {
        ui.server_lines
            .as_ref()
            .map(|l| l.lines.clone())
            .unwrap_or_default()
    } else {
        s.client_log.lines.clone()
    };
    let count = |lv: Level| {
        all_of_tab
            .iter()
            .filter(|l| l.level == lv && !l.ignored)
            .count()
    };
    let org = server_org(s);
    // Head: the title, This computer | Server, Copy and the file.
    let tabs = org.map(|o| {
        let opts = [
            tr("This computer").to_owned(),
            crate::trf!("Server · {}", o.m.name),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            seg_option(
                SharedString::from(format!("logs-tab-{i}")),
                t,
                (i == 1) == ui.server,
            )
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.logs_tab(i == 1, cx)))
            .test_support()
            .into_any_element()
        })
        .collect();
        div()
            .flex()
            .child(slide_seg("logs-tab", t, usize::from(ui.server), opts))
    });
    let head = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(page_heading(PAGE))
        .child(div().flex_1())
        .children(tabs)
        .when(ui.server, |d| {
            d.child(
                icon_button("logs-refresh", t, "refresh", false)
                    .tooltip(tip(tr("Read again")))
                    .on_click(cx.listener(|this, _, _, cx| this.logs_read_server(cx)))
                    .test_support(),
            )
        })
        .child(
            button("logs-copy", t, BtnKind::Default, false)
                .child(icon("copy", 14., t.text))
                .child(tr("Copy"))
                .tooltip(tip(tr("The lines selected, or every line shown")))
                .on_click(cx.listener(|this, _, _, cx| this.logs_copy(cx)))
                .test_support(),
        )
        .child(
            icon_button("logs-save", t, "download", false)
                .tooltip(tip(tr("Save as a text file")))
                .on_click(cx.listener(|this, _, _, cx| this.logs_save(cx)))
                .test_support(),
        );
    let filters = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .when_some(ui.search.as_ref(), |d, i| {
            d.child(div().w(px(260.)).child(search_box(i, "logs-search", t, cx)))
        })
        .child(chip_filter(
            "logs-all",
            t,
            "All",
            None,
            ui.level.is_none(),
            None,
            cx,
        ))
        .child(chip_filter(
            "logs-errors",
            t,
            "Errors",
            Some(count(Level::Error)),
            ui.level == Some(Level::Error),
            Some(Level::Error),
            cx,
        ))
        .child(chip_filter(
            "logs-warnings",
            t,
            "Warnings",
            Some(count(Level::Warning)),
            ui.level == Some(Level::Warning),
            Some(Level::Warning),
            cx,
        ))
        .child(chip_filter(
            "logs-info",
            t,
            "Info",
            None,
            ui.level == Some(Level::Info),
            Some(Level::Info),
            cx,
        ))
        .child(div().flex_1())
        .child({
            let opts = DAYS
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    seg_option(
                        SharedString::from(format!("logs-days-{i}")),
                        t,
                        i == ui.days,
                    )
                    .child(crate::i18n::tr_owned(l))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.session() {
                            s.logs.days = i;
                        }
                        cx.notify();
                    }))
                    .test_support()
                    .into_any_element()
                })
                .collect();
            div().flex().child(slide_seg("logs-days", t, ui.days, opts))
        });
    // The list: only the rows in sight.
    let rows = Rc::new(lines.clone());
    let n = rows.len();
    let list_el = gpui_kit::uniform_list(
        "logs-rows",
        n,
        cx.processor(
            move |this: &mut CleisApp, range: std::ops::Range<usize>, _window, cx| {
                let t = this.tokens(cx).clone();
                let crate::app::Phase::Main(s) = &this.phase else {
                    return vec![];
                };
                range
                    .filter_map(|i| rows.get(i).map(|l| (i, l)))
                    .map(|(i, l)| row(s, i, l, &t, cx))
                    .collect()
            },
        ),
    )
    .track_scroll(&s.scrolls.logs)
    .flex_1();
    let empty = n == 0;
    let list = div()
        .id("logs-list")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .when(empty, |d| {
            d.child(div().p(px(16.)).text_color(t.text_faint).child(
                if ui.server && ui.server_busy {
                    tr("Reading the server's log…")
                } else if ui.server && ui.server_error.is_some() {
                    tr("The server's log could not be read")
                } else {
                    tr("Nothing to show")
                },
            ))
        })
        .when(!empty, |d| {
            d.child(crate::scroll::uniform_area(&s.scrolls.logs, list_el, t, cx))
        })
        .test_support();
    let detail = ui
        .open
        .as_ref()
        .and_then(|k| lines.iter().find(|l| &l.key() == k))
        .map(|l| detail(s, l, t, cx));
    let frame = div()
        .flex_1()
        .min_h_0()
        .flex()
        .rounded(RADIUS_LG)
        .border_1()
        .border_color(t.line)
        .overflow_hidden()
        .child(list)
        .children(detail);
    div()
        .id("logs-page")
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(12.))
        .px(px(32.))
        .pt(px(24.))
        .pb(px(24.))
        .child(head)
        .child(filters)
        .child(frame)
        .test_support()
}

fn row(s: &Session, i: usize, l: &LogLine, t: &Tokens, cx: &mut Context<CleisApp>) -> AnyElement {
    let key = l.key();
    let on = s.logs.selected.contains(&key);
    let k2 = key.clone();
    div()
        .id(SharedString::from(format!("logs-row-{i}")))
        .w_full()
        .h(px(32.))
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(14.))
        .border_b_1()
        .border_color(t.line)
        .text_size(TEXT_SM)
        .cursor_pointer()
        .when(on, |d| d.bg(t.accent_soft))
        .when(!on, |d| d.hover(|d| d.bg(t.surface_hover)))
        .child(
            div()
                .w(px(66.))
                .flex_none()
                .font_family(FONT_MONO)
                .text_color(t.text_faint)
                .child(time_of(l.last)),
        )
        .child(
            div()
                .size(px(8.))
                .flex_none()
                .rounded(px(4.))
                .bg(if l.ignored {
                    t.text_faint
                } else {
                    level_colour(t, l.level)
                }),
        )
        .child(
            div()
                .w(px(96.))
                .flex_none()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_color(t.text_muted)
                .child(crate::i18n::tr_owned(&l.source)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(l.message.clone())
                .when(!l.org.is_empty(), |d| {
                    d.child(
                        div()
                            .ml(px(6.))
                            .text_color(t.text_faint)
                            .child(l.org.clone()),
                    )
                })
                .flex()
                .items_center(),
        )
        .when(l.count > 1, |d| {
            d.child(chip(t, Tone::Neutral, format!("×{}", l.count), false).flex_none())
        })
        .on_click(cx.listener(move |this, ev: &gpui_kit::ClickEvent, _, cx| {
            let m = ev.modifiers();
            let more = m.secondary(cx);
            this.logs_pick(&k2, m.shift, more, cx);
        }))
        .test_support()
        .into_any_element()
}

fn detail(s: &Session, l: &LogLine, t: &Tokens, cx: &mut Context<CleisApp>) -> impl IntoElement {
    let kv = |k: &str, v: String| {
        div()
            .flex()
            .gap(px(10.))
            .text_size(TEXT_SM)
            .py(px(2.))
            .child(
                div()
                    .w(px(92.))
                    .flex_none()
                    .text_color(t.text_muted)
                    .child(crate::i18n::tr_owned(k)),
            )
            .child(div().min_w_0().child(v))
    };
    let tone = match l.level {
        Level::Error => Tone::Danger,
        Level::Warning => Tone::Warn,
        Level::Done => Tone::Ok,
        Level::Info => Tone::Set,
    };
    let key = l.key();
    let k_ignore = key.clone();
    div()
        .id("logs-detail")
        .w(px(380.))
        .flex_none()
        .h_full()
        .border_l_1()
        .border_color(t.line)
        .bg(t.surface)
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(16.))
                .pt(px(14.))
                .pb(px(10.))
                .child(chip(t, tone, tr(l.level.label()), false))
                .when(l.ignored, |d| {
                    d.child(chip(t, Tone::Neutral, tr("Reviewed"), false))
                })
                .child(div().flex_1())
                .child(
                    icon_button("logs-detail-close", t, "x", true)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.session() {
                                s.logs.open = None;
                            }
                            cx.notify();
                        }))
                        .test_support(),
                ),
        )
        .child(
            div()
                .px(px(16.))
                .pb(px(10.))
                .font_weight(W_STRONG)
                .child(l.message.clone()),
        )
        .child(
            div()
                .px(px(16.))
                .pb(px(12.))
                .child(kv("First", when_of(l.first)))
                .child(kv("Last", when_of(l.last)))
                .child(kv("Times", l.count.to_string()))
                .child(kv("Source", crate::i18n::tr_owned(&l.source)))
                .when(!l.org.is_empty(), |d| {
                    d.child(kv(
                        if s.logs.server {
                            "Member"
                        } else {
                            "Organization"
                        },
                        l.org.clone(),
                    ))
                }),
        )
        .when(!l.detail.is_empty(), |d| {
            d.child(
                div()
                    .mx(px(16.))
                    .p(px(10.))
                    .rounded(RADIUS_MD)
                    .border_1()
                    .border_color(t.line)
                    .bg(t.bg)
                    .font_family(FONT_MONO)
                    .text_size(TEXT_XS)
                    .text_color(t.text_muted)
                    .children(l.detail.lines().map(|x| div().child(x.to_owned()))),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .p(px(16.))
                .child(
                    button("logs-detail-copy", t, BtnKind::Default, true)
                        .child(icon("copy", 13., t.text))
                        .child(tr("Copy"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.logs_copy_keys(vec![key.clone()], cx)
                        }))
                        .test_support(),
                )
                .child(div().flex_1())
                .when(
                    l.level == Level::Error && !l.ignored && !s.logs.server,
                    |d| {
                        d.child(
                            button("logs-ignore", t, BtnKind::Default, true)
                                .child(tr("Ignore"))
                                .tooltip(tip(tr(
                                    "Reviewed: no longer counted; back if it happens again",
                                )))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.logs_ignore(k_ignore.clone(), cx)
                                }))
                                .test_support(),
                        )
                    },
                ),
        )
        .test_support()
}

impl CleisApp {
    /// The search box of Logs, made at the first drawing of the page.
    pub fn ensure_logs_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        if s.logs.search.is_some() || !crate::screens::settings::on_page(s, PAGE) {
            return;
        }
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search")));
        let sub = cx.observe(&search, |_, _, cx| cx.notify());
        if let Some(s) = self.session() {
            s.logs.search = Some(search);
            s.logs.subs.push(sub);
        }
    }

    pub fn logs_tab(&mut self, server: bool, cx: &mut Context<Self>) {
        if let Some(s) = self.session() {
            s.logs.server = server;
            s.logs.selected.clear();
            s.logs.anchor = None;
            s.logs.open = None;
        }
        if server {
            self.logs_read_server(cx);
        }
        cx.notify();
    }

    /// The server's log read again (in the background).
    pub fn logs_read_server(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            if let Some(s) = self.session() {
                s.logs.server_lines = Some(crate::demo::server_log());
            }
            cx.notify();
            return;
        }
        let Some(conn) = self.org_conn() else { return };
        if let Some(s) = self.session() {
            s.logs.server_busy = true;
            s.logs.server_error = None;
        }
        let task = cx.background_spawn(async move {
            conn.client
                .get::<cleis_core::org::ServerLogs>("/v1/logs")
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    s.logs.server_busy = false;
                    match r {
                        Ok(l) => s.logs.server_lines = Some(group_server(l)),
                        Err(e) => s.logs.server_error = Some(e),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// A click on a line: Shift selects the run from the last click, Ctrl / ⌘ one more.
    pub fn logs_pick(&mut self, key: &str, shift: bool, more: bool, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let query = s
            .logs
            .search
            .as_ref()
            .map(|i| i.read(cx).value().to_string())
            .unwrap_or_default();
        let keys: Vec<String> = shown(s, &query).iter().map(LogLine::key).collect();
        let ui = &mut s.logs;
        match (shift, more, ui.anchor.clone()) {
            (true, _, Some(a)) => {
                let (i, j) = (
                    keys.iter().position(|k| *k == a),
                    keys.iter().position(|k| k == key),
                );
                if let (Some(i), Some(j)) = (i, j) {
                    let (i, j) = (i.min(j), i.max(j));
                    ui.selected = keys[i..=j].to_vec();
                }
            }
            (_, true, _) => {
                if let Some(p) = ui.selected.iter().position(|k| k == key) {
                    ui.selected.remove(p);
                } else {
                    ui.selected.push(key.to_owned());
                }
                ui.anchor = Some(key.to_owned());
            }
            _ => {
                ui.selected = vec![key.to_owned()];
                ui.anchor = Some(key.to_owned());
            }
        }
        ui.open = Some(key.to_owned());
        cx.notify();
    }

    /// Copy: the lines selected, or every line shown.
    pub fn logs_copy(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let keys = s.logs.selected.clone();
        self.logs_copy_keys(keys, cx);
    }

    pub fn logs_copy_keys(&mut self, keys: Vec<String>, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let query = s
            .logs
            .search
            .as_ref()
            .map(|i| i.read(cx).value().to_string())
            .unwrap_or_default();
        let mut lines = shown(s, &query);
        if !keys.is_empty() {
            lines.retain(|l| keys.contains(&l.key()));
        }
        let text = as_text(s, &lines);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        if let Some(s) = self.session() {
            s.toast =
                Some(crate::i18n::plural(lines.len(), "{} line copied", "{} lines copied").into());
        }
        cx.notify();
    }

    /// The same text in a file.
    pub fn logs_save(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let query = s
            .logs
            .search
            .as_ref()
            .map(|i| i.read(cx).value().to_string())
            .unwrap_or_default();
        let mut lines = shown(s, &query);
        if !s.logs.selected.is_empty() {
            lines.retain(|l| s.logs.selected.contains(&l.key()));
        }
        let text = as_text(s, &lines);
        let dir = directories::UserDirs::new()
            .and_then(|u| u.document_dir().map(std::path::Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir);
        let name = format!(
            "Cleis logs {}.txt",
            chrono::Local::now().format("%Y-%m-%d %H-%M")
        );
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let r = std::fs::write(&path, text.as_bytes());
                this.update(cx, |this, cx| {
                    if let Some(s) = this.session() {
                        s.toast = Some(match r {
                            Ok(()) => tr("Saved").into(),
                            Err(e) => crate::trf!("Not saved: {}", e).into(),
                        });
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Ignore: the line reviewed, with the lines selected with it.
    pub fn logs_ignore(&mut self, key: String, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let mut keys = s.logs.selected.clone();
        if !keys.contains(&key) {
            keys = vec![key];
        }
        s.client_log.ignore(&keys);
        cx.notify();
    }

    /// Details of the bar at the bottom of the window: Logs, on its line.
    /// 21/12/2026 (request of 17:02): Settings › Logs opened from another tab (Activity), back
    /// to it by the gear.
    pub fn logs_open(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        if s.tab != crate::app::Tab::Settings {
            s.before_settings = Some((s.tab, s.scope.clone()));
            self.open_tab(crate::app::Tab::Settings, None, cx);
        }
        self.go_to_page(PAGE, cx);
    }

    pub fn logs_open_message(&mut self, message: &str, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(key) = s.client_log.line_of(message).map(LogLine::key) else {
            return;
        };
        s.logs.server = false;
        s.logs.level = None;
        s.logs.days = 2;
        s.logs.selected = vec![key.clone()];
        s.logs.anchor = Some(key.clone());
        s.logs.open = Some(key);
        if s.tab != crate::app::Tab::Settings {
            s.before_settings = Some((s.tab, s.scope.clone()));
            self.open_tab(crate::app::Tab::Settings, None, cx);
        }
        self.go_to_page(PAGE, cx);
    }
}

/// The server's lines grouped as this computer's (the same message one line, with its count).
pub fn group_server(l: cleis_core::org::ServerLogs) -> ClientLog {
    let mut out = ClientLog::open(None);
    for x in l.lines.into_iter().rev() {
        out.add_at(
            x.at,
            Level::of(&x.level),
            &x.source,
            &x.message,
            &x.detail,
            &x.member,
        );
    }
    out
}

/// Mockup 97: Logs at the foot of a tab's navigation (Settings; Activity, 21/12/2026), below a
/// line, with its count of errors not reviewed (24 h).
pub fn nav_foot(
    s: &Session,
    t: &Tokens,
    active: bool,
    id: &'static str,
    cx: &mut Context<CleisApp>,
) -> gpui_kit::Div {
    let unseen = s.client_log.unseen_errors(cleis_core::now());
    let unseen_id = if id == "set-Logs" {
        "set-logs-unseen"
    } else {
        "act-logs-unseen"
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .child(div().flex_1().min_h(px(12.)))
        .child(div().mx(px(2.)).my(px(6.)).h(px(1.)).bg(t.line))
        .child(
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(8.))
                .h(CONTROL_MD)
                .flex_none()
                .px(px(8.))
                .rounded(RADIUS_MD)
                .cursor_pointer()
                .text_color(if active { t.accent_text } else { t.text_muted })
                .when(active, |d| d.bg(t.accent_soft))
                .hover(|d| d.bg(t.surface_hover))
                .child(icon(
                    "note",
                    16.,
                    if active { t.accent_text } else { t.text_muted },
                ))
                .child(tr("Logs"))
                .when(unseen > 0, |d| {
                    d.child(
                        div()
                            .id(unseen_id)
                            .ml_auto()
                            .px(px(6.))
                            .rounded(px(8.))
                            .bg(t.danger_bg)
                            .text_color(t.danger_text)
                            .text_size(TEXT_XS)
                            .font_weight(W_MEDIUM)
                            .child(unseen.to_string())
                            .test_support(),
                    )
                })
                .on_click(cx.listener(|this, _, _, cx| this.logs_open(cx)))
                .test_support(),
        )
}
