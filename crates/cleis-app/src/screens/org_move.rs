//! Moving an organization to another place (0.3.3, mockup 54, D-181): to another Cleis server
//! or to a shared folder, from Settings › Server. Three steps (charter § 6, steps of a wizard):
//! where to, the copy (everything, sealed as it is, then checked), the switch (members follow at
//! their next sync; the old place stays read-only until they all have, or until a date).
//!
//! Mockup state: drawn from [`MoveState`]; the demo menus `move-where`, `move-copy`,
//! `move-switch` and `move-notice` fill it for the captures.

use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::org::initials;
use crate::theme::*;
use crate::ui::*;
use cleis_core::MemberId;
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, div, px};
use std::collections::BTreeSet;

/// Where a move stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveStep {
    Where,
    Copy,
    Switch,
}

/// The copy, as it goes (counted on the old place, checked on the new one).
#[derive(Clone, Debug, Default)]
pub struct CopyProgress {
    pub spaces: u32,
    pub members: u32,
    pub items: (u32, u32),
    pub bytes: (u64, u64),
    pub log: u32,
    pub done: bool,
}

/// A move of the organization, from Settings › Server (Super Admin).
#[derive(Clone, Debug)]
pub struct MoveState {
    pub step: MoveStep,
    /// Where it goes, in words ("NAS · 192.168.1.20"), once chosen.
    pub to: Option<String>,
    pub copy: Option<CopyProgress>,
    /// Members whose app has switched to the new place.
    pub moved: BTreeSet<MemberId>,
    /// The day (days since 1970) the old place stops answering, read-only until then.
    pub keep_until: i64,
    /// D-181 coded (02/12/2026): the new place's address once copied, what runs now, the last
    /// error, and whether the members were sent there.
    pub address: Option<String>,
    pub busy: Option<&'static str>,
    pub error: Option<String>,
    pub switched: bool,
    /// When this app sent the members there (seconds since 1970): a member who signed in to
    /// the new place since has switched (17/12/2026: the others stayed « Waiting »).
    pub switched_at: Option<i64>,
    /// Moved to this computer: the server's folder, remembered as hosted here once the members
    /// switch, and made to start with the system (02/12/2026).
    pub here_dir: Option<std::path::PathBuf>,
}

impl MoveState {
    pub fn new() -> Self {
        Self {
            step: MoveStep::Where,
            to: None,
            copy: None,
            moved: BTreeSet::new(),
            keep_until: crate::screens::agenda::today() + 30,
            address: None,
            busy: None,
            error: None,
            switched: false,
            switched_at: None,
            here_dir: None,
        }
    }
}

impl Default for MoveState {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a member's app has switched to the new place: this app, or a member signed in to
/// it since the switch (the member list is read from the new place; a sign-in kept in its copy
/// is older). Two minutes of slack for the clocks of the two machines.
pub(crate) fn has_moved(m: &MoveState, mv: &cleis_core::org::MemberView) -> bool {
    m.moved.contains(&mv.id) || signed_in_since(m.switched_at, mv)
}

fn signed_in_since(at: Option<i64>, mv: &cleis_core::org::MemberView) -> bool {
    at.zip(mv.last_sign_in)
        .is_some_and(|(at, seen)| seen >= at - 120)
}

/// Mockup 90: a move, kept in the vault of the Super Admin who switched the members (setting
/// `org_move:<organization key>`): its card stays in Settings › Server until `until`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MoveRecord {
    /// The new place's address.
    pub to: String,
    /// When the members were sent there (seconds since 1970).
    pub at: i64,
    /// The old place's last day (days since 1970).
    pub until: i64,
}

const RECORD: &str = "org_move:";

/// The moves kept in this vault.
pub fn load_records(vault: &cleis_store::Vault) -> std::collections::BTreeMap<String, MoveRecord> {
    vault
        .setting_names(RECORD)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|k| {
            let r = vault.org_setting::<MoveRecord>(&k).ok().flatten()?;
            Some((k[RECORD.len()..].to_string(), r))
        })
        .collect()
}

/// The move of this organization still under way (its card shown, Move… off): kept in this
/// vault by the switch, or (Seamline 0.5.6, D-300) by the new place, for every Admin on any computer. A
/// move made before Seamline 0.5.6 has no last day (`until` 0): it stays until everyone has followed.
pub fn under_way(s: &Session, key: &str) -> Option<MoveRecord> {
    let today = crate::screens::agenda::today();
    if let Some(r) = s.org_moves.get(key).filter(|r| today <= r.until) {
        return Some(r.clone());
    }
    let o = s.org.as_ref().filter(|o| o.m.key() == key)?;
    let st = o.state.as_ref()?;
    let others = || {
        st.members
            .iter()
            .filter(|mv| !mv.revoked && mv.id != o.m.member)
    };
    let r = match (&st.moved_in, st.here_since) {
        (Some(m), _) => MoveRecord {
            to: o.m.address.clone(),
            at: m.at,
            until: m.until,
        },
        // A move made before Seamline 0.5.6: nothing kept it, but members who last signed in before
        // this place held the organization signed in elsewhere: it came from another place.
        (None, Some(h)) if others().any(|mv| mv.last_sign_in.is_some_and(|t| t < h - 120)) => {
            MoveRecord {
                to: o.m.address.clone(),
                at: h,
                until: 0,
            }
        }
        _ => return None,
    };
    if r.until > 0 {
        return (today <= r.until).then_some(r);
    }
    // No last day: shown while someone has not followed.
    others()
        .any(|mv| !signed_in_since(Some(r.at), mv))
        .then_some(r)
}

/// Settings › Server › Move: the entry, for the Super Admin.
/// The move is a mockup (D-181, D-183): shown in the demo only, never in a real vault, until
/// the copy and the signed message are written.
static MOCKUP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--demo`: the mockup of the move can be shown.
pub fn show_mockup(on: bool) {
    MOCKUP.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the demo shows the mockup's states (the captures).
pub fn shown() -> bool {
    MOCKUP.load(std::sync::atomic::Ordering::Relaxed)
}

/// The steps of a move's copy, as its log panel shows them.
const MOVE_STEPS: &[&str] = &[
    "Copying the server's file",
    "Looking at the machine",
    "Getting Seamline Server",
    "Sending Seamline Server",
    "Creating the organization",
    "Starting the server",
    "Checking the copy",
];

enum MoveEvent {
    Step(&'static str),
    Line(String),
    Copied(Result<(String, u64, Option<std::path::PathBuf>), String>),
}

/// The server's file while it is carried to its new place: erased whatever happens.
struct Passing(std::path::PathBuf);

impl Drop for Passing {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl CleisApp {
    fn moving(&mut self) -> Option<&mut MoveState> {
        crate::screens::org::org_mut(self).and_then(|o| o.ui.moving.as_mut())
    }

    /// Where to › Continue: a Cleis server (This computer, a NAS, a Linux machine).
    pub fn move_continue(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let place = s.join.place;
        let to = match place {
            crate::screens::org::OrgPlace::Here => Some(tr("This computer").to_owned()),
            crate::screens::org::OrgPlace::Nas | crate::screens::org::OrgPlace::Linux => s
                .join
                .nas
                .as_ref()
                .map(|n| n.address.read(cx).value().trim().to_owned())
                .filter(|a| !a.is_empty())
                // Mockup 60b: one SSH choice, whatever the machine runs.
                .map(|a| crate::trf!("SSH · {}", a)),
            _ => None,
        };
        let err = match (place, &to) {
            (crate::screens::org::OrgPlace::Folder, _) => Some(tr(
                "From a server to a shared folder: not yet; choose a Cleis server",
            )),
            (_, None) => Some(tr("Choose where it goes")),
            _ => None,
        };
        if let Some(m) = self.moving() {
            m.error = err.map(str::to_owned);
            if m.error.is_none() {
                m.to = to;
                m.step = MoveStep::Copy;
            }
        }
        cx.notify();
    }

    /// Copy: the server's file, as it is (everything sealed), set up on the new place, which
    /// must then answer with the same key.
    pub fn move_copy(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            self.toast(tr("Not in the demo"), cx);
            return;
        }
        let Some(s) = self.session() else { return };
        let place = s.join.place;
        // Mockup 61c: the data folder chosen on the machine.
        let data = s.join.nas.as_ref().and_then(|n| n.data.clone());
        let nas = s.join.nas.as_ref().map(|n| {
            let v = |e: &gpui_kit::Entity<gpui_kit::component::input::InputState>| {
                e.read(cx).value().trim().to_owned()
            };
            crate::nas::Nas {
                host: v(&n.address),
                port: v(&n.port).parse::<u16>().unwrap_or(22),
                user: v(&n.user),
                secret: crate::remote::Secret {
                    token: n.password.read(cx).value().to_string(),
                    ..Default::default()
                },
            }
        });
        let Some(o) = s.org.as_ref() else { return };
        let (name, trust) = (o.m.name.clone(), o.m.trust());
        let counts = o
            .state
            .as_ref()
            .map(|st| (st.spaces.len() as u32, st.members.len() as u32))
            .unwrap_or_default();
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        conn.client.timeout = std::time::Duration::from_secs(120);
        // 17/12/2026: every step and line in the log panel, to copy when it fails.
        let to_where = match (place, nas.as_ref()) {
            (crate::screens::org::OrgPlace::Here, _) => tr("this computer").to_owned(),
            (_, Some(n)) => format!("{}@{}", n.user, n.host),
            _ => String::new(),
        };
        if let Some(s) = self.session() {
            let mut job = crate::screens::job::Job::new(
                crate::trf!("Moving {} to {}", name, to_where),
                MOVE_STEPS,
            );
            job.step("Copying the server's file");
            s.job = Some(job);
        }
        if let Some(m) = self.moving() {
            m.error = None;
            m.busy = Some("Copying the server's file");
            m.copy = Some(CopyProgress {
                spaces: counts.0,
                members: counts.1,
                ..Default::default()
            });
        }
        let (tx, rx) = async_channel::unbounded::<MoveEvent>();
        let copy = Passing(
            crate::folders::local_dir()
                .unwrap_or_else(std::env::temp_dir)
                .join("server.db.copy"),
        );
        cx.background_spawn(async move {
            let step = |s: &'static str| {
                let _ = tx.send_blocking(MoveEvent::Step(s));
            };
            let line = |l: String| {
                let _ = tx.send_blocking(MoveEvent::Line(l));
            };
            let run = || -> Result<(String, u64, Option<std::path::PathBuf>), String> {
                if let Some(d) = copy.0.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                let size = conn.download("/v1/backup", &copy.0)?;
                line(format!(
                    "server file read: {:.1} MB",
                    size as f64 / 1_048_576.
                ));
                let mut here = None;
                let address = match place {
                    crate::screens::org::OrgPlace::Here => {
                        let exe = crate::host::server_exe()
                            .ok_or("seamline-server is not beside Cleis")?;
                        let dir = crate::host::default_dir();
                        if dir.join("server.db").exists() {
                            return Err(crate::trf!(
                                "A server already exists in {}",
                                dir.display()
                            ));
                        }
                        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                        let port = crate::host::free_port();
                        seamline_server::config::Config::write_default(
                            &dir,
                            &[format!("0.0.0.0:{port}"), format!("[::]:{port}")],
                        )
                        .map_err(|e| e.to_string())?;
                        let file = dir.join("server.db.copy");
                        std::fs::copy(&copy.0, &file).map_err(|e| e.to_string())?;
                        step("Setting it up here");
                        let out = std::process::Command::new(&exe)
                            .args(["restore", "--data"])
                            .arg(&dir)
                            .arg(&file)
                            .output()
                            .map_err(|e| e.to_string())?;
                        let _ = std::fs::remove_file(&file);
                        line(format!(
                            "{} restore --data {}",
                            exe.display(),
                            dir.display()
                        ));
                        for l in String::from_utf8_lossy(&out.stdout)
                            .lines()
                            .chain(String::from_utf8_lossy(&out.stderr).lines())
                        {
                            line(l.to_owned());
                        }
                        if !out.status.success() {
                            return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
                        }
                        step("Starting the server");
                        crate::host::ensure_running(&exe, &dir, port)?;
                        here = Some(dir.clone());
                        crate::host::addresses(port)
                            .into_iter()
                            .next()
                            .unwrap_or_else(|| format!("127.0.0.1:{port}"))
                    }
                    _ => {
                        let nas = nas.ok_or("Enter the address and its administrator")?;
                        step("Looking at the machine");
                        let found = crate::nas::probe(&nas)?;
                        step("Getting Seamline Server");
                        let file = found.package(seamline_server::VERSION);
                        let bytes = crate::nas::package_bytes(&file)?;
                        line(format!(
                            "{file}, Seamline {} ({:.1} MB)",
                            seamline_server::VERSION,
                            bytes.len() as f64 / 1_048_576.
                        ));
                        crate::nas::install(
                            &nas,
                            &found,
                            &name,
                            &bytes,
                            Some(&copy.0),
                            data.as_deref(),
                            step,
                            line,
                        )?;
                        step("Starting the server");
                        let up = (0..30).any(|_| {
                            if crate::nas::answers(&nas.host) {
                                return true;
                            }
                            std::thread::sleep(std::time::Duration::from_secs(1));
                            false
                        });
                        if !up {
                            return Err(crate::trf!(
                                "The server does not answer on {}:{}",
                                nas.host,
                                crate::nas::PORT
                            ));
                        }
                        format!("{}:{}", nas.host, crate::nas::PORT)
                    }
                };
                // Checked: the new place answers with the same key (the members' pins).
                step("Checking the copy");
                let client = seamline_net::Client::new(&address, trust);
                let r = client
                    .send("GET", "/v1/hello", None)
                    .map_err(|e| crate::trf!("The new place does not answer: {}", e))?;
                if r.status != 200 {
                    return Err(crate::trf!("The new place answers HTTP {}", r.status));
                }
                Ok((address, size, here))
            };
            let _ = tx.send_blocking(MoveEvent::Copied(run()));
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                let done = matches!(ev, MoveEvent::Copied(_));
                this.update(cx, |app, cx| {
                    if let Some(j) = app.session().and_then(|s| s.job.as_mut()) {
                        match &ev {
                            MoveEvent::Step(s) => j.step(s),
                            MoveEvent::Line(l) => j.note(l),
                            MoveEvent::Copied(Ok((a, ..))) => {
                                j.note(&format!("the copy answers at {a}"));
                                j.end(Ok(()));
                            }
                            MoveEvent::Copied(Err(e)) => j.end(Err(e.clone())),
                        }
                    }
                    if let Some(m) = app.moving() {
                        match ev {
                            MoveEvent::Step(s) => m.busy = Some(s),
                            MoveEvent::Line(_) => {}
                            MoveEvent::Copied(Ok((address, size, here))) => {
                                m.busy = None;
                                m.address = Some(address);
                                m.here_dir = here;
                                if let Some(p) = m.copy.as_mut() {
                                    p.bytes = (size, size);
                                    p.done = true;
                                }
                                m.step = MoveStep::Switch;
                            }
                            MoveEvent::Copied(Err(e)) => {
                                m.busy = None;
                                m.copy = None;
                                m.error = Some(e);
                            }
                        }
                    }
                    cx.notify();
                })
                .ok();
                if done {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// Switch members: the old place now only says where the organization went; this app
    /// follows at once, the others at their next sync.
    /// Seamline 0.5.6 (D-300): the new place keeps the move (old place, date, last day), so that every
    /// Admin, on any computer, sees who has followed (mockup 90).
    pub fn note_moved_in(&mut self, from: String, rec: MoveRecord, cx: &mut Context<Self>) {
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        let Some(key) = self
            .session()
            .and_then(|s| s.org.as_ref())
            .map(|o| o.m.key())
        else {
            return;
        };
        let m = cleis_core::org::MovedIn {
            from,
            at: rec.at,
            until: rec.until,
        };
        let task = cx.background_spawn(async move {
            conn.call::<_, cleis_core::org::MovedIn>("/v1/moved-in", &m)
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                app.in_org(&key, |app| {
                    if let Ok(m) = r
                        && let Some(st) = app
                            .session()
                            .and_then(|s| s.org.as_mut())
                            .and_then(|o| o.state.as_mut())
                    {
                        st.moved_in = Some(m);
                    }
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn move_switch(&mut self, cx: &mut Context<Self>) {
        let Some(to) = self.moving().and_then(|m| m.address.clone()) else {
            return;
        };
        let old = self
            .session()
            .and_then(|s| s.org.as_ref())
            .map(|o| o.m.address.clone())
            .unwrap_or_default();
        let Some(mut conn) = self.org_conn() else {
            return;
        };
        let body = serde_json::json!({ "to": to }).to_string();
        let task = cx.background_spawn(async move {
            conn.send("POST", "/v1/move-out", Some(body.as_bytes()))
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                let path = app.path.clone();
                let mut install_here = false;
                let mut new_place = None;
                match r {
                    Ok(_) => {
                        if let Some(s) = app.session()
                            && let Some(o) = s.org.as_mut()
                        {
                            let me = o.m.member;
                            if let Some(m) = o.ui.moving.as_mut() {
                                m.moved.insert(me);
                            }
                            o.m.address = to.clone();
                            o.token = None;
                            o.again = true;
                            let mut here = None;
                            if let Some(m) = o.ui.moving.as_mut() {
                                m.switched = true;
                                m.switched_at = Some(cleis_core::now());
                                here = m.here_dir.clone();
                                let rec = MoveRecord {
                                    to: to.clone(),
                                    at: cleis_core::now(),
                                    until: m.keep_until,
                                };
                                let key = o.m.key();
                                let _ = s.vault.set_org_setting(&format!("{RECORD}{key}"), &rec);
                                s.org_moves.insert(key, rec.clone());
                                new_place = Some(rec);
                            }
                            // Moved here: hosted by this computer from now on.
                            if let Some(dir) = here.clone() {
                                o.local.host_dir = Some(dir);
                                crate::org::save_local(&path, &o.m.key(), &o.local);
                            }
                            crate::org::save_memberships(s);
                            if here.is_some() {
                                install_here = true;
                            }
                        }
                        app.toast(crate::trf!("Moved · Now on {}", to), cx);
                        // Seamline 0.5.6 (D-300): the new place keeps the move, for every Admin.
                        if let Some(rec) = new_place {
                            app.note_moved_in(old.clone(), rec, cx);
                        }
                        // It starts with the system: Windows asks for administrator rights
                        // (never in the tests and the demo).
                        if install_here && !app.no_shortcuts {
                            app.org_install_host(cx);
                        }
                    }
                    Err(e) => {
                        if let Some(m) = app.moving() {
                            m.error = Some(e);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// Request of 17/12/2026, 12:10: Move… sits in the server's card, beside Sync now.
/// Mockup 90: off while a move is under way (`until`: the old place's last day).
pub fn move_button(t: &Tokens, until: Option<i64>, cx: &mut Context<CleisApp>) -> impl IntoElement {
    if let Some(day) = until {
        return button("move-org", t, BtnKind::Default, false)
            .opacity(0.45)
            .child(icon("arrowR", 14., t.text))
            .child(tr("Move…"))
            .tooltip(tip(if day > 0 {
                crate::trf!(
                    "A move is under way until {}",
                    crate::screens::agenda::short_date(day)
                )
            } else {
                tr("A move is under way").to_owned()
            }))
            .test_support()
            .into_any_element();
    }
    button("move-org", t, BtnKind::Default, false)
        .child(icon("arrowR", 14., t.text))
        .child(tr("Move…"))
        .tooltip(tip(tr(
            "To another Cleis server or a shared folder: everything is copied, sealed as it is; members follow at their next sync",
        )))
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(o) = crate::screens::org::org_mut(this) {
                o.ui.moving = Some(MoveState::new());
            }
            cx.notify();
        }))
        .test_support()
        .into_any_element()
}

/// One step of the wizard (charter § 6): its number in a ring (accent when current, green
/// with a tick when done), its title, a short state when done, its content when current.
fn step(
    t: &Tokens,
    n: u8,
    title: &str,
    state: Option<String>,
    current: bool,
    done: bool,
    body: Option<Div>,
) -> Div {
    let ring = div()
        .size(px(22.))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(TEXT_XS)
        .font_weight(W_MEDIUM);
    let ring = if done {
        ring.bg(t.success_text).child(icon("check", 13., t.bg))
    } else if current {
        ring.bg(t.primary)
            .text_color(t.primary_ink)
            .child(n.to_string())
    } else {
        ring.bg(t.surface_active)
            .text_color(t.text_muted)
            .child(n.to_string())
    };
    div()
        .flex()
        .gap(px(12.))
        .px(px(16.))
        .py(px(12.))
        .rounded(RADIUS_LG)
        .border_1()
        .border_color(if current {
            t.accent_text
        } else {
            t.line_strong
        })
        .when(!current && !done, |d| d.opacity(0.6))
        .child(div().w(px(24.)).flex_none().pt(px(1.)).child(ring))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .h(px(24.))
                                .flex()
                                .items_center()
                                .font_weight(W_MEDIUM)
                                .child(crate::i18n::tr_owned(title)),
                        )
                        .when_some(state.filter(|_| done), |d, s| {
                            d.child(div().text_size(TEXT_SM).text_color(t.text_muted).child(s))
                        }),
                )
                .when_some(body.filter(|_| current), |d, b| d.child(b)),
        )
}

/// A line of the copy: what, how much, a tick when done.
fn count_line(t: &Tokens, what: &str, value: String, done: bool) -> Div {
    div()
        .h(px(26.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .when(done, |d| d.child(icon("check", 13., t.success_text))),
        )
        .child(div().flex_1().child(crate::i18n::tr_owned(what)))
        .child(
            div()
                .text_color(t.text_muted)
                .font_family(FONT_MONO)
                .child(value),
        )
}

fn bar(t: &Tokens, part: f32) -> Div {
    div()
        .w_full()
        .h(px(4.))
        .rounded_full()
        .bg(t.surface_active)
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(t.accent_text)
                .w(gpui_kit::relative(part.clamp(0., 1.))),
        )
}

fn size_text(b: u64) -> String {
    crate::format::size(b)
}

/// Thousands grouped by the interface's language (1,920 · 1 920).
fn number(n: u32) -> String {
    let digits = n.to_string();
    let sep = if crate::i18n::is_french() {
        '\u{202f}'
    } else {
        ','
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// Settings › Server while a move runs: the three steps, in place of the server's cards.
pub fn page(s: &Session, m: &MoveState, t: &Tokens, cx: &mut Context<CleisApp>) -> Div {
    let Some(o) = s.org.as_ref() else {
        return div();
    };
    let from = if o.local.host_dir.is_some() {
        tr("This computer").to_owned()
    } else {
        o.m.address.clone()
    };
    let members: Vec<_> = o
        .state
        .as_ref()
        .map(|st| st.members.iter().filter(|m| !m.revoked).collect())
        .unwrap_or_default();
    let at = |x: MoveStep| match x {
        MoveStep::Where => 0,
        MoveStep::Copy => 1,
        MoveStep::Switch => 2,
    };
    let now = at(m.step);

    // 1. Where to: the choices of a new organization (Cleis server, shared folder), the place
    // it is now named above them.
    let j = &s.join;
    let server = j.place.is_server();
    let folder = j.place == crate::screens::org::OrgPlace::Folder;
    let choice = |id: &'static str,
                  on: bool,
                  p: crate::screens::org::OrgPlace,
                  title: &str,
                  tip_text: &'static str,
                  ico: &str,
                  extra: Option<Div>,
                  cx: &mut Context<CleisApp>| {
        div()
            .id(id)
            .cursor_pointer()
            .child(super::welcome::choice_with(t, on, title, "", ico, extra))
            .tooltip(tip(tr(tip_text)))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(j) = this.join_form_mut()
                    && !(p.is_server() && j.place.is_server())
                {
                    j.place = p;
                }
                cx.notify();
            }))
            .test_support()
    };
    let where_body = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            row(t, true)
                .child(div().flex_1().text_color(t.text_muted).child(tr("Now")))
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_color(t.text_muted)
                        .child(from.clone()),
                ),
        )
        .child(choice(
            "move-to-server",
            server,
            crate::screens::org::OrgPlace::Nas,
            "Cleis server",
            "Cleis installs its server there; access changes at once",
            "server",
            server.then(|| crate::screens::org::server_fields(j, t, cx)),
            cx,
        ))
        .child(choice(
            "move-to-folder",
            folder,
            crate::screens::org::OrgPlace::Folder,
            "Shared folder, no server",
            "SharePoint, Google shared drive, NAS share or SFTP; access changes at the next sync",
            "folder",
            folder.then(|| crate::screens::org::folder_places(j, t, cx)),
            cx,
        ))
        .child(
            div().flex().justify_end().child(
                button("move-continue", t, BtnKind::Primary, false)
                    .child(tr("Continue"))
                    .on_click(cx.listener(|this, _, _, cx| this.move_continue(cx)))
                    .test_support(),
            ),
        );

    // 2. The copy: what there is, then how far it went; checked on the new place.
    let p = m.copy.clone().unwrap_or_default();
    let started = m.copy.is_some();
    let part = if p.items.1 == 0 {
        0.
    } else {
        (p.items.0 as f32 / p.items.1 as f32) * 0.5
            + if p.bytes.1 == 0 {
                0.5
            } else {
                (p.bytes.0 as f64 / p.bytes.1 as f64) as f32 * 0.5
            }
    };
    let copy_body = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .when(started, |d| d.child(bar(t, part)))
        .child(count_line(t, "Spaces", number(p.spaces), started))
        .child(count_line(t, "Members", number(p.members), started))
        .child(count_line(
            t,
            "Items",
            if started {
                format!("{} / {}", number(p.items.0), number(p.items.1))
            } else {
                number(p.items.1)
            },
            p.items.1 > 0 && p.items.0 == p.items.1,
        ))
        .child(count_line(
            t,
            "Library files",
            if started {
                format!("{} / {}", size_text(p.bytes.0), size_text(p.bytes.1))
            } else {
                size_text(p.bytes.1)
            },
            p.bytes.1 > 0 && p.bytes.0 == p.bytes.1,
        ))
        .child(count_line(t, "Log", number(p.log), p.done))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .pt(px(4.))
                .child(div().flex_1())
                .when_some(m.busy, |d, b| {
                    d.child(div().flex_1().text_color(t.text_muted).child(tr(b)))
                })
                .child(
                    button("move-copy", t, BtnKind::Primary, false)
                        .when(started && !p.done, |b| b.opacity(0.45))
                        .child(if started && !p.done {
                            tr("Copying…")
                        } else {
                            tr("Copy")
                        })
                        .when(!started || p.done, |b| {
                            b.on_click(cx.listener(|this, _, _, cx| this.move_copy(cx)))
                        })
                        .tooltip(tip(tr(
                            "Changes made during the copy stay on the old place: copy at a quiet time",
                        )))
                        .test_support(),
                ),
        );

    // 3. The switch: members follow at their next sync; the old place read-only meanwhile.
    let moved = members.iter().filter(|x| has_moved(m, x)).count();
    let switched = m.switched || !m.moved.is_empty();
    let mut people = div().flex().flex_col();
    for (i, mv) in members.iter().enumerate() {
        let done = has_moved(m, mv);
        people =
            people.child(
                div()
                    .id(SharedString::from(format!("move-member-{}", mv.id)))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(i > 0, |d| d.border_t_1().border_color(t.line))
                    .child(avatar(t, &initials(&mv.name), 22.))
                    .child(div().flex_1().child(mv.name.clone()))
                    .when_some(mv.last_sign_in.filter(|_| !done), |d, ts| {
                        d.child(div().text_size(TEXT_SM).text_color(t.text_faint).child(
                            crate::trf!(
                                "Last seen {}",
                                crate::format::when_short(ts, cleis_core::now())
                            ),
                        ))
                    })
                    .child(if done {
                        chip(t, Tone::Ok, tr("Moved"), true)
                    } else {
                        chip(t, Tone::Neutral, tr("Waiting"), false)
                    })
                    .test_support(),
            );
    }
    let until = crate::screens::agenda::short_date(m.keep_until);
    let switch_body = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .when(switched, |d| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(W_MEDIUM)
                            .child(crate::trf!("{} of {} moved", moved, members.len())),
                    )
                    .child(div().w(px(160.)).child(bar(
                        t,
                        moved as f32 / members.len().max(1) as f32,
                    ))),
            )
            .child(people)
            .child(
                row(t, false)
                    .child(
                        div()
                            .id("move-old")
                            .flex_1()
                            .child(tr("Old place"))
                            .tooltip(tip(tr(
                                "Read-only: members who have not synced yet find the new place there",
                            ))),
                    )
                    .child(
                        div()
                            .text_color(t.text_muted)
                            .child(crate::trf!("Read-only until {}", until)),
                    )
                    // The old place is the old machine's: retired there (its service stopped).
                    .when(shown(), |d| {
                        d.child(
                            button("move-retire", t, BtnKind::DangerGhost, false)
                                .child(tr("Retire now"))
                                .tooltip(tip(tr(
                                    "Members who have not moved will need the new address",
                                )))
                                .test_support(),
                        )
                    }),
            )
        })
        .when(!switched, |d| {
            d.child(
                div().flex().justify_end().child(
                    button("move-switch", t, BtnKind::Primary, false)
                        .child(tr("Switch members"))
                        .on_click(cx.listener(|this, _, _, cx| this.move_switch(cx)))
                        .tooltip(tip(tr(
                            "The old place becomes read-only and tells each app where to go",
                        )))
                        .test_support(),
                ),
            )
        });

    let to = m.to.clone();
    let done_copy = p.done.then(|| {
        crate::trf!(
            "Copied and checked · {} items · {}",
            number(p.items.1),
            size_text(p.bytes.1)
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .text_size(TEXT_XL)
                        .line_height(px(26.))
                        .font_weight(W_STRONG)
                        .text_color(t.text)
                        .child(crate::trf!("Move {}", o.m.name)),
                )
                // Before the switch the move can be called off; after it, it goes on by
                // itself (the Server page shows how far), the wizard closes.
                .child({
                    button("move-close", t, BtnKind::Default, false)
                        .child(if switched { tr("Done") } else { tr("Cancel") })
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(o) = crate::screens::org::org_mut(this) {
                                o.ui.moving = None;
                            }
                            cx.notify();
                        }))
                        .test_support()
                }),
        )
        .when_some(m.error.clone(), |d, e| {
            d.child(div().id("move-error").text_color(t.danger_text).child(e))
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(step(
                    t,
                    1,
                    "Where to",
                    to,
                    now == 0,
                    now > 0,
                    Some(where_body),
                ))
                .child(step(
                    t,
                    2,
                    "Copy",
                    done_copy,
                    now == 1,
                    now > 1,
                    Some(copy_body),
                ))
                .child(step(
                    t,
                    3,
                    "Switch members",
                    None,
                    now == 2,
                    false,
                    Some(switch_body),
                )),
        )
}

/// Mockup 90: Settings › Server while the organization moves (Super Admin), from the switch to
/// the old place's last day: who has followed, who waits; folded once everyone has.
pub fn moved_card(
    s: &Session,
    o: &crate::org::OrgSession,
    t: &Tokens,
    cx: &mut Context<CleisApp>,
) -> Option<gpui_kit::AnyElement> {
    if !o.role().is_some_and(|r| r.is_super()) {
        return None;
    }
    let rec = under_way(s, &o.m.key())?;
    let mut members: Vec<_> = o
        .state
        .as_ref()
        .map(|st| st.members.iter().filter(|m| !m.revoked).collect())
        .unwrap_or_default();
    let me = o.m.member;
    let done = |mv: &cleis_core::org::MemberView| mv.id == me || signed_in_since(Some(rec.at), mv);
    // The waiting ones last.
    members.sort_by_key(|mv| !done(mv));
    let moved = members.iter().filter(|mv| done(mv)).count();
    let all = moved == members.len();
    let open = !all || o.ui.move_card_open;
    let when = crate::format::when_short(rec.at, cleis_core::now());
    let to = rec.to.clone();
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(icon("arrowR", 14., t.text))
        .child(
            div()
                .font_weight(W_STRONG)
                .flex_none()
                .child(tr("Move in progress")),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(TEXT_SM)
                .text_color(t.text_faint)
                .child(crate::trf!("to {} · {}", rec.to, when)),
        )
        .when(all, |d| {
            d.child(chip(
                t,
                Tone::Ok,
                crate::trf!("All {} moved", members.len()),
                true,
            ))
            .child(
                button("move-card-show", t, BtnKind::Ghost, false)
                    .child(if open { tr("Hide") } else { tr("Show") })
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(o) = crate::screens::org::org_mut(this) {
                            o.ui.move_card_open = !o.ui.move_card_open;
                        }
                        cx.notify();
                    }))
                    .test_support(),
            )
        })
        .child(
            button("move-card-copy", t, BtnKind::Default, false)
                .child(icon("link", 14., t.text))
                .child(tr("Copy the new address"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.copy_with(to.clone(), "Address", false, cx)
                }))
                .test_support(),
        );
    let mut card = section(t)
        .id("move-card")
        .border_color(t.accent_text)
        .child(head);
    if open {
        card = card.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(div().flex_none().font_weight(W_STRONG).child(crate::trf!(
                    "{} of {} moved",
                    moved,
                    members.len()
                )))
                .child(
                    div()
                        .flex_1()
                        .child(bar(t, moved as f32 / members.len().max(1) as f32)),
                )
                .when(rec.until > 0, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(TEXT_SM)
                            .text_color(t.text_faint)
                            .child(crate::trf!(
                                "Old place read-only until {}",
                                crate::screens::agenda::short_date(rec.until)
                            )),
                    )
                }),
        );
        let mut people = div().flex().flex_col();
        for (i, mv) in members.iter().enumerate() {
            let d = done(mv);
            people = people.child(
                div()
                    .id(SharedString::from(format!("move-card-member-{}", mv.id)))
                    .h(px(34.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(i > 0, |d| d.border_t_1().border_color(t.line))
                    .child(avatar(t, &initials(&mv.name), 22.))
                    .child(div().flex_1().min_w_0().truncate().child(mv.name.clone()))
                    .when_some(mv.last_sign_in, |d, ts| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(TEXT_SM)
                                .text_color(t.text_faint)
                                .child(crate::format::when_short(ts, cleis_core::now())),
                        )
                    })
                    .child(if d {
                        chip(t, Tone::Ok, tr("Moved"), true)
                    } else {
                        chip(t, Tone::Neutral, tr("Waiting"), false)
                    })
                    .test_support(),
            );
        }
        card = card.child(people);
    }
    Some(card.test_support().into_any_element())
}
