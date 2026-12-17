//! Open with › Fingerprint (78a, D-295). A key of this phone opens the vault (as a PIN's does,
//! `Vault::seal_for_device`); that key is sealed by the keystore behind the fingerprint
//! (`Secure.bioSeal`, a key the system forgets when a fingerprint is added) and kept beside the
//! vault in `<vault>.bio`: `{iv, wrapped, sealed}`. The unlock screen asks for the fingerprint
//! as it shows; the password stays below. The autofill and the widget read the same file
//! (`FillActivity`).
//!
//! The prompt answers later: `bioTake` is asked every 150 ms until it does ("ok:…",
//! "cancel:", "gone:", "err:…").

use crate::app::{MobileApp, Phase};
use crate::i18n::tr;
use crate::native::{b64, unb64};
use gpui_kit::{AppContext, Context, Window};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use zeroize::Zeroizing;

pub fn bio_path(vault: &Path) -> PathBuf {
    let mut p = vault.as_os_str().to_owned();
    p.push(".bio");
    PathBuf::from(p)
}

#[derive(Serialize, Deserialize)]
struct BioFile {
    iv: String,
    wrapped: String,
    sealed: String,
}

/// What the prompt was asked for.
pub enum BioWait {
    /// Turning it on: the vault's key for this phone, sealed by the phone key being made.
    Seal { sealed: String },
    /// Opening the vault.
    Open { sealed: String },
    /// A computer approved from the phone (78h): the fingerprint first, when it is on.
    Approve {
        org: usize,
        member: cleis_core::MemberId,
    },
}

/// "ready", "none" (no fingerprint in the phone's settings) or "absent".
pub fn state(app: &MobileApp) -> String {
    app.java
        .call("bioState", &[])
        .unwrap_or_else(|| "absent".into())
}

pub fn is_on(vault: &Path) -> bool {
    bio_path(vault).exists()
}

impl MobileApp {
    /// Security › Open with › Fingerprint: the fingerprint asked once to seal the key.
    pub fn bio_turn_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if state(self) != "ready" {
            if let Some(s) = self.session() {
                s.toast = Some(tr("Add a fingerprint in the phone's settings first").into());
            }
            cx.notify();
            return;
        }
        let Some(s) = self.session() else { return };
        let key: Zeroizing<[u8; 32]> = match seamline_crypto::random_bytes() {
            Ok(k) => Zeroizing::new(k),
            Err(_) => return,
        };
        let Ok(sealed) = s.vault.seal_for_device(&key) else {
            return;
        };
        let asked = self.java.call(
            "bioSeal",
            &[
                tr("Open Cleis with your fingerprint"),
                tr("Cancel"),
                &b64(&*key),
            ],
        );
        if asked.is_none() {
            return;
        }
        self.bio_wait = Some(BioWait::Seal {
            sealed: b64(&sealed),
        });
        self.bio_poll(window, cx);
    }

    /// Back to the password only.
    pub fn bio_turn_off(&mut self, cx: &mut Context<Self>) {
        let _ = std::fs::remove_file(bio_path(&self.path));
        self.java.call("bioForget", &[]);
        cx.notify();
    }

    /// The unlock screen's fingerprint, asked as it shows (and by its button).
    pub fn bio_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = std::fs::read(bio_path(&self.path))
            .ok()
            .and_then(|b| serde_json::from_slice::<BioFile>(&b).ok())
        else {
            return;
        };
        if self.bio_wait.is_some() {
            return;
        }
        let asked = self.java.call(
            "bioOpen",
            &[tr("Open Cleis"), tr("Use the password"), &f.iv, &f.wrapped],
        );
        if asked.is_none() {
            return;
        }
        if let Phase::Unlock(u) = &mut self.phase {
            u.bio_asked = true;
        }
        self.bio_wait = Some(BioWait::Open { sealed: f.sealed });
        self.bio_poll(window, cx);
    }

    /// Approve (78h): with Open with › Fingerprint, the fingerprint confirms it first.
    pub fn approve_checked(
        &mut self,
        org: usize,
        member: cleis_core::MemberId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let f = std::fs::read(bio_path(&self.path))
            .ok()
            .and_then(|b| serde_json::from_slice::<BioFile>(&b).ok());
        let Some(f) = f.filter(|_| self.bio_wait.is_none()) else {
            self.approve(org, member, cx);
            return;
        };
        if self
            .java
            .call(
                "bioOpen",
                &[tr("Approve this computer"), tr("Cancel"), &f.iv, &f.wrapped],
            )
            .is_none()
        {
            self.approve(org, member, cx);
            return;
        }
        self.bio_wait = Some(BioWait::Approve { org, member });
        self.bio_poll(window, cx);
    }

    /// At each drawing of the unlock screen: the fingerprint asked once.
    pub fn follow_bio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ask = matches!(&self.phase, Phase::Unlock(u) if u.bio && !u.bio_asked && !u.busy);
        if ask && self.bio_wait.is_none() {
            self.bio_open(window, cx);
        }
    }

    fn bio_poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let done = this
                    .update_in(cx, |this, window, cx| this.bio_tick(window, cx))
                    .unwrap_or(true);
                if done {
                    return;
                }
            }
        })
        .detach();
    }

    /// The prompt's answer, if it came; true once there is no more to wait for.
    fn bio_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.bio_wait.is_none() {
            return true;
        }
        let Some(answer) = self.java.call("bioTake", &[]) else {
            return false;
        };
        let Some(wait) = self.bio_wait.take() else {
            return true;
        };
        let (kind, rest) = answer.split_once(':').unwrap_or((answer.as_str(), ""));
        match (wait, kind) {
            (BioWait::Seal { sealed }, "ok") => {
                let (iv, wrapped) = rest.split_once(':').unwrap_or(("", ""));
                let f = BioFile {
                    iv: iv.into(),
                    wrapped: wrapped.into(),
                    sealed,
                };
                let ok = serde_json::to_vec(&f).ok().is_some_and(|b| {
                    crate::places::write_atomic(&bio_path(&self.path), &b).is_ok()
                });
                if let Some(s) = self.session() {
                    s.toast = Some(if ok {
                        tr("Cleis opens with your fingerprint").into()
                    } else {
                        tr("Not saved").into()
                    });
                }
            }
            (BioWait::Seal { .. }, "cancel") => {}
            (BioWait::Seal { .. }, _) => {
                if let Some(s) = self.session() {
                    s.toast = Some(crate::trf!("Fingerprint not set: {}", rest).into());
                }
            }
            (BioWait::Open { sealed }, "ok") => {
                let (Some(key), Some(sealed)) = (unb64(rest), unb64(&sealed)) else {
                    return true;
                };
                let Ok(key) = <[u8; 32]>::try_from(key.as_slice()) else {
                    return true;
                };
                let key = Zeroizing::new(key);
                let path = self.path.clone();
                if let Phase::Unlock(u) = &mut self.phase {
                    u.busy = true;
                }
                let task = cx.background_spawn(async move {
                    cleis_store::LockedVault::open(&path)
                        .and_then(|l| l.unlock_device(&key, &sealed))
                });
                cx.spawn_in(window, async move |this, cx| {
                    let r = task.await;
                    this.update_in(cx, |this, window, cx| match r {
                        Ok(v) => this.enter(v, window, cx),
                        Err(_) => {
                            // The vault's key changed since (a new password elsewhere).
                            let _ = std::fs::remove_file(bio_path(&this.path));
                            if let Phase::Unlock(u) = &mut this.phase {
                                u.busy = false;
                                u.bio = false;
                                u.error =
                                    Some(tr("The fingerprint no longer opens the vault").into());
                            }
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .detach();
            }
            (BioWait::Open { .. }, "gone") => {
                let _ = std::fs::remove_file(bio_path(&self.path));
                if let Phase::Unlock(u) = &mut self.phase {
                    u.bio = false;
                    u.error = Some(tr("A fingerprint was added: the password once").into());
                }
            }
            (BioWait::Open { .. }, "cancel") => {}
            (BioWait::Approve { org, member }, "ok") => self.approve(org, member, cx),
            (BioWait::Approve { .. }, "gone") => {
                let _ = std::fs::remove_file(bio_path(&self.path));
            }
            (BioWait::Approve { .. }, _) => {}
            (BioWait::Open { .. }, _) => {
                if let Phase::Unlock(u) = &mut self.phase {
                    u.error = Some(rest.to_owned().into());
                }
            }
        }
        cx.notify();
        true
    }
}
