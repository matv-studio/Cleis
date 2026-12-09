//! Shared sync (mockups 69c, 69c2, D-236): a vault's folders shared with others through a place
//! they all reach, without a server. It is an organization kept in a shared folder (D-78) whose
//! spaces mirror the folders ticked: a folder stays in the vault, its copy lives in the shared
//! sync, and what changes on one side is carried to the other.

use crate::app::{CleisApp, Session};
use crate::cloud::Cloud;
use crate::i18n::tr;
use crate::remote::{RemotePlace, Secret};
use crate::sync::Provider;
use crate::theme::*;
use crate::ui::*;
use cleis_core::{Contact, ContactId, Entry, EntryId, SpaceId};

type Timestamp = i64;
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, SharedString, Window, div, px};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The folder of the shared syncs at a place reached by an account.
pub const SHARE_DIR: &str = "Cleis-share";

/// What a shared sync shares from this vault (a setting of the vault, `shared_sync:<key>`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shared {
    /// A folder of the vault (Vault or Contacts), and its copy in the shared sync once made.
    pub spaces: Vec<(SpaceId, Option<SpaceId>)>,
    /// The items carried over (their id in the vault), with the date they had then: one
    /// missing on a side since was deleted there.
    pub seen: BTreeMap<uuid::Uuid, Timestamp>,
}

pub fn setting(key: &str) -> String {
    format!("shared_sync:{key}")
}

pub fn shared_of(s: &Session, key: &str) -> Option<Shared> {
    s.vault.org_setting::<Shared>(&setting(key)).ok().flatten()
}

/// An item's id on the other side: the same bits turned by the shared sync's id, so both sides
/// find each other's copy without a table (and turning twice gives the id back).
pub fn pair(id: uuid::Uuid, org: uuid::Uuid) -> uuid::Uuid {
    let mask = cleis_crypto::sha256(org.as_bytes());
    let mut b = *id.as_bytes();
    for (i, x) in b.iter_mut().enumerate() {
        // The version and variant bits stay.
        let keep = match i {
            6 => 0xf0,
            8 => 0xc0,
            _ => 0,
        };
        *x ^= mask[i] & !keep;
    }
    uuid::Uuid::from_bytes(b)
}

/// A name as a folder's name at a place.
pub fn slug(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    if s.is_empty() { "share".into() } else { s }
}

/// The folder of the shared sync `dir` at the account's place.
pub fn share_place(c: Cloud, api: &str, account: &str, dir: &str) -> RemotePlace {
    match c {
        Cloud::Microsoft => RemotePlace::OneDrive {
            path: dir.into(),
            api: api.into(),
            account: account.into(),
            folder: None,
        },
        Cloud::Google => RemotePlace::GoogleDrive {
            name: dir.into(),
            api: api.into(),
            account: account.into(),
            folder: None,
        },
    }
}

/// How `Local::folder` names it (shown in the card).
pub fn share_url(c: Cloud, account: &str, dir: &str) -> PathBuf {
    let scheme = match c {
        Cloud::Microsoft => "onedrive",
        Cloud::Google => "gdrive",
    };
    PathBuf::from(format!("{scheme}://{account}/{dir}"))
}

/// The shared syncs kept in the account (their folder's name under `SHARE_DIR`).
pub fn shares_at(
    c: Cloud,
    api: &str,
    account: &str,
    secret: &Secret,
) -> Result<Vec<String>, String> {
    let names = crate::remote::names(&share_place(c, api, account, SHARE_DIR), secret)
        .map_err(|e| e.to_string())?;
    Ok(match c {
        // Folders, one per shared sync.
        Cloud::Microsoft => names,
        // No folders in the app data folder: `<name>-org.json`.
        Cloud::Google => {
            let end = format!("-{}", crate::folder_org::ORG_FILE);
            names
                .iter()
                .filter_map(|n| n.strip_suffix(&end).map(str::to_owned))
                .collect()
        }
    })
}

pub enum SharePlace {
    Folder(PathBuf),
    Sftp,
    Account {
        cloud: Cloud,
        api: String,
        account: String,
        secret: Secret,
    },
}

/// Mockup 69c2: the dialog of a new shared sync, or of what one shares.
pub struct SharedForm {
    pub place: SharePlace,
    pub name: Entity<InputState>,
    /// SFTP: server, port, user, folder, password.
    pub sftp: Vec<Entity<InputState>>,
    pub ticks: BTreeSet<SpaceId>,
    /// "What is shared" of this shared sync, rather than a new one.
    pub edit: Option<String>,
    pub error: Option<SharedString>,
}

#[derive(Default)]
pub struct SharedUi {
    pub form: Option<SharedForm>,
    /// What the shared sync being made will share.
    pub pending: Option<Vec<SpaceId>>,
}

/// The folders of the vault a shared sync can share: (Vault, Contacts).
fn own_folders(s: &Session) -> (Vec<&cleis_store::SpaceInfo>, Vec<&cleis_store::SpaceInfo>) {
    let own = |contacts: bool| {
        s.spaces
            .iter()
            .filter(|sp| !sp.calendar && sp.for_contacts == contacts && !s.is_org_space(sp.id))
            .collect::<Vec<_>>()
    };
    (own(false), own(true))
}

/// "Vault: Shared logins · Contacts: Suppliers" under a shared sync's name.
pub fn summary(s: &Session, key: &str) -> String {
    let Some(c) = shared_of(s, key) else {
        return String::new();
    };
    let (vault, contacts) = own_folders(s);
    let names = |list: &[&cleis_store::SpaceInfo]| {
        list.iter()
            .filter(|sp| c.spaces.iter().any(|(p, _)| *p == sp.id))
            .map(|sp| crate::i18n::tr_dynamic(&sp.name).to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut parts = vec![];
    for (tab, list) in [("Vault", vault), ("Contacts", contacts)] {
        let n = names(&list);
        if !n.is_empty() {
            parts.push(format!("{}: {n}", tr(tab)));
        }
    }
    parts.join(" · ")
}

fn place_text(f: &SharedForm, cx: &gpui_kit::App) -> String {
    match &f.place {
        SharePlace::Folder(p) => p.display().to_string(),
        SharePlace::Sftp => "SFTP".into(),
        SharePlace::Account { cloud, account, .. } => {
            let name = slug(f.name.read(cx).value().as_ref());
            format!("{} › {SHARE_DIR}/{name} · {account}", cloud.storage())
        }
    }
}

pub fn dialog(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let f = s.shared.form.as_ref()?;
    let (vault, contacts) = own_folders(s);
    let mut body = dialog_box(t).id("shared-form").child(
        div()
            .text_size(TEXT_LG)
            .line_height(px(20.))
            .font_weight(W_MEDIUM)
            .child(tr(if f.edit.is_some() {
                "What is shared"
            } else {
                "New shared sync"
            })),
    );
    if f.edit.is_none() {
        body = body.child(field(
            t,
            "Place",
            div()
                .id("shared-place")
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .truncate()
                .child(place_text(f, cx)),
        ));
        if matches!(f.place, SharePlace::Sftp) && f.sftp.len() == 5 {
            body = body
                .child(
                    div()
                        .flex()
                        .gap(px(12.))
                        .child(div().flex_1().child(field(
                            t,
                            "Server",
                            Input::new(&f.sftp[0]).id("shared-sftp-host"),
                        )))
                        .child(div().w(px(80.)).child(field(
                            t,
                            "Port",
                            Input::new(&f.sftp[1]).id("shared-sftp-port"),
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(12.))
                        .child(div().flex_1().child(field(
                            t,
                            "User",
                            Input::new(&f.sftp[2]).id("shared-sftp-user"),
                        )))
                        .child(div().flex_1().child(field(
                            t,
                            "Folder",
                            Input::new(&f.sftp[3]).id("shared-sftp-path"),
                        ))),
                )
                .child(field(
                    t,
                    "Password",
                    Input::new(&f.sftp[4]).id("shared-sftp-pass"),
                ));
        }
        body = body.child(field(t, "Name", Input::new(&f.name).id("shared-name")));
    }
    let mut tree = div()
        .flex()
        .flex_col()
        .px(px(8.))
        .py(px(4.))
        .bg(t.bg)
        .border_1()
        .border_color(t.line_strong)
        .rounded(RADIUS_MD);
    for (tab, icon_name, list) in [("Vault", "key", vault), ("Contacts", "users", contacts)] {
        if list.is_empty() {
            continue;
        }
        let ids: Vec<SpaceId> = list.iter().map(|sp| sp.id).collect();
        let on = ids.iter().filter(|id| f.ticks.contains(id)).count();
        let all = on == ids.len();
        let these = ids.clone();
        tree = tree.child(
            div()
                .id(SharedString::from(format!("shared-tab-{tab}")))
                .h(px(30.))
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .child(tick_box_some(t, all, on > 0 && !all))
                .child(icon(icon_name, 14., t.text_muted))
                .child(div().flex_1().font_weight(W_MEDIUM).child(tr(tab)))
                .child(
                    div()
                        .text_size(TEXT_XS)
                        .text_color(t.text_faint)
                        .child(format!("{on}/{}", ids.len())),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(f) = this.session().and_then(|s| s.shared.form.as_mut()) {
                        for id in &these {
                            if all {
                                f.ticks.remove(id);
                            } else {
                                f.ticks.insert(*id);
                            }
                        }
                    }
                    cx.notify();
                }))
                .test_support(),
        );
        for sp in list {
            let id = sp.id;
            let ticked = f.ticks.contains(&id);
            tree = tree.child(
                div()
                    .id(SharedString::from(format!("shared-folder-{id}")))
                    .h(px(28.))
                    .pl(px(22.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .child(tick_box_some(t, ticked, false))
                    .child(icon(
                        sp.icon.as_deref().unwrap_or("folder"),
                        14.,
                        t.text_muted,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .child(crate::i18n::tr_dynamic(&sp.name).to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = this.session().and_then(|s| s.shared.form.as_mut())
                            && !f.ticks.remove(&id)
                        {
                            f.ticks.insert(id);
                        }
                        cx.notify();
                    }))
                    .test_support(),
            );
        }
    }
    body = body
        .child(field(t, "Shared", tree))
        .when_some(f.error.clone(), |d, e| {
            d.child(
                div()
                    .text_size(TEXT_SM)
                    .text_color(t.danger_text)
                    .child(crate::i18n::tr_dynamic(&e)),
            )
        })
        .child(
            div()
                .pt(px(8.))
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    button("shared-cancel", t, BtnKind::Default, false)
                        .child(tr("Cancel"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(s) = this.session() {
                                s.shared.form = None;
                            }
                            cx.notify();
                        }))
                        .test_support(),
                )
                .child(
                    button("shared-go", t, BtnKind::Primary, false)
                        .child(tr(if f.edit.is_some() { "Save" } else { "Create" }))
                        .on_click(cx.listener(|this, _, _, cx| this.shared_go(cx)))
                        .test_support(),
                ),
        );
    Some(scrim(t).child(body.test_support()))
}

impl CleisApp {
    /// The dialog of a new shared sync at `place` (mockup 69c2).
    pub fn open_shared_form(
        &mut self,
        place: SharePlace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let make = |ph: &str, mask: bool, window: &mut Window, cx: &mut Context<Self>| {
            let ph = ph.to_owned();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph).masked(mask))
        };
        let name = make("Studio share", false, window, cx);
        name.update(cx, |i, cx| i.focus(window, cx));
        let sftp = if matches!(place, SharePlace::Sftp) {
            let port = make("22", false, window, cx);
            port.update(cx, |i, cx| i.set_value("22", window, cx));
            vec![
                make("nas.example-studio.com", false, window, cx),
                port,
                make("", false, window, cx),
                make("/share/cleis", false, window, cx),
                make("", true, window, cx),
            ]
        } else {
            vec![]
        };
        if let Some(s) = self.session() {
            s.place_menu = None;
            s.shared.form = Some(SharedForm {
                place,
                name,
                sftp,
                ticks: BTreeSet::new(),
                edit: None,
                error: None,
            });
        }
        cx.notify();
    }

    /// "···" › What is shared: the same boxes, for a shared sync that exists.
    pub fn open_shared_edit(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        let name = cx.new(|cx| InputState::new(window, cx));
        if let Some(s) = self.session() {
            let ticks = shared_of(s, &key)
                .map(|c| c.spaces.iter().map(|(p, _)| *p).collect())
                .unwrap_or_default();
            s.place_menu = None;
            s.shared.form = Some(SharedForm {
                place: SharePlace::Sftp,
                name,
                sftp: vec![],
                ticks,
                edit: Some(key),
                error: None,
            });
        }
        cx.notify();
    }

    /// New shared sync › Folder (a folder of this computer, a network share, one kept in step
    /// by a drive's app).
    pub fn pick_shared_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = self.session() {
            s.place_menu = None;
        }
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Choose folder").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.into_iter().next()
            {
                this.update_in(cx, |app, window, cx| {
                    app.open_shared_form(SharePlace::Folder(p), window, cx)
                })
                .ok();
            }
        })
        .detach();
        cx.notify();
    }

    /// Signed in to the account everybody shares (Google Drive, OneDrive): a new shared sync
    /// there, or the one it holds to join.
    pub fn shared_signed(
        &mut self,
        c: Cloud,
        api: &str,
        g: crate::cloud::Grant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new = self.cloud_shared.take().unwrap_or(true);
        self.cloud = None;
        let secret = Secret {
            token: g.token,
            key: String::new(),
            refresh: g.refresh,
            expires: g.expires,
        };
        if new {
            self.open_shared_form(
                SharePlace::Account {
                    cloud: c,
                    api: api.to_owned(),
                    account: g.account,
                    secret,
                },
                window,
                cx,
            );
            return;
        }
        let (api, account) = (api.to_owned(), g.account);
        let task = cx.background_spawn({
            let (api, account, secret) = (api.clone(), account.clone(), secret.clone());
            async move { shares_at(c, &api, &account, &secret) }
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| match r {
                Ok(list) if !list.is_empty() => {
                    // One shared sync per account most of the time: the first one.
                    let dir = format!("{SHARE_DIR}/{}", list[0]);
                    let url = share_url(c, &account, &dir).display().to_string();
                    if let Some(j) = app.join_form_mut() {
                        j.remote = Some(crate::org::SftpSecret {
                            secret,
                            host_key: String::new(),
                            place: Some(share_place(c, &api, &account, &dir)),
                        });
                        j.address_fill = Some(url);
                    }
                    app.new_shared_sync(false, cx);
                }
                Ok(_) => app.toast(tr("No shared sync in this account"), cx),
                Err(e) => app.toast(crate::i18n::tr_dynamic(&e).to_string(), cx),
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Create (or Save, for what a shared sync shares).
    pub fn shared_go(&mut self, cx: &mut Context<Self>) {
        let demo = self.demo;
        let Some(s) = self.session() else { return };
        let Some(f) = s.shared.form.as_ref() else {
            return;
        };
        let ticks: Vec<SpaceId> = f.ticks.iter().copied().collect();
        if let Some(key) = f.edit.clone() {
            let mut c = shared_of(s, &key).unwrap_or_default();
            c.spaces.retain(|(p, _)| ticks.contains(p));
            for p in ticks {
                if !c.spaces.iter().any(|(x, _)| *x == p) {
                    c.spaces.push((p, None));
                }
            }
            let _ = s.vault.set_org_setting(&setting(&key), &c);
            s.shared.form = None;
            self.in_org(&key, |app| app.shared_follow(cx));
            cx.notify();
            return;
        }
        let name = f.name.read(cx).value().trim().to_owned();
        if name.is_empty() {
            if let Some(f) = s.shared.form.as_mut() {
                f.error = Some(tr("Name the shared sync").into());
            }
            cx.notify();
            return;
        }
        if demo {
            s.shared.form = None;
            self.toast(tr("Not in the demo"), cx);
            return;
        }
        let me = match super::profile::effective(s).name.trim() {
            "" => crate::org::device_name(),
            n => n.to_owned(),
        };
        let v = |e: &Entity<InputState>| e.read(cx).value().trim().to_owned();
        let (folder, sign_in) = match &f.place {
            SharePlace::Folder(p) => {
                if p.join(crate::folder_org::ORG_FILE).is_file() {
                    if let Some(f) = s.shared.form.as_mut() {
                        f.error =
                            Some(tr("This folder already holds a shared sync: join it").into());
                    }
                    cx.notify();
                    return;
                }
                (p.clone(), None)
            }
            SharePlace::Sftp => {
                let place = crate::folder_store::SftpPlace {
                    host: v(&f.sftp[0]),
                    port: v(&f.sftp[1]).parse().unwrap_or(22),
                    user: v(&f.sftp[2]),
                    path: format!("/{}", v(&f.sftp[3]).trim_start_matches('/')),
                };
                if place.host.is_empty() || place.user.is_empty() {
                    if let Some(f) = s.shared.form.as_mut() {
                        f.error = Some(tr("Enter the server and the user").into());
                    }
                    cx.notify();
                    return;
                }
                let secret = crate::org::SftpSecret {
                    secret: Secret {
                        token: f.sftp[4].read(cx).value().to_string(),
                        ..Default::default()
                    },
                    host_key: String::new(),
                    place: None,
                };
                (PathBuf::from(place.url()), Some(secret))
            }
            SharePlace::Account {
                cloud,
                api,
                account,
                secret,
            } => {
                let dir = format!("{SHARE_DIR}/{}", slug(&name));
                (
                    share_url(*cloud, account, &dir),
                    Some(crate::org::SftpSecret {
                        secret: secret.clone(),
                        host_key: String::new(),
                        place: Some(share_place(*cloud, api, account, &dir)),
                    }),
                )
            }
        };
        s.shared.form = None;
        s.shared.pending = Some(ticks);
        self.org_create_in_folder(name, me, folder, sign_in, cx);
    }

    /// The shared sync just made: what it shares, kept under its key.
    pub fn shared_made(&mut self, key: &str) {
        let Some(s) = self.session() else { return };
        if let Some(ticks) = s.shared.pending.take() {
            let c = Shared {
                spaces: ticks.into_iter().map(|p| (p, None)).collect(),
                seen: BTreeMap::new(),
            };
            let _ = s.vault.set_org_setting(&setting(key), &c);
        }
    }

    /// Carries what changed between the folders shared and their copies in the shared sync
    /// shown (`Session::org`): called before each of its syncs.
    pub fn shared_follow(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(o) = s.org.as_ref() else { return };
        if !o.m.in_folder() || o.state.is_none() || o.pin.is_some() {
            return;
        }
        let (key, org) = (o.m.key(), o.m.org);
        let Some(mut c) = shared_of(s, &key).filter(|c| !c.spaces.is_empty()) else {
            return;
        };
        let before = c.clone();
        let mut changed = false;
        for i in 0..c.spaces.len() {
            let (p, there) = c.spaces[i];
            let Some(s) = self.session() else { return };
            let Some(info) = s.spaces.iter().find(|x| x.id == p).cloned() else {
                continue;
            };
            let o_space = match there {
                Some(id) => id,
                None => {
                    let Some(id) =
                        self.org_new_shared_space(info.name.clone(), info.for_contacts, cx)
                    else {
                        continue;
                    };
                    c.spaces[i].1 = Some(id);
                    id
                }
            };
            let Some(s) = self.session() else { return };
            // The copy is not in this vault (yet): nothing is carried, nothing is deleted.
            if !s.spaces.iter().any(|x| x.id == o_space) {
                continue;
            }
            changed |= if info.for_contacts {
                follow_contacts(s, &mut c, p, o_space, org)
            } else {
                follow_entries(s, &mut c, p, o_space, org)
            };
        }
        let Some(s) = self.session() else { return };
        if c != before {
            let _ = s.vault.set_org_setting(&setting(&key), &c);
        }
        if changed {
            let _ = crate::sync::reload(s);
            s.refilter();
            cx.notify();
        }
    }
}

/// One kind of item carried both ways between a folder `p` and its copy `o`.
macro_rules! follow {
    ($name:ident, $ty:ty, $id:ident, $list:ident, $put:ident, $delete:ident) => {
        fn $name(s: &mut Session, c: &mut Shared, p: SpaceId, o: SpaceId, org: uuid::Uuid) -> bool {
            let mine: Vec<$ty> = s.$list.iter().filter(|e| e.space == p).cloned().collect();
            let theirs: Vec<$ty> = s.$list.iter().filter(|e| e.space == o).cloned().collect();
            let mut changed = false;
            for e in &mine {
                let there = $id(pair(e.id.0, org));
                let mut copy = e.clone();
                copy.id = there;
                copy.space = o;
                match theirs.iter().find(|x| x.id == there) {
                    Some(x) if *x == copy => {
                        c.seen.insert(e.id.0, e.updated);
                    }
                    // Changed on a side: the last change wins.
                    Some(x) if x.updated > e.updated => {
                        let mut back = x.clone();
                        back.id = e.id;
                        back.space = p;
                        if s.vault.$put(&back).is_ok() {
                            c.seen.insert(e.id.0, back.updated);
                            changed = true;
                        }
                    }
                    Some(_) => {
                        if s.vault.$put(&copy).is_ok() {
                            c.seen.insert(e.id.0, e.updated);
                            changed = true;
                        }
                    }
                    // Carried before and unchanged since: deleted in the shared sync.
                    None if c.seen.get(&e.id.0).is_some_and(|at| e.updated <= *at) => {
                        if s.vault.$delete(e.id).is_ok() {
                            c.seen.remove(&e.id.0);
                            changed = true;
                        }
                    }
                    None => {
                        if s.vault.$put(&copy).is_ok() {
                            c.seen.insert(e.id.0, e.updated);
                            changed = true;
                        }
                    }
                }
            }
            for x in &theirs {
                let here = $id(pair(x.id.0, org));
                if mine.iter().any(|e| e.id == here) {
                    continue;
                }
                // Carried before and unchanged since: deleted in the vault.
                if c.seen.get(&here.0).is_some_and(|at| x.updated <= *at) {
                    if s.vault.$delete(x.id).is_ok() {
                        c.seen.remove(&here.0);
                        changed = true;
                    }
                } else {
                    let mut back = x.clone();
                    back.id = here;
                    back.space = p;
                    if s.vault.$put(&back).is_ok() {
                        c.seen.insert(here.0, back.updated);
                        changed = true;
                    }
                }
            }
            changed
        }
    };
}

follow!(
    follow_entries,
    Entry,
    EntryId,
    entries,
    put_entry,
    delete_entry
);
follow!(
    follow_contacts,
    Contact,
    ContactId,
    contacts,
    put_contact,
    delete_contact
);

/// The menu of places of "New shared sync" and of "Join" (mockup 69c: the menu of "Add a
/// place").
pub fn place_menu(new: bool, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let item = |id: String,
                icon_name: &'static str,
                label: &'static str,
                tip_text: &'static str,
                p: Provider,
                cx: &mut Context<CleisApp>| {
        menu_item(id, t, Some(icon_name), tr(label).to_owned(), false)
            .tooltip(tip(crate::i18n::tr_dynamic(tip_text)))
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(s) = this.session() {
                    s.place_menu = None;
                }
                match p {
                    Provider::GoogleDrive | Provider::OneDrive => {
                        let c = if p == Provider::OneDrive {
                            Cloud::Microsoft
                        } else {
                            Cloud::Google
                        };
                        this.start_cloud(c, window, cx);
                        if this.cloud.is_some() {
                            this.cloud_shared = Some(new);
                        }
                    }
                    Provider::Sftp if new => this.open_shared_form(SharePlace::Sftp, window, cx),
                    Provider::Folder if new => this.pick_shared_folder(window, cx),
                    Provider::Folder => {
                        this.new_shared_sync(false, cx);
                        this.pick_join_folder(cx);
                    }
                    _ => this.new_shared_sync(false, cx),
                }
                cx.notify();
            }))
            .test_support()
    };
    let pre = if new { "shared-new" } else { "shared-join" };
    let id = |n: &str| format!("{pre}-{n}");
    menu_box(t)
        .top(px(32.))
        .right_0()
        .w(px(240.))
        .child(item(
            id("gdrive"),
            "cloud",
            "Google Drive",
            "A Google account everybody signs in to; Cleis sees only its own files",
            Provider::GoogleDrive,
            cx,
        ))
        .child(item(
            id("onedrive"),
            "cloud",
            "OneDrive",
            "A Microsoft account everybody signs in to; Cleis sees only its own folder",
            Provider::OneDrive,
            cx,
        ))
        .child(item(
            id("sftp"),
            "window",
            "SFTP",
            "Any server or NAS you reach over SSH",
            Provider::Sftp,
            cx,
        ))
        .child(item(
            id("folder"),
            "folder",
            "Folder",
            "A folder on this computer, a network share, or one kept in step by a drive's app",
            Provider::Folder,
            cx,
        ))
}
