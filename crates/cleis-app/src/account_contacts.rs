//! Mockup 84f: an account's contacts (Microsoft, Google) in Cleis: Off, Read, or Read and
//! write, into a personal contacts folder ("Into"), the account's other folders each into a
//! personal folder of the same name ("Its folders": All). Kept as a personal mailbox record
//! (`acct:<provider>:<address>`, sealed in the personal space): an organization never sees
//! it, and an account added here never fills the organization's contacts (that is its
//! mailbox, D-237). The sync itself is the mailbox's (`cleis_core::mailbox::plan`).

use crate::app::{CleisApp, Session};
use crate::mailbox::{LinkOut, apply_outs, cloud_of, folders, fresh, run};
use crate::screens::accounts::Mode;
use cleis_core::Contact;
use cleis_core::SpaceId;
use cleis_core::mailbox::{FolderLink, MY_CONTACTS, Mailbox, Service};
use cleis_core::outside::Provider;
use cleis_store::SpaceKind;
use gpui_kit::Context;
use gpui_kit::prelude::*;
use std::collections::BTreeMap;

/// The record's id for an account.
pub fn id_of(pv: Provider, account: &str) -> String {
    let p = match pv {
        Provider::Microsoft => "ms",
        Provider::Google => "g",
    };
    format!("acct:{p}:{}", account.to_lowercase())
}

fn service_of(pv: Provider) -> Service {
    match pv {
        Provider::Microsoft => Service::Outlook,
        Provider::Google => Service::Google,
    }
}

/// Whether a mailbox record is an account's (not an organization's).
pub fn is_account(m: &Mailbox) -> bool {
    m.id.starts_with("acct:")
}

/// Every account's record this vault keeps.
pub fn all(s: &Session) -> Vec<Mailbox> {
    s.vault
        .mailboxes()
        .unwrap_or_default()
        .into_iter()
        .filter(is_account)
        .collect()
}

/// An account's record.
pub fn of(s: &Session, pv: Provider, account: &str) -> Option<Mailbox> {
    let id = id_of(pv, account);
    all(s).into_iter().find(|m| m.id == id)
}

/// How an account's contacts are used.
pub fn mode(s: &Session, pv: Provider, account: &str) -> Mode {
    match of(s, pv, account) {
        Some(m) if m.contacts_on && m.write => Mode::Write,
        Some(m) if m.contacts_on => Mode::Read,
        _ => Mode::Off,
    }
}

/// The personal folder an account's own contacts go into.
pub fn into_of(m: &Mailbox) -> Option<SpaceId> {
    m.folders
        .iter()
        .find(|f| is_default_remote(m, f))
        .map(|f| f.space)
}

fn default_remote(service: Service) -> &'static str {
    match service {
        Service::Outlook => "",
        Service::Google => MY_CONTACTS,
    }
}

fn is_default_remote(m: &Mailbox, f: &FolderLink) -> bool {
    f.remote == default_remote(m.service)
}

/// Whether the account's other folders come too (the record's `tenant` is not used by an
/// account: "all" there says so).
pub fn all_folders(m: &Mailbox) -> bool {
    m.tenant == "all"
}

/// The personal contacts folders, My contacts first.
pub fn personal_folders(s: &Session) -> Vec<cleis_store::SpaceInfo> {
    let first = crate::screens::contacts::personal_default(s);
    let mut v: Vec<_> = s
        .spaces
        .iter()
        .filter(|sp| sp.for_contacts && sp.kind == SpaceKind::Personal)
        .cloned()
        .collect();
    v.sort_by_key(|sp| (Some(sp.id) != first, cleis_core::text::fold(&sp.name)));
    v
}

impl CleisApp {
    /// Changes an account's record (made when missing, with the sign-in its calendars use).
    fn account_contacts_with(
        &mut self,
        pv: Provider,
        account: &str,
        f: impl FnOnce(&mut Mailbox),
        cx: &mut Context<Self>,
    ) -> Option<Mailbox> {
        let api = self.cloud_hosts.of(cloud_of(service_of(pv))).api.clone();
        let s = self.session()?;
        let mut m = match of(s, pv, account) {
            Some(m) => m,
            None => {
                let space = crate::screens::contacts::personal_default(s)?;
                let kept = crate::outlook::kept_account(s, pv, account);
                Mailbox {
                    id: id_of(pv, account),
                    space,
                    service: service_of(pv),
                    account: account.to_owned(),
                    api,
                    refresh: kept.map(|k| k.refresh).unwrap_or_default(),
                    folders: vec![FolderLink {
                        space,
                        remote: default_remote(service_of(pv)).to_owned(),
                        remote_name: "Contacts".into(),
                        links: BTreeMap::new(),
                        from: String::new(),
                    }],
                    contacts_on: false,
                    ..Default::default()
                }
            }
        };
        f(&mut m);
        m.updated = cleis_core::now();
        let _ = s.vault.put_mailbox(&m);
        cx.notify();
        Some(m)
    }

    /// Off, Read, Read and write (mockup 84f); synced at once when on.
    pub fn set_account_contacts(
        &mut self,
        pv: Provider,
        account: &str,
        mode: Mode,
        cx: &mut Context<Self>,
    ) {
        let m = self.account_contacts_with(
            pv,
            account,
            |m| {
                m.contacts_on = mode != Mode::Off;
                m.write = mode == Mode::Write;
            },
            cx,
        );
        if mode != Mode::Off && m.is_some() && !self.demo {
            self.account_contacts_sync(&id_of(pv, account), cx);
        }
    }

    /// "Into": the personal folder the account's own contacts go to; what was linked before
    /// starts again (each contact is matched anew).
    pub fn set_account_contacts_into(
        &mut self,
        pv: Provider,
        account: &str,
        space: SpaceId,
        cx: &mut Context<Self>,
    ) {
        self.account_contacts_with(
            pv,
            account,
            |m| {
                let service = m.service;
                m.folders.retain(|f| f.remote != default_remote(service));
                m.folders.insert(
                    0,
                    FolderLink {
                        space,
                        remote: default_remote(service).to_owned(),
                        remote_name: "Contacts".into(),
                        links: BTreeMap::new(),
                        from: String::new(),
                    },
                );
            },
            cx,
        );
        if !self.demo {
            self.account_contacts_sync(&id_of(pv, account), cx);
        }
    }

    /// "Its folders": all of them (each into a personal folder of its name), or its own only.
    pub fn set_account_contacts_all(
        &mut self,
        pv: Provider,
        account: &str,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        self.account_contacts_with(
            pv,
            account,
            |m| {
                m.tenant = if on { "all".into() } else { String::new() };
                if !on {
                    let service = m.service;
                    m.folders.retain(|f| f.remote == default_remote(service));
                }
            },
            cx,
        );
        if on && !self.demo {
            self.account_contacts_sync(&id_of(pv, account), cx);
        }
    }

    /// Whether an account's contacts are due (every few minutes).
    pub fn account_contacts_due(&self) -> Vec<String> {
        let crate::app::Phase::Main(s) = &self.phase else {
            return vec![];
        };
        if self.demo || self.no_shortcuts {
            return vec![];
        }
        all(s)
            .into_iter()
            .filter(|m| {
                m.contacts_on
                    && !s.mailbox.accounts_busy.contains(&m.id)
                    && cleis_core::now() - m.last_at >= cleis_core::mailbox::EVERY_SECS
            })
            .map(|m| m.id)
            .collect()
    }

    /// Syncs every account whose contacts are on (Sync devices).
    pub fn account_contacts_sync_all(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<String> = self
            .session()
            .map(|s| {
                all(s)
                    .into_iter()
                    .filter(|m| m.contacts_on)
                    .map(|m| m.id)
                    .collect()
            })
            .unwrap_or_default();
        for id in ids {
            self.account_contacts_sync(&id, cx);
        }
    }

    /// One account's contacts brought into line: its folders read first when all are wanted
    /// (each linked to a personal folder of its name, made when missing), then the sync.
    pub fn account_contacts_sync(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(m) = all(s).into_iter().find(|m| m.id == id) else {
            return;
        };
        if !m.contacts_on {
            return;
        }
        // 17/12/2026: asked by hand, its outcome told (with the calendars').
        if s.told.asked {
            s.told.pending.insert(format!("contacts:{id}"));
        }
        if s.mailbox.accounts_busy.contains(id) {
            return;
        }
        s.mailbox.accounts_busy.insert(id.to_owned());
        let e = self.cloud_hosts.of(cloud_of(m.service)).clone();
        let want_all = all_folders(&m);
        let id = id.to_owned();
        let task = cx.background_spawn(async move {
            let mut m = m;
            fresh(&mut m, &e)?;
            let list = if want_all { folders(&m)? } else { vec![] };
            Ok::<_, String>((m, list, e))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| match r {
                Ok((m, list, e)) => app.account_contacts_run(&id, m, list, e, cx),
                Err(err) => app.account_contacts_failed(&id, err, cx),
            })
            .ok();
        })
        .detach();
    }

    fn account_contacts_run(
        &mut self,
        id: &str,
        mut m: Mailbox,
        list: Vec<(String, String)>,
        e: crate::cloud::Endpoints,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.session() else { return };
        // Its other folders, each into a personal folder of the same name.
        for (remote, name) in list.into_iter().skip(1) {
            if m.folders.iter().any(|f| f.remote == remote) {
                continue;
            }
            let fold = cleis_core::text::fold(&name);
            let space = match personal_folders(s)
                .iter()
                .find(|sp| cleis_core::text::fold(&sp.name) == fold)
            {
                Some(sp) => sp.id,
                None => match s.vault.create_space(
                    &name,
                    SpaceKind::Personal,
                    cleis_store::EncryptionMode::EndToEnd,
                    true,
                ) {
                    Ok(id) => {
                        if let Ok(spaces) = s.vault.spaces() {
                            s.spaces = spaces;
                            crate::screens::agenda_org::take_calendars(s);
                        }
                        id
                    }
                    Err(_) => continue,
                },
            };
            m.folders.push(FolderLink {
                space,
                remote,
                remote_name: name,
                links: BTreeMap::new(),
                from: String::new(),
            });
        }
        // D-306: contacts hidden (locked) are not in the list: never a sync then, it would take
        // them for deleted.
        if m.folders.iter().any(|f| s.hides("contacts", f.space)) {
            s.mailbox.accounts_busy.remove(id);
            return;
        }
        let locals: Vec<Vec<Contact>> = m
            .folders
            .iter()
            .map(|f| {
                s.contacts
                    .iter()
                    .filter(|c| c.space == f.space)
                    .cloned()
                    .collect()
            })
            .collect();
        let id = id.to_owned();
        let task = cx.background_spawn(async move { run(m, locals, e) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| app.account_contacts_done(&id, r, cx))
                .ok();
        })
        .detach();
    }

    fn account_contacts_failed(&mut self, id: &str, err: String, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        s.mailbox.accounts_busy.remove(id);
        let label = all(s)
            .into_iter()
            .find(|m| m.id == id)
            .map(|m| m.account)
            .unwrap_or_default();
        crate::outlook::told_done(self, &format!("contacts:{id}"), &label, Some(err.clone()));
        let Some(s) = self.session() else { return };
        if let Some(mut m) = all(s).into_iter().find(|m| m.id == id) {
            m.last_error = Some(err);
            m.last_at = cleis_core::now();
            m.updated = cleis_core::now();
            let _ = s.vault.put_mailbox(&m);
        }
        cx.notify();
    }

    fn account_contacts_done(
        &mut self,
        id: &str,
        r: Result<(Mailbox, Vec<LinkOut>), String>,
        cx: &mut Context<Self>,
    ) {
        let (m, outs) = match r {
            Ok(x) => x,
            Err(e) => return self.account_contacts_failed(id, e, cx),
        };
        crate::outlook::told_done(self, &format!("contacts:{id}"), &m.account, None);
        let Some(s) = self.session() else { return };
        s.mailbox.accounts_busy.remove(id);
        let at = cleis_core::now();
        let (changed, folders) = apply_outs(s, &m, outs, at);
        // The record as it is now (a choice changed meanwhile is kept).
        let mut now = all(s)
            .into_iter()
            .find(|x| x.id == id)
            .unwrap_or_else(|| m.clone());
        let keep_default = now
            .folders
            .iter()
            .find(|f| is_default_remote(&now, f))
            .map(|f| f.space);
        now.folders = folders
            .into_iter()
            .filter(|f| {
                // "Into" changed during the sync: the new link starts again.
                !is_default_remote(&m, f) || keep_default == Some(f.space)
            })
            .collect();
        if keep_default.is_some() && into_of(&now).is_none() {
            now.folders.insert(
                0,
                FolderLink {
                    space: keep_default.unwrap_or(m.space),
                    remote: default_remote(m.service).to_owned(),
                    remote_name: "Contacts".into(),
                    links: BTreeMap::new(),
                    from: String::new(),
                },
            );
        }
        if !all_folders(&now) {
            let service = now.service;
            now.folders.retain(|f| f.remote == default_remote(service));
        }
        now.token = m.token;
        now.refresh = m.refresh;
        now.expires = m.expires;
        now.last_at = at;
        // D-306: a folder stopped (linked twice, an error, too many to erase) says why.
        now.last_error = m.last_error.clone();
        if let Some(e) = &m.last_error {
            s.client_log.add(
                crate::client_log::Level::Error,
                "Accounts",
                &crate::trf!("Contacts not fully synced: {}", crate::i18n::tr_dynamic(e)),
                "",
                "",
            );
        }
        now.updated = at;
        let _ = s.vault.put_mailbox(&now);
        if changed {
            let _ = crate::sync::reload(s);
            s.refilter();
        }
        cx.notify();
    }
}
