//! The phone's vault kept in sync with its place (mockups 78d, 78k): at the first launch, a vault
//! opened from OneDrive or Google Drive (the same file the computers sync, in Cleis' folder of
//! the account: `cleis-places`, shared with the desktop); then each change merged both ways, the
//! rows still sealed (`Vault::sync_with_place`). Without network the vault works the same, and
//! its changes leave at the next sync.

use crate::app::{MobileApp, Phase, Unlock};
use cleis_places::cloud::{self, Cloud, Endpoints};
use cleis_places::{DriveFolder, RemoteError, Version};
use cleis_store::LeftOut;
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, Window};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The file's name in the account, the same on every computer (as the desktop's).
pub const VAULT_FILE: &str = "vault.cleis";

/// Seconds between two automatic syncs while the vault is open.
pub const EVERY_SECS: i64 = 5 * 60;

/// Where the phone's vault is kept, beside it in `<vault>.place.json` (the sign-in itself is
/// sealed in the vault).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub cloud: Cloud,
    /// Graph or Google's API (a stand-in in the tests).
    pub api: String,
    /// The account's address, as shown.
    pub account: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<DriveFolder>,
    pub file: String,
    /// The file's version as last read or written.
    #[serde(default)]
    pub version: Version,
    /// This phone, naming its sign-in in the vault.
    pub device: String,
    #[serde(default)]
    pub last_sync: Option<i64>,
    #[serde(default)]
    pub last_error: Option<String>,
    /// What the place leaves out, as it says (the computers choose it).
    #[serde(default)]
    pub left: Vec<String>,
    #[serde(default)]
    pub left_at: i64,
}

impl Place {
    /// `OneDrive · lea@example-studio.com`.
    pub fn label(&self) -> String {
        if self.account.is_empty() {
            self.cloud.storage().to_owned()
        } else {
            format!("{} · {}", self.cloud.storage(), self.account)
        }
    }

    fn endpoints(&self) -> Endpoints {
        Endpoints::of_api(self.cloud, &self.api)
    }

    fn secret_key(&self) -> String {
        format!("place_secret:{}", self.device)
    }

    fn left_out(&self) -> LeftOut {
        LeftOut {
            kinds: self.left.clone(),
            at: self.left_at,
        }
    }
}

/// The sign-in of a place, sealed in the vault (the desktop's shape).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Secret {
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub refresh: String,
    #[serde(default)]
    pub expires: i64,
}

impl Secret {
    fn of(g: cloud::Grant) -> Self {
        Self {
            token: g.token,
            key: String::new(),
            refresh: g.refresh,
            expires: g.expires,
        }
    }

    /// A token about to end (5 minutes left) that can be renewed.
    fn renewable(&self) -> bool {
        self.expires > 0 && !self.refresh.is_empty() && cleis_core::now() >= self.expires - 300
    }
}

fn beside(vault: &Path, ext: &str) -> PathBuf {
    let mut p = vault.as_os_str().to_owned();
    p.push(ext);
    PathBuf::from(p)
}

pub fn config_path(vault: &Path) -> PathBuf {
    beside(vault, ".place.json")
}

fn cache_path(vault: &Path) -> PathBuf {
    beside(vault, ".remote")
}

pub fn load(vault: &Path) -> Option<Place> {
    std::fs::read(config_path(vault))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

pub fn save(vault: &Path, p: &Place) {
    if let Ok(b) = serde_json::to_vec_pretty(p) {
        let _ = std::fs::write(config_path(vault), b);
    }
}

fn write_atomic(to: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = beside(to, ".part");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, to).map_err(|e| e.to_string())
}

fn read(
    cloud: Cloud,
    api: &str,
    folder: Option<&DriveFolder>,
    file: &str,
    token: &str,
) -> Result<Option<(String, Vec<u8>)>, RemoteError> {
    match cloud {
        Cloud::Microsoft => cloud::onedrive_read(api, folder, file, token),
        Cloud::Google => cloud::gdrive_read(api, folder, file, token),
    }
}

fn write(p: &Place, token: &str, bytes: &[u8], version: Version) -> Result<(), RemoteError> {
    match p.cloud {
        Cloud::Microsoft => {
            cloud::onedrive_write(&p.api, p.folder.as_ref(), &p.file, token, bytes, version)
        }
        Cloud::Google => {
            cloud::gdrive_write(&p.api, p.folder.as_ref(), &p.file, token, bytes, version)
        }
    }
}

/// The first launch (78d): open a vault from a place, or try the demo.
#[derive(Default)]
pub struct Welcome {
    /// Signing in with this provider (the browser open).
    pub waiting: Option<Cloud>,
    pub error: Option<SharedString>,
    cancel: Option<Arc<AtomicBool>>,
}

/// The outcome of a round with the place.
type Round = Result<(cleis_store::SyncReport, LeftOut, Version), String>;

impl MobileApp {
    /// "Open a vault from OneDrive / Google Drive": the provider's page in the browser, the
    /// answer on this phone's loopback address, then the vault's file read from Cleis' folder.
    pub fn open_from(&mut self, c: Cloud, window: &mut Window, cx: &mut Context<Self>) {
        let e = self.hosts.of(c).clone();
        let Phase::Welcome(w) = &mut self.phase else {
            return;
        };
        if !e.usable(c) {
            w.error = Some(format!("This copy of Cleis cannot sign in to {}", c.name()).into());
            cx.notify();
            return;
        }
        let pending = match cloud::prepare(c, &e, "", false) {
            Ok(p) => p,
            Err(err) => {
                w.error = Some(err.into());
                cx.notify();
                return;
            }
        };
        w.waiting = Some(c);
        w.error = None;
        w.cancel = Some(pending.cancel.clone());
        cx.open_url(&pending.url);
        cx.notify();
        let task = cx.background_spawn(async move {
            let g = cloud::finish(pending)?;
            let found = read(c, &e.api, None, VAULT_FILE, &g.token).map_err(|e| e.to_string())?;
            Ok::<_, String>((g, e.api, found))
        });
        let path = self.path.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| {
                let outcome = match result {
                    Ok((g, api, Some((version, bytes)))) => {
                        write_atomic(&path, &bytes).map(|()| (g, api, version))
                    }
                    Ok((_, _, None)) => {
                        Err(format!("No Cleis vault in this account's {}", c.storage()))
                    }
                    Err(e) => Err(e),
                };
                match outcome {
                    Ok((g, api, version)) => {
                        let device = cleis_places::pkce::random_b64(12).unwrap_or_default();
                        let place = Place {
                            cloud: c,
                            api,
                            account: g.account.clone(),
                            folder: None,
                            file: VAULT_FILE.into(),
                            version: Some(version),
                            device,
                            last_sync: Some(cleis_core::now()),
                            last_error: None,
                            left: Vec::new(),
                            left_at: 0,
                        };
                        save(&path, &place);
                        let note = format!("From {}", place.label());
                        this.pending_secret = Some(Secret::of(g));
                        this.show_unlock(Some(note), window, cx);
                    }
                    Err(e) => {
                        if let Phase::Welcome(w) = &mut this.phase {
                            w.waiting = None;
                            w.cancel = None;
                            if e != "Cancelled" {
                                w.error = Some(e.into());
                            }
                        }
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// The sign-in given up (the browser left open).
    pub fn cancel_open(&mut self, cx: &mut Context<Self>) {
        if let Phase::Welcome(w) = &mut self.phase {
            if let Some(c) = w.cancel.take() {
                c.store(true, Ordering::Relaxed);
            }
            w.waiting = None;
        }
        cx.notify();
    }

    /// The fictitious vault, to try the phone without one's own.
    pub fn try_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match crate::demo::create(&self.path) {
            Ok(()) => self.show_unlock(None, window, cx),
            Err(e) => {
                if let Phase::Welcome(w) = &mut self.phase {
                    w.error = Some(e.to_string().into());
                }
                cx.notify();
            }
        }
    }

    /// The vault just opened: the sign-in kept, then a first sync.
    pub(crate) fn place_opened(&mut self, cx: &mut Context<Self>) {
        let secret = self.pending_secret.take();
        let path = self.path.clone();
        let Some(s) = self.session() else { return };
        s.kept_at = load(&path);
        if let (Some(p), Some(secret)) = (s.kept_at.as_ref(), secret) {
            let _ = s.vault.set_org_setting(&p.secret_key(), &Some(secret));
        }
        if s.kept_at.is_some() {
            self.sync_place(cx);
        }
        for i in self.org_due() {
            self.org_sync(i, cx);
        }
    }

    /// The periodic sync: every few minutes, or soon after a change on the phone.
    pub(crate) fn sync_ticker(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(20))
                    .await;
                let Ok(go) = this.update(cx, |this, _| {
                    this.session().is_some_and(|s| {
                        s.kept_at.as_ref().is_some_and(|p| {
                            !s.syncing
                                && (s.dirty
                                    || p.last_sync
                                        .is_none_or(|t| cleis_core::now() - t >= EVERY_SECS))
                        })
                    })
                }) else {
                    return;
                };
                if go {
                    this.update(cx, |this, cx| this.sync_place(cx)).ok();
                }
                this.update(cx, |this, cx| {
                    for i in this.org_due() {
                        this.org_sync(i, cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    /// One round with the place (as the desktop's): its file read into a local copy, merged
    /// here, sent back when this phone had something new; another copy sent meanwhile is read
    /// and merged again.
    pub fn sync_place(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let cache = cache_path(&path);
        let Some(s) = self.session() else { return };
        let Some(place) = s.kept_at.clone() else {
            return;
        };
        if s.syncing {
            return;
        }
        s.syncing = true;
        s.dirty = false;
        let key = place.secret_key();
        let secret: Secret = s
            .vault
            .org_setting::<Option<Secret>>(&key)
            .ok()
            .flatten()
            .flatten()
            .unwrap_or_default();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = round(&this, cx, &place, secret, &key, &cache).await;
            this.update(cx, |this, cx| {
                let path = this.path.clone();
                let Some(s) = this.session() else { return };
                s.syncing = false;
                let mut received = 0;
                if let Some(p) = s.kept_at.as_mut() {
                    match outcome {
                        Ok((rep, left, version)) => {
                            received = rep.received;
                            p.version = version;
                            p.left = left.kinds;
                            p.left_at = left.at;
                            p.last_sync = Some(cleis_core::now());
                            p.last_error = None;
                        }
                        Err(e) => p.last_error = Some(e),
                    }
                    save(&path, p);
                }
                if received > 0 {
                    crate::app::reload(s);
                    // Memberships may have come with the vault.
                    this.load_orgs();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Sync from More › Sync or the offline line (a tap).
    pub fn sync_now(&mut self, cx: &mut Context<Self>) {
        self.sync_place(cx);
    }

    /// The phone stops syncing (its vault stays, its sign-in is forgotten).
    pub fn stop_sync(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let Some(s) = self.session() else { return };
        if let Some(p) = s.kept_at.take() {
            let _ = s.vault.set_org_setting(&p.secret_key(), &None::<Secret>);
        }
        let _ = std::fs::remove_file(config_path(&path));
        let _ = std::fs::remove_file(cache_path(&path));
        cx.notify();
    }

    /// The unlock screen, after the first launch or a lock.
    pub(crate) fn show_unlock(
        &mut self,
        note: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (u, sub) = Unlock::new(note.map(Into::into), window, cx);
        self.phase = Phase::Unlock(u);
        self._subs.push(sub);
        cx.notify();
    }
}

async fn round(
    this: &gpui_kit::WeakEntity<MobileApp>,
    cx: &mut gpui_kit::AsyncApp,
    place: &Place,
    secret: Secret,
    key: &str,
    cache: &Path,
) -> Round {
    let mut secret = secret;
    if secret.renewable() {
        let (e, c, refresh, custom) = (
            place.endpoints(),
            place.cloud,
            secret.refresh.clone(),
            place.folder.is_some(),
        );
        let g = cx
            .background_spawn(async move { cloud::refresh(c, &e, &refresh, custom) })
            .await?;
        secret = Secret::of(g);
        let kept = secret.clone();
        let key = key.to_owned();
        this.update(cx, |this, _| {
            if let Some(s) = this.session() {
                let _ = s.vault.set_org_setting(&key, &Some(kept));
            }
        })
        .ok();
    }
    let mut known = place.version.clone();
    for _ in 0..3 {
        let (p, token, to) = (place.clone(), secret.token.clone(), cache.to_owned());
        let version = cx
            .background_spawn(async move {
                match read(p.cloud, &p.api, p.folder.as_ref(), &p.file, &token)
                    .map_err(|e| e.to_string())?
                {
                    Some((v, bytes)) => write_atomic(&to, &bytes).map(|()| Some(v)),
                    None => {
                        let _ = std::fs::remove_file(&to);
                        Ok(None)
                    }
                }
            })
            .await?;
        known = version.clone().or(known);
        let left = place.left_out();
        let merged = this
            .update(cx, |this, _| {
                this.session().map(|s| {
                    s.vault
                        .sync_with_place(cache, &left, true)
                        .map_err(|e| e.to_string())
                })
            })
            .ok()
            .flatten()
            .ok_or_else(|| "Cleis is locked".to_owned())?;
        // The Library's files stay at the place (D-173): the phone has none to move there.
        let (rep, kept, _plan) = merged?;
        if rep.sent == 0 && !rep.created {
            return Ok((rep, kept, version));
        }
        let bytes = std::fs::read(cache).map_err(|e| e.to_string())?;
        let (p, token) = (place.clone(), secret.token.clone());
        match cx
            .background_spawn(async move { write(&p, &token, &bytes, version) })
            .await
        {
            Ok(()) => return Ok((rep, kept, None)),
            Err(RemoteError::Conflict) => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    let _ = known;
    Err("The place kept changing: try again".into())
}

/// The first launch (78d): "Add this phone".
pub fn welcome_screen(
    w: &Welcome,
    t: &crate::theme::Tokens,
    cx: &mut Context<MobileApp>,
) -> gpui_kit::Div {
    use crate::theme::*;
    use gpui_kit::{TestSupportExt, div, px};
    let button = |id: &'static str, label: String| {
        div()
            .id(id)
            .w_full()
            .h(px(48.))
            .rounded(RADIUS)
            .bg(t.raised)
            .flex()
            .items_center()
            .justify_center()
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .cursor_pointer()
            .active(|d| d.bg(t.hover))
            .child(label)
    };
    let mut d = div()
        .flex_1()
        .flex()
        .flex_col()
        .px(px(24.))
        .pt(px(64.))
        .gap(px(12.))
        .child(
            div()
                .id("m-welcome-title")
                .text_size(px(26.))
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child("Add this phone")
                .test_support(),
        )
        .child(
            div()
                .text_color(t.muted)
                .child("Open the vault your computers sync. It stays sealed on this phone."),
        )
        .child(div().flex_1());
    if let Some(c) = w.waiting {
        d = d
            .child(
                div()
                    .id("m-welcome-waiting")
                    .text_color(t.muted)
                    .child(format!("Signing in with {} in the browser…", c.name()))
                    .test_support(),
            )
            .child(
                button("m-welcome-cancel", "Cancel".into())
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_open(cx)))
                    .test_support(),
            );
    } else {
        d = d
            .child(
                button("m-open-onedrive", "Open a vault from OneDrive".into())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_from(Cloud::Microsoft, window, cx)
                    }))
                    .test_support(),
            )
            .child(
                button("m-open-gdrive", "Open a vault from Google Drive".into())
                    .on_click(
                        cx.listener(|this, _, window, cx| {
                            this.open_from(Cloud::Google, window, cx)
                        }),
                    )
                    .test_support(),
            )
            .child(
                div()
                    .id("m-try-demo")
                    .py(px(10.))
                    .flex()
                    .justify_center()
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .cursor_pointer()
                    .child("Try with a demo vault")
                    .on_click(cx.listener(|this, _, window, cx| this.try_demo(window, cx)))
                    .test_support(),
            );
    }
    d.when_some(w.error.clone(), |d, e| {
        d.child(
            div()
                .id("m-welcome-error")
                .text_size(TEXT_SM)
                .text_color(t.danger)
                .child(e)
                .test_support(),
        )
    })
    .child(div().h(px(28.)))
}

/// More › Sync: where the vault is kept, when it last synced, Sync now, Stop syncing.
pub fn sync_screen(
    s: &crate::app::Session,
    t: &crate::theme::Tokens,
    cx: &mut Context<MobileApp>,
) -> gpui_kit::Div {
    use crate::theme::*;
    use gpui_kit::{TestSupportExt, div, px};
    let mut d = div().flex_1().flex().flex_col().child(
        div().h(px(48.)).px(px(8.)).flex().items_center().child(
            crate::app::round_button("m-sync-back".into(), "chevronL", t)
                .on_click(cx.listener(|this, _, _, cx| this.set(cx, |s| s.page = None)))
                .test_support(),
        ),
    );
    d = d.child(
        div()
            .px(px(18.))
            .pb(px(12.))
            .text_size(TITLE)
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .child("Sync"),
    );
    let Some(p) = s.kept_at.as_ref() else {
        return d.child(
            div()
                .id("m-sync-none")
                .px(px(18.))
                .text_color(t.muted)
                .child("This phone's vault is not synced. Open a vault from its place at the first launch.")
                .test_support(),
        );
    };
    let when = if s.syncing {
        "Syncing…".to_owned()
    } else if let Some(e) = &p.last_error {
        format!("Not synced: {e}")
    } else {
        p.last_sync.map_or("Not synced yet".to_owned(), |at| {
            let mins = (cleis_core::now() - at).max(0) / 60;
            match mins {
                0 => "Synced just now".to_owned(),
                1 => "Synced a minute ago".to_owned(),
                m if m < 60 => format!("Synced {m} minutes ago"),
                m => format!("Synced {} h ago", m / 60),
            }
        })
    };
    let failed = p.last_error.is_some() && !s.syncing;
    d.child(
        div()
            .mx(px(14.))
            .rounded(RADIUS)
            .bg(t.surface)
            .border_1()
            .border_color(t.line)
            .flex()
            .flex_col()
            .child(crate::app::field_row(
                "m-sync-place",
                "Kept in",
                p.label(),
                None,
                t,
            ))
            .child(
                div()
                    .id("m-sync-when")
                    .min_h(px(46.))
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .text_color(if failed { t.danger } else { t.muted })
                    .child(when)
                    .test_support(),
            ),
    )
    .child(
        div()
            .id("m-sync-now")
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
            .child("Sync now")
            .on_click(cx.listener(|this, _, _, cx| this.sync_now(cx)))
            .test_support(),
    )
    .child(
        div()
            .id("m-sync-stop")
            .mx(px(14.))
            .mt(px(10.))
            .h(px(46.))
            .rounded(RADIUS)
            .bg(t.surface)
            .flex()
            .items_center()
            .justify_center()
            .text_color(t.danger)
            .cursor_pointer()
            .active(|d| d.bg(t.hover))
            .child("Stop syncing on this phone")
            .on_click(cx.listener(|this, _, _, cx| this.stop_sync(cx)))
            .test_support(),
    )
}
