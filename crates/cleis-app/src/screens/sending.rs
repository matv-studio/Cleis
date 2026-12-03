//! Settings › Server › Sign-in with Google or Microsoft (mockup 57, D-187): the identity
//! providers the organization's server accepts for the second sign-in step, set from Cleis by
//! whoever holds the Rules right (a Super Admin). The server writes them in its
//! `cleis-server.toml` and applies them at once; secrets are never read back. E-mail was retired
//! on 03/12/2026 (D-195); SMS has no card since the same day (`[sms]` still works).

use super::org::org_mut;
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::org::*;
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, Window, div, px};

pub struct SendingUi {
    /// As the server last said.
    pub view: Option<Sending>,
    /// Read, to put in the boxes at the next drawing (a box needs the window).
    pub fill: Option<Sending>,
    pub error: Option<String>,
    /// A request under way: its section.
    pub busy: Option<&'static str>,
    /// Tests sent, by section, with their time.
    pub tested: Vec<(&'static str, i64)>,
    pub g_id: Entity<InputState>,
    pub g_secret: Entity<InputState>,
    pub g_domains: Entity<InputState>,
    pub m_tenant: Entity<InputState>,
    pub m_id: Entity<InputState>,
    pub m_domains: Entity<InputState>,
}

impl SendingUi {
    pub fn new(window: &mut Window, cx: &mut Context<CleisApp>) -> Self {
        let line = |ph: &'static str, window: &mut Window, cx: &mut Context<CleisApp>| {
            let ph = tr(ph).to_owned();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph))
        };
        let secret = |ph: &'static str, window: &mut Window, cx: &mut Context<CleisApp>| {
            let ph = tr(ph).to_owned();
            cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(ph))
        };
        Self {
            view: None,
            fill: None,
            error: None,
            busy: None,
            tested: vec![],
            g_id: line("….apps.googleusercontent.com", window, cx),
            g_secret: secret("Client secret", window, cx),
            g_domains: line("example-studio.com", window, cx),
            m_tenant: line("Tenant id, or {tenantid} for any", window, cx),
            m_id: line("Application (client) id", window, cx),
            m_domains: line("example-studio.com", window, cx),
        }
    }

    /// The server's settings put in the boxes (never a secret: those stay empty, "kept").
    fn apply(&mut self, v: &Sending, window: &mut Window, cx: &mut Context<CleisApp>) {
        let set = |e: &Entity<InputState>, s: &str, w: &mut Window, cx: &mut Context<CleisApp>| {
            let s = s.to_owned();
            e.update(cx, |i, cx| i.set_value(s, w, cx));
        };
        for p in &v.oidc {
            let domains = p.domains.join(", ");
            if p.name == "google" {
                set(&self.g_id, &p.client_id, window, cx);
                set(&self.g_domains, &domains, window, cx);
            } else if p.name == "microsoft" {
                let tenant = p
                    .issuer
                    .trim_start_matches("https://login.microsoftonline.com/")
                    .trim_end_matches("/v2.0")
                    .to_owned();
                set(&self.m_tenant, &tenant, window, cx);
                set(&self.m_id, &p.client_id, window, cx);
                set(&self.m_domains, &domains, window, cx);
            }
        }
    }
}

fn text(e: &Entity<InputState>, cx: &Context<CleisApp>) -> String {
    e.read(cx).value().trim().to_owned()
}

fn domains(e: &Entity<InputState>, cx: &Context<CleisApp>) -> Vec<String> {
    text(e, cx)
        .split([',', ' ', ';'])
        .filter(|d| !d.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether this page shows the sending cards: a server's organization, and the Rules right.
pub fn shown(s: &Session) -> bool {
    s.org
        .as_ref()
        .is_some_and(|o| !o.m.in_folder() && o.can(Perm::Rules))
}

impl CleisApp {
    /// Made when Settings › Server shows, then read from the server once (called while
    /// drawing, with the window).
    pub fn ensure_sending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        if s.tab != crate::app::Tab::Settings || s.settings_page != "Server" || !shown(s) {
            return;
        }
        let Some(o) = s.org.as_mut() else { return };
        if o.ui.sending.is_none() {
            o.ui.sending = Some(SendingUi::new(window, cx));
            self.load_sending(cx);
            return;
        }
        if let Some(ui) = o.ui.sending.as_mut()
            && let Some(v) = ui.fill.take()
        {
            ui.apply(&v, window, cx);
        }
    }

    pub fn load_sending(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            if let Some(ui) = org_mut(self).and_then(|o| o.ui.sending.as_mut()) {
                let v = demo_sending();
                ui.fill = Some(v.clone());
                ui.view = Some(v);
            }
            return;
        }
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        let task = cx.background_spawn(async move {
            conn.get::<Sending>("/v1/sending")
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                if let Some(ui) = org_mut(app).and_then(|o| o.ui.sending.as_mut()) {
                    match r {
                        Ok(v) => {
                            ui.fill = Some(v.clone());
                            ui.view = Some(v);
                            ui.error = None;
                        }
                        Err(e) => ui.error = Some(e),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Saves one section (`None` in it turns it off).
    pub fn save_sending(&mut self, section: &'static str, off: bool, cx: &mut Context<Self>) {
        let Some(ui) = org_mut(self).and_then(|o| o.ui.sending.as_ref()) else {
            return;
        };
        let mut req = SetSending {
            section: section.into(),
            ..Default::default()
        };
        if !off {
            match section {
                "google" => {
                    let secret = text(&ui.g_secret, cx);
                    req.oidc = Some(OidcSetting {
                        name: "google".into(),
                        issuer: "https://accounts.google.com".into(),
                        client_id: text(&ui.g_id, cx),
                        client_secret: (!secret.is_empty()).then_some(secret),
                        domains: domains(&ui.g_domains, cx),
                    });
                }
                _ => {
                    let tenant = text(&ui.m_tenant, cx);
                    let tenant = if tenant.is_empty() {
                        "{tenantid}".to_owned()
                    } else {
                        tenant
                    };
                    req.oidc = Some(OidcSetting {
                        name: "microsoft".into(),
                        issuer: format!("https://login.microsoftonline.com/{tenant}/v2.0"),
                        client_id: text(&ui.m_id, cx),
                        client_secret: None,
                        domains: domains(&ui.m_domains, cx),
                    });
                }
            }
        }
        if self.demo {
            self.toast(tr("Not in the demo"), cx);
            return;
        }
        if let Some(ui) = org_mut(self).and_then(|o| o.ui.sending.as_mut()) {
            ui.busy = Some(section);
        }
        self.org_request::<_, Sending>(
            "/v1/sending",
            req,
            move |app, r, cx| {
                if let Some(ui) = org_mut(app).and_then(|o| o.ui.sending.as_mut()) {
                    ui.busy = None;
                    if let Ok(v) = r {
                        ui.fill = Some(v.clone());
                        ui.view = Some(v);
                        ui.tested.retain(|t| t.0 != section);
                        app.toast(tr("Saved on the server"), cx);
                    }
                }
                // The methods members may set up follow.
                app.org_sync(None, cx);
            },
            cx,
        );
    }
}

fn demo_sending() -> Sending {
    Sending {
        sms: None,
        oidc: vec![OidcSetting {
            name: "google".into(),
            issuer: "https://accounts.google.com".into(),
            client_id: "0000-example.apps.googleusercontent.com".into(),
            client_secret: Some(String::new()),
            domains: vec!["example-studio.com".into()],
        }],
    }
}

/// A label on the left, a control on the right.
fn line(
    t: &Tokens,
    label: &'static str,
    tip_text: Option<&'static str>,
    control: impl IntoElement,
) -> Div {
    row(t, false)
        .child(
            div()
                .id(gpui_kit::SharedString::from(format!("snd-l-{label}")))
                .flex_1()
                .min_w_0()
                .child(tr(label).to_owned())
                .when_some(tip_text, |d, tx| d.tooltip(tip(tr(tx)))),
        )
        .child(control)
}

fn boxed(input: &Entity<InputState>, id: &'static str, w: f32) -> Div {
    div().w(px(w)).child(Input::new(input).id(id))
}

fn status(t: &Tokens, set: bool, tested: Option<i64>, off_label: &'static str) -> Div {
    match (set, tested) {
        (true, Some(ts)) => chip(
            t,
            Tone::Ok,
            crate::trf!(
                "Working · test sent {}",
                crate::format::when_short(ts, cleis_core::now())
            ),
            true,
        ),
        (true, None) => chip(t, Tone::Ok, tr("Set up"), true),
        (false, _) => chip(t, Tone::Neutral, tr(off_label), false),
    }
}

fn actions(id: &'static str, t: &Tokens, set: bool, busy: bool, cx: &mut Context<CleisApp>) -> Div {
    row(t, false)
        .justify_end()
        .gap(px(8.))
        .when(set, |d| {
            d.child(
                button(
                    gpui_kit::SharedString::from(format!("{id}-off")),
                    t,
                    BtnKind::DangerGhost,
                    false,
                )
                .child(tr("Turn off"))
                .on_click(cx.listener(move |this, _, _, cx| this.save_sending(id, true, cx)))
                .test_support(),
            )
        })
        .child(div().flex_1())
        .child(
            button(
                gpui_kit::SharedString::from(format!("{id}-save")),
                t,
                BtnKind::Primary,
                busy,
            )
            .child(if busy { tr("Saving…") } else { tr("Save") })
            .when(!busy, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| this.save_sending(id, false, cx)))
            })
            .test_support(),
        )
}

/// The card: Sign-in with Google / Microsoft.
pub fn cards(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Vec<gpui_kit::AnyElement> {
    let Some(o) = s.org.as_ref() else {
        return vec![];
    };
    let Some(ui) = o.ui.sending.as_ref() else {
        return vec![];
    };
    let view = ui.view.clone().unwrap_or_default();
    let busy = |sec: &str| ui.busy == Some(sec);
    let mut out = vec![];
    // E-mail: retired on 03/12/2026 (D-195). SMS (D-187): no card since the same day (user's
    // request); `[sms]` of cleis-server.toml still works.
    // ----- Sign-in with Google, Microsoft
    let has = |n: &str| view.oidc.iter().any(|p| p.name == n);
    let g_kept = view
        .oidc
        .iter()
        .any(|p| p.name == "google" && p.client_secret.is_some());
    out.push(
        section(t)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(titled(
                        t,
                        tr("Sign-in with Google or Microsoft"),
                        Some("A second sign-in step through the member's Google or Microsoft account. Redirect address to register with the provider: http://127.0.0.1 (desktop app)"),
                    ))
                    .child(div().flex_1()),
            )
            .child(
                row(t, false)
                    .child(div().flex_1().font_weight(W_MEDIUM).child("Google"))
                    .child(status(t, has("google"), None, "Not set up")),
            )
            .child(line(
                t,
                "Client id",
                Some("Google Cloud › Credentials › OAuth client of type Desktop app"),
                boxed(&ui.g_id, "g-id", 360.),
            ))
            .child(line(
                t,
                "Client secret",
                if g_kept {
                    Some("Kept on the server: leave empty to keep it")
                } else {
                    Some("A desktop client's secret is not secret: it is handed to the apps")
                },
                boxed(&ui.g_secret, "g-secret", 360.),
            ))
            .child(line(
                t,
                "Domains",
                Some("Only these e-mail domains, separated by commas; empty: any member's address"),
                boxed(&ui.g_domains, "g-domains", 360.),
            ))
            .child(actions("google", t, has("google"), busy("google"), cx))
            .child(
                row(t, false)
                    .child(div().flex_1().font_weight(W_MEDIUM).child("Microsoft"))
                    .child(status(t, has("microsoft"), None, "Not set up")),
            )
            .child(line(
                t,
                "Tenant",
                Some("Microsoft Entra › the registration's Directory (tenant) id; {tenantid} accepts any work or personal account the registration allows"),
                boxed(&ui.m_tenant, "m-tenant", 360.),
            ))
            .child(line(
                t,
                "Client id",
                Some("Microsoft Entra › App registrations › Application (client) id; public client, redirect http://127.0.0.1"),
                boxed(&ui.m_id, "m-id", 360.),
            ))
            .child(line(
                t,
                "Domains",
                Some("Only these e-mail domains, separated by commas; empty: any member's address"),
                boxed(&ui.m_domains, "m-domains", 360.),
            ))
            .child(actions(
                "microsoft",
                t,
                has("microsoft"),
                busy("microsoft"),
                cx,
            ))
            .into_any_element(),
    );
    out
}

/// A card's title with its info mark (the explanation in its tooltip, audit U-14).
fn titled(t: &Tokens, title: &str, info: Option<&'static str>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(section_title(t, title))
        .when_some(info, |d, i| {
            d.child(hint(&format!("st-{title}-info"), t, i))
        })
}
