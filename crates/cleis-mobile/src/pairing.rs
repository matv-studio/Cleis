//! This phone added from a computer of the vault (D-292, mockup 85a): the code typed (or
//! scanned), the computer found on the Wi-Fi by its beacons, the same three words on both
//! screens, then the vault received sealed to a key this phone made (`cleis_places::pair`).
//! Added, the phone chooses how it opens: a PIN of its own, or the vault's password.

use crate::app::{MobileApp, Phase};
use crate::i18n::tr;
use cleis_places::pair::{self, Code, Gift, Phone};
use cleis_store::{LockedVault, Vault};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Window};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zeroize::Zeroizing;

pub enum PairStage {
    Typing,
    /// Looking for the computer on the Wi-Fi.
    Looking,
    /// Both sides know the code: the words shown, Approve awaited on the computer.
    Asking {
        computer: String,
        words: [&'static str; 3],
    },
    Failed(SharedString),
}

type Met = Option<(String, [&'static str; 3])>;
type Done = Option<Result<Option<Gift>, String>>;

#[derive(Default)]
struct Shared {
    met: Met,
    done: Done,
}

pub struct PairForm {
    pub input: Entity<InputState>,
    pub stage: PairStage,
    stop: Arc<AtomicBool>,
    shared: Arc<Mutex<Shared>>,
}

impl Drop for PairForm {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The phone just added: the vault open, how it opens from now on still to choose.
pub struct Added {
    pub vault: Option<Vault>,
    /// The vault has a password (else it opens with nothing, D-96).
    pub password: bool,
    /// "A PIN" chosen: its box.
    pub pin: Option<Entity<InputState>>,
    pub error: Option<SharedString>,
    pub busy: bool,
    /// Where the vault is kept, as said under the choices (`OneDrive`).
    pub kept: Option<String>,
}

/// This phone as it introduces itself.
pub fn this_phone(vault: &Path) -> Phone {
    let os = match std::env::consts::OS {
        "android" => "Android",
        "ios" => "iOS",
        _ => "Android",
    };
    let model = if cfg!(target_os = "android") {
        std::process::Command::new("getprop")
            .arg("ro.product.model")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .filter(|m| !m.is_empty())
    } else {
        None
    };
    Phone {
        name: model.unwrap_or_else(|| {
            if os == "iOS" {
                "iPhone".into()
            } else {
                "Phone".into()
            }
        }),
        os: os.into(),
        device: crate::org::phone_device(vault),
    }
}

// ---------- PIN of this phone ----------

/// Where a PIN's sealed key is kept, beside the vault. The phone's own storage is closed to
/// other apps; unlike a computer's PIN (DPAPI, Keychain), its secret is not sealed by the
/// system yet, so the tries are counted here and the file goes after five wrong ones.
pub fn pin_path(vault: &Path) -> PathBuf {
    let mut p = vault.as_os_str().to_owned();
    p.push(".pin");
    PathBuf::from(p)
}

pub const PIN_TRIES: u8 = 5;

#[derive(Serialize, Deserialize)]
struct PinFile {
    salt: String,
    /// The secret mixed with the PIN; empty when the phone's keystore keeps it (`secret_ks`,
    /// D-295): the file copied off the phone then opens nothing, whatever the PIN.
    secret: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    secret_ks: String,
    sealed: String,
    kdf: seamline_crypto::KdfParams,
    tries_left: u8,
}

fn b64(b: &[u8]) -> String {
    data_encoding::BASE64.encode(b)
}

fn unb64(s: &str) -> Option<Vec<u8>> {
    data_encoding::BASE64.decode(s.as_bytes()).ok()
}

/// A PIN set for this phone: Argon2id of the PIN with a secret kept here (`derive_pin_key`),
/// the key that opens the vault sealed with it.
pub fn set_pin(
    vault_path: &Path,
    v: &Vault,
    pin: &str,
    kdf: seamline_crypto::KdfParams,
    java: &dyn crate::native::Java,
) -> Result<(), String> {
    let salt: [u8; 16] = seamline_crypto::random_bytes().map_err(|e| e.to_string())?;
    let secret: Zeroizing<[u8; 32]> =
        Zeroizing::new(seamline_crypto::random_bytes().map_err(|e| e.to_string())?);
    let key =
        seamline_crypto::derive_pin_key(pin, &salt, &secret, kdf).map_err(|e| e.to_string())?;
    let sealed = v.seal_for_device(&key).map_err(|e| e.to_string())?;
    let kept = crate::native::ks_seal(java, &*secret);
    let f = PinFile {
        salt: b64(&salt),
        secret: if kept.is_some() {
            String::new()
        } else {
            b64(&*secret)
        },
        secret_ks: kept.unwrap_or_default(),
        sealed: b64(&sealed),
        kdf,
        tries_left: PIN_TRIES,
    };
    let bytes = serde_json::to_vec(&f).map_err(|e| e.to_string())?;
    std::fs::write(pin_path(vault_path), bytes).map_err(|e| e.to_string())
}

pub enum PinError {
    Wrong {
        left: u8,
    },
    /// Too many wrong tries: the PIN is gone, the password opens the vault.
    Gone,
    Other(String),
}

/// The vault opened with this phone's PIN; a wrong one counted.
pub fn open_pin(
    vault_path: &Path,
    pin: &str,
    java: &dyn crate::native::Java,
) -> Result<Vault, PinError> {
    let p = pin_path(vault_path);
    let mut f: PinFile = std::fs::read(&p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or(PinError::Gone)?;
    let bad = || PinError::Other("This phone's PIN file is damaged".into());
    let salt: [u8; 16] = unb64(&f.salt)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(bad)?;
    let plain = if f.secret_ks.is_empty() {
        unb64(&f.secret)
    } else {
        crate::native::ks_open(java, &f.secret_ks)
    };
    let secret: Zeroizing<[u8; 32]> =
        Zeroizing::new(plain.and_then(|s| s.try_into().ok()).ok_or_else(bad)?);
    let sealed = unb64(&f.sealed).ok_or_else(bad)?;
    let key = seamline_crypto::derive_pin_key(pin, &salt, &secret, f.kdf)
        .map_err(|e| PinError::Other(e.to_string()))?;
    let locked = LockedVault::open(vault_path).map_err(|e| PinError::Other(e.to_string()))?;
    match locked.unlock_device(&key, &sealed) {
        Ok(v) => {
            if f.tries_left != PIN_TRIES {
                f.tries_left = PIN_TRIES;
                if let Ok(b) = serde_json::to_vec(&f) {
                    let _ = std::fs::write(&p, b);
                }
            }
            Ok(v)
        }
        Err(cleis_store::StoreError::WrongDeviceKey) => {
            f.tries_left = f.tries_left.saturating_sub(1);
            if f.tries_left == 0 {
                let _ = std::fs::remove_file(&p);
                return Err(PinError::Gone);
            }
            if let Ok(b) = serde_json::to_vec(&f) {
                let _ = std::fs::write(&p, b);
            }
            Err(PinError::Wrong { left: f.tries_left })
        }
        Err(e) => Err(PinError::Other(e.to_string())),
    }
}

// ---------- Pairing ----------

impl MobileApp {
    /// "Type the code instead" (or the camera's code): the box of the code.
    pub fn open_pair(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("XXXX-XXXX-XXXX-XXXX"));
        let sub = cx.subscribe_in(&input, window, |this, input, ev, window, cx| match ev {
            InputEvent::Change => {
                let now = input.read(cx).value().to_string();
                let shown = Code::typed(&now);
                if shown != now {
                    input.update(cx, |i, cx| i.set_value(shown, window, cx));
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.pair_continue(cx),
            _ => {}
        });
        self._subs.push(sub);
        input.update(cx, |i, cx| i.focus(window, cx));
        if let Phase::Welcome(w) = &mut self.phase {
            w.error = None;
            w.pair = Some(Box::new(PairForm {
                input,
                stage: PairStage::Typing,
                stop: Arc::new(AtomicBool::new(false)),
                shared: Arc::new(Mutex::new(Shared::default())),
            }));
        }
        cx.notify();
    }

    pub fn pair_cancel(&mut self, cx: &mut Context<Self>) {
        if let Phase::Welcome(w) = &mut self.phase {
            w.pair = None;
        }
        cx.notify();
    }

    /// Continue: the code read, the computer looked for, then the words, then the vault.
    pub fn pair_continue(&mut self, cx: &mut Context<Self>) {
        let phone = this_phone(&self.path);
        let port = self.pair_port;
        let Phase::Welcome(w) = &mut self.phase else {
            return;
        };
        let Some(f) = w.pair.as_mut() else { return };
        if matches!(f.stage, PairStage::Looking | PairStage::Asking { .. }) {
            return;
        }
        let typed = f.input.read(cx).value().to_string();
        let Some((at, code)) = pair::parse_scanned(&typed) else {
            f.stage = PairStage::Failed(tr("16 letters and digits, as on the computer").into());
            cx.notify();
            return;
        };
        f.stage = PairStage::Looking;
        f.stop = Arc::new(AtomicBool::new(false));
        f.shared = Arc::new(Mutex::new(Shared::default()));
        let (stop, shared) = (f.stop.clone(), f.shared.clone());
        std::thread::spawn(move || {
            let r = (|| {
                let at = match at {
                    Some(a) => a,
                    None => pair::find(&code, port, pair::LIFETIME, &stop)?,
                };
                let j = pair::join(at, &code, &phone)?;
                if let Ok(mut s) = shared.lock() {
                    s.met = Some((j.computer.clone(), j.words));
                }
                j.receive(&stop)
            })();
            if let Ok(mut s) = shared.lock() {
                s.done = Some(r);
            }
        });
        let stop = f.stop.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(go) = this.update(cx, |this, cx| this.pair_tick(cx)) else {
                    return;
                };
                if !go {
                    return;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// What the exchange brought since; whether to keep looking.
    fn pair_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Phase::Welcome(w) = &mut self.phase else {
            return false;
        };
        let Some(f) = w.pair.as_mut() else {
            return false;
        };
        let (met, done) = match f.shared.lock() {
            Ok(mut s) => (s.met.take(), s.done.take()),
            Err(_) => return false,
        };
        if let Some((computer, words)) = met {
            f.stage = PairStage::Asking { computer, words };
            cx.notify();
        }
        match done {
            None => true,
            Some(Ok(Some(gift))) => {
                let me = cx.entity().downgrade();
                cx.defer(move |cx| {
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| this.pair_received(gift, cx));
                    }
                });
                false
            }
            Some(Ok(None)) => {
                f.stage = PairStage::Failed(tr("The computer refused").into());
                cx.notify();
                false
            }
            Some(Err(e)) => {
                f.stage = if e == "Cancelled" {
                    PairStage::Typing
                } else {
                    PairStage::Failed(crate::i18n::tr_owned(&e).into())
                };
                cx.notify();
                false
            }
        }
    }

    /// The vault received: kept here with where it is kept, opened with this phone's key.
    fn pair_received(&mut self, gift: Gift, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let fail = |this: &mut Self, e: String, cx: &mut Context<Self>| {
            if let Phase::Welcome(w) = &mut this.phase
                && let Some(f) = w.pair.as_mut()
            {
                f.stage = PairStage::Failed(e.into());
            }
            cx.notify();
        };
        if let Err(e) = crate::places::write_atomic(&path, &gift.vault) {
            return fail(self, e, cx);
        }
        let kept = gift.place.as_ref().map(|p| p.cloud.storage().to_owned());
        if let Some(p) = &gift.place {
            let place = crate::places::Place {
                cloud: p.cloud,
                api: p.api.clone(),
                account: p.account.clone(),
                folder: p.folder.clone(),
                file: p.file.clone(),
                version: None,
                device: crate::org::phone_device(&path),
                last_sync: None,
                last_error: None,
                left: Vec::new(),
                left_at: 0,
            };
            crate::places::save(&path, &place);
            self.pending_secret = gift.secret.as_ref().map(|s| crate::places::Secret {
                token: s.token.clone(),
                key: String::new(),
                refresh: s.refresh.clone(),
                expires: s.expires,
            });
        }
        // A vault with no password opens with its key here (D-96), as one read from a place.
        if !gift.password {
            let k = serde_json::json!({
                "key": data_encoding::HEXLOWER.encode(&*gift.key),
                "sealed": b64(&gift.sealed),
            });
            let _ = crate::places::write_atomic(
                &crate::places::key_path(&path),
                k.to_string().as_bytes(),
            );
        }
        let opened =
            LockedVault::open(&path).and_then(|l| l.unlock_device(&gift.key, &gift.sealed));
        match opened {
            Ok(v) => {
                self.phase = Phase::Added(Box::new(Added {
                    vault: Some(v),
                    password: gift.password,
                    pin: None,
                    error: None,
                    busy: false,
                    kept,
                }));
                cx.notify();
            }
            Err(e) => fail(self, e.to_string(), cx),
        }
    }

    /// "A PIN": its box.
    pub fn added_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(tr("PIN (4 to 8 digits)"))
        });
        let sub = cx.subscribe_in(&input, window, |this, _, ev, window, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                this.added_pin_save(window, cx);
            }
        });
        self._subs.push(sub);
        input.update(cx, |i, cx| i.focus(window, cx));
        if let Phase::Added(a) = &mut self.phase {
            a.pin = Some(input);
            a.error = None;
        }
        cx.notify();
    }

    /// The PIN kept (Argon2id away from the interface), then the vault shown.
    pub fn added_pin_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let kdf = self.pin_kdf;
        let Phase::Added(a) = &mut self.phase else {
            return;
        };
        let Some(input) = a.pin.as_ref() else { return };
        let pin = input.read(cx).value().to_string();
        if !(4..=8).contains(&pin.len()) || !pin.chars().all(|c| c.is_ascii_digit()) {
            a.error = Some(tr("4 to 8 digits").into());
            cx.notify();
            return;
        }
        let Some(v) = a.vault.take() else { return };
        a.busy = true;
        cx.notify();
        let java = self.java.clone();
        let task = cx.background_spawn(async move {
            let r = set_pin(&path, &v, &pin, kdf, &*java);
            if r.is_ok() {
                // A PIN replaces opening with nothing (D-96).
                let _ = std::fs::remove_file(crate::places::key_path(&path));
            }
            (v, r)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (v, r) = task.await;
            this.update_in(cx, |this, window, cx| match r {
                Ok(()) => this.enter(v, window, cx),
                Err(e) => {
                    if let Phase::Added(a) = &mut this.phase {
                        a.vault = Some(v);
                        a.busy = false;
                        a.error = Some(e.into());
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// "Your password" (or nothing to type): the vault shown; the next opening asks for it.
    pub fn added_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Added(a) = &mut self.phase
            && let Some(v) = a.vault.take()
        {
            self.enter(v, window, cx);
        }
    }
}

impl MobileApp {
    /// The PIN tried: the vault shown, a wrong PIN counted, or the password asked once the PIN
    /// is gone.
    pub(crate) fn pin_tried(
        &mut self,
        r: Result<Vault, PinError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match r {
            Ok(v) => self.enter(v, window, cx),
            Err(e) => {
                if let Phase::Unlock(u) = &mut self.phase {
                    u.busy = false;
                    match e {
                        PinError::Wrong { left } => {
                            u.error = Some(if left == 1 {
                                tr("Wrong PIN · 1 try left").into()
                            } else {
                                crate::trf!("Wrong PIN · {} tries left", left).into()
                            });
                            u.password.update(cx, |i, cx| i.set_value("", window, cx));
                        }
                        PinError::Gone => {
                            u.set_pin(false, window, cx);
                            u.error = Some(tr("Too many wrong PINs: use the password").into());
                        }
                        PinError::Other(e) => u.error = Some(e.into()),
                    }
                }
                cx.notify();
            }
        }
    }
}

// ---------- Screens ----------

use gpui_kit::component::Sizable;
use gpui_kit::{Div, TestSupportExt, div, px};

fn big_button(
    id: &'static str,
    t: &crate::theme::Tokens,
    label: impl Into<SharedString>,
) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .h(px(48.))
        .rounded(crate::theme::RADIUS)
        .bg(t.raised)
        .flex()
        .items_center()
        .justify_center()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .cursor_pointer()
        .active(|d| d.bg(t.hover))
        .child(label.into())
}

fn title(id: &'static str, text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .id(id)
        .text_size(px(26.))
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .child(text.into())
        .test_support()
}

/// The first launch's camera frame (78d, D-294): what the camera sees, with the four corners of
/// the aim. Without a picture (no camera, refused, asked), a dashed frame: a tap asks again for
/// the camera, or opens the code's box.
pub fn camera_box(
    scan: Option<&crate::scan::Scan>,
    t: &crate::theme::Tokens,
    cx: &mut Context<MobileApp>,
) -> impl IntoElement {
    let frame = div()
        .id("m-pair-camera")
        .mx_auto()
        .my(px(8.))
        .size(px(190.))
        .rounded(px(18.))
        .overflow_hidden()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .text_color(t.muted)
        .cursor_pointer()
        .on_click(cx.listener(|this, _, window, cx| this.scan_tapped(window, cx)));
    let picture = scan.and_then(|s| s.image.clone());
    let Some(picture) = picture else {
        let label = match scan.map(|s| &s.cam) {
            Some(crate::scan::Cam::Asking) => tr("Allow the camera"),
            _ => tr("Camera"),
        };
        return frame
            .border_2()
            .border_dashed()
            .border_color(t.line)
            .child(label)
            .test_support();
    };
    // The aim: an L at each corner, 26 px long, 3 px thick, inset by 14 px.
    let corner = |top: bool, left: bool| {
        let (len, thick, inset) = (px(26.), px(3.), px(14.));
        let arm = |w, h| {
            div()
                .absolute()
                .w(w)
                .h(h)
                .rounded(px(2.))
                .bg(gpui_kit::white())
        };
        let mut c = div().absolute().size(len);
        c = if top { c.top(inset) } else { c.bottom(inset) };
        c = if left { c.left(inset) } else { c.right(inset) };
        let h = arm(len, thick);
        let v = arm(thick, len);
        let (h, v) = (
            if top { h.top_0() } else { h.bottom_0() },
            if top { v.top_0() } else { v.bottom_0() },
        );
        let (h, v) = if left {
            (h.left_0(), v.left_0())
        } else {
            (h.right_0(), v.right_0())
        };
        c.child(h).child(v)
    };
    frame
        .bg(gpui_kit::black())
        .child(
            gpui_kit::img(picture)
                .id("m-pair-picture")
                .absolute()
                .inset_0()
                .size_full()
                .rounded(px(18.))
                .test_support(),
        )
        .child(corner(true, true))
        .child(corner(true, false))
        .child(corner(false, true))
        .child(corner(false, false))
        .test_support()
}

/// Type the code, then Waiting for the computer with the three words.
pub fn pair_screen(f: &PairForm, t: &crate::theme::Tokens, cx: &mut Context<MobileApp>) -> Div {
    use crate::theme::TEXT_SM;
    use gpui_kit::component::input::Input;
    let shell = div()
        .flex_1()
        .flex()
        .flex_col()
        .px(px(24.))
        .pt(px(64.))
        .gap(px(12.));
    if let PairStage::Asking { computer, words } = &f.stage {
        return shell
            .child(div().flex_1())
            .child(title("m-pair-waiting", tr("Waiting for the computer")))
            .child(div().text_color(t.muted).child(crate::trf!(
                "Check that {} shows the same words, then approve there.",
                computer
            )))
            .child(
                div()
                    .id("m-pair-words")
                    .pt(px(8.))
                    .text_size(px(22.))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(words.join(" · "))
                    .test_support(),
            )
            .child(div().flex_1())
            .child(div().flex_1())
            .child(
                big_button("m-pair-cancel", t, tr("Cancel"))
                    .on_click(cx.listener(|this, _, _, cx| this.pair_cancel(cx)))
                    .test_support(),
            )
            .child(div().h(px(28.)));
    }
    let looking = matches!(f.stage, PairStage::Looking);
    shell
        .child(title("m-pair-title", tr("Type the code")))
        .child(
            div()
                .text_color(t.muted)
                .child(tr("As the computer shows it.")),
        )
        .child(
            div()
                .pt(px(8.))
                .font_family("Geist Mono")
                .child(Input::new(&f.input).id("m-pair-code").large()),
        )
        .when(looking, |d| {
            d.child(
                div()
                    .id("m-pair-looking")
                    .text_size(TEXT_SM)
                    .text_color(t.muted)
                    .child(tr("Looking for the computer on this Wi-Fi…"))
                    .test_support(),
            )
        })
        .when_some(
            match &f.stage {
                PairStage::Failed(e) => Some(e.clone()),
                _ => None,
            },
            |d, e| {
                d.child(
                    div()
                        .id("m-pair-error")
                        .text_size(TEXT_SM)
                        .text_color(t.danger)
                        .child(e)
                        .test_support(),
                )
            },
        )
        .child(div().flex_1())
        .child(
            div()
                .id("m-pair-continue")
                .w_full()
                .h(px(48.))
                .rounded(crate::theme::RADIUS)
                .bg(t.accent)
                .flex()
                .items_center()
                .justify_center()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(gpui_kit::white())
                .cursor_pointer()
                .child(if looking {
                    tr("Cancel")
                } else {
                    tr("Continue")
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if looking {
                        this.pair_cancel(cx);
                        this.open_pair(window, cx);
                    } else {
                        this.pair_continue(cx);
                    }
                }))
                .test_support(),
        )
        .child(div().h(px(28.)))
}

/// Phone added: how it opens from now on.
pub fn added_screen(a: &Added, t: &crate::theme::Tokens, cx: &mut Context<MobileApp>) -> Div {
    use crate::theme::TEXT_SM;
    use gpui_kit::component::input::Input;
    let mut d = div()
        .flex_1()
        .flex()
        .flex_col()
        .px(px(24.))
        .pt(px(64.))
        .gap(px(12.))
        .child(div().flex_1())
        .child(title("m-added-title", tr("Phone added")))
        .child(
            div()
                .text_color(t.muted)
                .child(tr("Your vault is on this phone. Open it with:")),
        );
    if let Some(pin) = &a.pin {
        d = d
            .child(
                div()
                    .pt(px(8.))
                    .child(Input::new(pin).id("m-added-pin-box").large()),
            )
            .child(
                div()
                    .id("m-added-pin-save")
                    .w_full()
                    .h(px(48.))
                    .rounded(crate::theme::RADIUS)
                    .bg(t.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(gpui_kit::white())
                    .cursor_pointer()
                    .child(if a.busy { "…" } else { tr("Continue") })
                    .on_click(cx.listener(|this, _, window, cx| this.added_pin_save(window, cx)))
                    .test_support(),
            );
    } else {
        d = d
            .child(
                big_button("m-added-pin", t, tr("A PIN"))
                    .mt(px(8.))
                    .on_click(cx.listener(|this, _, window, cx| this.added_pin(window, cx)))
                    .test_support(),
            )
            .child(if a.password {
                big_button("m-added-password", t, tr("Your password"))
                    .on_click(cx.listener(|this, _, window, cx| this.added_open(window, cx)))
                    .test_support()
            } else {
                big_button("m-added-nothing", t, tr("Nothing to type"))
                    .on_click(cx.listener(|this, _, window, cx| this.added_open(window, cx)))
                    .test_support()
            });
    }
    d.when_some(a.error.clone(), |d, e| {
        d.child(
            div()
                .id("m-added-error")
                .text_size(TEXT_SM)
                .text_color(t.danger)
                .child(e)
                .test_support(),
        )
    })
    .child(
        div()
            .text_size(TEXT_SM)
            .text_color(t.faint)
            .child(match &a.kept {
                Some(k) => crate::trf!(
                    "It syncs where the vault is kept ({}), and with your organizations.",
                    k
                ),
                None => tr("It syncs with your organizations.").into(),
            }),
    )
    .child(div().flex_1())
    .child(div().flex_1())
}

impl MobileApp {
    /// Captures (85a): `typing` (the code typed, the computer looked for), `asking` (the
    /// words), `added` (how it opens). No network.
    pub fn pair_demo(&mut self, what: &str, window: &mut Window, cx: &mut Context<Self>) {
        if what == "camera" {
            // What the camera sees: a QR-like pattern on a screen (read as nothing, no network).
            let si: crate::scan::StandIn = Default::default();
            if let Ok(mut f) = si.lock() {
                *f = Some(crate::scan::demo_frame());
            }
            self.camera_stand_in = Some(si);
            cx.notify();
            return;
        }
        if what == "added" {
            self.phase = Phase::Added(Box::new(Added {
                vault: None,
                password: true,
                pin: None,
                error: None,
                busy: false,
                kept: Some("OneDrive".into()),
            }));
            cx.notify();
            return;
        }
        self.open_pair(window, cx);
        if let Phase::Welcome(w) = &mut self.phase
            && let Some(f) = w.pair.as_mut()
        {
            f.input
                .update(cx, |i, cx| i.set_value("WQ7R-M4KX-2JHT-9P", window, cx));
            f.stage = match what {
                "asking" => PairStage::Asking {
                    computer: "Studio PC".into(),
                    words: ["harbor", "velvet", "seven"],
                },
                _ => PairStage::Looking,
            };
        }
        cx.notify();
    }
}
