//! Settings › Devices › Add a phone (D-292, mockup 85a): a code (and its QR) good for 5 minutes
//! and one phone; the phone that knows it shows the same three words; Approve sends it the vault
//! sealed to its own key, with where the vault is kept (`cleis_places::pair`).

use crate::app::{CleisApp, Session};
use crate::i18n::tr;
use crate::theme::*;
use crate::ui::*;
use cleis_places::pair::{self, Asking, Gift, GiftPlace, GiftSecret, Host, Phone};
use gpui_kit::TestSupportExt;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, SharedString, div, px};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The Library's files given with the vault to a phone, in bytes, at most.
const FILES_TO_PHONE: u64 = 200 << 20;

type Found = Arc<Mutex<Option<Result<Asking, String>>>>;

pub enum Stage {
    Waiting,
    /// A phone that knows the code; `asking` is taken by Approve or Refuse (`None` in the demo).
    Asking {
        phone: Phone,
        words: [&'static str; 3],
        asking: Option<Box<Asking>>,
    },
    Sending {
        phone: Phone,
    },
    Failed(SharedString),
}

pub struct AddPhone {
    pub code: String,
    pub payload: String,
    pub since: Instant,
    pub stage: Stage,
    stop: Arc<AtomicBool>,
    found: Found,
}

impl Drop for AddPhone {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl AddPhone {
    pub fn left(&self) -> Duration {
        pair::LIFETIME.saturating_sub(self.since.elapsed())
    }

    /// The demo's dialog: no network.
    pub fn demo(asking: bool) -> Self {
        let code = pair::Code::parse("WQ7R-M4KX-2JHT-9PZD").expect("demo code");
        Self {
            code: code.text(),
            payload: pair::payload(SocketAddr::from(([192, 168, 1, 24], 52731)), &code),
            since: Instant::now() - Duration::from_secs(8),
            stage: if asking {
                Stage::Asking {
                    phone: Phone {
                        name: "Pixel 8".into(),
                        os: "Android".into(),
                        device: "demo-phone".into(),
                    },
                    words: ["harbor", "velvet", "seven"],
                    asking: None,
                }
            } else {
                Stage::Waiting
            },
            stop: Arc::new(AtomicBool::new(true)),
            found: Arc::new(Mutex::new(None)),
        }
    }
}

/// A phone line of Settings › Devices.
pub fn is_phone(os: &str) -> bool {
    matches!(os, "Android" | "iOS" | "iPadOS")
}

impl CleisApp {
    /// Add a phone: a new code, this computer listening and sending its beacons.
    pub fn open_add_phone(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            if let Some(s) = self.session() {
                s.add_phone = Some(AddPhone::demo(false));
            }
            cx.notify();
            return;
        }
        let made = pair::Code::new().and_then(|c| Host::open(c, self.pair_beacon_to));
        let host = match made {
            Ok(h) => h,
            Err(e) => {
                if let Some(s) = self.session() {
                    s.toast = Some(e.into());
                }
                cx.notify();
                return;
            }
        };
        let name = crate::org::computer_name();
        let at = if self.pair_beacon_to.is_some() {
            SocketAddr::from(([127, 0, 0, 1], host.port()))
        } else {
            host.address()
        };
        let stop = Arc::new(AtomicBool::new(false));
        let found: Found = Arc::new(Mutex::new(None));
        let a = AddPhone {
            code: host.code().text(),
            payload: pair::payload(at, host.code()),
            since: Instant::now(),
            stage: Stage::Waiting,
            stop: stop.clone(),
            found: found.clone(),
        };
        std::thread::spawn({
            let (stop, found) = (stop.clone(), found.clone());
            move || listen(host, &name, &stop, &found)
        });
        if let Some(s) = self.session() {
            s.add_phone = Some(a);
        }
        // The countdown and the phone that came.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(()) = this.update(cx, |this, cx| this.add_phone_tick(cx)) else {
                    return;
                };
            }
        })
        .detach();
        cx.notify();
    }

    fn add_phone_tick(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(a) = s.add_phone.as_mut() else {
            return;
        };
        let got = a.found.lock().ok().and_then(|mut f| f.take());
        match got {
            Some(Ok(asking)) => {
                a.stage = Stage::Asking {
                    phone: asking.phone.clone(),
                    words: asking.words,
                    asking: Some(Box::new(asking)),
                };
            }
            Some(Err(e)) => a.stage = Stage::Failed(tr_err(&e)),
            None => {
                if let Stage::Asking {
                    asking: Some(x), ..
                } = &a.stage
                    && x.gone()
                {
                    a.stage = Stage::Failed(tr("The phone cancelled").into());
                } else if matches!(a.stage, Stage::Waiting) && a.left().is_zero() {
                    a.stage = Stage::Failed(tr("The code expired").into());
                }
            }
        }
        cx.notify();
    }

    pub fn close_add_phone(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.session()
            && let Some(mut a) = s.add_phone.take()
            && let Stage::Asking {
                asking: Some(x), ..
            } = std::mem::replace(&mut a.stage, Stage::Waiting)
        {
            (*x).refuse();
        }
        cx.notify();
    }

    /// Approve: the phone's line written, the vault copied and sent sealed to the phone's key.
    pub fn approve_phone(&mut self, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let demo = self.demo;
        let Some(s) = self.session() else { return };
        let Some(a) = s.add_phone.as_mut() else {
            return;
        };
        let Stage::Asking { phone, asking, .. } = std::mem::replace(&mut a.stage, Stage::Waiting)
        else {
            return;
        };
        let Some(asking) = asking.filter(|_| !demo) else {
            s.add_phone = None;
            s.toast = Some(crate::trf!("{} added", phone.name).into());
            cx.notify();
            return;
        };
        let gift = gift_for(s, &path, &phone);
        let Some(a) = s.add_phone.as_mut() else {
            return;
        };
        let gift = match gift {
            Ok(g) => g,
            Err(e) => {
                a.stage = Stage::Failed(e.into());
                cx.notify();
                return;
            }
        };
        a.stage = Stage::Sending {
            phone: phone.clone(),
        };
        let task = cx.background_spawn(async move { (*asking).approve(&gift) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    match r {
                        Ok(()) => {
                            s.add_phone = None;
                            s.toast = Some(crate::trf!("{} added", phone.name).into());
                        }
                        Err(e) => {
                            if let Some(a) = s.add_phone.as_mut() {
                                a.stage = Stage::Failed(tr_err(&e));
                            }
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

fn tr_err(e: &str) -> SharedString {
    crate::i18n::tr_dynamic(e).into()
}

/// The listening thread: a beacon each second, a look for a phone five times a second.
fn listen(mut host: Host, name: &str, stop: &AtomicBool, found: &Found) {
    let mut last = Instant::now() - Duration::from_secs(2);
    while !stop.load(Ordering::Relaxed) {
        if last.elapsed() >= Duration::from_secs(1) {
            host.beacon();
            last = Instant::now();
        }
        match host.poll(name) {
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Ok(Some(a)) => {
                if let Ok(mut f) = found.lock() {
                    *f = Some(Ok(a));
                }
                return;
            }
            Err(e) => {
                if let Ok(mut f) = found.lock() {
                    *f = Some(Err(e));
                }
                return;
            }
        }
    }
}

/// What the phone receives: the vault with its line, a key of its own, and the place.
fn gift_for(s: &mut Session, path: &std::path::Path, phone: &Phone) -> Result<Gift, String> {
    let now = cleis_core::now();
    s.vault
        .put_device(&cleis_core::device::Device {
            id: phone.device.clone(),
            name: phone.name.clone(),
            os: phone.os.clone(),
            version: String::new(),
            first_seen: now,
            last_seen: now,
            forgotten: false,
        })
        .map_err(|e| e.to_string())?;
    let key: [u8; 32] = seamline_crypto::random_bytes().map_err(|e| e.to_string())?;
    let sealed = s.vault.seal_for_device(&key).map_err(|e| e.to_string())?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".phone");
    let tmp = std::path::PathBuf::from(tmp);
    let _ = std::fs::remove_file(&tmp);
    // 22/12/2026 (audit): the Stack's files go too while they are few; many of them would not
    // fit in what a phone takes at once (they stay on the computers and at the place).
    let files = cleis_store::LeftOut {
        kinds: vec!["blob".into()],
        at: 0,
    };
    let many = s.vault.files_size().map_err(|e| e.to_string())? > FILES_TO_PHONE;
    s.vault
        .copy_to_leaving(&tmp, many.then_some(&files))
        .map_err(|e| e.to_string())?;
    let vault = std::fs::read(&tmp).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&tmp);
    let vault = vault?;
    let (place, secret) = match &s.sync.remote {
        Some(
            r @ crate::remote::RemotePlace::OneDrive {
                path,
                api,
                account,
                folder,
            },
        ) => (
            r.cloud().map(|c| GiftPlace {
                cloud: c,
                api: api.clone(),
                account: account.clone(),
                folder: folder.clone(),
                file: path.clone(),
            }),
            true,
        ),
        Some(
            r @ crate::remote::RemotePlace::GoogleDrive {
                name,
                api,
                account,
                folder,
            },
        ) => (
            r.cloud().map(|c| GiftPlace {
                cloud: c,
                api: api.clone(),
                account: account.clone(),
                folder: folder.clone(),
                file: name.clone(),
            }),
            true,
        ),
        _ => (None, false),
    };
    let secret = secret.then(|| {
        let x = s.sync.secret(&s.vault);
        GiftSecret {
            token: x.token,
            refresh: x.refresh,
            expires: x.expires,
        }
    });
    Ok(Gift {
        vault,
        key: zeroize::Zeroizing::new(key),
        sealed,
        password: s.vault.has_password().unwrap_or(true),
        place,
        secret,
    })
}

fn close_x(cx: &mut Context<CleisApp>, t: &Tokens) -> impl IntoElement {
    div()
        .id("add-phone-close")
        .size(px(24.))
        .rounded(RADIUS_SM)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|d| d.bg(t.surface_hover))
        .child(icon("x", 15., t.text_muted))
        .on_click(cx.listener(|this, _, _, cx| this.close_add_phone(cx)))
        .test_support()
}

pub fn dialog(s: &Session, t: &Tokens, cx: &mut Context<CleisApp>) -> Option<Div> {
    let a = s.add_phone.as_ref()?;
    let words_line = |w: &[&str; 3]| {
        div()
            .id("add-phone-words")
            .text_size(TEXT_XL)
            .font_weight(W_STRONG)
            .child(w.join(" · "))
            .test_support()
    };
    let body = match &a.stage {
        Stage::Waiting | Stage::Failed(_) => {
            let left = a.left().as_secs();
            let failed = match &a.stage {
                Stage::Failed(e) => Some(e.clone()),
                _ => None,
            };
            dialog_box(t)
                .id("add-phone")
                .w(px(520.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .text_size(TEXT_LG)
                                .font_weight(W_MEDIUM)
                                .child(tr("Add a phone")),
                        )
                        .child(close_x(cx, t)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(20.))
                        .items_center()
                        .child(
                            div()
                                .id("add-phone-qr")
                                .flex_none()
                                .child(super::security::qr(t, &a.payload))
                                .test_support(),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_color(t.text_muted)
                                        .child(tr(
                                            "On the phone, in Cleis: Add this phone, then scan the code, or type it:",
                                        )),
                                )
                                .child(
                                    div()
                                        .id("add-phone-code")
                                        .font_family(FONT_MONO)
                                        .text_size(TEXT_XL)
                                        .font_weight(W_STRONG)
                                        .child(a.code.clone())
                                        .test_support(),
                                )
                                .child(match failed {
                                    Some(e) => div()
                                        .id("add-phone-error")
                                        .flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .text_size(TEXT_SM)
                                        .text_color(t.danger_text)
                                        .child(e)
                                        .child(
                                            button("add-phone-again", t, BtnKind::Ghost, true)
                                                .child(tr("New code"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.close_add_phone(cx);
                                                    this.open_add_phone(cx);
                                                }))
                                                .test_support(),
                                        )
                                        .test_support(),
                                    None => div()
                                        .id("add-phone-waiting")
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .text_size(TEXT_SM)
                                        .text_color(t.text_muted)
                                        .child(div().size(px(7.)).rounded_full().bg(t.success_text))
                                        .child(crate::trf!(
                                            "Waiting for the phone · {}",
                                            format!("{}:{:02}", left / 60, left % 60)
                                        ))
                                        .test_support(),
                                }),
                        ),
                )
                .child(
                    div()
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(t.line)
                        .text_size(TEXT_SM)
                        .text_color(t.text_muted)
                        .child(tr(
                            "Both on the same Wi-Fi. The phone gets a key of its own; the vault goes over encrypted.",
                        )),
                )
        }
        Stage::Asking { phone, words, .. } => dialog_box(t)
            .id("add-phone-asking")
            .child(
                div()
                    .text_size(TEXT_LG)
                    .font_weight(W_MEDIUM)
                    .child(crate::trf!("{} asks to join", phone.name)),
            )
            .child(
                div()
                    .text_color(t.text_muted)
                    .child(tr("Check that the phone shows the same words:")),
            )
            .child(words_line(words))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        button("add-phone-refuse", t, BtnKind::Default, false)
                            .child(tr("Refuse"))
                            .on_click(cx.listener(|this, _, _, cx| this.close_add_phone(cx)))
                            .test_support(),
                    )
                    .child(
                        button("add-phone-approve", t, BtnKind::Primary, false)
                            .child(tr("Approve"))
                            .on_click(cx.listener(|this, _, _, cx| this.approve_phone(cx)))
                            .test_support(),
                    ),
            ),
        Stage::Sending { phone } => dialog_box(t)
            .id("add-phone-sending")
            .child(
                div()
                    .text_size(TEXT_LG)
                    .font_weight(W_MEDIUM)
                    .child(crate::trf!("{} asks to join", phone.name)),
            )
            .child(
                div()
                    .text_color(t.text_muted)
                    .child(tr("Sending the vault…")),
            ),
    };
    Some(scrim(t).child(body.test_support()))
}
