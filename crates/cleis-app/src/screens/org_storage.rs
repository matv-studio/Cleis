//! Mockup 91 (S-13): Settings › Server › Sync & backups of an organization on a server. Its
//! data, backups and copies are the server's: This server (where it keeps the organization,
//! Back up now, Move…), Copies elsewhere (SFTP and NAS made by the server, Move…, Disconnect),
//! History (on the server and at each copy: Restore…, Download, Delete).

use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::org::OrgSession;
use crate::theme::*;
use crate::ui::*;
use cleis_core::org::{BackupName, CopyChange, CopySpec, Storage};
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, div, px};

/// Whether `o` keeps its data on its server (every organization but a shared folder's).
pub fn on_server(o: &OrgSession) -> bool {
    !o.m.in_folder()
}

enum Ask {
    View,
    Backup,
    Delete(String),
    Restore(String),
    Copies(CopyChange),
}

impl CleisApp {
    fn org_storage(&mut self, ask: Ask, cx: &mut Context<Self>) {
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        let busy = match &ask {
            Ask::View => None,
            Ask::Backup => Some("Backing up…"),
            Ask::Delete(_) => Some("Deleting…"),
            Ask::Restore(_) => Some("Restoring…"),
            Ask::Copies(_) => Some("Checking the place…"),
        };
        let Some(key) = crate::screens::org::org_mut(self).map(|o| {
            o.ui.storage_asked = true;
            o.ui.storage_busy = busy;
            o.ui.storage_error = None;
            o.m.key()
        }) else {
            return;
        };
        cx.notify();
        let task = cx.background_spawn(async move {
            let r: Result<Option<Storage>, String> = (|| {
                Ok(match ask {
                    Ask::View => Some(conn.client.get("/v1/storage").map_err(|e| e.to_string())?),
                    Ask::Backup => Some(
                        conn.call("/v1/storage/backup", &())
                            .map_err(|e| e.to_string())?,
                    ),
                    Ask::Delete(name) => Some(
                        conn.call("/v1/storage/delete", &BackupName { name })
                            .map_err(|e| e.to_string())?,
                    ),
                    Ask::Restore(name) => {
                        let _: cleis_core::org::PushReply = conn
                            .call("/v1/storage/restore", &BackupName { name })
                            .map_err(|e| e.to_string())?;
                        Some(conn.client.get("/v1/storage").map_err(|e| e.to_string())?)
                    }
                    Ask::Copies(c) => Some(
                        conn.call("/v1/storage/copies", &c)
                            .map_err(|e| e.to_string())?,
                    ),
                })
            })();
            r
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                app.in_org(&key, |app| {
                    let Some(s) = app.session() else { return };
                    let placing = s.place.as_ref().is_some_and(|d| d.org_backups && d.busy);
                    let placed = r.is_ok() && placing;
                    if placing
                        && let Err(e) = &r
                        && let Some(d) = s.place.as_mut()
                    {
                        d.busy = false;
                        d.error = Some(e.clone().into());
                    }
                    if let Some(o) = s.org.as_mut() {
                        o.ui.storage_busy = None;
                        match r {
                            Ok(Some(st)) => o.ui.storage = Some(st),
                            Ok(None) => {}
                            Err(e) => o.ui.storage_error = Some(e),
                        }
                        o.ui.storage_restore = None;
                    }
                    if placed {
                        s.place = None;
                        s.toast = Some(tr("Backups will be copied there too").into());
                    }
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn org_storage_view(&mut self, cx: &mut Context<Self>) {
        self.org_storage(Ask::View, cx);
    }

    pub fn org_storage_backup(&mut self, cx: &mut Context<Self>) {
        self.org_storage(Ask::Backup, cx);
    }

    /// A copy given to the server from the place dialog (SFTP or NAS): added, or put in place
    /// of the one being moved.
    pub fn org_storage_copy(
        &mut self,
        place: crate::remote::RemotePlace,
        secret: crate::remote::Secret,
        cx: &mut Context<Self>,
    ) {
        use crate::remote::RemotePlace;
        let weekly = self
            .session()
            .and_then(|s| s.place.as_ref())
            .is_some_and(|d| d.weekly);
        let every_hours = if weekly { 168 } else { 24 };
        let spec = match place {
            RemotePlace::Sftp {
                host,
                port,
                user,
                path,
                host_key,
            } => CopySpec {
                kind: "sftp".into(),
                host,
                port,
                user,
                path,
                password: secret.token,
                key: secret.key,
                host_key,
                every_hours,
            },
            RemotePlace::WebDav {
                url, user, cert, ..
            } => CopySpec {
                kind: "webdav".into(),
                host: url,
                user,
                password: secret.token,
                host_key: cert,
                every_hours,
                ..Default::default()
            },
            _ => {
                if let Some(d) = self.session().and_then(|s| s.place.as_mut()) {
                    d.busy = false;
                    d.error = Some(tr("The server copies to SFTP or a NAS").into());
                }
                cx.notify();
                return;
            }
        };
        self.org_storage_spec(spec, cx);
    }

    /// A copy given to the server: added, or put in place of the one being moved.
    pub fn org_storage_spec(&mut self, spec: CopySpec, cx: &mut Context<Self>) {
        let id = crate::screens::org::org_mut(self).and_then(|o| o.ui.storage_move.take());
        self.org_storage(
            Ask::Copies(CopyChange {
                spec: Some(spec),
                id,
                remove: false,
            }),
            cx,
        );
    }

    /// Mockup 93, items 6 and 7: the data folder moved to `to` on the same machine. The server
    /// copies, then starts again from there; its page is asked again until it has.
    pub fn org_relocate(&mut self, to: String, cx: &mut Context<Self>) {
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        let Some(key) = crate::screens::org::org_mut(self).map(|o| {
            o.ui.storage_busy = Some("Moving the data…");
            o.ui.storage_error = None;
            o.m.key()
        }) else {
            return;
        };
        cx.notify();
        let demo = self.demo;
        let task = cx.background_spawn(async move {
            if demo {
                return Err(tr("Not in the demo").to_owned());
            }
            conn.call::<_, Storage>("/v1/storage/relocate", &cleis_core::org::Relocate { to })
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            let mut before = String::new();
            let started = this
                .update(cx, |app, cx| {
                    let mut ok = false;
                    app.in_org(&key, |app| {
                        if let Some(o) = crate::screens::org::org_mut(app) {
                            before =
                                o.ui.storage
                                    .as_ref()
                                    .map(|s| s.data_dir.clone())
                                    .unwrap_or_default();
                            match r {
                                Ok(st) => {
                                    o.ui.storage = Some(st);
                                    ok = true;
                                }
                                Err(e) => {
                                    o.ui.storage_busy = None;
                                    o.ui.storage_error = Some(e);
                                }
                            }
                        }
                    });
                    cx.notify();
                    ok
                })
                .unwrap_or(false);
            if !started {
                return;
            }
            // Asked again until the copy is over (the server stops a moment to start again).
            for _ in 0..450 {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                let Some(mut conn) = this
                    .update(cx, |app, _| app.in_org(&key, |a| a.org_conn()).flatten())
                    .ok()
                    .flatten()
                else {
                    return;
                };
                let st = cx
                    .background_spawn(async move { conn.get::<Storage>("/v1/storage").ok() })
                    .await;
                let Some(st) = st else { continue };
                let done = st.relocating.is_none();
                let moved = done && st.data_dir != before;
                this.update(cx, |app, cx| {
                    app.in_org(&key, |app| {
                        if let Some(o) = crate::screens::org::org_mut(app) {
                            if done {
                                o.ui.storage_busy = None;
                                if moved {
                                    o.ui.relocated_at = Some(cleis_core::now());
                                }
                            }
                            o.ui.storage = Some(st);
                        }
                    });
                    cx.notify();
                })
                .ok();
                if done {
                    return;
                }
            }
        })
        .detach();
    }

    fn org_storage_download(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(conn) = self.org_conn() else {
            return;
        };
        let dir = dirs_download();
        let rx = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(to))) = rx.await else { return };
            let r = cx
                .background_spawn(async move {
                    let res = conn
                        .client
                        .send("GET", &format!("/v1/storage/file?name={name}"), None)
                        .map_err(|e| e.to_string())?;
                    if res.status != 200 {
                        return Err(String::from_utf8_lossy(&res.body).into_owned());
                    }
                    std::fs::write(&to, &res.body).map_err(|e| e.to_string())
                })
                .await;
            this.update(cx, |app, cx| {
                if let Some(s) = app.session() {
                    match r {
                        Ok(()) => s.toast_tone(tr("Backup downloaded"), true),
                        Err(e) => s.toast_tone(crate::trf!("Not downloaded: {}", e), false),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// Mockup 93, item 2: the organization's Stack as files on the server (its Readable folders):
/// where, how many, and Copy the path.
fn stack_row(sp: &cleis_core::org::StackPlace, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let path = crate::format::path_shown(&sp.dir);
    let copy = path.clone();
    row(t, true)
        .child(div().flex_none().child(tr("Stack")))
        .child(
            div()
                .id("st-stack-info")
                .child(icon("info", 12., t.text_faint))
                .tooltip(tip(tr(
                    "The Readable folders of the organization's Stack, as files: pages in Markdown, tables in CSV, files as they are. Encrypted folders stay sealed in the server's data.",
                ))),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("st-stack-dir")
                .min_w_0()
                .truncate()
                .font_family(FONT_MONO)
                .text_size(TEXT_SM)
                .child(path)
                .test_support(),
        )
        .child(
            div()
                .flex_none()
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(crate::trf!(
                    "{} · {}",
                    crate::i18n::plural(sp.files as usize, "{} file", "{} files"),
                    crate::format::size(sp.bytes)
                )),
        )
        .child(
            icon_button("st-stack-copy", t, "copy", true)
                .tooltip(tip(tr("Copy the path")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_with(copy.clone(), "Path", false, cx)
                }))
                .test_support(),
        )
}

/// Mockup 93, item 12: the Stack card of the organization's Stack page, once the server keeps
/// it (asks the server for its storage page the first time).
pub fn stack_card(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let o = s.org.as_ref().filter(|o| on_server(o))?;
    if !o.can(cleis_core::org::Perm::Backups) {
        return None;
    }
    if !o.ui.storage_asked {
        let app = cx.entity().downgrade();
        cx.defer(move |cx| {
            app.update(cx, |a, cx| a.org_storage_view(cx)).ok();
        });
    }
    let sp = o.ui.storage.as_ref()?.stack.clone()?;
    Some(
        section(t)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon("layers", 14., t.text_muted))
                    .child(section_title(t, "On the server")),
            )
            .child(stack_row(&sp, t, cx)),
    )
}

/// An element id made once per row and kept (ids are `&'static str` for some helpers).
fn leak_id(prefix: &str, i: usize) -> &'static str {
    Box::leak(format!("{prefix}-{i}").into_boxed_str())
}

/// Organization's data (mockup 93, items 1 and 7): where the server keeps it, its size; while
/// it moves, the old folder, the new one and Moving…; then Moved and the time.
fn data_place_line(d: Div, st: &Storage, moved_at: Option<i64>, t: &Tokens) -> Div {
    let mono = |p: &str, c| {
        div()
            .min_w_0()
            .truncate()
            .font_family(FONT_MONO)
            .text_size(TEXT_SM)
            .text_color(c)
            .child(crate::format::path_shown(p))
    };
    if let Some(to) = &st.relocating {
        return d
            .child(mono(&st.data_dir, t.text_faint))
            .child(icon("arrowR", 12., t.text_faint))
            .child(mono(to, t.text))
            .child(chip(t, Tone::Set, tr("Moving…"), false));
    }
    d.child(mono(&st.data_dir, t.text))
        .when(st.data_bytes > 0, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_size(TEXT_SM)
                    .text_color(t.text_muted)
                    .child(crate::format::size(st.data_bytes)),
            )
        })
        .when_some(moved_at, |d, at| {
            d.child(chip(
                t,
                Tone::Ok,
                crate::trf!("Moved {}", crate::format::when_short(at, cleis_core::now())),
                true,
            ))
        })
        .when_some(st.relocate_error.clone(), |d, e| {
            d.child(
                chip(t, Tone::Danger, tr("Not moved"), true)
                    .id("st-move-error")
                    .tooltip(tip(e)),
            )
        })
}

fn dirs_download() -> std::path::PathBuf {
    directories::UserDirs::new()
        .and_then(|d| d.download_dir().map(|p| p.to_path_buf()))
        .unwrap_or_else(std::env::temp_dir)
}

/// The page (Super Admin, admins with the Backups right).
pub fn page(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let Some(o) = s.org.as_ref() else {
        return div();
    };
    if !o.ui.storage_asked {
        let app = cx.entity().downgrade();
        cx.defer(move |cx| {
            app.update(cx, |a, cx| a.org_storage_view(cx)).ok();
        });
    }
    let st = o.ui.storage.clone().unwrap_or_default();
    let busy = o.ui.storage_busy;
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_h(px(32.))
        .child(crate::ui::page_heading("Sync & backups"))
        .child(
            chip(t, Tone::Neutral, o.m.name.clone(), false)
                .child(icon("users", 12., t.text_muted))
                .flex_row_reverse(),
        );
    // This server: where it keeps the organization; Back up now on its line (22:14).
    let server = section(t)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon("server", 16., t.text_muted))
                .child(section_title(t, tr("This server")))
                .child(div().flex_1())
                .when_some(busy, |d, b| {
                    d.child(div().text_size(TEXT_SM).text_color(t.text_muted).child(tr(b)))
                })
                .child(
                    button("org-backup-now", t, BtnKind::Primary, false)
                        .when(busy.is_some(), |b| b.opacity(0.45))
                        .child(icon("upload", 16., t.primary_ink))
                        .child(tr("Back up now"))
                        .when(busy.is_none(), |b| {
                            b.on_click(cx.listener(|this, _, _, cx| this.org_storage_backup(cx)))
                        })
                        .test_support(),
                ),
        )
        .child(
            row(t, true)
                .child(div().flex_none().child(tr("Organization's data")))
                .child(
                    div()
                        .id("st-data-info")
                        .child(icon("info", 12., t.text_faint))
                        .tooltip(tip(tr(
                            "Kept by the server only: nothing of the organization stays on the members' computers",
                        ))),
                )
                .child(div().flex_1())
                .map(|d| data_place_line(d, &st, o.ui.relocated_at, t))
                .child({
                    let moving = st.relocating.is_some() || busy.is_some();
                    button("st-move", t, BtnKind::Default, true)
                        .when(moving, |b| b.opacity(0.45))
                        .child(icon("arrowR", 13., t.text))
                        .child(tr("Move…"))
                        .tooltip(tip(tr(
                            "Another folder of this server's machine: the server stays, with its address",
                        )))
                        .when(!moving, |b| {
                            b.on_click(cx.listener(|this, _, window, cx| {
                                this.open_relocate(window, cx)
                            }))
                        })
                        .test_support()
                }),
        )
        .when_some(st.stack.clone(), |d, sp| d.child(stack_row(&sp, t, cx)));
    let mut copies = div().flex().flex_col().child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .pt(px(6.))
            .child(icon("copy", 14., t.text_muted))
            .child(div().font_weight(W_STRONG).child(tr("Copies elsewhere")))
            .child(div().flex_1())
            .child(
                button("st-add-sftp", t, BtnKind::Default, true)
                    .child(icon("plus", 13., t.text))
                    .child(tr("SFTP"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_org_backup_place(crate::sync::Provider::Sftp, window, cx)
                    }))
                    .test_support(),
            )
            .child(
                button("st-add-nas", t, BtnKind::Default, true)
                    .child(icon("plus", 13., t.text))
                    .child(tr("NAS"))
                    .tooltip(tip(tr(
                        "Synology, QNAP, Nextcloud: WebDAV, https or http on the local network",
                    )))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_org_backup_place(crate::sync::Provider::WebDav, window, cx)
                    }))
                    .test_support(),
            )
            .child(
                button("st-add-smb", t, BtnKind::Default, true)
                    .child(icon("plus", 13., t.text))
                    .child(tr("Network folder"))
                    .tooltip(tip(tr(
                        "A shared folder of the local network (SMB): a NAS, a Windows PC",
                    )))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_org_backup_place(crate::sync::Provider::Smb, window, cx)
                    }))
                    .test_support(),
            ),
    );
    for (i, c) in st.copies.iter().enumerate() {
        let id_move = c.id.clone();
        let id_off = c.id.clone();
        let kind = match c.kind.as_str() {
            "sftp" => crate::sync::Provider::Sftp,
            "smb" => crate::sync::Provider::Smb,
            _ => crate::sync::Provider::WebDav,
        };
        let plain = c.kind == "webdav" && c.place.starts_with("http://");
        let pinned = c.kind == "webdav" && c.place.starts_with("https://");
        copies = copies.child(
            row(t, false)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(FONT_MONO)
                        .text_size(TEXT_SM)
                        .child(c.place.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(TEXT_SM)
                        .text_color(t.text_faint)
                        .child(crate::trf!(
                            "{} · {}",
                            tr(kind.name()),
                            if c.every_hours >= 168 {
                                tr("weekly")
                            } else {
                                tr("daily")
                            }
                        )),
                )
                .when(plain, |d| {
                    d.child(crate::screens::places::local_http_chip(t, leak_id("st-copy-http", i)))
                })
                .when(pinned, |d| {
                    d.child(
                        chip(t, Tone::Neutral, tr("Own certificate"), false)
                            .id(SharedString::from(format!("st-copy-cert-{i}")))
                            .child(icon("lock", 11., t.text_muted))
                            .flex_row_reverse()
                            .tooltip(tip(tr(
                                "The NAS's own certificate, trusted at the first connection and checked at each copy",
                            ))),
                    )
                })
                .child(div().flex_1())
                .child(
                    div()
                        .flex_none()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(match c.last_at {
                            Some(ts) => crate::trf!(
                                "Last copy {}",
                                crate::format::when(ts, cleis_core::now())
                            ),
                            None => tr("Not copied yet").to_string(),
                        }),
                )
                .child(match &c.error {
                    None if c.last_at.is_some() => {
                        chip(t, Tone::Ok, tr("OK"), true).into_any_element()
                    }
                    None => chip(t, Tone::Neutral, tr("Waiting"), false).into_any_element(),
                    Some(e) => chip(t, Tone::Danger, tr("Failed"), true)
                        .id(SharedString::from(format!("st-copy-err-{i}")))
                        .tooltip(tip(e.clone()))
                        .into_any_element(),
                })
                .child(
                    button(
                        SharedString::from(format!("st-copy-move-{i}")),
                        t,
                        BtnKind::Default,
                        true,
                    )
                    .child(tr("Move…"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(o) = crate::screens::org::org_mut(this) {
                            o.ui.storage_move = Some(id_move.clone());
                        }
                        this.open_org_backup_place(kind, window, cx)
                    }))
                    .test_support(),
                )
                .child(
                    button(
                        SharedString::from(format!("st-copy-off-{i}")),
                        t,
                        BtnKind::Ghost,
                        true,
                    )
                    .text_color(t.danger_text)
                    .child(tr("Disconnect"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.org_storage(
                            Ask::Copies(CopyChange {
                                id: Some(id_off.clone()),
                                remove: true,
                                spec: None,
                            }),
                            cx,
                        )
                    }))
                    .test_support(),
                ),
        );
    }
    if st.copies.is_empty() {
        copies = copies.child(
            row(t, false).child(
                div()
                    .text_color(t.text_faint)
                    .child(tr("On the server only")),
            ),
        );
    }
    let place_of = |id: &str| -> String {
        st.copies
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.place.clone())
            .unwrap_or_default()
    };
    let mut hist = div().flex().flex_col().child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .pt(px(6.))
            .child(icon("clock", 14., t.text_muted))
            .child(div().font_weight(W_STRONG).child(tr("History")))
            .child(div().flex_1())
            .when(st.keep > 0, |d| {
                d.child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.text_faint)
                        .child(crate::trf!("{} kept", st.keep)),
                )
            }),
    );
    if st.backups.is_empty() {
        hist = hist.child(row(t, false).child(div().text_color(t.text_faint).child(
            if o.ui.storage.is_none() {
                tr("Asking the server…")
            } else {
                tr("No backup yet")
            },
        )));
    }
    // 21/12/2026: the last five, the rest behind "Show N more", as in My account.
    const SHOWN: usize = 5;
    let more = st.backups.len().saturating_sub(SHOWN);
    let all = o.ui.storage_all;
    for (i, b) in st
        .backups
        .iter()
        .enumerate()
        .take(if all { usize::MAX } else { SHOWN })
    {
        let on_server = b.copy.is_none();
        let group = SharedString::from(format!("st-bk-{i}"));
        let (n1, n2, n3) = (b.name.clone(), b.name.clone(), b.name.clone());
        let asked = on_server && o.ui.storage_restore.as_deref() == Some(b.name.as_str());
        hist = hist.child(
            row(t, false)
                .id(group.clone())
                .group(group.clone())
                .child(icon("clock", 13., t.text_faint))
                .child(
                    div()
                        .flex_none()
                        .child(crate::format::when(b.at, cleis_core::now())),
                )
                .child(match &b.copy {
                    None => chip(t, Tone::Neutral, tr("On the server"), false),
                    Some(id) => chip(t, Tone::Warn, crate::trf!("Copy · {}", place_of(id)), false),
                })
                .child(
                    div()
                        .flex_none()
                        .text_size(TEXT_SM)
                        .text_color(t.text_faint)
                        .child(match &b.by {
                            Some(who) => crate::trf!("by {}", who),
                            None => tr("auto").to_string(),
                        }),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .flex_none()
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(crate::format::size(b.bytes)),
                )
                .when(on_server && !asked, |d| {
                    d.child(
                        button(
                            SharedString::from(format!("st-restore-{i}")),
                            t,
                            BtnKind::Ghost,
                            true,
                        )
                        .child(tr("Restore…"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(o) = crate::screens::org::org_mut(this) {
                                o.ui.storage_restore = Some(n1.clone());
                            }
                            cx.notify();
                        }))
                        .test_support(),
                    )
                    .child(
                        icon_button(
                            SharedString::from(format!("st-dl-{i}")),
                            t,
                            "download",
                            true,
                        )
                        .tooltip(tip("Download"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.org_storage_download(n2.clone(), cx)
                        }))
                        .test_support(),
                    )
                    .child(
                        div()
                            .invisible()
                            .group_hover(group.clone(), |d| d.visible())
                            .child(
                                icon_button(
                                    SharedString::from(format!("st-del-{i}")),
                                    t,
                                    "trash",
                                    true,
                                )
                                .tooltip(tip("Delete this backup"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.org_storage(Ask::Delete(n3.clone()), cx)
                                }))
                                .test_support(),
                            ),
                    )
                })
                .when(asked, |d| {
                    let name = b.name.clone();
                    d.child(
                        div()
                            .flex_none()
                            .text_size(TEXT_SM)
                            .text_color(t.warning_text)
                            .child(tr("Changes made since are lost")),
                    )
                    .child(
                        button("st-restore-no", t, BtnKind::Ghost, true)
                            .child(tr("Cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(o) = crate::screens::org::org_mut(this) {
                                    o.ui.storage_restore = None;
                                }
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(
                        button("st-restore-yes", t, BtnKind::Danger, true)
                            .child(tr("Restore"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.org_storage(Ask::Restore(name.clone()), cx)
                            }))
                            .test_support(),
                    )
                })
                .test_support(),
        );
    }
    if more > 0 {
        hist = hist.child(crate::screens::sync::more_row(
            "st-more",
            more,
            all,
            t,
            cx.listener(|this, _, _, cx| {
                if let Some(o) = crate::screens::org::org_mut(this) {
                    o.ui.storage_all = !o.ui.storage_all;
                }
                cx.notify();
            }),
        ));
    }
    let server = server
        .child(copies)
        .child(hist)
        .when_some(o.ui.storage_error.clone(), |d, e| {
            d.child(div().text_size(TEXT_SM).text_color(t.danger_text).child(e))
        });
    let page = div()
        .id("org-sync-page")
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(head)
        .child(server)
        .test_support();
    div().child(page)
}
