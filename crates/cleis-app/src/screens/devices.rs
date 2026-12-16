//! Settings › Devices (D-176): the computers using this vault (each writes its own line, the
//! sync carries it to the others), then where you are signed in to the organization's server.

use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::device::Device;
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, div, px};
use std::path::{Path, PathBuf};

thread_local! {
    static IDS: std::cell::RefCell<std::collections::HashMap<PathBuf, String>> =
        Default::default();
}

/// The columns of both tables of Settings › Devices, so they stand one above the other.
pub const DEV_SECOND: f32 = 160.;
pub const DEV_ACTIVE: f32 = 180.;
pub const DEV_ACTION: f32 = 120.;

/// Where this computer keeps its id: beside the vault, never in it (the vault goes to the
/// other computers).
pub fn id_path(vault: &Path) -> PathBuf {
    let mut p = vault.as_os_str().to_owned();
    p.push(".device");
    PathBuf::from(p)
}

/// This computer's id for the vault at `vault` (made at the first call).
pub fn this_device(vault: &Path) -> String {
    if let Some(id) = IDS.with(|m| m.borrow().get(vault).cloned()) {
        return id;
    }
    let file = id_path(vault);
    let id = std::fs::read_to_string(&file)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| s.len() >= 16)
        .unwrap_or_else(|| {
            let id = uuid::Uuid::new_v4().to_string();
            let _ = std::fs::write(&file, &id);
            id
        });
    IDS.with(|m| m.borrow_mut().insert(vault.to_owned(), id.clone()));
    id
}

impl CleisApp {
    /// Writes this computer's line into the vault when it is new or old (D-176): at opening and
    /// after a sync, at most once an hour.
    pub fn note_device(&mut self) {
        let id = this_device(&self.path);
        let demo = self.demo;
        let Some(s) = self.session() else { return };
        let now = cleis_core::now();
        // The demo is "MAC-LEA" wherever it runs (captures).
        let (name, os) = if demo {
            ("MAC-LEA".to_owned(), "macOS")
        } else {
            (crate::org::computer_name(), crate::org::os_name())
        };
        let version = env!("CARGO_PKG_VERSION");
        let known = s
            .vault
            .devices()
            .ok()
            .and_then(|l| l.into_iter().find(|d| d.id == id));
        if known
            .as_ref()
            .is_some_and(|d| d.forgotten || !d.stale(&name, os, version, now))
        {
            return;
        }
        let d = Device {
            id,
            name,
            os: os.into(),
            version: version.into(),
            first_seen: known.map_or(now, |d| d.first_seen),
            last_seen: now,
            forgotten: false,
        };
        let _ = s.vault.put_device(&d);
    }

    /// 16/12/2026 (user's request): the device kept as forgotten; at its next sync it signs
    /// out of its accounts, closes the vault and erases what it keeps of it
    /// (`erase_if_forgotten`).
    pub fn forget_device(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(mut d) = s
            .vault
            .devices()
            .ok()
            .and_then(|l| l.into_iter().find(|d| d.id == id))
        else {
            return;
        };
        d.forgotten = true;
        if s.vault.put_device(&d).is_ok() {
            s.toast = Some(tr("Forgotten").into());
        }
        cx.notify();
    }

    pub fn ask_forget_device(&mut self, id: &str, cx: &mut Context<Self>) {
        let name = self
            .session()
            .and_then(|s| s.vault.devices().ok())
            .and_then(|l| l.into_iter().find(|d| d.id == id))
            .map(|d| d.name.to_uppercase())
            .unwrap_or_default();
        if let Some(s) = self.session() {
            s.device_to_forget = Some(id.to_owned());
        }
        self.ask(
            crate::app::Confirm {
                title: crate::trf!("Forget {}?", name).into(),
                body: tr(
                    "At its next sync it signs out of its accounts, closes the vault and erases it there. The vault stays here and at its place.",
                )
                .into(),
                button: tr("Forget").into(),
                action: crate::app::ConfirmAction::ForgetDevice,
                alt: None,
            },
            cx,
        );
    }

    /// This computer forgotten from another device: back at the first launch, the vault's
    /// files here erased (its accounts' sign-ins with them). Checked every few seconds.
    pub fn erase_if_forgotten(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        if self.demo {
            return;
        }
        let Some(s) = self.session() else { return };
        let now = cleis_core::now();
        if now - s.forgotten_checked < 5 {
            return;
        }
        s.forgotten_checked = now;
        let me = this_device(&path);
        let gone = s
            .vault
            .devices()
            .ok()
            .is_some_and(|l| l.iter().any(|d| d.id == me && d.forgotten));
        if gone {
            cx.defer_in(window, |this, window, cx| this.erase_here(window, cx));
        }
    }
}

pub fn page(s: &Session, path: &Path, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let me = this_device(path);
    let mut list: Vec<Device> = s
        .vault
        .devices()
        .unwrap_or_default()
        .into_iter()
        .filter(|d| !d.forgotten)
        .collect();
    list.sort_by_key(|d| (d.id != me, std::cmp::Reverse(d.last_seen)));
    let now = cleis_core::now();
    let cols = |d: Div| d.flex().items_center().gap(px(12.)).px(px(20.));
    let mut table = div().flex().flex_col().child(
        cols(div())
            .h(px(32.))
            .border_b_1()
            .border_color(t.line)
            .text_size(TEXT_XS)
            .text_color(t.text_muted)
            .font_weight(W_MEDIUM)
            .child(div().flex_1().min_w_0().child(tr("Device")))
            // D-183: the same columns as the table below (Cleis there, Two-step verification
            // in the organization's).
            .child(div().w(px(DEV_SECOND)).child("Cleis"))
            .child(div().w(px(DEV_ACTIVE)).child(tr("Last active")))
            .child(div().w(px(DEV_ACTION))),
    );
    let n = list.len();
    for (i, d) in list.into_iter().enumerate() {
        let current = d.id == me;
        let id = d.id.clone();
        table = table.child(
            cols(div())
                .id(SharedString::from(format!("device-{i}")))
                .h(px(44.))
                .when(i + 1 < n, |r| r.border_b_1().border_color(t.line))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon(
                            if super::add_phone::is_phone(&d.os) {
                                "phone"
                            } else {
                                "laptop"
                            },
                            16.,
                            t.text_muted,
                        ))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(format!("{} · {}", d.name.to_uppercase(), d.os)),
                        ),
                )
                .child(
                    div()
                        .w(px(DEV_SECOND))
                        .text_color(t.text_muted)
                        .child(d.version.clone()),
                )
                .child(
                    div()
                        .w(px(DEV_ACTIVE))
                        .text_color(t.text_muted)
                        .child(if current {
                            tr("Now").to_owned()
                        } else {
                            crate::format::when_short(d.last_seen, now)
                        }),
                )
                .child(
                    div()
                        .w(px(DEV_ACTION))
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .when(current, |x| x.child(chip(t, Tone::Ok, tr("This device"), true)))
                        .when(!current && now - d.first_seen < 86_400, |x| {
                            x.child(
                                div()
                                    .id(SharedString::from(format!("device-new-{i}")))
                                    .child(chip(t, Tone::Ok, tr("New"), false))
                                    .test_support(),
                            )
                        })
                        .when(!current, |x| {
                            x.child(
                                button(
                                    SharedString::from(format!("forget-device-{i}")),
                                    t,
                                    BtnKind::Ghost,
                                    true,
                                )
                                .child(tr("Forget"))
                                .tooltip(tip(tr(
                                    "At its next sync it signs out, closes the vault and erases it there",
                                )))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.ask_forget_device(&id, cx)
                                }))
                                .test_support(),
                            )
                        }),
                )
                .test_support(),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .child(crate::ui::page_heading("Devices"))
                .child(
                    button("add-phone-open", t, BtnKind::Primary, false)
                        .child(icon("plus", 13., gpui_kit::white()))
                        .child(tr("Add a phone"))
                        .on_click(cx.listener(|this, _, _, cx| this.open_add_phone(cx)))
                        .test_support(),
                ),
        )
        .child(
            section(t)
                .p_0()
                .gap_0()
                .overflow_hidden()
                .child(
                    div()
                        .id("devices-vault-title")
                        .px(px(20.))
                        .pt(px(16.))
                        .pb(px(8.))
                        .child(section_title(t, tr("This vault")))
                        .tooltip(tip(tr(
                            "The computers that open this vault, as its sync tells them to each other",
                        ))),
                )
                .child(table),
        )
        .children(super::org::devices_section(s, t, cx))
}
