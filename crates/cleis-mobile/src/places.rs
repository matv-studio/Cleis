//! The phone's vault kept in sync with its place (mockups 78d, 78k): at the first launch, a vault
//! opened from OneDrive or Google Drive (the same file the computers sync, in Cleis' folder of
//! the account: `cleis-places`, shared with the desktop); then each change merged both ways, the
//! rows still sealed (`Vault::sync_with_place`). Without network the vault works the same, and
//! its changes leave at the next sync.

use crate::app::{MobileApp, Phase, Unlock};
use crate::i18n::tr;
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

pub(crate) fn write_atomic(to: &Path, bytes: &[u8]) -> Result<(), String> {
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

/// The files' pieces written beside the vault, and those taken away (as the computer does,
/// `cleis_app::remote::carry_out`).
fn pieces(p: &Place, token: &str, plan: &cleis_store::FilesPlan) -> Result<(), String> {
    let at = |name: &str| Place {
        file: {
            let stem = p.file.rsplit_once('.').map_or(p.file.as_str(), |x| x.0);
            format!("{stem}.f.{name}")
        },
        ..p.clone()
    };
    for (name, _, sealed) in &plan.put {
        match write(&at(name), token, sealed, None) {
            Ok(()) | Err(RemoteError::Conflict) => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    for name in &plan.drop {
        let q = at(name);
        let _ = match q.cloud {
            Cloud::Microsoft => cloud::onedrive_delete(&q.api, q.folder.as_ref(), &q.file, token),
            Cloud::Google => cloud::gdrive_delete(&q.api, q.folder.as_ref(), &q.file, token),
        };
    }
    Ok(())
}

/// The first launch (78d): open a vault from a place, or try the demo.
#[derive(Default)]
pub struct Welcome {
    /// Signing in with this provider (the browser open).
    pub waiting: Option<Cloud>,
    pub error: Option<SharedString>,
    cancel: Option<Arc<AtomicBool>>,
    /// No vault in Cleis' folder: its folder chosen in the drive (D-110).
    pub browse: Option<Box<Browse>>,
    /// "Join an organization" with an invitation (a new vault, 78d).
    pub join: Option<Box<crate::join::JoinForm>>,
    /// "Add this phone" from a computer (85a): the code typed.
    pub pair: Option<Box<crate::pairing::PairForm>>,
}

/// A OneDrive's folders browsed to find the vault a computer keeps in a folder of its own
/// (D-110; Google Drive picks it in its own window).
pub struct Browse {
    pub cloud: Cloud,
    pub api: String,
    pub grant: cloud::Grant,
    /// The folders opened, from the drive's top.
    pub path: Vec<String>,
    pub folders: Vec<String>,
    pub busy: bool,
}

/// What a sign-in found: the vault (and its key when it has no password, D-96), or the drive's
/// folders to choose from.
enum Found {
    Vault {
        grant: cloud::Grant,
        api: String,
        folder: Option<DriveFolder>,
        version: Version,
        bytes: Vec<u8>,
        key: Option<Vec<u8>>,
    },
    Browse {
        grant: cloud::Grant,
        api: String,
        folders: Vec<String>,
    },
}

/// The vault's version and bytes, and its key file (D-96) when there is one.
type VaultRead = (Version, Vec<u8>, Option<Vec<u8>>);

/// The vault and its key file (D-96) read from a folder of the place.
fn read_vault(
    c: Cloud,
    api: &str,
    folder: Option<&DriveFolder>,
    token: &str,
) -> Result<Option<VaultRead>, String> {
    let Some((version, bytes)) =
        read(c, api, folder, VAULT_FILE, token).map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let key = read(c, api, folder, KEY_FILE, token)
        .ok()
        .flatten()
        .map(|(_, b)| b);
    Ok(Some((Some(version), bytes, key)))
}

/// The key of a vault with no password (D-96), kept beside it in the account by the computers
/// (`remote::AccountKey`): whoever reaches the account opens it.
pub const KEY_FILE: &str = "vault.key";

#[derive(Deserialize)]
struct AccountKey {
    key: String,
    sealed: String,
}

/// Where the phone keeps a passwordless vault's key (its own storage, as the computers keep
/// theirs beside the vault).
pub fn key_path(vault: &Path) -> PathBuf {
    beside(vault, ".key")
}

/// Opens the vault with the key kept beside it (D-96).
pub fn open_with_key(vault: &Path) -> Result<cleis_store::Vault, String> {
    let bytes = std::fs::read(key_path(vault)).map_err(|e| e.to_string())?;
    let k: AccountKey = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let key: [u8; 32] = data_encoding::HEXLOWER
        .decode(k.key.as_bytes())
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or("unreadable account key")?;
    let sealed = data_encoding::BASE64
        .decode(k.sealed.as_bytes())
        .map_err(|e| e.to_string())?;
    cleis_store::LockedVault::open(vault)
        .and_then(|l| l.unlock_device(&key, &sealed))
        .map_err(|e| e.to_string())
}

/// Whether the vault has no password and its key is here (it opens with nothing, D-96).
pub fn opens_with_key(vault: &Path) -> bool {
    key_path(vault).exists()
        && cleis_store::LockedVault::open(vault)
            .and_then(|l| l.has_password())
            .is_ok_and(|p| !p)
}

/// The outcome of a round with the place.
type Round = Result<(cleis_store::SyncReport, LeftOut, Version), String>;

impl MobileApp {
    /// "Open a vault from OneDrive / Google Drive": the provider's page in the browser, the
    /// answer on this phone's loopback address, then the vault's file read from Cleis' folder;
    /// `custom` (D-110): from a folder of one's own (Google picks it in its window, OneDrive's
    /// folders are browsed here).
    pub fn open_from(
        &mut self,
        c: Cloud,
        custom: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let e = self.hosts.of(c).clone();
        let Phase::Welcome(w) = &mut self.phase else {
            return;
        };
        if !e.usable(c) {
            w.error = Some(crate::trf!("This copy of Cleis cannot sign in to {}", c.name()).into());
            cx.notify();
            return;
        }
        let pending = match cloud::prepare(c, &e, "", custom) {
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
            let mut g = cloud::finish(pending)?;
            let api = e.api.clone();
            let folder = match (custom, c) {
                (true, Cloud::Microsoft) => {
                    let folders =
                        cloud::onedrive_folders(&api, "", &g.token).map_err(|e| e.to_string())?;
                    return Ok(Found::Browse {
                        grant: g,
                        api,
                        folders,
                    });
                }
                (true, Cloud::Google) => {
                    let id = g.picked.first().cloned().ok_or("No folder chosen")?;
                    let (f, account) =
                        cloud::gdrive_picked(&api, &id, &g.token).map_err(|e| e.to_string())?;
                    if g.account.is_empty() {
                        g.account = account;
                    }
                    Some(f)
                }
                _ => None,
            };
            match read_vault(c, &api, folder.as_ref(), &g.token)? {
                Some((version, bytes, key)) => Ok(Found::Vault {
                    grant: g,
                    api,
                    folder,
                    version,
                    bytes,
                    key,
                }),
                None if folder.is_some() => Err(tr("No Cleis vault in this folder").into()),
                None => Err(crate::trf!(
                    "No Cleis vault in this account's {}",
                    c.storage()
                )),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            this.update_in(cx, |this, window, cx| this.found(c, result, window, cx))
                .ok();
        })
        .detach();
    }

    /// What a sign-in or a folder found: the vault kept and opened (with its key when it has
    /// no password), the folders to browse, or what went wrong.
    fn found(
        &mut self,
        c: Cloud,
        result: Result<Found, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = self.path.clone();
        match result {
            Ok(Found::Browse {
                grant,
                api,
                folders,
            }) => {
                if let Phase::Welcome(w) = &mut self.phase {
                    w.waiting = None;
                    w.cancel = None;
                    w.browse = Some(Box::new(Browse {
                        cloud: c,
                        api,
                        grant,
                        path: vec![],
                        folders,
                        busy: false,
                    }));
                }
                cx.notify();
            }
            Ok(Found::Vault {
                grant,
                api,
                folder,
                version,
                bytes,
                key,
            }) => {
                if let Err(e) = write_atomic(&path, &bytes) {
                    self.welcome_error(e, cx);
                    return;
                }
                if let Some(k) = &key {
                    let _ = write_atomic(&key_path(&path), k);
                }
                let device = cleis_places::pkce::random_b64(12).unwrap_or_default();
                let place = Place {
                    cloud: c,
                    api,
                    account: grant.account.clone(),
                    folder,
                    file: VAULT_FILE.into(),
                    version,
                    device,
                    last_sync: Some(cleis_core::now()),
                    last_error: None,
                    left: Vec::new(),
                    left_at: 0,
                };
                save(&path, &place);
                let note = crate::trf!("From {}", place.label());
                self.pending_secret = Some(Secret::of(grant));
                // A vault with no password opens with its key (D-96): nothing to type.
                if opens_with_key(&path)
                    && let Ok(v) = open_with_key(&path)
                {
                    self.enter(v, window, cx);
                    return;
                }
                self.show_unlock(Some(note), window, cx);
            }
            Err(e) => self.welcome_error(e, cx),
        }
    }

    fn welcome_error(&mut self, e: String, cx: &mut Context<Self>) {
        if let Phase::Welcome(w) = &mut self.phase {
            w.waiting = None;
            w.cancel = None;
            if let Some(b) = w.browse.as_mut() {
                b.busy = false;
            }
            if e != "Cancelled" {
                w.error = Some(e.into());
            }
        }
        cx.notify();
    }

    /// A folder of the drive opened (`None`: back up one).
    pub fn browse_to(&mut self, into: Option<String>, cx: &mut Context<Self>) {
        let Phase::Welcome(w) = &mut self.phase else {
            return;
        };
        let Some(b) = w.browse.as_mut() else { return };
        match into {
            Some(n) => b.path.push(n),
            None => {
                if b.path.pop().is_none() {
                    w.browse = None;
                    cx.notify();
                    return;
                }
            }
        }
        b.busy = true;
        w.error = None;
        let (api, token, path) = (b.api.clone(), b.grant.token.clone(), b.path.join("/"));
        cx.notify();
        let task = cx.background_spawn(async move {
            cloud::onedrive_folders(&api, &path, &token).map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                let Phase::Welcome(w) = &mut this.phase else {
                    return;
                };
                let Some(b) = w.browse.as_mut() else { return };
                b.busy = false;
                match r {
                    Ok(f) => b.folders = f,
                    Err(e) => w.error = Some(e.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The folder shown is the vault's (D-110): its file read there.
    pub fn browse_use(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Welcome(w) = &mut self.phase else {
            return;
        };
        let Some(b) = w.browse.as_mut() else { return };
        if b.path.is_empty() {
            w.error = Some(tr("Choose the folder that holds vault.cleis").into());
            cx.notify();
            return;
        }
        b.busy = true;
        let c = b.cloud;
        let folder = DriveFolder {
            id: b.path.join("/"),
            name: b.path.join(" / "),
        };
        let (api, grant) = (b.api.clone(), b.grant.clone());
        cx.notify();
        let task = cx.background_spawn(async move {
            match read_vault(c, &api, Some(&folder), &grant.token)? {
                Some((version, bytes, key)) => Ok(Found::Vault {
                    grant,
                    api,
                    folder: Some(folder),
                    version,
                    bytes,
                    key,
                }),
                None => Err("No Cleis vault in this folder".to_owned()),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let r = task.await;
            this.update_in(cx, |this, window, cx| this.found(c, r, window, cx))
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
        let mine = self.conflict_snapshot();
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
                    this.follow_conflicts(mine, cx);
                    this.keep_lists();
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
        let (mut u, sub) = Unlock::new(note.map(Into::into), window, cx);
        u.set_pin(crate::pairing::pin_path(&self.path).exists(), window, cx);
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
    // What every turn received, a turn begun again included.
    let mut received = 0;
    let mut tries = 0;
    while tries < 3 {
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
        let left = place.left_out();
        let merged = this
            .update(cx, |this, _| {
                this.session().map(|s| {
                    let r = s
                        .vault
                        .sync_with_place(cache, &left, true)
                        .map_err(|e| e.to_string());
                    // Shown at once, whatever happens to what is sent next.
                    if r.as_ref().map_or(true, |r| r.0.received > 0) {
                        crate::app::reload(s);
                    }
                    r
                })
            })
            .ok()
            .flatten()
            .ok_or_else(|| "Cleis is locked".to_owned())?;
        // The Library's files stay at the place (D-173): the phone does not read them, and
        // sends the pictures added on it.
        let (mut rep, kept, plan) = merged?;
        received += rep.received;
        rep.received = received;
        if !plan.put.is_empty() || !plan.drop.is_empty() {
            let (p, token) = (place.clone(), secret.token.clone());
            cx.background_spawn(async move { pieces(&p, &token, &plan) })
                .await?;
        }
        if rep.sent == 0 && !rep.created {
            return Ok((rep, kept, version));
        }
        let bytes = std::fs::read(cache).map_err(|e| e.to_string())?;
        let (p, token) = (place.clone(), secret.token.clone());
        match cx
            .background_spawn(async move { write(&p, &token, &bytes, version) })
            .await
        {
            Ok(()) if rep.more => {}
            Ok(()) => return Ok((rep, kept, None)),
            Err(RemoteError::Conflict) => tries += 1,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(tr("The place kept changing: try again").into())
}

/// The first launch (78d): "Add this phone".
pub fn welcome_screen(
    w: &Welcome,
    scan: Option<&crate::scan::Scan>,
    t: &crate::theme::Tokens,
    cx: &mut Context<MobileApp>,
) -> gpui_kit::Div {
    use crate::theme::*;
    if let Some(f) = &w.join {
        return crate::join::join_screen(f, t, cx);
    }
    if let Some(b) = &w.browse {
        return crate::join::browse_screen(b, w.error.clone(), t, cx);
    }
    if let Some(f) = &w.pair {
        return crate::pairing::pair_screen(f, t, cx);
    }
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
                .child(tr("Add this phone"))
                .test_support(),
        )
        .child(div().text_color(t.muted).child(tr(
            "On the computer: Settings › Devices › Add a phone. Scan the code it shows.",
        )))
        .child(crate::pairing::camera_box(scan, t, cx))
        .child(
            div()
                .id("m-pair-type")
                .py(px(4.))
                .flex()
                .justify_center()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(t.accent_text)
                .cursor_pointer()
                .child(tr("Type the code instead"))
                .on_click(cx.listener(|this, _, window, cx| this.open_pair(window, cx)))
                .test_support(),
        )
        .child(div().flex_1());
    if let Some(c) = w.waiting {
        d = d
            .child(
                div()
                    .id("m-welcome-waiting")
                    .text_color(t.muted)
                    .child(crate::trf!("Signing in with {} in the browser…", c.name()))
                    .test_support(),
            )
            .child(
                button("m-welcome-cancel", tr("Cancel").into())
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_open(cx)))
                    .test_support(),
            );
    } else {
        d = d
            .child(
                button("m-open-onedrive", tr("Open a vault from OneDrive").into())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_from(Cloud::Microsoft, false, window, cx)
                    }))
                    .test_support(),
            )
            .child(
                button("m-open-gdrive", tr("Open a vault from Google Drive").into())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_from(Cloud::Google, false, window, cx)
                    }))
                    .test_support(),
            )
            .child(
                div()
                    .flex()
                    .justify_center()
                    .gap(px(6.))
                    .text_size(TEXT_SM)
                    .text_color(t.faint)
                    .child(tr("In a folder of its own:"))
                    .child(
                        div()
                            .id("m-open-onedrive-folder")
                            .text_color(t.accent_text)
                            .cursor_pointer()
                            .child(tr("OneDrive"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_from(Cloud::Microsoft, true, window, cx)
                            }))
                            .test_support(),
                    )
                    .child("·")
                    .child(
                        div()
                            .id("m-open-gdrive-folder")
                            .text_color(t.accent_text)
                            .cursor_pointer()
                            .child(tr("Google Drive"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_from(Cloud::Google, true, window, cx)
                            }))
                            .test_support(),
                    ),
            )
            .child(
                button("m-join-org", tr("Join an organization").into())
                    .mt(px(6.))
                    .on_click(cx.listener(|this, _, window, cx| this.open_join(window, cx)))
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
                    .child(tr("Try with a demo vault"))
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
            .child(tr("Sync")),
    );
    let Some(p) = s.kept_at.as_ref() else {
        return d.child(
            div()
                .id("m-sync-none")
                .px(px(18.))
                .text_color(t.muted)
                .child(tr("This phone's vault is not synced. Open a vault from its place at the first launch."))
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
                0 => tr("Synced just now").to_owned(),
                1 => tr("Synced a minute ago").to_owned(),
                m if m < 60 => format!("Synced {m} minutes ago"),
                m => crate::trf!("Synced {} h ago", m / 60),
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
                tr("Kept in"),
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
            .child(tr("Sync now"))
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
            .child(tr("Stop syncing on this phone"))
            .on_click(cx.listener(|this, _, _, cx| this.stop_sync(cx)))
            .test_support(),
    )
}
