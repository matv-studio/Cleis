//! "Join an organization" (mockup 78d, first launch; More once a vault is open): the server's
//! address and the invitation code an admin gave, checked first (the organization's name
//! shown); one's name and e-mail; on the first launch the password of the new vault made on
//! the phone. The phone then joins with the vault's own keys, as a computer does
//! (`/v1/invite-info`, `/v1/join`), and the membership is kept in the vault beside the others.

use crate::app::{MobileApp, Phase};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui;
use cleis_core::org::*;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, SharedString, TestSupportExt, Window, div, px};
use seamline_crypto::{SigningKeyPair, hex};
use seamline_net::{Client, NetError, Trust};

/// The settings the memberships are kept in (as the computers).
const SETTING_ALL: &str = "orgs";
const SETTING: &str = "org";

pub struct JoinForm {
    pub address: Entity<InputState>,
    pub code: Entity<InputState>,
    pub name: Entity<InputState>,
    pub email: Entity<InputState>,
    /// The new vault's password (first launch only).
    pub password: Option<Entity<InputState>>,
    /// The organization the invitation is for, once checked.
    pub org: Option<String>,
    pub busy: bool,
    pub error: Option<SharedString>,
}

/// What an invitation is for (the organization's name), asked of its server.
fn lookup(address: &str, code: &str) -> Result<InviteInfo, String> {
    let mut addr = server_address(address).ok_or("Enter the server address")?;
    let inv = Invitation::parse(code).ok_or("Invitation code incomplete")?;
    let req = InviteLookup {
        token: inv.token.to_vec(),
    };
    for _ in 0..3 {
        match Client::new(&addr, Trust::Prefix(inv.pin)).call("/v1/invite-info", &req) {
            Err(NetError::Api(_, a)) if a.error == "moved" => {
                addr = server_address(&a.message).ok_or_else(|| a.message.clone())?;
            }
            r => return r.map_err(|e| e.to_string()),
        }
    }
    Err("moved".into())
}

/// Joins with the vault's keys; the membership to keep (as JSON, the computers' shape).
fn join(
    address: &str,
    code: &str,
    name: &str,
    email: &str,
    account_public: [u8; 32],
    signing: &SigningKeyPair,
) -> Result<serde_json::Value, String> {
    let mut addr = server_address(address).ok_or("Enter the server address")?;
    let inv = Invitation::parse(code).ok_or("Invitation code incomplete")?;
    let mut req = JoinRequest {
        token: inv.token.to_vec(),
        name: name.trim().into(),
        email: email.trim().into(),
        device: tr("Phone").into(),
        account_public,
        verify_key: signing.verifying_key().0,
        signature: [0; 64],
        proof: vec![],
    };
    req.signature = signing.sign(JOIN_DOMAIN, &req.signed_bytes());
    let mut hops = 0;
    let (reply, cert): (JoinReply, [u8; 32]) = loop {
        match Client::new(&addr, Trust::Prefix(inv.pin)).call_cert("/v1/join", &req) {
            Err(NetError::Api(_, a)) if a.error == "moved" && hops < 3 => {
                addr = server_address(&a.message).ok_or_else(|| a.message.clone())?;
                hops += 1;
            }
            r => break r.map_err(|e| e.to_string())?,
        }
    };
    Ok(serde_json::json!({
        "org": reply.org.id,
        "name": reply.org.name,
        "address": addr,
        "pins": [hex(&cert)],
        "member": reply.member,
        "addresses": [],
        "mine": [],
    }))
}

/// The membership kept beside the vault's others (written as they are: the computers keep
/// more fields than the phone reads).
fn keep(vault: &cleis_store::Vault, m: serde_json::Value) {
    let mut all: Vec<serde_json::Value> = vault
        .org_setting::<Vec<serde_json::Value>>(SETTING_ALL)
        .ok()
        .flatten()
        .unwrap_or_default();
    let key = m["org"].clone();
    all.retain(|x| x["org"] != key);
    all.push(m);
    let _ = vault.set_org_setting(SETTING_ALL, &all);
    let _ = vault.set_org_setting(SETTING, &all.first().cloned());
}

impl MobileApp {
    fn join_input(
        &mut self,
        ph: &str,
        masked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let ph = ph.to_owned();
        let i = cx.new(|cx| {
            let s = InputState::new(window, cx).placeholder(ph);
            if masked { s.masked(true) } else { s }
        });
        let sub = cx.subscribe_in(&i, window, |_, _, _: &InputEvent, _, cx| cx.notify());
        self._subs.push(sub);
        i
    }

    /// The form opened: on the first launch (with the new vault's password) or from More.
    pub fn open_join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = matches!(self.phase, Phase::Welcome(_));
        let f = JoinForm {
            address: self.join_input("nas.example-studio.com:8443", false, window, cx),
            code: self.join_input("Invitation code", false, window, cx),
            name: self.join_input("Your name", false, window, cx),
            email: self.join_input("Your e-mail", false, window, cx),
            password: first.then(|| self.join_input("New vault's password", true, window, cx)),
            org: None,
            busy: false,
            error: None,
        };
        let focus = f.address.clone();
        match &mut self.phase {
            Phase::Welcome(w) => w.join = Some(Box::new(f)),
            Phase::Main(s) => s.join = Some(f),
            Phase::Unlock(_) | Phase::Added(_) => return,
        }
        focus.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    pub fn close_join(&mut self, cx: &mut Context<Self>) {
        match &mut self.phase {
            Phase::Welcome(w) => w.join = None,
            Phase::Main(s) => s.join = None,
            Phase::Unlock(_) | Phase::Added(_) => {}
        }
        cx.notify();
    }

    fn join_form(&mut self) -> Option<&mut JoinForm> {
        match &mut self.phase {
            Phase::Welcome(w) => w.join.as_deref_mut(),
            Phase::Main(s) => s.join.as_mut(),
            Phase::Unlock(_) | Phase::Added(_) => None,
        }
    }

    /// Join: the invitation checked, the vault made (first launch), the organization joined,
    /// its membership kept; the phone then syncs with it.
    pub fn join_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read =
            |i: &Entity<InputState>, cx: &Context<Self>| i.read(cx).value().trim().to_owned();
        let Some(f) = self.join_form() else { return };
        if f.busy {
            return;
        }
        let (address, code, name, email) = (
            f.address.clone(),
            f.code.clone(),
            f.name.clone(),
            f.email.clone(),
        );
        let password = f.password.clone();
        let (address, code, name, email) = (
            read(&address, cx),
            read(&code, cx),
            read(&name, cx),
            read(&email, cx),
        );
        let password = password.map(|p| p.read(cx).value().to_string());
        let Some(f) = self.join_form() else { return };
        if name.is_empty() {
            f.error = Some(tr("Enter your name").into());
            cx.notify();
            return;
        }
        if password.as_ref().is_some_and(|p| p.chars().count() < 8) {
            f.error = Some(tr("The vault's password needs 8 characters at least").into());
            cx.notify();
            return;
        }
        f.busy = true;
        f.error = None;
        cx.notify();
        let path = self.path.clone();
        // First launch: a new vault on this phone. Otherwise the open vault's keys.
        let keys = match &self.phase {
            Phase::Main(s) => Some((
                s.vault.account_public().0,
                *s.vault.signing_key().secret_bytes(),
            )),
            _ => None,
        };
        let task = cx.background_spawn(async move {
            let info = lookup(&address, &code)?;
            let made = match (&keys, &password) {
                (None, Some(pw)) => Some(
                    cleis_store::Vault::create(&path, pw, seamline_crypto::KdfParams::default())
                        .map_err(|e| e.to_string())?,
                ),
                _ => None,
            };
            let (public, signing) = match (&made, keys) {
                (Some(v), _) => (v.account_public().0, *v.signing_key().secret_bytes()),
                (None, Some(k)) => k,
                (None, None) => return Err("No vault".to_owned()),
            };
            let signing = SigningKeyPair::from_secret_bytes(signing);
            let m = match join(&address, &code, &name, &email, public, &signing) {
                Ok(m) => m,
                Err(e) => {
                    // The vault made for nothing is not left behind.
                    if made.is_some() {
                        drop(made);
                        let _ = std::fs::remove_file(&path);
                    }
                    return Err(e);
                }
            };
            if let Some(v) = &made {
                keep(v, m.clone());
            }
            Ok::<_, String>((info.org, m, made))
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            this.update_in(cx, |this, window, cx| match r {
                Ok((org, m, made)) => {
                    match made {
                        Some(v) => this.enter(v, window, cx),
                        None => {
                            if let Some(s) = this.session() {
                                keep(&s.vault, m);
                                s.join = None;
                                s.dirty = true;
                            }
                            this.load_orgs();
                        }
                    }
                    let due = this.org_due();
                    for i in due {
                        this.org_sync(i, cx);
                    }
                    this.say(&format!("Joined {org}"), cx);
                }
                Err(e) => {
                    if let Some(f) = this.join_form() {
                        f.busy = false;
                        f.error = Some(e.into());
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

/// The form (78d "Join an organization").
pub fn join_screen(f: &JoinForm, t: &Tokens, cx: &mut Context<MobileApp>) -> Div {
    let field = |id: &str, label: &str, input: &Entity<InputState>| {
        ui::field(
            id,
            label,
            Input::new(input)
                .id(SharedString::from(format!("{id}-box")))
                .appearance(false),
            t,
        )
    };
    let mut g = ui::group(t)
        .child(field("m-join-address", "Server", &f.address))
        .child(field("m-join-code", "Invitation code", &f.code));
    let me = ui::group(t)
        .child(field("m-join-name", "Name", &f.name))
        .child(field("m-join-email", "E-mail", &f.email).border_b_0());
    if let Some(p) = &f.password {
        g = g.child(field("m-join-password", "New vault's password", p).border_b_0());
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-join-back", tr("Back"), t, cx, |this, cx| {
            this.close_join(cx)
        }))
        .child(ui::title(tr("Join an organization"), t))
        .child(
            div()
                .px(px(18.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(tr("The address and the code an admin gave you.")),
        )
        .child(
            div()
                .id("m-join-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .child(g)
                .child(me)
                .when_some(f.error.clone(), |d, e| {
                    d.child(
                        div()
                            .id("m-join-error")
                            .px(px(18.))
                            .pt(px(10.))
                            .text_size(TEXT_SM)
                            .text_color(t.danger)
                            .child(e)
                            .test_support(),
                    )
                }),
        )
        .child(
            div().pb(px(16.)).child(
                ui::wide(
                    "m-join-go",
                    if f.busy { tr("Joining…") } else { tr("Join") },
                    true,
                    t,
                )
                .on_click(cx.listener(|this, _, window, cx| this.join_go(window, cx)))
                .test_support(),
            ),
        )
}

/// The drive's folders (D-110): one opened by a tap, "Use this folder" where the vault is.
pub fn browse_screen(
    b: &crate::places::Browse,
    error: Option<SharedString>,
    t: &Tokens,
    cx: &mut Context<MobileApp>,
) -> Div {
    let here = if b.path.is_empty() {
        b.cloud.storage().to_owned()
    } else {
        b.path.join(" / ")
    };
    let mut list = div()
        .id("m-browse-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .restrict_scroll_to_axis();
    for (i, f) in b.folders.iter().enumerate() {
        let name = f.clone();
        list = list.child(
            ui::line(&format!("m-browse-{i}"), "folder", f, None, true, t)
                .on_click(cx.listener(move |this, _, _, cx| this.browse_to(Some(name.clone()), cx)))
                .test_support(),
        );
    }
    if b.folders.is_empty() && !b.busy {
        list = list.child(
            div()
                .px(px(18.))
                .py(px(12.))
                .text_color(t.faint)
                .child(tr("No folder here")),
        );
    }
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(ui::back("m-browse-back", tr("Back"), t, cx, |this, cx| {
            this.browse_to(None, cx)
        }))
        .child(ui::title(tr("Where is the vault?"), t))
        .child(
            div()
                .id("m-browse-here")
                .px(px(18.))
                .pb(px(6.))
                .text_size(TEXT_SM)
                .text_color(t.faint)
                .child(here)
                .test_support(),
        )
        .child(list)
        .when_some(error, |d, e| {
            d.child(
                div()
                    .id("m-browse-error")
                    .px(px(18.))
                    .pb(px(8.))
                    .text_size(TEXT_SM)
                    .text_color(t.danger)
                    .child(e)
                    .test_support(),
            )
        })
        .child(
            div().pb(px(16.)).child(
                ui::wide(
                    "m-browse-use",
                    if b.busy { "…" } else { tr("Use this folder") },
                    true,
                    t,
                )
                .on_click(cx.listener(|this, _, window, cx| this.browse_use(window, cx)))
                .test_support(),
            ),
        )
}
