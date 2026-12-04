//! Settings › Server › Sign-in with a work account (mockup 57, D-187): the identity
//! providers the organization's server accepts for the second sign-in step, set from Cleis by
//! whoever holds the Rules right (a Super Admin). The server writes them in its
//! `cleis-server.toml` and applies them at once; secrets are never read back. E-mail was retired
//! on 03/12/2026 (D-195); SMS has no card since the same day (`[sms]` still works).

use super::org::{OrgMenu, org_mut};
use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_core::org::*;
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, SharedString, Window, div, px};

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
    /// The provider whose fields are shown in the dialog (mockup 59a3).
    pub dialog: Option<&'static str>,
    /// Mockup 60a: the server's version, an update asked (its version, its state, what went
    /// wrong), the confirmation shown.
    pub server_version: Option<String>,
    pub updating: Option<(String, String, Option<String>)>,
    pub confirm_update: bool,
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
            dialog: None,
            server_version: None,
            updating: None,
            confirm_update: false,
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

thread_local! {
    /// `--menu signin-dialog` (captures): the dialog shown once the demo settings are read.
    pub static DEMO_DIALOG: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
    /// `--menu server-update` (captures): the confirmation shown.
    pub static DEMO_UPDATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
                ui.dialog = DEMO_DIALOG.with(|d| d.take());
                // Mockup 60a: a server one version behind.
                ui.server_version = Some("0.3.6".into());
                ui.confirm_update = DEMO_UPDATE.with(|d| d.take());
                let v = demo_sending();
                ui.fill = Some(v.clone());
                ui.view = Some(v);
            }
            return;
        }
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        if let Some(mut c2) = self.org_conn() {
            let hello = cx.background_spawn(async move { c2.get::<Hello>("/v1/hello").ok() });
            cx.spawn(async move |this, cx| {
                let h = hello.await;
                this.update(cx, |app, cx| {
                    if let (Some(h), Some(ui)) =
                        (h, org_mut(app).and_then(|o| o.ui.sending.as_mut()))
                    {
                        ui.server_version = Some(h.version);
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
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
                        ui.dialog = None;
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

/// The card: Sign-in with Google / Microsoft.
pub fn cards(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Vec<gpui_kit::AnyElement> {
    let Some(o) = s.org.as_ref() else {
        return vec![];
    };
    let Some(ui) = o.ui.sending.as_ref() else {
        return vec![];
    };
    let view = ui.view.clone().unwrap_or_default();
    let mut out = vec![];
    // E-mail: retired on 03/12/2026 (D-195). SMS (D-187): no card since the same day (user's
    // request); `[sms]` of cleis-server.toml still works.
    // ----- Sign-in with Google, Microsoft (mockup 59a): one line per provider set up, Add ▾,
    // the fields in a dialog.
    let has = |n: &str| view.oidc.iter().any(|p| p.name == n);
    let open = o.ui.menu == Some(OrgMenu::Policy("signin-add"));
    let mut menu = menu_box(t).w(px(190.));
    for (name, label, ico) in [
        ("microsoft", "Microsoft", "window"),
        ("google", "Google", "globe"),
    ] {
        let set = has(name);
        menu = menu.child(
            menu_item(
                SharedString::from(format!("signin-add-{name}")),
                t,
                Some(ico),
                label.to_owned(),
                false,
            )
            .when(set, |d| {
                d.child(div().flex_1()).child(
                    div()
                        .text_size(TEXT_XS)
                        .text_color(t.text_faint)
                        .child(tr("Set up")),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(o) = org_mut(this) {
                    o.ui.menu = None;
                    if let Some(ui) = o.ui.sending.as_mut() {
                        ui.dialog = Some(name);
                    }
                }
                cx.notify();
            }))
            .test_support(),
        );
    }
    let add = div()
        .relative()
        .child(
            button("signin-add", t, BtnKind::Default, true)
                .child(icon("plus", 13., t.text_muted))
                .child(tr("Add"))
                .child(icon("chevron", 12., t.text_muted))
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if this.just_closed("org:signin-add") {
                        return;
                    }
                    if let Some(o) = org_mut(this) {
                        o.ui.menu = Some(OrgMenu::Policy("signin-add"));
                    }
                    cx.notify();
                }))
                .test_support(),
        )
        .when(open, |d| {
            d.child(crate::ui::popup_below(
                crate::ui::drop_in(menu.id("signin-add-menu").occlude()),
                CONTROL_SM,
            ))
        });
    let mut card = section(t).child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(titled(
                t,
                tr("Sign-in with a work account"),
                Some("A second sign-in step through the member's Google or Microsoft account. Redirect address to register with the provider: http://127.0.0.1 (desktop app)"),
            ))
            .child(div().flex_1())
            .child(add),
    );
    if view.oidc.is_empty() {
        card = card.child(
            div()
                .text_size(TEXT_SM)
                .text_color(t.text_muted)
                .child(tr("Not set up")),
        );
    }
    for p in &view.oidc {
        let name: &'static str = if p.name == "google" {
            "google"
        } else {
            "microsoft"
        };
        let (label, ico) = if name == "google" {
            ("Google", "globe")
        } else {
            ("Microsoft", "window")
        };
        let domains = if p.domains.is_empty() {
            tr("Any address").to_owned()
        } else {
            p.domains.join(", ")
        };
        card = card.child(
            row(t, false)
                .id(SharedString::from(format!("signin-row-{name}")))
                .cursor_pointer()
                .child(icon(ico, 16., t.text_muted))
                .child(div().w(px(110.)).font_weight(W_MEDIUM).child(label))
                .child(status(t, true, None, "Not set up"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(t.text_muted)
                        .child(domains),
                )
                .child(icon("more", 16., t.text_muted))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(ui) = org_mut(this).and_then(|o| o.ui.sending.as_mut()) {
                        ui.dialog = Some(name);
                    }
                    cx.notify();
                }))
                .test_support(),
        );
    }
    out.push(card.into_any_element());
    out
}

/// The provider's fields in a dialog (mockup 59a3): Turn off when set up, Cancel, Save.
pub fn dialog(o: &crate::org::OrgSession, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let ui = o.ui.sending.as_ref()?;
    let which = ui.dialog?;
    let view = ui.view.clone().unwrap_or_default();
    let set = view.oidc.iter().any(|p| p.name == which);
    let busy = ui.busy == Some(which);
    let google = which == "google";
    let g_kept = view
        .oidc
        .iter()
        .any(|p| p.name == "google" && p.client_secret.is_some());
    let field =
        |label: &'static str, info: &'static str, input: &Entity<InputState>, id: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(tr(label))
                        .child(hint(&format!("snd-{id}-info"), t, info)),
                )
                .child(Input::new(input).id(id))
        };
    let mut body = dialog_box(t).w(px(500.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon(if google { "globe" } else { "window" }, 16., t.text))
            .child(
                div()
                    .text_size(TEXT_LG)
                    .font_weight(W_MEDIUM)
                    .child(if google {
                        tr("Google sign-in")
                    } else {
                        tr("Microsoft sign-in")
                    }),
            ),
    );
    body = if google {
        body.child(field(
            "Client id",
            "Google Cloud › APIs & Services › Credentials › OAuth client ID of type Desktop app",
            &ui.g_id,
            "g-id",
        ))
        .child(field(
            "Client secret",
            if g_kept {
                "Kept on the server: leave empty to keep it"
            } else {
                "Shown with the client id; a desktop client's secret is handed to the apps"
            },
            &ui.g_secret,
            "g-secret",
        ))
        .child(field(
            "Domains",
            "Only these e-mail domains, separated by commas; empty: any member's address",
            &ui.g_domains,
            "g-domains",
        ))
    } else {
        body.child(field(
            "Tenant",
            "Microsoft Entra › the registration's Overview › Directory (tenant) ID; {tenantid} accepts any account the registration allows",
            &ui.m_tenant,
            "m-tenant",
        ))
        .child(field(
            "Client id",
            "Microsoft Entra › App registrations › Application (client) ID; platform Mobile and desktop applications, redirect http://127.0.0.1",
            &ui.m_id,
            "m-id",
        ))
        .child(field(
            "Domains",
            "Only these e-mail domains, separated by commas; empty: any member's address",
            &ui.m_domains,
            "m-domains",
        ))
    };
    body = body.child(
        div()
            .pt(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .when(set, |d| {
                d.child(
                    button(
                        SharedString::from(format!("{which}-off")),
                        t,
                        BtnKind::DangerGhost,
                        false,
                    )
                    .child(tr("Turn off"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save_sending(which, true, cx);
                        if let Some(ui) = org_mut(this).and_then(|o| o.ui.sending.as_mut()) {
                            ui.dialog = None;
                        }
                    }))
                    .test_support(),
                )
            })
            .child(div().flex_1())
            .child(
                button("signin-cancel", t, BtnKind::Default, false)
                    .child(tr("Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(ui) = org_mut(this).and_then(|o| o.ui.sending.as_mut()) {
                            ui.dialog = None;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(
                button(
                    SharedString::from(format!("{which}-save")),
                    t,
                    BtnKind::Primary,
                    busy,
                )
                .child(if busy { tr("Saving…") } else { tr("Save") })
                .when(!busy, |b| {
                    b.on_click(
                        cx.listener(move |this, _, _, cx| this.save_sending(which, false, cx)),
                    )
                })
                .test_support(),
            ),
    );
    Some(body)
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

/// The newest version known: this app's, or a newer one GitHub has (the app's own check).
pub fn latest_known(app_update: Option<&str>) -> String {
    let mine = crate::update::current().to_owned();
    match app_update {
        Some(v) if crate::update::newer(v, &mine) => v.to_owned(),
        _ => mine,
    }
}

/// Mockup 60a: the server's version, and Update when a newer one is known (a Super Admin).
pub fn version_row(
    o: &crate::org::OrgSession,
    latest: &str,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Option<Div> {
    let ui = o.ui.sending.as_ref()?;
    let v = ui.server_version.clone()?;
    let admin = o.can(Perm::Admins) && !o.m.in_folder();
    let newer = admin && crate::update::newer(latest, &v);
    let mut r = row(t, false)
        .child(div().flex_1().min_w_0().child(tr("Version")))
        .child(
            div()
                .font_family(FONT_MONO)
                .text_color(t.text_muted)
                .child(v.clone()),
        );
    match &ui.updating {
        Some((to, state, None)) => {
            let _ = state;
            r = r.child(
                div()
                    .id("server-updating")
                    .child(chip(
                        t,
                        Tone::Auto,
                        crate::trf!("Updating to {}…", to),
                        false,
                    ))
                    .test_support(),
            );
        }
        Some((_, _, Some(e))) => {
            r = r.child(
                div()
                    .id("server-update-failed")
                    .child(chip(t, Tone::Danger, tr("Not updated"), false))
                    .tooltip(tip(e.clone()))
                    .test_support(),
            );
        }
        None => {}
    }
    if newer {
        let busy = ui.updating.as_ref().is_some_and(|u| u.2.is_none());
        if !busy {
            r = r.child(chip(
                t,
                Tone::Set,
                crate::trf!("{} available", latest),
                false,
            ));
        }
        r = r.child(
            button("server-update", t, BtnKind::Default, busy)
                .child(icon("download", 13., t.text_muted))
                .child(tr("Update"))
                .when(!busy, |b| {
                    b.on_click(cx.listener(|this, _, _, cx| {
                        if let Some(ui) = org_mut(this).and_then(|o| o.ui.sending.as_mut()) {
                            ui.confirm_update = true;
                        }
                        cx.notify();
                    }))
                })
                .test_support(),
        );
    }
    Some(r)
}

/// Update the server to … ? (mockup 60a2)
pub fn update_dialog(
    o: &crate::org::OrgSession,
    latest: &str,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Option<Div> {
    let ui = o.ui.sending.as_ref()?;
    if !ui.confirm_update {
        return None;
    }
    let to = latest.to_owned();
    Some(
        dialog_box(t)
            .w(px(500.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon("download", 16., t.text))
                    .child(
                        div()
                            .text_size(TEXT_LG)
                            .font_weight(W_MEDIUM)
                            .child(crate::trf!("Update the server to {}?", latest)),
                    ),
            )
            .child(div().text_color(t.text_muted).child(tr(
                "The server downloads it from GitHub, checks it against SHA256SUMS, replaces itself and restarts. Members are offline for a few seconds.",
            )))
            .child(
                div()
                    .pt(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .text_size(TEXT_SM)
                            .text_color(t.text_faint)
                            .child(format!("{} · {}", o.m.name, o.m.address)),
                    )
                    .child(
                        button("server-update-cancel", t, BtnKind::Default, false)
                            .child(tr("Cancel"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(ui) = org_mut(this).and_then(|o| o.ui.sending.as_mut()) {
                                    ui.confirm_update = false;
                                }
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(
                        button("server-update-go", t, BtnKind::Primary, false)
                            .child(tr("Update"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.update_server(to.clone(), cx)
                            }))
                            .test_support(),
                    ),
            ),
    )
}

impl CleisApp {
    /// Asks the server to update itself, then follows it until it answers with the version.
    pub fn update_server(&mut self, to: String, cx: &mut Context<Self>) {
        if let Some(ui) = org_mut(self).and_then(|o| o.ui.sending.as_mut()) {
            ui.confirm_update = false;
            ui.updating = Some((to.clone(), "downloading".into(), None));
        }
        cx.notify();
        if self.demo {
            return;
        }
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        let target = to.clone();
        let task = cx.background_spawn(async move {
            #[derive(serde::Serialize)]
            struct Ask {
                version: String,
            }
            #[derive(serde::Deserialize)]
            struct St {
                state: String,
                #[serde(default)]
                error: Option<String>,
            }
            let st: St = conn
                .call(
                    "/v1/server-update",
                    &Ask {
                        version: target.clone(),
                    },
                )
                .map_err(|e| e.to_string())?;
            if st.state == "failed" {
                return Err(st.error.unwrap_or_default());
            }
            // Followed for at most five minutes.
            for _ in 0..150 {
                std::thread::sleep(std::time::Duration::from_secs(2));
                if let Ok(st) = conn.get::<St>("/v1/server-update")
                    && st.state == "failed"
                {
                    return Err(st.error.unwrap_or_default());
                }
                if let Ok(h) = conn.get::<Hello>("/v1/hello")
                    && h.version.trim_start_matches('v') == target.trim_start_matches('v')
                {
                    return Ok(h.version);
                }
            }
            Err(tr("The server did not come back with the new version").to_owned())
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                if let Some(ui) = org_mut(app).and_then(|o| o.ui.sending.as_mut()) {
                    match &r {
                        Ok(v) => {
                            ui.server_version = Some(v.clone());
                            ui.updating = None;
                        }
                        Err(e) => {
                            ui.updating = Some((to.clone(), "failed".into(), Some(e.clone())))
                        }
                    }
                }
                app.toast(
                    match r {
                        Ok(v) => crate::trf!("Server updated to {}", v),
                        Err(e) => crate::trf!("Server not updated: {}", e),
                    },
                    cx,
                );
            })
            .ok();
        })
        .detach();
    }
}
