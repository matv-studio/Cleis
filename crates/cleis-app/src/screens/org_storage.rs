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
                every_hours: 24,
            },
            RemotePlace::WebDav {
                url, user, cert, ..
            } => CopySpec {
                kind: "webdav".into(),
                host: url,
                user,
                password: secret.token,
                host_key: cert,
                every_hours: 24,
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
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(FONT_MONO)
                        .text_size(TEXT_SM)
                        .child(crate::format::path_shown(&st.data_dir)),
                )
                .when(st.data_bytes > 0, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(TEXT_SM)
                            .text_color(t.text_muted)
                            .child(crate::format::size(st.data_bytes)),
                    )
                })
                .child(
                    button("st-move", t, BtnKind::Default, true)
                        .child(icon("arrowR", 13., t.text))
                        .child(tr("Move…"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(o) = crate::screens::org::org_mut(this) {
                                o.ui.moving = Some(crate::screens::org_move::MoveState::new());
                            }
                            cx.notify();
                        }))
                        .test_support(),
                ),
        );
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
                    .tooltip(tip(tr("Synology, QNAP, Nextcloud over WebDAV")))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_org_backup_place(crate::sync::Provider::WebDav, window, cx)
                    }))
                    .test_support(),
            ),
    );
    for (i, c) in st.copies.iter().enumerate() {
        let id_move = c.id.clone();
        let id_off = c.id.clone();
        let kind = if c.kind == "sftp" {
            crate::sync::Provider::Sftp
        } else {
            crate::sync::Provider::WebDav
        };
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
                        .child(if c.kind == "sftp" { "SFTP" } else { "NAS" }),
                )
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
    for (i, b) in st.backups.iter().enumerate() {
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
