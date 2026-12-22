//! The organizations on the phone (mockups 78e, 78h): the vault opened from its place carries
//! its memberships (sealed in its settings, as on every computer of the member), so the phone
//! signs in to each organization's server with the vault's own keys, sends what changed in the
//! organization's spaces and takes what the others changed (Seamline's push, pull and state, as
//! the desktop does). A verification code or the organization's PIN, when its policy asks, is
//! typed in a sheet. An organization in a shared folder stays on the computers.

use crate::app::{MobileApp, Session, Sheet};
use crate::i18n::tr;
use cleis_core::org::*;
use cleis_core::{MemberId, SpaceId};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Window};
use seamline_crypto::{SigningKeyPair, hex};
use seamline_net::{Client, NetError, Trust};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The settings the computers keep the memberships in (the desktop's `org::SETTING_ALL` and
/// `org::SETTING`).
const SETTING_ALL: &str = "orgs";
const SETTING: &str = "org";

/// Seconds between two syncs with an organization while the vault is open.
pub const ORG_EVERY_SECS: i64 = 60;

/// A membership as the computers keep it (the fields the phone needs; the others are left as
/// they are, the phone never writes it back).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Membership {
    pub org: uuid::Uuid,
    pub name: String,
    /// `host:port`, or `folder` for a shared folder.
    pub address: String,
    pub pins: Vec<String>,
    pub member: MemberId,
    #[serde(default)]
    pub addresses: Vec<String>,
    #[serde(default)]
    pub mine: Vec<String>,
}

impl Membership {
    pub fn key(&self) -> String {
        self.org.to_string()
    }

    fn in_folder(&self) -> bool {
        self.address == "folder"
    }

    fn trust(&self) -> Trust {
        Trust::Pinned(
            self.pins
                .iter()
                .filter_map(|p| data_encoding::HEXLOWER.decode(p.as_bytes()).ok())
                .filter_map(|b| b.try_into().ok())
                .collect(),
        )
    }

    /// Every address but the one in use (those added on a computer first).
    fn others(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for a in self.mine.iter().chain(&self.addresses) {
            if *a != self.address && !out.contains(a) {
                out.push(a.clone());
            }
        }
        out
    }
}

/// The vault's memberships.
pub fn memberships(vault: &cleis_store::Vault) -> Vec<Membership> {
    match vault.org_setting::<Vec<Membership>>(SETTING_ALL) {
        Ok(Some(all)) => all,
        _ => vault
            .org_setting::<Option<Membership>>(SETTING)
            .ok()
            .flatten()
            .flatten()
            .into_iter()
            .collect(),
    }
}

/// What the organization asks before it answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskFor {
    Code,
    Pin { password: bool },
}

/// One organization as the phone follows it.
pub struct OrgLink {
    pub m: Membership,
    pub token: Option<String>,
    pub busy: bool,
    pub last: Option<i64>,
    pub last_ok: Option<i64>,
    pub error: Option<String>,
    /// A code or the PIN to type (its sheet), what the server said after a wrong one.
    pub ask: Option<AskFor>,
    pub ask_note: Option<String>,
    pub field: Option<Entity<InputState>>,
    /// Spaces to take whole at the next pull (just shared with this member).
    full: Vec<SpaceId>,
    /// Names of the organization's spaces this phone opens.
    pub names: BTreeMap<SpaceId, String>,
    /// Spaces never listed (the admins', another app's).
    pub hidden: std::collections::BTreeSet<SpaceId>,
    /// The organization's people, by name (78j Team), from its last state.
    pub members: Vec<(MemberId, String)>,
    /// Its last state (members, roles, spaces, requests), for the admin pages (78h).
    pub state: Option<Box<State>>,
}

impl OrgLink {
    /// A link to a fictitious organization (the captures).
    pub fn demo(name: &str) -> Self {
        let mut o = Self::new(Membership {
            org: uuid::Uuid::nil(),
            name: name.into(),
            address: "nas.example-studio.com:8443".into(),
            pins: vec![],
            member: MemberId(uuid::Uuid::nil()),
            addresses: vec![],
            mine: vec![],
        });
        o.last_ok = Some(cleis_core::now() - 60);
        o.names
            .insert(SpaceId(uuid::Uuid::nil()), tr("General").into());
        o
    }

    fn new(m: Membership) -> Self {
        Self {
            m,
            token: None,
            busy: false,
            last: None,
            last_ok: None,
            error: None,
            ask: None,
            ask_note: None,
            field: None,
            full: vec![],
            names: BTreeMap::new(),
            hidden: Default::default(),
            members: vec![],
            state: None,
        }
    }

    /// `Synced`, `Not reachable`, `Code needed`… for More.
    pub fn status(&self) -> String {
        if self.m.in_folder() {
            return tr("On the computers").into();
        }
        if self.busy {
            return tr("Syncing…").into();
        }
        match (&self.ask, &self.error) {
            (Some(AskFor::Code), _) => tr("Code needed").into(),
            (Some(AskFor::Pin { password: true }), _) => tr("Password needed").into(),
            (Some(AskFor::Pin { .. }), _) => tr("PIN needed").into(),
            (None, Some(_)) => tr("Not synced").into(),
            (None, None) if self.last_ok.is_some() => tr("Synced").into(),
            _ => tr("Not synced yet").into(),
        }
    }
}

/// This phone's name on the organization's devices and activity.
fn device_name() -> String {
    format!(
        "PHONE · {}",
        match std::env::consts::OS {
            "android" => "Android",
            "ios" => "iOS",
            "macos" => "macOS",
            "windows" => "Windows",
            o => o,
        }
    )
}

/// The setting keeping this phone's "remembered device" token for an organization.
fn remembered_setting(device: &str, key: &str) -> String {
    format!("org_remembered:{device}:{key}")
}

/// Everything a sync needs, copied out of the session (it runs off the interface thread).
struct Job {
    client: Client,
    member: MemberId,
    signing: [u8; 32],
    account: [u8; 32],
    remembered: Option<String>,
    code: Option<String>,
    pin: Option<String>,
    others: Vec<String>,
    push: Changes,
    since: u64,
    full: Vec<SpaceId>,
}

enum Outcome {
    Done {
        token: Option<String>,
        remembered: Option<String>,
        changes: Box<Changes>,
        state: Box<State>,
        refused: Vec<(String, String)>,
        address: String,
    },
    Ask(AskFor, Option<String>),
    Failed(String),
    Gone,
}

impl Job {
    fn sign_in(&mut self) -> Result<Option<String>, NetError> {
        let (ch, cert): (Challenge, [u8; 32]) = self.client.call_cert("/v1/challenge", &())?;
        let key = SigningKeyPair::from_secret_bytes(self.signing);
        let reply: SessionReply = self.client.call(
            "/v1/session",
            &SessionRequest {
                member: self.member,
                signature: key.sign(SIGN_IN_DOMAIN, &sign_in_message(&ch.nonce, &cert)),
                nonce: ch.nonce,
                device: device_name(),
                code: self.code.take(),
                remembered: self.remembered.clone(),
                id_token: None,
                pin: self.pin.clone(),
                key: Some(self.account.to_vec()),
            },
        )?;
        self.client.token = Some(reply.token);
        if reply.setup_code {
            return Err(NetError::Unreachable(
                tr("Set up the verification code on a computer first").into(),
            ));
        }
        Ok(reply.remembered)
    }

    fn call<Q: Serialize, R: serde::de::DeserializeOwned>(
        &mut self,
        path: &str,
        req: &Q,
    ) -> Result<R, NetError> {
        match self.client.call(path, req) {
            Err(e) if e.code() == Some("unauthorized") => {
                self.client.token = None;
                self.sign_in()?;
                self.client.call(path, req)
            }
            r => r,
        }
    }

    fn get<R: serde::de::DeserializeOwned>(&mut self, path: &str) -> Result<R, NetError> {
        match self.client.get(path) {
            Err(e) if e.code() == Some("unauthorized") => {
                self.client.token = None;
                self.sign_in()?;
                self.client.get(path)
            }
            r => r,
        }
    }

    fn run(&mut self) -> Result<Outcome, NetError> {
        let mut remembered = None;
        if self.client.token.is_none() {
            remembered = self.sign_in()?;
        }
        let mut refused = vec![];
        if !self.push.rows.is_empty() || !self.push.purged.is_empty() {
            let push = self.push.clone();
            let r: PushReply = self.call("/v1/push", &push)?;
            refused = r.refused;
        }
        let mut changes = Changes {
            seq: self.since,
            ..Default::default()
        };
        let mut full = std::mem::take(&mut self.full);
        let mut full_after = None;
        let mut bytes = 0usize;
        for _ in 0..100 {
            let ch: Changes = self.call(
                "/v1/pull",
                &Pull {
                    since: changes.seq,
                    full: std::mem::take(&mut full),
                    full_after: full_after.take(),
                    ..Default::default()
                },
            )?;
            let done = ch.full_rest.is_empty()
                && (ch.seq == changes.seq || ch.rows.is_empty() && ch.purged.is_empty());
            bytes += ch.rows.iter().map(|r| r.sealed.len()).sum::<usize>();
            changes.rows.extend(ch.rows);
            changes.purged.extend(ch.purged);
            changes.seq = ch.seq;
            full = ch.full_rest;
            full_after = ch.full_after;
            if done {
                break;
            }
            if bytes > 3 * PULL_BYTES {
                changes.full_rest = std::mem::take(&mut full);
                changes.full_after = full_after.take();
                break;
            }
        }
        let state: State = self.get("/v1/state")?;
        Ok(Outcome::Done {
            token: self.client.token.clone(),
            remembered,
            changes: Box::new(changes),
            state: Box::new(state),
            refused,
            address: self.client.address.clone(),
        })
    }
}

fn job(mut j: Job) -> Outcome {
    let mut first = j.run();
    // The address in use does not answer: the first other one with the same certificate.
    if matches!(first, Err(NetError::Unreachable(_))) {
        for alt in j.others.clone() {
            let mut c = Client::new(&alt, j.client.trust.clone());
            c.timeout = std::time::Duration::from_secs(3);
            if c.get::<Hello>("/v1/hello").is_ok() {
                j.client.address = alt;
                j.client.token = None;
                first = j.run();
                break;
            }
        }
    }
    match first {
        Ok(o) => o,
        Err(e) => {
            let message = match &e {
                NetError::Api(_, a) => Some(a.message.clone()),
                _ => None,
            };
            match e.code() {
                Some("code_required") => Outcome::Ask(AskFor::Code, None),
                Some("code_sent") => Outcome::Ask(AskFor::Code, message),
                Some("wrong_code") => Outcome::Ask(AskFor::Code, Some(tr("Wrong code").into())),
                Some(c @ ("pin_required" | "wrong_pin" | "pin_locked")) => Outcome::Ask(
                    AskFor::Pin {
                        password: matches!(&e, NetError::Api(_, a) if a.password),
                    },
                    message.filter(|_| c != "pin_required"),
                ),
                Some("identity_google" | "identity_microsoft") => Outcome::Failed(
                    tr("This organization signs in with Google or Microsoft: open it on a computer")
                        .into(),
                ),
                Some("revoked" | "deleted") => Outcome::Gone,
                _ => Outcome::Failed(match e {
                    NetError::Unreachable(_) => tr("The organization's server is not reachable").into(),
                    e => e.to_string(),
                }),
            }
        }
    }
}

/// This phone's own id, beside the vault (names its remembered tokens).
pub fn phone_device(vault: &std::path::Path) -> String {
    let mut p = vault.as_os_str().to_owned();
    p.push(".device");
    let p = std::path::PathBuf::from(p);
    if let Ok(id) = std::fs::read_to_string(&p)
        && !id.trim().is_empty()
    {
        return id.trim().to_owned();
    }
    let id = format!(
        "phone-{}",
        cleis_places::pkce::random_b64(9).unwrap_or_default()
    );
    let _ = std::fs::write(&p, &id);
    id
}

impl MobileApp {
    /// The memberships of the vault just opened (or synced from its place).
    pub(crate) fn load_orgs(&mut self) {
        let Some(s) = self.session() else { return };
        let all = memberships(&s.vault);
        let mut links: Vec<OrgLink> = vec![];
        for m in all {
            match s.orgs.iter_mut().position(|o| o.m.org == m.org) {
                Some(i) => {
                    let mut o = s.orgs.remove(i);
                    o.m = m;
                    links.push(o);
                }
                None => links.push(OrgLink::new(m)),
            }
        }
        s.orgs = links;
    }

    /// Whether an organization is due a sync (a change here, or a minute gone).
    pub(crate) fn org_due(&self) -> Vec<usize> {
        let crate::app::Phase::Main(s) = &self.phase else {
            return vec![];
        };
        s.orgs
            .iter()
            .enumerate()
            .filter(|(_, o)| !o.busy && o.ask.is_none() && !o.m.in_folder())
            .filter(|(_, o)| {
                s.vault.org_has_dirty(&o.m.key()).unwrap_or(false)
                    || o.last
                        .is_none_or(|t| cleis_core::now() - t >= ORG_EVERY_SECS)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// One sync with an organization: sign-in if needed, push, pull, state.
    pub fn org_sync(&mut self, i: usize, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let device = phone_device(&path);
        let Some(s) = self.session() else { return };
        let Some(o) = s.orgs.get(i) else { return };
        if o.busy || o.m.in_folder() {
            return;
        }
        let key = o.m.key();
        let code = (o.ask == Some(AskFor::Code))
            .then(|| {
                o.field
                    .as_ref()
                    .map(|f| f.read(cx).value().trim().to_owned())
            })
            .flatten()
            .filter(|c| !c.is_empty());
        let pin = matches!(o.ask, Some(AskFor::Pin { .. }))
            .then(|| o.field.as_ref().map(|f| f.read(cx).value().to_string()))
            .flatten()
            .filter(|p| !p.is_empty());
        let mut client = Client::new(&o.m.address, o.m.trust());
        client.token = if code.is_some() || pin.is_some() {
            None
        } else {
            o.token.clone()
        };
        let known: Option<std::collections::BTreeSet<SpaceId>> =
            (!o.names.is_empty()).then(|| o.names.keys().copied().collect());
        let mut rows = s.vault.org_dirty(&key).unwrap_or_default();
        if let Some(k) = &known {
            rows.retain(|r| k.contains(&r.space));
        }
        let push = Changes {
            again: s.vault.org_again(&rows).unwrap_or_default(),
            rows,
            purged: s.vault.org_unsent_purges(&key).unwrap_or_default(),
            seq: 0,
            ..Default::default()
        };
        let j = Job {
            client,
            member: o.m.member,
            signing: *s.vault.signing_key().secret_bytes(),
            account: s.vault.account_public().0,
            remembered: s
                .vault
                .org_setting::<Option<String>>(&remembered_setting(&device, &key))
                .ok()
                .flatten()
                .flatten(),
            code,
            pin,
            others: o.m.others(),
            since: s.vault.org_cursor(&key).unwrap_or(0),
            full: o.full.clone(),
            push: push.clone(),
        };
        let o = &mut s.orgs[i];
        o.busy = true;
        o.last = Some(cleis_core::now());
        cx.notify();
        let mine = self.conflict_snapshot();
        let task = cx.background_spawn(async move { job(j) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            this.update(cx, |this, cx| {
                if this.org_done(&key, &device, out, push, cx) {
                    this.follow_conflicts(mine, cx);
                    this.keep_lists();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The outcome of a sync taken in; whether it brought changes.
    fn org_done(
        &mut self,
        key: &str,
        device: &str,
        out: Outcome,
        sent: Changes,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut brought = false;
        let Some(s) = self.session() else {
            return false;
        };
        let Some(i) = s.orgs.iter().position(|o| o.m.key() == key) else {
            return false;
        };
        s.orgs[i].busy = false;
        match out {
            Outcome::Done {
                token,
                remembered,
                changes,
                state,
                refused,
                address,
            } => {
                let o = &mut s.orgs[i];
                o.token = token;
                o.error = None;
                o.ask = None;
                o.ask_note = None;
                o.field = None;
                o.last_ok = Some(cleis_core::now());
                o.m.address = address;
                if remembered.is_some() {
                    let _ = s
                        .vault
                        .set_org_setting(&remembered_setting(device, key), &remembered);
                }
                let _ = s.vault.org_pushed(&sent.rows, &sent.purged);
                if !refused.is_empty() {
                    let spaces = s.vault.org_refused(&refused).unwrap_or_default();
                    s.orgs[i].full.extend(spaces);
                }
                if apply_state(s, i, *state, &changes) {
                    crate::app::reload(s);
                    brought = true;
                }
            }
            Outcome::Ask(what, note) => {
                let o = &mut s.orgs[i];
                o.token = None;
                o.ask = Some(what);
                o.ask_note = note;
                o.field = None;
                s.sheet = Some(Sheet::OrgAsk(i));
            }
            Outcome::Failed(e) => s.orgs[i].error = Some(e),
            Outcome::Gone => {
                let o = &mut s.orgs[i];
                o.error = Some(tr("This phone is no longer in the organization").into());
                o.last = Some(i64::MAX / 2);
            }
        }
        cx.notify();
        brought
    }

    /// One request to an organization's server with this phone's session (signed in again
    /// when it ended), off the interface thread; `done` gets the answer.
    pub fn org_call<Q, R>(
        &mut self,
        i: usize,
        path: &'static str,
        req: Q,
        done: impl FnOnce(&mut MobileApp, Result<R, String>, &mut Context<MobileApp>) + 'static,
        cx: &mut Context<Self>,
    ) where
        Q: Serialize + Send + 'static,
        R: serde::de::DeserializeOwned + Send + 'static,
    {
        let device = phone_device(&self.path);
        let Some(s) = self.session() else { return };
        let Some(o) = s.orgs.get(i) else { return };
        let key = o.m.key();
        let mut client = Client::new(&o.m.address, o.m.trust());
        client.token = o.token.clone();
        let mut j = Job {
            client,
            member: o.m.member,
            signing: *s.vault.signing_key().secret_bytes(),
            account: s.vault.account_public().0,
            remembered: s
                .vault
                .org_setting::<Option<String>>(&remembered_setting(&device, &key))
                .ok()
                .flatten()
                .flatten(),
            code: None,
            pin: None,
            others: vec![],
            since: 0,
            full: vec![],
            push: Changes::default(),
        };
        let task = cx.background_spawn(async move {
            if j.client.token.is_none() {
                j.sign_in().map_err(|e| e.to_string())?;
            }
            let r: R = j.call(path, &req).map_err(|e| match e {
                NetError::Api(_, a) => a.message,
                e => e.to_string(),
            })?;
            Ok::<_, String>((r, j.client.token.clone()))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                let r = match r {
                    Ok((r, token)) => {
                        if let Some(o) = this
                            .session()
                            .and_then(|s| s.orgs.iter_mut().find(|o| o.m.key() == key))
                        {
                            o.token = token;
                        }
                        Ok(r)
                    }
                    Err(e) => Err(e),
                };
                done(this, r, cx);
            })
            .ok();
        })
        .detach();
    }

    /// The box of the code or PIN sheet, made when the sheet is drawn first.
    pub(crate) fn ensure_org_field(
        &mut self,
        i: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let needs = self
            .session()
            .and_then(|s| s.orgs.get(i))
            .is_some_and(|o| o.ask.is_some() && o.field.is_none());
        if !needs {
            return;
        }
        let masked = self
            .session()
            .and_then(|s| s.orgs.get(i))
            .is_some_and(|o| matches!(o.ask, Some(AskFor::Pin { .. })));
        let field = cx.new(|cx| {
            let f = InputState::new(window, cx).placeholder(if masked {
                tr("PIN or password")
            } else {
                tr("Code")
            });
            if masked { f.masked(true) } else { f }
        });
        field.update(cx, |f, cx| f.focus(window, cx));
        if let Some(o) = self.session().and_then(|s| s.orgs.get_mut(i)) {
            o.field = Some(field);
        }
    }
}

/// The spaces the state lists for this member taken in (keys, names), the rows applied.
/// `true` when the lists changed.
fn apply_state(s: &mut Session, i: usize, st: State, changes: &Changes) -> bool {
    let key = s.orgs[i].m.key();
    let mut changed = false;
    let here: BTreeMap<SpaceId, u32> = s
        .vault
        .org_spaces(&key)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let mut keep = vec![];
    for sv in &st.spaces {
        let Some(w) = &sv.wrapped else { continue };
        if !sv.members.contains(&st.me.id) {
            continue;
        }
        keep.push(sv.id);
        let gen_here = here.get(&sv.id).copied();
        if (gen_here != Some(sv.key_gen) || s.vault.space_key(sv.id).is_none())
            && s.vault
                .put_org_space(&key, sv.id, &sv.sealed, w, sv.key_gen)
                .is_ok()
        {
            changed = true;
            s.orgs[i].full.push(sv.id);
        }
    }
    for id in here.keys() {
        if !keep.contains(id) {
            let _ = s.vault.remove_org_space(*id);
            changed = true;
        }
    }
    if s.vault
        .org_apply(&changes.rows, &changes.purged)
        .unwrap_or(0)
        > 0
    {
        changed = true;
    }
    let _ = s.vault.set_org_cursor(&key, changes.seq);
    if !changes.full_rest.is_empty() {
        let o = &mut s.orgs[i];
        o.full.extend(changes.full_rest.iter().copied());
    }
    let mut names = BTreeMap::new();
    let mut hidden = std::collections::BTreeSet::new();
    for sv in &st.spaces {
        if let Some(k) = s.vault.space_key(sv.id)
            && let Ok(info) = cleis_store::open_space_info(k, sv.id, &sv.sealed)
        {
            if info.admin || info.app.is_some() || info.billing {
                hidden.insert(sv.id);
            }
            names.insert(sv.id, info.name);
        }
    }
    let o = &mut s.orgs[i];
    o.names = names;
    o.hidden = hidden;
    o.members = st
        .members
        .iter()
        .filter(|m| !m.revoked)
        .map(|m| (m.id, m.name.clone()))
        .collect();
    // A new certificate announced: trusted from now on (kept for this run; a computer keeps it).
    if let Some(next) = &st.org.next_cert {
        let h = hex(next);
        if next.len() == 32 && !o.m.pins.contains(&h) {
            o.m.pins.push(h);
        }
    }
    o.m.name.clone_from(&st.org.name);
    o.state = Some(Box::new(st));
    changed
}

/// The sheet of a code or PIN asked by an organization.
pub fn ask_sheet(
    s: &Session,
    i: usize,
    t: &crate::theme::Tokens,
    cx: &mut Context<MobileApp>,
) -> gpui_kit::Div {
    use crate::theme::*;
    use gpui_kit::component::input::Input;
    use gpui_kit::{TestSupportExt, div, px};
    let Some(o) = s.orgs.get(i) else { return div() };
    let title = match o.ask {
        Some(AskFor::Code) => crate::trf!("{} · verification code", o.m.name),
        Some(AskFor::Pin { password: true }) => crate::trf!("{} · password", o.m.name),
        _ => crate::trf!("{} · PIN", o.m.name),
    };
    div()
        .flex()
        .flex_col()
        .px(px(18.))
        .gap(px(10.))
        .child(
            div()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(title),
        )
        .when_some(o.ask_note.clone(), |d, n| {
            d.child(div().text_size(TEXT_SM).text_color(t.muted).child(n))
        })
        .when_some(o.field.clone(), |d, f| {
            d.child(div().id("m-org-field").child(Input::new(&f)).test_support())
        })
        .child(
            div()
                .id("m-org-send")
                .h(px(46.))
                .rounded(RADIUS)
                .bg(t.accent)
                .flex()
                .items_center()
                .justify_center()
                .text_color(gpui_kit::white())
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .child(if o.busy { "…" } else { tr("Continue") })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set(cx, |s| s.sheet = None);
                    this.org_sync(i, cx);
                }))
                .test_support(),
        )
}

/// More › an organization: its server, how it syncs, Sync now.
pub fn org_screen(
    s: &Session,
    i: usize,
    t: &crate::theme::Tokens,
    cx: &mut Context<MobileApp>,
) -> gpui_kit::Div {
    use crate::theme::*;
    use gpui_kit::{TestSupportExt, div, px};
    let back = div().h(px(48.)).px(px(8.)).flex().items_center().child(
        crate::app::round_button("m-org-back".into(), "chevronL", t)
            .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.page = None)))
            .test_support(),
    );
    let Some(o) = s.orgs.get(i) else {
        return div().flex_1().child(back);
    };
    let spaces: Vec<String> = o
        .names
        .iter()
        .filter(|(id, _)| !o.hidden.contains(id))
        .map(|(_, n)| n.clone())
        .collect();
    let failed = o.error.is_some() && !o.busy;
    div()
        .flex_1()
        .flex()
        .flex_col()
        .child(back)
        .child(
            div()
                .id("m-org-name")
                .px(px(18.))
                .pb(px(12.))
                .text_size(TITLE)
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(o.m.name.clone())
                .test_support(),
        )
        .child(
            div()
                .mx(px(14.))
                .rounded(RADIUS)
                .bg(t.surface)
                .border_1()
                .border_color(t.line)
                .flex()
                .flex_col()
                .child(crate::app::field_row(
                    "m-org-server",
                    tr("Server"),
                    o.m.address.clone(),
                    None,
                    t,
                ))
                .when(!spaces.is_empty(), |d| {
                    d.child(crate::app::field_row(
                        "m-org-spaces",
                        tr("Spaces"),
                        spaces.join(", "),
                        None,
                        t,
                    ))
                })
                .child(
                    div()
                        .id("m-org-status")
                        .min_h(px(46.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .text_color(if failed { t.danger } else { t.muted })
                        .child(o.error.clone().unwrap_or_else(|| o.status()))
                        .test_support(),
                ),
        )
        .children(crate::admin::admin_rows(s, i, t, cx))
        .when(!o.m.in_folder(), |d| {
            d.child(
                div()
                    .id("m-org-sync")
                    .mx(px(14.))
                    .mt(px(12.))
                    .h(px(46.))
                    .rounded(RADIUS)
                    .bg(t.surface)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .active(|d| d.bg(t.hover))
                    .child(tr("Sync now"))
                    .on_click(cx.listener(move |this, _, _, cx| this.org_sync(i, cx)))
                    .test_support(),
            )
        })
}

/// The label of an organization's line in More.
pub fn line_label(o: &OrgLink) -> SharedString {
    o.status().into()
}
