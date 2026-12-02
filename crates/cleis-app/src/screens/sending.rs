//! Settings › Server › E-mail, SMS, Sign-in (mockup 57, D-187): what the organization's server
//! sends with, set from Cleis by whoever holds the Rules right (a Super Admin). The server
//! writes them in its `cleis-server.toml` and applies them at once; secrets are never read back.

use super::org::{OrgMenu, Pick, org_mut};
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::org::*;
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, Window, div, px};
use std::rc::Rc;

/// E-mail providers offered, then "Custom": name, server, port, security. Each fills the boxes,
/// which stay editable.
pub const PRESETS: [(&str, &str, u16, &str); 5] = [
    ("OVHcloud (MX Plan)", "smtp.mail.ovh.net", 465, "tls"),
    ("OVHcloud (Email Pro)", "pro1.mail.ovh.net", 587, "starttls"),
    ("Microsoft 365", "smtp.office365.com", 587, "starttls"),
    (
        "Google Workspace / Gmail",
        "smtp.gmail.com",
        587,
        "starttls",
    ),
    ("Custom", "", 587, "starttls"),
];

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
    pub preset: Option<usize>,
    pub security: String,
    pub host: Entity<InputState>,
    pub port: Entity<InputState>,
    pub user: Entity<InputState>,
    pub pass: Entity<InputState>,
    pub from: Entity<InputState>,
    pub sms_url: Entity<InputState>,
    pub sms_method: Entity<InputState>,
    pub sms_headers: Entity<TextareaState>,
    pub sms_body: Entity<InputState>,
    pub sms_phone: Entity<InputState>,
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
            preset: None,
            security: "starttls".into(),
            host: line("smtp.example.com", window, cx),
            port: line("587", window, cx),
            user: line("name@your-domain.com", window, cx),
            pass: secret("Password", window, cx),
            from: line("Cleis <name@your-domain.com>", window, cx),
            sms_url: line("https://sms.example-gateway.com/send?to={to}", window, cx),
            sms_method: line("POST", window, cx),
            sms_headers: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(2, 6)
                    .placeholder("Authorization: Bearer …\nContent-Type: application/json")
            }),
            sms_body: line("{\"to\":\"{to}\",\"text\":\"{text}\"}", window, cx),
            sms_phone: line("+33 6 99 00 00 00", window, cx),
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
        if let Some(m) = &v.smtp {
            set(&self.host, &m.host, window, cx);
            set(&self.port, &m.port.to_string(), window, cx);
            set(&self.user, &m.username, window, cx);
            set(&self.from, &m.from, window, cx);
            set(&self.pass, "", window, cx);
            self.security = m.security.clone();
            self.preset = Some(
                PRESETS
                    .iter()
                    .position(|p| {
                        p.1 == m.host
                            || (p.1.starts_with("pro")
                                && m.host.ends_with(".mail.ovh.net")
                                && m.host.starts_with("pro"))
                    })
                    .unwrap_or(PRESETS.len() - 1),
            );
        }
        if let Some(m) = &v.sms {
            set(&self.sms_url, &m.url, window, cx);
            set(&self.sms_method, &m.method, window, cx);
            let h = m.headers.join("\n");
            self.sms_headers
                .update(cx, |i, cx| i.set_value(h, window, cx));
            set(&self.sms_body, &m.body, window, cx);
        }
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
                "smtp" => {
                    let pass = text(&ui.pass, cx);
                    req.smtp = Some(SmtpSetting {
                        host: text(&ui.host, cx),
                        port: text(&ui.port, cx).parse().unwrap_or(0),
                        security: ui.security.clone(),
                        username: text(&ui.user, cx),
                        password: (!pass.is_empty()).then_some(pass),
                        from: text(&ui.from, cx),
                    });
                }
                "sms" => {
                    req.sms = Some(SmsSetting {
                        url: text(&ui.sms_url, cx),
                        method: text(&ui.sms_method, cx),
                        headers: ui
                            .sms_headers
                            .read(cx)
                            .value()
                            .lines()
                            .map(|l| l.trim().to_owned())
                            .filter(|l| !l.is_empty())
                            .collect(),
                        body: ui.sms_body.read(cx).value().to_string(),
                    });
                }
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

    /// A test e-mail to my address, or an SMS to the number typed.
    pub fn test_sending(&mut self, section: &'static str, cx: &mut Context<Self>) {
        let Some(ui) = org_mut(self).and_then(|o| o.ui.sending.as_mut()) else {
            return;
        };
        let req = TestSending {
            method: if section == "smtp" {
                Method::Email
            } else {
                Method::Sms
            },
            to: text(&ui.sms_phone, cx),
        };
        let _ = ui;
        if self.demo {
            self.toast(tr("Not in the demo"), cx);
            return;
        }
        if let Some(ui) = org_mut(self).and_then(|o| o.ui.sending.as_mut()) {
            ui.busy = Some(section);
        }
        self.org_request::<_, bool>(
            "/v1/sending/test",
            req,
            move |app, r, cx| {
                if let Some(ui) = org_mut(app).and_then(|o| o.ui.sending.as_mut()) {
                    ui.busy = None;
                    if r.is_ok() {
                        ui.tested.retain(|t| t.0 != section);
                        ui.tested.push((section, cleis_core::now()));
                        app.toast(tr("Test sent"), cx);
                    }
                }
            },
            cx,
        );
    }

    fn pick_preset(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ui) = org_mut(self).and_then(|o| o.ui.sending.as_mut()) else {
            return;
        };
        ui.preset = Some(i);
        let (_, host, port, sec) = PRESETS[i];
        // "Custom" leaves the boxes as they are, to be filled.
        if i + 1 < PRESETS.len() {
            ui.host
                .update(cx, |b, cx| b.set_value(host.to_owned(), window, cx));
            ui.port
                .update(cx, |b, cx| b.set_value(port.to_string(), window, cx));
            ui.security = sec.into();
        }
        cx.notify();
    }
}

fn demo_sending() -> Sending {
    Sending {
        smtp: Some(SmtpSetting {
            host: "smtp.mail.ovh.net".into(),
            port: 465,
            security: "tls".into(),
            username: "cleis@example-studio.com".into(),
            password: Some(String::new()),
            from: "Cleis · Example Studio <cleis@example-studio.com>".into(),
        }),
        sms: None,
        oidc: vec![],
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

fn actions(
    id: &'static str,
    t: &Tokens,
    set: bool,
    busy: bool,
    test_label: String,
    cx: &mut Context<CleisApp>,
) -> Div {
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
        .when(!test_label.is_empty(), |d| {
            d.child(
                button(
                    gpui_kit::SharedString::from(format!("{id}-test")),
                    t,
                    BtnKind::Default,
                    !set || busy,
                )
                .child(icon(
                    if id == "smtp" { "mail" } else { "phone" },
                    14.,
                    t.text,
                ))
                .child(test_label)
                .when(set && !busy, |b| {
                    b.on_click(cx.listener(move |this, _, _, cx| this.test_sending(id, cx)))
                })
                .test_support(),
            )
        })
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

/// The cards: E-mail, SMS, Sign-in with Google / Microsoft.
pub fn cards(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Vec<gpui_kit::AnyElement> {
    let Some(o) = s.org.as_ref() else {
        return vec![];
    };
    let Some(ui) = o.ui.sending.as_ref() else {
        return vec![];
    };
    let view = ui.view.clone().unwrap_or_default();
    let busy = |sec: &str| ui.busy == Some(sec);
    let tested = |sec: &str| ui.tested.iter().find(|x| x.0 == sec).map(|x| x.1);
    let me_mail = o.me().map(|m| m.email.clone()).unwrap_or_default();
    let mut out = vec![];

    // ----- E-mail (57a, 57b)
    let options: Vec<(String, bool)> = PRESETS
        .iter()
        .enumerate()
        .map(|(i, p)| (p.0.to_owned(), ui.preset == Some(i)))
        .collect();
    let options = if ui.preset.is_none() {
        let mut v = options;
        v.insert(0, (tr("Choose…").to_owned(), true));
        v
    } else {
        options
    };
    let shift = usize::from(ui.preset.is_none());
    let pick: Pick = Rc::new(move |app, i, cx| {
        if i < shift {
            return;
        }
        let i = i - shift;
        // A box needs the window: chosen now, filled at the next drawing.
        if let Some(ui) = org_mut(app).and_then(|o| o.ui.sending.as_mut()) {
            ui.preset = Some(i);
        }
        app.pending_preset = Some(i);
        cx.notify();
    });
    let menu = o.ui.menu;
    let tls = ui.security == "tls";
    // The track hugs its two options (never stretched to a width: its background would run on).
    let secured = div()
        .id("smtp-security")
        .flex()
        .child(segmented(
            "smtp-sec",
            t,
            &["SSL/TLS", "STARTTLS"],
            usize::from(!tls),
        ))
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(ui) = org_mut(this).and_then(|o| o.ui.sending.as_mut()) {
                ui.security = if ui.security == "tls" {
                    "starttls".into()
                } else {
                    "tls".into()
                };
            }
            cx.notify();
        }))
        .test_support();
    let smtp_set = view.smtp.is_some();
    let kept = view.smtp.as_ref().is_some_and(|m| m.password.is_some());
    let pro_hint = ui.preset == Some(1);
    out.push(
        section(t)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(titled(
                        t,
                        tr("E-mail"),
                        Some("Invitations and sign-in codes are sent from this account"),
                    ))
                    .child(div().flex_1())
                    .child(status(t, smtp_set, tested("smtp"), "Not set up · codes shown in Cleis")),
            )
            .when_some(ui.error.clone(), |d, e| {
                d.child(
                    div()
                        .text_size(TEXT_SM)
                        .text_color(t.danger_text)
                        .child(crate::i18n::tr_dynamic(&e)),
                )
            })
            .child(line(
                t,
                "Provider",
                None,
                super::org::select(
                    "smtp-provider",
                    t,
                    360.,
                    menu == Some(OrgMenu::Policy("smtp-provider")),
                    OrgMenu::Policy("smtp-provider"),
                    options,
                    pick,
                    cx,
                ),
            ))
            .child(line(
                t,
                "Server",
                if pro_hint {
                    Some("Email Pro: replace 1 by your server's number (OVHcloud Control Panel › Email Pro › General information)")
                } else {
                    None
                },
                boxed(&ui.host, "smtp-host", 360.),
            ))
            .child(
                row(t, false)
                    .child(div().flex_1().child(tr("Port")))
                    .child(boxed(&ui.port, "smtp-port", 90.))
                    .child(secured),
            )
            .child(line(t, "Account", None, boxed(&ui.user, "smtp-user", 360.)))
            .child(line(
                t,
                "Password",
                if kept {
                    Some("Kept on the server: leave empty to keep it")
                } else {
                    None
                },
                boxed(&ui.pass, "smtp-pass", 360.),
            ))
            .child(line(
                t,
                "Sent from",
                Some("Name and address members see, e.g. Cleis <cleis@your-domain.com>"),
                boxed(&ui.from, "smtp-from", 360.),
            ))
            .child(actions(
                "smtp",
                t,
                smtp_set,
                busy("smtp"),
                if me_mail.contains('@') {
                    crate::trf!("Send a test to {}", mask(&me_mail))
                } else {
                    tr("Send a test").to_owned()
                },
                cx,
            ))
            .into_any_element(),
    );

    // ----- SMS
    let sms_set = view.sms.is_some();
    out.push(
        section(t)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(titled(
                        t,
                        tr("SMS"),
                        Some("Any SMS gateway reached by HTTPS: {to}, {code} and {text} are replaced in the address and the body"),
                    ))
                    .child(div().flex_1())
                    .child(status(t, sms_set, tested("sms"), "Not set up")),
            )
            .child(line(t, "Gateway address", None, boxed(&ui.sms_url, "sms-url", 360.)))
            .child(line(t, "Method", None, boxed(&ui.sms_method, "sms-method", 90.)))
            .child(line(
                t,
                "Headers",
                Some("One per line, Name: value; values kept on the server show as ••••"),
                div()
                    .w(px(360.))
                    .child(Textarea::new(&ui.sms_headers)),
            ))
            .child(line(t, "Body", None, boxed(&ui.sms_body, "sms-body", 360.)))
            .child(line(
                t,
                "Test number",
                None,
                boxed(&ui.sms_phone, "sms-phone", 360.),
            ))
            .child(actions(
                "sms",
                t,
                sms_set,
                busy("sms"),
                tr("Send a test SMS").to_owned(),
                cx,
            ))
            .into_any_element(),
    );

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
            .child(actions("google", t, has("google"), busy("google"), String::new(), cx))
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
                String::new(),
                cx,
            ))
            .into_any_element(),
    );
    out
}

/// `lea@example-studio.com` → `l•••@example-studio.com`.
fn mask(email: &str) -> String {
    match email.split_once('@') {
        Some((u, d)) => format!("{}•••@{d}", u.chars().next().unwrap_or('•')),
        None => email.to_owned(),
    }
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

impl CleisApp {
    /// A provider chosen in the menu fills the boxes at the next drawing (with the window).
    pub fn apply_pending_preset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.pending_preset.take() {
            self.pick_preset(i, window, cx);
        }
    }
}
