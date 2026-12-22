//! Organization scenario against a real `seamline-server` on 127.0.0.1, two windows: Lea (first
//! admin) and Hugo (invited member).
//!
//! Lea creates her vault with the server's first invitation code, makes a space, invites Hugo;
//! Hugo joins with the code and receives the space's items once Lea's app wraps the key for him.
//! Lea requires a verification code: Hugo sets one up. Lea checks the activity log, then
//! removes Hugo, whose app forgets the space.

use cleis_app::app::{CleisApp, Phase, Tab};
use cleis_app::theme;
use cleis_core::org::AccessWith;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowHandle, WindowOptions,
    base::Root, px, size,
};
use std::path::{Path, PathBuf};

fn open(cx: &mut TestAppContext, path: &Path) -> (WindowHandle<Root>, Entity<CleisApp>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        // Animations at their end state: elements are where the test clicks.
        cx.set_reduce_motion(true);
        theme::apply(&theme::Appearance::default(), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(1440.), px(2000.)),
            })),
            ..Default::default()
        };
        let path = path.to_owned();
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| {
                let mut a = CleisApp::new(path, None, window, cx);
                a.no_shortcuts = true;
                a.autofill.dry_run = Some(vec![]);
                a
            })
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    })
}

fn act(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App),
) {
    cx.update_window(h.into(), |_, w, cx| f(w, cx)).unwrap();
    cx.run_until_parked();
}

/// A server in its own thread and runtime.
fn server(dir: PathBuf) -> (String, String) {
    let code = seamline_server::App::init(&dir, "Example Studio", &[]).unwrap();
    let app = seamline_server::App::open(&dir).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(l.local_addr().unwrap().to_string()).unwrap();
            seamline_server::serve(app, l, std::future::pending())
                .await
                .unwrap();
        });
    });
    (rx.recv().unwrap(), code)
}

/// Runs syncs until the app has nothing left to do with the server.
/// Lot 74 (D-249): a settings page holds several former pages; `settings-body` scrolls until
/// the element `id` shows.
fn reveal(cx: &mut TestAppContext, h: WindowHandle<Root>, id: &str) {
    for _ in 0..40 {
        let key = gpui_kit::SharedString::from(id.to_owned());
        let step = cx
            .update_window(h.into(), move |_, w, _| {
                let Some(e) = w.try_find(key) else {
                    return 0.;
                };
                let Some(body) = w.try_find("settings-body").map(|b| b.bounds()) else {
                    return 0.;
                };
                let b = e.bounds();
                if b.origin.y < body.origin.y {
                    200.
                } else if b.origin.y + b.size.height > body.origin.y + body.size.height {
                    -200.
                } else {
                    0.
                }
            })
            .unwrap();
        if step == 0. {
            return;
        }
        act(cx, h, |w, cx| {
            w.scroll(
                "settings-body",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(step),
                )),
                cx,
            )
        });
    }
}

fn window_has(cx: &mut TestAppContext, h: WindowHandle<Root>, id: &str) -> bool {
    let id = gpui_kit::SharedString::from(id.to_owned());
    cx.update_window(h.into(), move |_, w, _| w.try_find(id).is_some())
        .unwrap()
}

fn sync(cx: &mut TestAppContext, app: &Entity<CleisApp>) {
    for _ in 0..4 {
        app.update(cx, |a, cx| a.org_sync(None, cx));
        cx.run_until_parked();
    }
}

fn session<R>(
    cx: &mut TestAppContext,
    app: &Entity<CleisApp>,
    f: impl FnOnce(&cleis_app::app::Session) -> R,
) -> R {
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => f(s),
        _ => panic!("not unlocked"),
    })
}

/// The invitation's look-up, asked 350 ms after the last letter typed.
fn looked_up(cx: &mut TestAppContext) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
}

fn first_launch(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    addr: &str,
    code: &str,
    name: Option<&str>,
) {
    act(cx, h, |w, cx| w.click("org-server", cx));
    act(cx, h, |w, cx| {
        w.click("org-address", cx);
        w.input(addr, cx);
        w.click("org-code", cx);
        w.input(code, cx);
    });
    // The invitation is read once the typing pauses (03/12/2026).
    looked_up(cx);
    if let Some(n) = name {
        act(cx, h, |w, cx| {
            w.click("org-name", cx);
            w.input(n, cx);
            // D-184: an e-mail when the invitation brings none.
            w.click("org-email", cx);
            w.input("member@example-studio.com", cx);
        });
    }
    act(cx, h, |w, cx| {
        w.click("new-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("confirm-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("create", cx);
    });
    // The recovery key shown once after the creation (D-76).
    act(cx, h, |w, cx| w.click("recovery-key-done", cx));
}

#[gpui_kit::test]
fn organization_admin_and_member(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));

    // Lea: first launch with the server's first code (no name in it: she types hers).
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    session(cx, &lea, |s| {
        let o = s.org.as_ref().expect("joined");
        assert_eq!(o.m.name, "Example Studio");
    });
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let o = s.org.as_ref().unwrap();
        assert!(o.error.is_none(), "{:?}", o.error);
        let st = o.state.as_ref().unwrap();
        assert_eq!(st.me.role, cleis_core::org::SUPER_ADMIN);
        assert!(
            st.org.org_public.is_some(),
            "organization key made by the first admin"
        );
        assert!(o.org_key.is_some());
    });

    // New space from the sidebar.
    act(cx, lh, |w, cx| w.click("new-space", cx));
    act(cx, lh, |w, cx| {
        w.click("space-name", cx);
        w.input("General", cx);
        w.click("space-create", cx);
    });
    sync(cx, &lea);
    let general = session(cx, &lea, |s| {
        let o = s.org.as_ref().unwrap();
        let st = o.state.as_ref().unwrap();
        assert_eq!(st.spaces.len(), 1);
        assert_eq!(o.space_name(st.spaces[0].id), "General");
        st.spaces[0].id
    });
    // An item in it, sent at the next sync.
    lea.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            let mut e = cleis_core::Entry::new(general, "Figma");
            e.username = "design@example-studio.com".into();
            e.password = "figma-pass-2026".into();
            s.vault.put_entry(&e).unwrap();
        }
    });
    sync(cx, &lea);
    session(cx, &lea, |s| {
        assert_eq!(
            s.org.as_ref().unwrap().state.as_ref().unwrap().spaces[0].items,
            1
        )
    });

    // Invitation from Settings › Members.
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        // D-305 (mockup 98a): no choice of spaces; every space not reserved is given.
        assert!(w.try_find(format!("inv-sp-{general}")).is_none());
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org
            .as_ref()
            .unwrap()
            .ui
            .invite_code
            .clone()
            .expect("code shown")
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    sync(cx, &lea);
    session(cx, &lea, |s| {
        assert_eq!(
            s.org
                .as_ref()
                .unwrap()
                .state
                .as_ref()
                .unwrap()
                .invites
                .len(),
            1
        )
    });

    // Hugo joins: his name comes with the invitation.
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        assert_eq!(st.me.name, "Hugo Bernard");
        assert!(s.entries.iter().all(|e| e.space != general), "no key yet");
    });
    // Lea's app wraps the space key for him; Hugo receives the item.
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let f = s
            .entries
            .iter()
            .find(|e| e.name == "Figma")
            .expect("shared item");
        assert_eq!(f.password, "figma-pass-2026");
        assert_eq!(f.space, general);
    });

    // Reserved space (D-61) from the sidebar dialog: hidden from Hugo until Lea, a Super Admin,
    // gives it to him; then his app gets its key from Lea's.
    act(cx, lh, |w, cx| w.click("tab-Vault", cx));
    act(cx, lh, |w, cx| w.click("new-space", cx));
    act(cx, lh, |w, cx| {
        w.click("space-name", cx);
        w.input("Accounting", cx);
        w.click("space-reserved", cx);
        w.click("space-create", cx);
    });
    sync(cx, &lea);
    let acc = session(cx, &lea, |s| {
        let sv = s
            .org
            .as_ref()
            .unwrap()
            .state
            .as_ref()
            .unwrap()
            .spaces
            .iter()
            .find(|x| x.reserved)
            .cloned()
            .expect("reserved space");
        assert_eq!(sv.mode, cleis_core::org::SpaceMode::EndToEnd);
        sv.id
    });
    // D-207: Lea owns it, and her app leaves its copy for the Super Admin key.
    sync(cx, &lea);
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        let sv = st.spaces.iter().find(|x| x.id == acc).unwrap();
        assert_eq!(sv.owner, Some(st.me.id));
        assert!(sv.escrowed, "copy for the Super Admin key");
        assert!(sv.escrow.is_none(), "not given while she owns it");
    });
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(
            s.org
                .as_ref()
                .unwrap()
                .state
                .as_ref()
                .unwrap()
                .spaces
                .iter()
                .all(|x| x.id != acc)
        )
    });
    let hugo_member = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.member);
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    // Mockup 98d: + Reserved shows on the member's row under the pointer.
    act(cx, lh, |w, cx| w.hover(format!("member-{hugo_member}"), cx));
    act(cx, lh, |w, cx| w.click(format!("spaces-{hugo_member}"), cx));
    act(cx, lh, |w, cx| {
        w.click(format!("msp-{hugo_member}-{acc}"), cx)
    });
    // The menu stays open for several spaces; a click outside closes it (audit U-2).
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    session(cx, &lea, |s| {
        assert!(s.org.as_ref().unwrap().ui.menu.is_none());
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(
            s.spaces
                .iter()
                .any(|x| x.id == acc && x.name == "Accounting"),
            "key received"
        )
    });

    // Detail "Everything" (lower on the page: set directly), then Hugo copies the item: the log
    // keeps who, what, and the item's name sealed for the admins.
    lea.update(cx, |a, cx| {
        a.org_set_policy(|p| p.detail = cleis_core::org::LogDetail::Everything, cx)
    });
    cx.run_until_parked();
    sync(cx, &hugo);
    let figma = session(cx, &hugo, |s| {
        s.entries.iter().find(|e| e.name == "Figma").unwrap().id
    });
    // Its row first: the copy buttons show on the selected row.
    act(cx, hh, |w, cx| {
        w.click_at(
            format!("row-{figma}"),
            gpui_kit::point(px(30.), px(10.)),
            cx,
        )
    });
    act(cx, hh, |w, cx| w.click(format!("cu-{figma}"), cx));
    cx.run_until_parked();

    // Policy: verification code required. Hugo is asked to set one up at his next sign-in.
    act(cx, lh, |w, cx| w.click("set-Security policy", cx));
    act(cx, lh, |w, cx| w.click("code-req-1", cx));
    sync(cx, &lea);
    // D-177: the organization's items given to one paste only, for every member (on by
    // default since 07/12/2026: turned off, then on again).
    session(cx, &hugo, |s| {
        let p = s.org.as_ref().unwrap().policy().unwrap();
        assert!(p.clear_after_paste);
    });
    act(cx, lh, |w, cx| w.click("sub-Autofill and clipboard", cx));
    act(cx, lh, |w, cx| w.click("pol-paste", cx));
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let p = s.org.as_ref().unwrap().policy().unwrap();
        assert!(!p.clear_after_paste);
    });
    act(cx, lh, |w, cx| w.click("pol-paste", cx));
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let p = s.org.as_ref().unwrap().policy().unwrap();
        assert!(p.clear_after_paste);
    });
    hugo.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(o) = s.org.as_mut()
        {
            o.token = None;
        }
    });
    sync(cx, &hugo);
    let secret = session(cx, &hugo, |s| {
        s.org
            .as_ref()
            .unwrap()
            .code
            .as_ref()
            .and_then(|c| c.secret.clone())
            .expect("set-up dialog")
    });
    let now = cleis_core::now();
    let code_now = cleis_core::totp::Totp::from_base32(&secret)
        .unwrap()
        .code_at(now);
    act(cx, hh, |w, cx| {
        w.click("srv-code", cx);
        w.input(&code_now, cx);
        w.click("srv-code-ok", cx);
    });
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let o = s.org.as_ref().unwrap();
        assert!(o.code.is_none());
        assert!(o.error.is_none(), "{:?}", o.error);
        assert!(o.state.as_ref().unwrap().me.two_fa);
    });

    // Activity: Lea sees Hugo's copy with the item's name.
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("tab-Activity", cx));
    session(cx, &lea, |s| {
        assert_eq!(s.tab, Tab::Activity);
        let o = s.org.as_ref().unwrap();
        let page = o.ui.log.as_ref().expect("log loaded");
        let copy = page
            .events
            .iter()
            .find(|e| e.action == cleis_core::org::Action::Copied)
            .expect("copy written");
        let k = o.org_key.as_ref().unwrap();
        let d = seamline_crypto::open_from(
            k,
            cleis_core::org::DETAIL_CONTEXT,
            copy.detail.as_ref().unwrap(),
        )
        .unwrap();
        let d: cleis_core::org::EventDetail = serde_json::from_slice(&d).unwrap();
        assert_eq!(d.item, "Figma");
        assert!(
            page.events
                .iter()
                .any(|e| e.action == cleis_core::org::Action::Joined)
        );
    });
    act(cx, lh, |w, cx| w.click("log-verify", cx));
    session(cx, &lea, |s| {
        let i = s
            .org
            .as_ref()
            .unwrap()
            .state
            .as_ref()
            .unwrap()
            .integrity
            .clone()
            .unwrap();
        assert!(i.intact, "{i:?}");
    });

    // One administrator role (07/12/2026): Lea makes Hugo Admin (Super Admin underneath) from
    // his row's menu; both stay Admin.
    let lea_id = session(cx, &lea, |s| s.org.as_ref().unwrap().m.member);
    let hugo_id0 = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.member);
    let _ = lea_id;
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    reveal(cx, lh, &format!("more-{hugo_id0}"));
    act(cx, lh, |w, cx| w.click(format!("more-{hugo_id0}"), cx));
    assert!(!window_has(cx, lh, &format!("transfer-{hugo_id0}")));
    act(cx, lh, |w, cx| w.click(format!("mksuper-{hugo_id0}"), cx));
    act(cx, lh, |w, cx| w.click("confirm-ok", cx));
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &lea, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        assert_eq!(st.me.role, cleis_core::org::SUPER_ADMIN);
    });
    session(cx, &hugo, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        assert_eq!(st.me.role, cleis_core::org::SUPER_ADMIN);
    });
    // A member still in the old Admin role (an older Cleis) is made Admin by the first one
    // who opens the organization.
    lea.update(cx, |a, cx| {
        a.org_member(
            cleis_core::org::MemberChange {
                member: hugo_id0,
                role: Some(cleis_core::org::ADMIN.into()),
                ..Default::default()
            },
            cx,
        )
    });
    cx.run_until_parked();
    lea.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            s.promoted.clear();
        }
    });
    sync(cx, &lea);
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        let h = st.members.iter().find(|m| m.id == hugo_id0).unwrap();
        assert_eq!(h.role, cleis_core::org::SUPER_ADMIN);
    });
    // Hugo is Admin now: back to Member before he is removed.
    lea.update(cx, |a, cx| {
        a.org_member(
            cleis_core::org::MemberChange {
                member: hugo_id0,
                role: Some("member".into()),
                ..Default::default()
            },
            cx,
        )
    });
    cx.run_until_parked();

    // Settings › Spaces: a space renamed and an empty one deleted.
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    reveal(cx, lh, &format!("rename-{general}"));
    act(cx, lh, |w, cx| w.click(format!("rename-{general}"), cx));
    act(cx, lh, |w, cx| {
        w.click("rename-space", cx);
        w.press("ctrl-a", cx);
        w.input("Shared", cx);
        w.click("rename-go", cx);
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(
            s.spaces
                .iter()
                .any(|x| x.id == general && x.name == "Shared"),
            "renamed for everyone"
        )
    });
    act(cx, lh, |w, cx| w.click("spaces-new-vault", cx));
    act(cx, lh, |w, cx| {
        w.click("space-name", cx);
        w.input("Temp", cx);
        w.click("space-create", cx);
    });
    sync(cx, &lea);
    let temp = session(cx, &lea, |s| {
        s.spaces.iter().find(|x| x.name == "Temp").unwrap().id
    });
    act(cx, lh, |w, cx| w.click(format!("delspace-{temp}"), cx));
    act(cx, lh, |w, cx| w.click("del-space-go", cx));
    sync(cx, &lea);
    session(cx, &lea, |s| {
        assert!(s.spaces.iter().all(|x| x.id != temp));
        assert!(
            s.org
                .as_ref()
                .unwrap()
                .state
                .as_ref()
                .unwrap()
                .spaces
                .iter()
                .all(|x| x.id != temp)
        );
    });

    // Lea removes Hugo: his app forgets the space; the space is marked for re-encryption.
    let hugo_id = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.member);
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    reveal(cx, lh, &format!("more-{hugo_id}"));
    act(cx, lh, |w, cx| w.click(format!("more-{hugo_id}"), cx));
    act(cx, lh, |w, cx| w.click(format!("revoke-{hugo_id}"), cx));
    act(cx, lh, |w, cx| w.click("confirm-ok", cx));
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(s.org.is_none(), "removed");
        assert!(s.entries.iter().all(|e| e.name != "Figma"));
    });

    // Re-encryption from Settings › Encryption, to end-to-end.
    act(cx, lh, |w, cx| w.click("set-Security policy", cx));
    session(cx, &lea, |s| {
        assert!(s.org.as_ref().unwrap().state.as_ref().unwrap().spaces[0].needs_rekey)
    });
    act(cx, lh, |w, cx| w.click(format!("mode-{general}-1"), cx));
    act(cx, lh, |w, cx| w.click("reencrypt", cx));
    act(cx, lh, |w, cx| w.click("rk-backup", cx));
    act(cx, lh, |w, cx| w.click("rk-go", cx));
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let sv = &s.org.as_ref().unwrap().state.as_ref().unwrap().spaces[0];
        assert_eq!(sv.key_gen, 2);
        assert!(!sv.needs_rekey);
        assert_eq!(sv.mode, cleis_core::org::SpaceMode::EndToEnd);
        let f = s.entries.iter().find(|e| e.name == "Figma").unwrap();
        assert_eq!(f.password, "figma-pass-2026");
    });
}

/// Settings › Organization › Create on this computer: Cleis starts `seamline-server` beside it and
/// joins as the first administrator (D-63). Skipped when the server is not built beside the tests.
#[gpui_kit::test]
fn organization_hosted_here(cx: &mut TestAppContext) {
    if cleis_app::host::server_exe().is_none() {
        // Audit X-3: where everything must run (Linux CI), a missing server is a failure.
        assert!(
            std::env::var_os("CLEIS_REQUIRE_ALL").is_none(),
            "not run: seamline-server is not built"
        );
        eprintln!("skipped: seamline-server is not built");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let _host = HOST_DIR.lock().unwrap_or_else(|e| e.into_inner());
    cleis_app::host::use_dir(dir.path().join("server"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("local-only", cx);
        w.click("new-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("confirm-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("create", cx);
    });
    act(cx, h, |w, cx| w.click("recovery-key-done", cx));
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, h, |w, cx| w.click("set-Organization", cx));
    act(cx, h, |w, cx| {
        // D-78: the server on this computer, not on a NAS.
        w.click("create-server", cx);
        w.click("create-where-1", cx);
        w.click("create-name", cx);
        w.input("Example Studio", cx);
        w.click("create-me", cx);
        w.input("Lea Martin", cx);
        w.click("create-email", cx);
        w.input("lea@example-studio.com", cx);
        w.click("create-org", cx);
    });
    for _ in 0..50 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.org.is_some() || s.join.error.is_some(),
            _ => false,
        }) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    sync(cx, &app);
    session(cx, &app, |s| {
        assert!(s.join.error.is_none(), "{:?}", s.join.error);
        let o = s.org.as_ref().expect("created");
        assert_eq!(o.m.name, "Example Studio");
        assert!(o.m.address.starts_with("127.0.0.1:"));
        assert!(o.local.host_dir.is_some());
        assert!(o.error.is_none(), "{:?}", o.error);
        // Audit L-10: the name typed, not the computer's account.
        assert_eq!(o.me().map(|m| m.name.as_str()), Some("Lea Martin"));
        assert_eq!(
            o.role().map(|r| r.id.clone()).as_deref(),
            Some(cleis_core::org::SUPER_ADMIN)
        );
        assert_eq!(s.settings_page, "Server");
    });
    cleis_app::host::stop();
}

/// Second step by SMS (D-64): set up from Settings › Profile, then asked at the next sign-in. The
/// server keeps the codes instead of sending them.
#[gpui_kit::test]
fn sms_second_step(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let sdir = dir.path().join("server");
    let code = seamline_server::App::init(&sdir, "Example Studio", &[]).unwrap();
    std::fs::write(
        sdir.join("seamline-server.toml"),
        "[sms]\nurl = \"https://sms.example-gateway.com/send\"\nbody = \"{to} {code}\"\n",
    )
    .unwrap();
    let srv = seamline_server::App::open(&sdir).unwrap();
    srv.capture_codes();
    let (tx, rx) = std::sync::mpsc::channel();
    let app2 = srv.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(l.local_addr().unwrap().to_string()).unwrap();
            seamline_server::serve(app2, l, std::future::pending())
                .await
                .unwrap();
        });
    });
    let addr = rx.recv().unwrap();
    let (h, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    lea.update(cx, |a, cx| {
        a.org_set_policy(
            |p| {
                p.methods.insert(cleis_core::org::Method::Sms);
            },
            cx,
        )
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    // The organization's Profile page (D-176, out of Account).
    act(cx, h, |w, cx| w.click("set-Server", cx));
    act(cx, h, |w, cx| w.click("second-step-set", cx));
    act(cx, h, |w, cx| w.click("srv-method-1", cx));
    act(cx, h, |w, cx| {
        w.click("srv-phone", cx);
        w.input("+33 6 99 00 00 12", cx);
        w.click("srv-send", cx);
    });
    let sent = srv.sent_codes();
    assert_eq!(sent.len(), 1, "{sent:?}");
    act(cx, h, |w, cx| {
        w.click("srv-code", cx);
        w.input(&sent[0].code, cx);
        w.click("srv-code-ok", cx);
    });
    session(cx, &lea, |s| {
        assert!(s.org.as_ref().unwrap().code.is_none())
    });
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let o = s.org.as_ref().unwrap();
        assert_eq!(o.me().unwrap().factor, Some(cleis_core::org::Method::Sms));
    });

    // Next sign-in (session dropped, device not remembered): a code goes by SMS.
    lea.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            let o = s.org.as_mut().unwrap();
            o.token = None;
            o.local.remembered = None;
        }
    });
    lea.update(cx, |a, cx| a.org_sync(None, cx));
    cx.run_until_parked();
    session(cx, &lea, |s| {
        let c = s.org.as_ref().unwrap().code.as_ref().expect("code asked");
        assert!(c.message.as_deref().unwrap().contains("00 12"));
    });
    let code = srv.sent_codes().last().unwrap().code.clone();
    act(cx, h, |w, cx| {
        w.click("srv-code", cx);
        w.input(&code, cx);
        w.click("srv-code-ok", cx);
    });
    session(cx, &lea, |s| {
        let o = s.org.as_ref().unwrap();
        assert!(o.code.is_none());
        assert!(o.error.is_none(), "{:?}", o.error);
    });
}

/// Audit L-1, L-2: a read-only member's change refused by the server is put back; an
/// organization's item does not move to a personal folder.
#[gpui_kit::test]
fn refused_changes_and_moves(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("new-space", cx));
    act(cx, lh, |w, cx| {
        w.click("space-name", cx);
        w.input("General", cx);
        w.click("space-create", cx);
    });
    sync(cx, &lea);
    let general = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().state.as_ref().unwrap().spaces[0].id
    });
    let figma = lea.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut e = cleis_core::Entry::new(general, "Figma");
        e.password = "figma-pass-2026".into();
        s.vault.put_entry(&e).unwrap();
        e.id
    });
    sync(cx, &lea);
    // 27/11/2026 (mockup 44a): a contact at the organization's level, outside any folder: its
    // "Uncategorized" space is made the first time, and goes to whoever is invited.
    let okey = session(cx, &lea, |s| s.org.as_ref().unwrap().m.key());
    act(cx, lh, |w, cx| w.click("tab-Contacts", cx));
    act(cx, lh, |w, cx| w.click(format!("cf-org-{okey}"), cx));
    act(cx, lh, |w, cx| w.click("new-contact", cx));
    sync(cx, &lea);
    let unfiled = session(cx, &lea, |s| {
        let sp = cleis_app::screens::contacts::unfiled_of(s, &okey).expect("made");
        let c = s
            .contacts
            .iter()
            .find(|c| Some(c.id) == s.selected_contact)
            .unwrap();
        assert_eq!(c.space, sp);
        sp
    });
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        // D-305 (mockup 98a): no choice of spaces; every space not reserved is given.
        assert!(w.try_find(format!("inv-sp-{general}")).is_none());
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    // Invited, Hugo has the organization's "Uncategorized" contacts too.
    session(cx, &hugo, |s| {
        assert!(
            s.contacts.iter().any(|c| c.space == unfiled),
            "the contact reached him"
        );
    });
    let hugo_id = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.member);
    let lea_id = session(cx, &lea, |s| s.org.as_ref().unwrap().m.member);

    // Mockup 46f (D-101): Settings › Spaces, General unfolded; Lea takes from Hugo the editing
    // and the showing of passwords there (his role keeps both elsewhere). An administrator's
    // boxes cannot be clicked.
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    reveal(cx, lh, &format!("space-row-{general}"));
    act(cx, lh, |w, cx| w.click(format!("space-row-{general}"), cx));
    assert!(window_has(cx, lh, &format!("sm-edit-{general}-{hugo_id}")));
    reveal(cx, lh, &format!("sm-edit-{general}-{lea_id}"));
    act(cx, lh, |w, cx| {
        w.click(format!("sm-edit-{general}-{lea_id}"), cx)
    });
    reveal(cx, lh, &format!("sm-edit-{general}-{hugo_id}"));
    act(cx, lh, |w, cx| {
        w.click(format!("sm-edit-{general}-{hugo_id}"), cx)
    });
    sync(cx, &lea);
    reveal(cx, lh, &format!("sm-show-{general}-{hugo_id}"));
    act(cx, lh, |w, cx| {
        w.click(format!("sm-show-{general}-{hugo_id}"), cx)
    });
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        let h = st.members.iter().find(|m| m.id == hugo_id).unwrap();
        let l = h.limits.get(&general).copied().unwrap_or_default();
        assert!(l.no_edit && l.no_show, "{l:?}");
        let me = st.members.iter().find(|m| m.id == lea_id).unwrap();
        assert!(me.limits.is_empty(), "an administrator keeps everything");
    });
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(!s.may(general, cleis_core::org::Perm::Edit));
        assert!(!s.may(general, cleis_core::org::Perm::See));
        assert!(s.may(general, cleis_core::org::Perm::Fill));
    });
    // Written behind the interface's back: the server refuses it, the app puts it back.
    hugo.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = s.entries.iter_mut().find(|e| e.id == figma).unwrap();
        e.password = "changed-in-general".into();
        e.touch(None);
        s.vault.put_entry(e).unwrap();
    });
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let e = s.vault.entries().unwrap();
        assert_eq!(
            e.iter().find(|e| e.id == figma).unwrap().password,
            "figma-pass-2026"
        );
    });
    // Given back: Edit again.
    reveal(cx, lh, &format!("sm-edit-{general}-{hugo_id}"));
    act(cx, lh, |w, cx| {
        w.click(format!("sm-edit-{general}-{hugo_id}"), cx)
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(s.may(general, cleis_core::org::Perm::Edit))
    });

    // Mockup 46c (D-101): Lea's profile from the picture at the top right, a photo with it;
    // the organization shows them to Hugo.
    let photo = dir.path().join("lea.png");
    image::RgbImage::from_pixel(300, 200, image::Rgb([120, 90, 60]))
        .save(&photo)
        .unwrap();
    act(cx, lh, |w, cx| w.click("acc-avatar", cx));
    act(cx, lh, |w, cx| w.click("acc-menu-profile", cx));
    lea.update(cx, |a, cx| a.profile_photo_from(&photo, cx));
    act(cx, lh, |w, cx| {
        w.click("profile-me-name", cx);
        w.press("ctrl-a", cx);
        w.input("Léa Martin", cx);
        w.click("profile-me-email", cx);
        w.press("ctrl-a", cx);
        w.input("lea@example-studio.com", cx);
        w.click("profile-me-save", cx);
    });
    cx.run_until_parked();
    session(cx, &lea, |s| {
        if let Some(e) = s.profile_edit.as_ref() {
            panic!("not saved: {:?}", e.error);
        }
    });
    sync(cx, &lea);
    session(cx, &lea, |s| {
        assert_eq!(s.prefs.profile.name, "Léa Martin");
        assert!(
            s.prefs
                .profile
                .photo
                .as_deref()
                .is_some_and(|p| p.starts_with("data:image/jpeg"))
        );
    });
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        let l = st.members.iter().find(|m| m.id == lea_id).unwrap();
        assert_eq!(l.name, "Léa Martin");
        assert!(l.photo.is_some(), "the photo reached the organization");
    });

    // Mockup 84b: with a server, Sync now is cut in two; Sync server runs the server's sync.
    lea.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            s.org.as_mut().unwrap().last_attempt = None;
        }
    });
    act(cx, lh, |w, cx| w.click("acc-avatar", cx));
    assert!(window_has(cx, lh, "acc-menu-sync-devices"));
    act(cx, lh, |w, cx| w.click("acc-menu-sync-server", cx));
    cx.run_until_parked();
    session(cx, &lea, |s| {
        assert!(
            s.org.as_ref().unwrap().last_attempt.is_some(),
            "the server synced"
        );
        assert!(!s.account_menu, "the menu closed");
    });

    // The e-mail is optional (27/11/2026): emptied, the profile is saved and the organization
    // keeps the address it has.
    act(cx, lh, |w, cx| w.click("acc-avatar", cx));
    act(cx, lh, |w, cx| w.click("acc-menu-profile", cx));
    act(cx, lh, |w, cx| {
        w.click("profile-me-name", cx);
        w.press("ctrl-a", cx);
        w.input("Léa M.", cx);
        w.click("profile-me-email", cx);
        w.press("ctrl-a", cx);
        w.press("backspace", cx);
        w.click("profile-me-save", cx);
    });
    cx.run_until_parked();
    session(cx, &lea, |s| {
        if let Some(e) = s.profile_edit.as_ref() {
            panic!("not saved without an e-mail: {:?}", e.error);
        }
        assert_eq!(s.prefs.profile.email, "");
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        let l = st.members.iter().find(|m| m.id == lea_id).unwrap();
        assert_eq!(l.name, "Léa M.");
        assert_eq!(l.email, "lea@example-studio.com");
    });

    // Mockup 48g: an admin gives a space an icon; every member sees it.
    let space = session(cx, &hugo, |s| {
        s.spaces
            .iter()
            .find(|x| s.is_org_space(x.id) && !x.for_contacts)
            .map(|x| x.id)
            .expect("a space of the organization")
    });
    lea.update(cx, |a, cx| a.set_space_icon(space, Some("palette"), cx));
    cx.run_until_parked();
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let sp = s.spaces.iter().find(|x| x.id == space).unwrap();
        assert_eq!(
            sp.icon.as_deref(),
            Some("palette"),
            "the icon reached the member"
        );
    });

    lea.update(cx, |a, cx| {
        a.org_member(
            cleis_core::org::MemberChange {
                member: hugo_id,
                role: Some("read_only".into()),
                ..Default::default()
            },
            cx,
        )
    });
    cx.run_until_parked();
    sync(cx, &hugo);
    // A change written behind the interface's back is refused, then put back.
    hugo.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = s.entries.iter_mut().find(|e| e.id == figma).unwrap();
        e.password = "changed-by-hugo".into();
        e.touch(None);
        s.vault.put_entry(e).unwrap();
    });
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let e = s.vault.entries().unwrap();
        let f = e.iter().find(|e| e.id == figma).unwrap();
        assert_eq!(f.password, "figma-pass-2026", "server's version put back");
    });
    // Through the interface, the role stops it before anything is written.
    hugo.update(cx, |a, cx| a.trash_entry(figma, cx));
    session(cx, &hugo, |s| {
        assert!(s.entries.iter().any(|e| e.id == figma))
    });

    // Lea cannot move it to her personal vault.
    let home = session(cx, &lea, |s| s.vault.home_space());
    lea.update(cx, |a, cx| a.move_entry(figma, home, cx));
    session(cx, &lea, |s| {
        let f = s.vault.entries().unwrap();
        assert_eq!(f.iter().find(|e| e.id == figma).unwrap().space, general);
    });

    // D-102: the organization's import makes a space per department; the server keeps it.
    let csv = dir.path().join("org.csv");
    std::fs::write(
        &csv,
        "Name,Department,Login,Password\nExample Payroll,Finance,pay@example-studio.com,Pay-2026\n",
    )
    .unwrap();
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| {
        w.click("set-Organization import & export", cx)
    });
    lea.update(cx, |a, cx| a.load_import(&csv, cx));
    cx.run_until_parked();
    act(cx, lh, |w, cx| w.click("import-continue", cx));
    act(cx, lh, |w, cx| w.click("import-run", cx));
    cx.run_until_parked();
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let o = s.org.as_ref().unwrap();
        let st = o.state.as_ref().unwrap();
        let fin = st
            .spaces
            .iter()
            .find(|sv| o.names.get(&sv.id).is_some_and(|n| n == "Finance"))
            .expect("the space reached the server");
        let e = s
            .entries
            .iter()
            .find(|e| e.name == "Example Payroll")
            .unwrap();
        assert_eq!(e.space, fin.id);
    });
}

/// Scenario (mockups 36g, 36h, D-79): Lea turns the organization PIN on and sets it; Hugo's
/// app closes the organization's spaces and asks the PIN in their place; a wrong PIN is refused,
/// the right one opens them again (the lock-out after too many is in the server's tests).
#[gpui_kit::test]
fn organization_pin(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("new-space", cx));
    act(cx, lh, |w, cx| {
        w.click("space-name", cx);
        w.input("General", cx);
        w.click("space-create", cx);
    });
    sync(cx, &lea);
    let general = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().state.as_ref().unwrap().spaces[0].id
    });
    lea.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.vault
            .put_entry(&cleis_core::Entry::new(general, "Figma"))
            .unwrap();
    });
    sync(cx, &lea);
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        // D-305 (mockup 98a): no choice of spaces; every space not reserved is given.
        assert!(w.try_find(format!("inv-sp-{general}")).is_none());
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    let sees_figma = |cx: &mut TestAppContext| {
        session(cx, &hugo, |s| s.entries.iter().any(|e| e.name == "Figma"))
    };
    assert!(sees_figma(cx));

    // Lea: Security policy › Accessing (mockups 42), on, with a PIN of 4 digits, set.
    act(cx, lh, |w, cx| w.click("set-Security policy", cx));
    act(cx, lh, |w, cx| w.click("pol-lock-1", cx));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("pol-access-with-1", cx));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("pin-len-0", cx));
    sync(cx, &lea);
    // Set: typed twice in the boxes of 37f (the first ones have the keyboard).
    act(cx, lh, |w, cx| w.click("pin-set", cx));
    assert!(session(cx, &lea, |s| s
        .pin_setup
        .as_ref()
        .is_some_and(|d| d.org.is_some() && d.first.len == 4)));
    act(cx, lh, |w, cx| {
        w.input("4821", cx);
        w.input("4821", cx);
    });
    cx.run_until_parked();
    assert!(session(cx, &lea, |s| s.pin_setup.is_none()));
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        assert!(st.policy.access.on && st.policy.access.with == AccessWith::Pin && st.pin_set);
        assert!(
            s.org.as_ref().unwrap().pin.is_none(),
            "not asked of the admin who set it"
        );
    });

    // Hugo: the next session asks it; the organization's items are closed.
    hugo.update(cx, |a, _| {
        if let Some(o) = a.session().and_then(|s| s.org.as_mut()) {
            o.token = None;
        }
    });
    sync(cx, &hugo);
    assert!(session(cx, &hugo, |s| s
        .org
        .as_ref()
        .unwrap()
        .pin
        .is_some()));
    assert!(!sees_figma(cx));
    let okey = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.key());
    act(cx, hh, |w, cx| w.click(format!("org-{okey}"), cx));
    // The boxes take the server's length and go on once full (mockup 36h).
    assert_eq!(
        session(cx, &hugo, |s| s
            .org
            .as_ref()
            .unwrap()
            .pin
            .as_ref()
            .unwrap()
            .len),
        4
    );
    act(cx, hh, |w, cx| {
        w.click("org-pin", cx);
        w.input("0000", cx);
    });
    cx.run_until_parked();
    let err = session(cx, &hugo, |s| {
        s.org
            .as_ref()
            .unwrap()
            .pin
            .as_ref()
            .and_then(|p| p.error.clone())
    });
    assert!(err.is_some_and(|e| e.starts_with("Wrong PIN")));
    assert!(!sees_figma(cx));
    act(cx, hh, |w, cx| {
        w.click("org-pin", cx);
        w.input("4821", cx);
    });
    cx.run_until_parked();
    assert!(session(cx, &hugo, |s| s
        .org
        .as_ref()
        .unwrap()
        .pin
        .is_none()));
    assert!(sees_figma(cx));

    // D-98: a password in place of the PIN; asked again after 5 minutes without using Cleis.
    act(cx, lh, |w, cx| w.click("pol-access-with-0", cx));
    sync(cx, &lea);
    // Mockup 92: locked again 30 seconds after it was unlocked.
    act(cx, lh, |w, cx| w.click("pol-pin-again", cx));
    act(cx, lh, |w, cx| w.click("pol-pin-again-0", cx));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("pin-set", cx));
    act(cx, lh, |w, cx| {
        w.click("access-pw", cx);
        w.input("short", cx);
        w.click("access-pw-confirm", cx);
        w.input("short", cx);
        w.click("access-pw-save", cx);
    });
    assert!(session(cx, &lea, |s| s
        .org
        .as_ref()
        .unwrap()
        .ui
        .access_pw
        .as_ref()
        .is_some_and(|f| f.error.is_some())));
    let org_pw = "studio access 2026";
    act(cx, lh, |w, cx| {
        w.click("access-pw", cx);
        w.press("ctrl-a", cx);
        w.input(org_pw, cx);
        w.click("access-pw-confirm", cx);
        w.press("ctrl-a", cx);
        w.input(org_pw, cx);
        w.click("access-pw-save", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if session(cx, &lea, |s| s.org.as_ref().unwrap().ui.access_pw.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(session(cx, &lea, |s| s
        .org
        .as_ref()
        .unwrap()
        .ui
        .access_pw
        .is_none()));
    // Hugo's next session asks the password (a field, not boxes).
    hugo.update(cx, |a, _| {
        if let Some(o) = a.session().and_then(|s| s.org.as_mut()) {
            o.token = None;
        }
    });
    sync(cx, &hugo);
    assert!(session(cx, &hugo, |s| s
        .org
        .as_ref()
        .unwrap()
        .pin
        .as_ref()
        .is_some_and(|p| p.with == AccessWith::Password)));
    assert!(!sees_figma(cx));
    act(cx, hh, |w, cx| {
        w.click("org-password", cx);
        w.input(org_pw, cx);
        w.press("enter", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if sees_figma(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(sees_figma(cx));
    // Thirty seconds later: asked again, here, without a server's word.
    hugo.update(cx, |a, cx| {
        if let Some(o) = a.session().and_then(|s| s.org.as_mut()) {
            assert_eq!(o.local.pin_secs, Some(30));
            o.local.pin_until = Some(cleis_core::now() - 1);
        }
        a.org_idle_check(cx);
    });
    assert!(!sees_figma(cx));
    // A wrong one is counted by the server; the right one opens again.
    act(cx, hh, |w, cx| {
        w.click("org-password", cx);
        w.input("not it at all", cx);
        w.press("enter", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if session(cx, &hugo, |s| {
            s.org
                .as_ref()
                .unwrap()
                .pin
                .as_ref()
                .is_some_and(|p| p.error.is_some())
        }) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let err = session(cx, &hugo, |s| {
        s.org
            .as_ref()
            .unwrap()
            .pin
            .as_ref()
            .and_then(|p| p.error.clone())
    });
    assert!(
        err.as_ref()
            .is_some_and(|e| e.starts_with("Wrong password")),
        "{err:?}"
    );
    act(cx, hh, |w, cx| {
        w.click("org-password", cx);
        w.press("ctrl-a", cx);
        w.input(org_pw, cx);
        w.press("enter", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if sees_figma(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(sees_figma(cx));

    // 15/12/2026: Lea turns the lock off: Hugo's organization opens at his next sync, nothing
    // asked; turned on again, it closes there at once (not at his next session), not on Lea's.
    let hugo_sees_on = |cx: &mut TestAppContext, on: bool| {
        for _ in 0..100 {
            sync(cx, &lea);
            // As `org_sync_due`: no sync while the organization's card is asked.
            for _ in 0..4 {
                hugo.update(cx, |a, cx| {
                    if a.session()
                        .and_then(|s| s.org.as_ref())
                        .is_some_and(|o| o.pin.is_none())
                    {
                        a.org_sync(None, cx);
                    }
                });
                cx.run_until_parked();
            }
            let seen = session(cx, &hugo, |s| {
                s.org
                    .as_ref()
                    .unwrap()
                    .state
                    .as_ref()
                    .unwrap()
                    .policy
                    .access
                    .on
            });
            if seen == on {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("Hugo never saw the lock {}", if on { "on" } else { "off" });
    };
    act(cx, lh, |w, cx| w.click("pol-lock-0", cx));
    hugo_sees_on(cx, false);
    assert!(session(cx, &hugo, |s| s
        .org
        .as_ref()
        .unwrap()
        .pin
        .is_none()));
    assert!(sees_figma(cx));
    hugo.update(cx, |a, cx| {
        if let Some(s) = a.session() {
            s.last_activity = std::time::Instant::now() - std::time::Duration::from_secs(3600);
        }
        a.org_idle_check(cx);
    });
    assert!(sees_figma(cx), "off: no idle lock either");
    act(cx, lh, |w, cx| w.click("pol-lock-1", cx));
    hugo_sees_on(cx, true);
    assert!(session(cx, &hugo, |s| s
        .org
        .as_ref()
        .unwrap()
        .pin
        .is_some()));
    assert!(!sees_figma(cx));
    assert!(session(cx, &lea, |s| s.org.as_ref().unwrap().pin.is_none()));
}

/// Scenario (mockup 36i, D-78): no server. Lea creates the organization in a shared folder,
/// makes a space with an item, invites Hugo; Hugo joins from the same folder with the code (put in
/// the address box) and receives the item once Lea's app gives him the space's key.
#[gpui_kit::test]
fn organization_in_shared_folder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let shared = dir.path().join("SharePoint/Example Studio");
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    act(cx, lh, |w, cx| {
        w.click("local-only", cx);
        w.click("new-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("confirm-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("create", cx);
    });
    act(cx, lh, |w, cx| w.click("recovery-key-done", cx));
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Organization", cx));
    act(cx, lh, |w, cx| w.click("create-folder", cx));
    // The folder dialog of the system is not driven here: the folder is set as it would be.
    let s2 = shared.clone();
    lea.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.join.folder = Some((0, s2));
        }
        cx.notify();
    });
    act(cx, lh, |w, cx| {
        w.click("create-name", cx);
        w.input("Example Studio", cx);
        w.click("create-me", cx);
        w.input("Lea Martin", cx);
        w.click("create-org", cx);
    });
    for _ in 0..50 {
        cx.run_until_parked();
        if session(cx, &lea, |s| s.org.is_some() || s.join.error.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    session(cx, &lea, |s| {
        assert!(s.join.error.is_none(), "{:?}", s.join.error);
        assert!(s.org.as_ref().unwrap().m.in_folder());
    });
    assert!(shared.join("cleis-org.json").is_file());
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let o = s.org.as_ref().unwrap();
        assert!(o.error.is_none(), "{:?}", o.error);
        assert_eq!(
            o.state.as_ref().unwrap().me.role,
            cleis_core::org::SUPER_ADMIN
        );
    });
    // Mockup 59g: Sync & backups lists it under Shared sync; its ⋯ opens its settings.
    lea.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = Tab::Settings;
            s.settings_page = "Sync & backups";
        }
        cx.notify();
    });
    act(cx, lh, |_, _| {});
    assert!(window_has(cx, lh, "shared-sync-0"));
    act(cx, lh, |w, cx| w.click("shared-sync-open-0", cx));
    assert!(window_has(cx, lh, "shared-what-0"));
    act(cx, lh, |w, cx| w.click("shared-settings-0", cx));
    assert_eq!(session(cx, &lea, |s| s.settings_page), "Server");
    // Mockup 49l (28/11/2026): alone, Lea cannot leave: no one could let her back in. The
    // question offers Members or the organization's deletion instead; Cancel keeps everything.
    act(cx, lh, |w, cx| w.click("set-Server", cx));
    act(cx, lh, |w, cx| w.click("org-leave", cx));
    session(cx, &lea, |s| {
        let c = s.confirm.as_ref().expect("asked");
        assert_eq!(c.action, cleis_app::app::ConfirmAction::OpenDeleteOrg);
        assert!(
            c.alt
                .as_ref()
                .is_some_and(|a| a.2 == cleis_app::app::ConfirmAction::GoMembers)
        );
    });
    assert!(window_has(cx, lh, "confirm-alt"));
    act(cx, lh, |w, cx| w.click("confirm-alt", cx));
    session(cx, &lea, |s| {
        assert!(s.confirm.is_none() && s.org.is_some());
        assert_eq!(s.settings_page, "Members");
    });

    act(cx, lh, |w, cx| w.click("tab-Vault", cx));
    act(cx, lh, |w, cx| w.click("new-space", cx));
    act(cx, lh, |w, cx| {
        w.click("space-name", cx);
        w.input("General", cx);
        w.click("space-create", cx);
    });
    sync(cx, &lea);
    let general = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().state.as_ref().unwrap().spaces[0].id
    });
    lea.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            let mut e = cleis_core::Entry::new(general, "Figma");
            e.password = "figma-pass-2026".into();
            s.vault.put_entry(&e).unwrap();
        }
    });
    sync(cx, &lea);
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        // D-305 (mockup 98a): no choice of spaces; every space not reserved is given.
        assert!(w.try_find(format!("inv-sp-{general}")).is_none());
        w.click("inv-send", cx);
    });
    let code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    assert!(
        cleis_core::org::Invitation::parse(&code).is_some(),
        "{code}"
    );
    act(cx, lh, |w, cx| w.click("invite-done", cx));

    // Hugo: a vault of his own, then Settings › Organization › Join with the folder.
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    act(cx, hh, |w, cx| {
        w.click("local-only", cx);
        w.click("new-password", cx);
        w.input("another horse battery staple", cx);
        w.click("confirm-password", cx);
        w.input("another horse battery staple", cx);
        w.click("create", cx);
    });
    act(cx, hh, |w, cx| w.click("recovery-key-done", cx));
    act(cx, hh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, hh, |w, cx| w.click("set-Organization", cx));
    let folder_text = shared.display().to_string();
    act(cx, hh, |w, cx| {
        w.click("org-address", cx);
        w.input(&folder_text, cx);
        w.click("org-code", cx);
        w.input(&code, cx);
    });
    looked_up(cx);
    // "Join" is below the window's fold here.
    hugo.update(cx, |a, cx| a.join_from_settings(cx));
    for _ in 0..50 {
        cx.run_until_parked();
        if session(cx, &hugo, |s| s.org.is_some() || s.join.error.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    session(cx, &hugo, |s| {
        assert!(s.join.error.is_none(), "{:?}", s.join.error)
    });
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        assert_eq!(st.me.name, "Hugo Bernard");
    });
    // Lea's app wraps the space key for him; Hugo receives the item.
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let f = s
            .entries
            .iter()
            .find(|e| e.name == "Figma")
            .expect("shared item");
        assert_eq!(f.password, "figma-pass-2026");
    });

    // D-98: a PIN in a shared folder. Set by Lea (only its digest goes to the folder); Hugo's app
    // checks it and counts wrong ones itself.
    act(cx, lh, |w, cx| w.click("set-Security policy", cx));
    act(cx, lh, |w, cx| w.click("pol-lock-1", cx));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("pol-access-with-1", cx));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("pin-len-0", cx));
    sync(cx, &lea);
    act(cx, lh, |w, cx| w.click("pin-set", cx));
    act(cx, lh, |w, cx| {
        w.input("2468", cx);
        w.input("2468", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if session(cx, &lea, |s| s.pin_setup.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(session(cx, &lea, |s| s.pin_setup.is_none()));
    // Nothing in clear in the folder.
    let mut found = false;
    for f in walk(&shared) {
        let text = std::fs::read(&f).unwrap_or_default();
        // The four digits can also turn up inside a longer hex or base64 text (a key, a
        // signature): only an occurrence standing on its own would be the PIN (07/12/2026, seen
        // once in genesis.db on Windows).
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'+' || b == b'/';
        let alone = text.windows(4).enumerate().any(|(i, w)| {
            w == b"2468"
                && (i == 0 || !word(text[i - 1]))
                && text.get(i + 4).is_none_or(|&b| !word(b))
        });
        assert!(!alone, "PIN in {f:?}");
        found = true;
    }
    assert!(found);
    sync(cx, &hugo);
    let sees = |cx: &mut TestAppContext| {
        session(cx, &hugo, |s| s.entries.iter().any(|e| e.name == "Figma"))
    };
    assert!(!sees(cx), "asked first");
    let okey = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.key());
    act(cx, hh, |w, cx| w.click("tab-Vault", cx));
    act(cx, hh, |w, cx| w.click(format!("org-{okey}"), cx));
    act(cx, hh, |w, cx| {
        w.click("org-pin", cx);
        w.input("1111", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if session(cx, &hugo, |s| s.org.as_ref().unwrap().local.fails == 1) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(
        session(cx, &hugo, |s| s.org.as_ref().unwrap().local.fails),
        1
    );
    assert!(!sees(cx));
    act(cx, hh, |w, cx| {
        w.click("org-pin", cx);
        w.input("2468", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if sees(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(sees(cx));

    // D-98: Lea, Super Admin, deletes the organization; the folder keeps only the mark and
    // Hugo's app forgets it at its next sync.
    act(cx, lh, |w, cx| w.click("set-Server", cx));
    reveal(cx, lh, "del-org");
    act(cx, lh, |w, cx| {
        w.click("del-org", cx);
    });
    act(cx, lh, |w, cx| {
        w.click("del-org-export", cx);
        w.click("del-org-name", cx);
        w.input("Example Studio", cx);
        w.click("del-org-go", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if session(cx, &lea, |s| s.org.is_none()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(session(cx, &lea, |s| s.org.is_none()));
    assert!(shared.join("deleted.json").is_file());
    assert!(walk(&shared.join("ops")).is_empty());
    sync(cx, &hugo);
    assert!(session(cx, &hugo, |s| s.org.is_none()));
    assert!(!sees(cx));
}

/// Every file under `dir`.
#[gpui_kit::test]
fn shared_sync_mirrors_a_folder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let shared = dir.path().join("Drive/Studio share");
    std::fs::create_dir_all(&shared).unwrap();
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    act(cx, lh, |w, cx| {
        w.click("local-only", cx);
        w.click("new-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("confirm-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("create", cx);
    });
    act(cx, lh, |w, cx| w.click("recovery-key-done", cx));
    // A folder of her vault with one item.
    let mine = lea.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let sp = s.spaces.iter().find(|x| !x.for_contacts).unwrap().id;
        let mut e = cleis_core::Entry::new(sp, "Netflix");
        e.password = "netflix-pass-2026".into();
        s.vault.put_entry(&e).unwrap();
        cleis_app::sync::reload(s).unwrap();
        (sp, e.id)
    });
    // A page of her Library with a page under it (mockup 69c2: the Library shared too).
    let (brand, logo) = lea.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        use cleis_core::library::{NodeKind, PageDoc};
        let home = s.vault.home_space();
        let brand = cleis_core::PageId::new();
        let logo = cleis_core::PageId::new();
        let d = PageDoc::new(brand, NodeKind::Page, "Brand assets", None);
        s.vault.put_page(brand, home, 1, &d.to_bytes()).unwrap();
        let d = PageDoc::new(logo, NodeKind::Page, "Logo rules", Some(brand));
        s.vault.put_page(logo, home, 1, &d.to_bytes()).unwrap();
        (brand, logo)
    });
    // Mockup 69c: Shared sync under Sync; New shared sync opens the menu of places.
    lea.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = Tab::Settings;
            s.settings_page = "Sync & backups";
        }
        cx.notify();
    });
    act(cx, lh, |_, _| {});
    act(cx, lh, |w, cx| w.click("shared-sync-new", cx));
    for id in [
        "shared-new-gdrive",
        "shared-new-onedrive",
        "shared-new-sftp",
        "shared-new-folder",
    ] {
        assert!(window_has(cx, lh, id), "{id}");
    }
    // The folder dialog of the system is not driven here: the folder is given as it would be.
    let place = shared.clone();
    lh.update(cx, |_, window, cx| {
        lea.update(cx, |a, cx| {
            a.open_shared_form(
                cleis_app::screens::shared_sync::SharePlace::Folder(place),
                window,
                cx,
            )
        })
    })
    .unwrap();
    act(cx, lh, |_, _| {});
    // Mockup 69c2: no name, nothing made; then the folder ticked and Create.
    act(cx, lh, |w, cx| w.click("shared-go", cx));
    session(cx, &lea, |s| {
        assert!(s.shared.form.as_ref().unwrap().error.is_some());
    });
    let tick = format!("shared-folder-{}", mine.0);
    let page_tick = format!("shared-page-{brand}");
    act(cx, lh, |w, cx| {
        w.click("shared-name", cx);
        w.input("Studio share", cx);
        w.click(tick, cx);
        w.click(page_tick, cx);
        w.click("shared-cal-mine", cx);
    });
    act(cx, lh, |w, cx| w.click("shared-go", cx));
    for _ in 0..50 {
        cx.run_until_parked();
        if session(cx, &lea, |s| s.org.is_some() || s.join.error.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    session(cx, &lea, |s| {
        assert!(s.join.error.is_none(), "{:?}", s.join.error);
        assert!(s.shared.form.is_none());
        assert!(s.org.as_ref().unwrap().m.in_folder());
    });
    assert!(shared.join("cleis-org.json").is_file());
    sync(cx, &lea);
    sync(cx, &lea);
    // The folder has its copy in the shared sync, the item carried there; hers stays.
    let (copy_space, copy) = session(cx, &lea, |s| {
        let key = s.org.as_ref().unwrap().m.key();
        let c = cleis_app::screens::shared_sync::shared_of(s, &key).unwrap();
        let there = c.spaces[0].1.expect("copy made");
        assert!(s.is_org_space(there));
        let e = s
            .entries
            .iter()
            .find(|e| e.space == there)
            .expect("item carried");
        assert_eq!(
            (e.name.as_str(), e.password.as_str()),
            ("Netflix", "netflix-pass-2026")
        );
        assert!(
            s.entries
                .iter()
                .any(|e| e.id == mine.1 && e.space == mine.0)
        );
        (there, e.clone())
    });
    // The pages have their copies in the shared sync's calendar space, the page under the
    // other one still under its copy; My calendar is shown there with its titles.
    let cal = lea.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let key = s.org.as_ref().unwrap().m.key();
        let org = s.org.as_ref().unwrap().m.org;
        let cal = cleis_app::screens::agenda_org::calendar_of(s, &key).expect("calendar made");
        let pages = s.vault.pages().unwrap();
        let there = |id: cleis_core::PageId| {
            cleis_core::PageId(cleis_app::screens::shared_sync::pair(id.0, org))
        };
        let (_, sp, b) = pages
            .iter()
            .find(|(id, _, _)| *id == there(logo))
            .expect("copied");
        assert_eq!(*sp, cal);
        let m = cleis_core::library::PageDoc::from_bytes(there(logo), b)
            .unwrap()
            .meta_info();
        assert_eq!(
            (m.title.as_str(), m.parent),
            ("Logo rules", Some(there(brand)))
        );
        assert!(pages.iter().any(|(id, _, _)| *id == brand), "hers stays");
        // Changed in the shared sync (by another member): the title comes back here.
        let (_, _, b) = pages.iter().find(|(id, _, _)| *id == there(brand)).unwrap();
        let d = cleis_core::library::PageDoc::from_bytes(there(brand), b).unwrap();
        d.set_title("Brand book").unwrap();
        d.touch(None);
        s.vault
            .put_page(there(brand), cal, 2, &d.to_bytes())
            .unwrap();
        (cal, there(brand))
    });
    sync(cx, &lea);
    // The timer publishes My calendar (not run in the tests).
    lea.update(cx, |a, cx| a.publish_mirrors(cx));
    session(cx, &lea, |s| {
        let pages = s.vault.pages().unwrap();
        let (_, _, b) = pages.iter().find(|(id, _, _)| *id == brand).unwrap();
        let m = cleis_core::library::PageDoc::from_bytes(brand, b)
            .unwrap()
            .meta_info();
        assert_eq!((m.title.as_str(), m.parent), ("Brand book", None));
        assert!(
            s.agenda
                .mirrors
                .iter()
                .any(|m| m.space == Some(cal.0) && m.share == cleis_core::work::Share::Members),
            "{:?}",
            s.agenda.mirrors
        );
    });
    let _ = cal.1;
    // Its line says the place and what it shares.
    lea.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = Tab::Settings;
            s.settings_page = "Sync & backups";
        }
        cx.notify();
    });
    act(cx, lh, |_, _| {});
    assert!(window_has(cx, lh, "shared-sync-0"));
    session(cx, &lea, |s| {
        let key = s.org.as_ref().unwrap().m.key();
        assert!(cleis_app::screens::shared_sync::summary(s, &key).starts_with("Vault: "));
    });
    // Changed in the shared sync (by another member): the change comes back to her folder.
    lea.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut e = copy.clone();
        e.password = "changed-by-hugo".into();
        e.updated += 10;
        s.vault.put_entry(&e).unwrap();
        cleis_app::sync::reload(s).unwrap();
    });
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let e = s.entries.iter().find(|e| e.id == mine.1).unwrap();
        assert_eq!(e.password, "changed-by-hugo");
    });
    // A new item in the copy reaches her folder; one she deletes leaves the copy.
    lea.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = cleis_core::Entry::new(copy_space, "Canva");
        s.vault.put_entry(&e).unwrap();
        s.vault.delete_entry(mine.1).unwrap();
        cleis_app::sync::reload(s).unwrap();
    });
    sync(cx, &lea);
    session(cx, &lea, |s| {
        assert!(
            s.entries
                .iter()
                .any(|e| e.space == mine.0 && e.name == "Canva")
        );
        assert!(
            !s.entries.iter().any(|e| e.name == "Netflix"),
            "deleted on both sides"
        );
    });
    // "···" › What is shared: unticked, the folder is no longer carried.
    act(cx, lh, |w, cx| w.click("shared-sync-open-0", cx));
    act(cx, lh, |w, cx| w.click("shared-what-0", cx));
    assert!(window_has(cx, lh, "shared-form"));
    let tick = format!("shared-folder-{}", mine.0);
    act(cx, lh, |w, cx| w.click(tick, cx));
    act(cx, lh, |w, cx| w.click("shared-go", cx));
    session(cx, &lea, |s| {
        let key = s.org.as_ref().unwrap().m.key();
        let c = cleis_app::screens::shared_sync::shared_of(s, &key).unwrap();
        assert!(c.spaces.is_empty() && s.shared.form.is_none());
    });
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// The calendar with an organization (D-149, mockups Cal-New, Notifications, Cal-People): Lea,
/// admin, opens the Calendar and the organization's calendar is made; Hugo, invited, gets it.
/// Lea invites Hugo to an event and gives him a task; Hugo sees both, answers Yes from the bell;
/// Lea reads his answer. Lea's own calendar reaches Hugo as she shares it, private event left
/// out.
#[gpui_kit::test]
fn calendar_shared_with_member(cx: &mut TestAppContext) {
    use cleis_app::screens::agenda::FormKind;
    use cleis_app::screens::agenda_org::{NoteKind, calendar_of, notes};
    use cleis_core::work::{Answer, Person};
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    // The Calendar opened by an admin: the organization's calendar is made, everyone's.
    act(cx, lh, |w, cx| w.click("tab-Calendar", cx));
    sync(cx, &lea);
    let okey = session(cx, &lea, |s| s.org.as_ref().unwrap().m.key());
    let cal = session(cx, &lea, |s| calendar_of(s, &okey).expect("calendar made"));
    session(cx, &lea, |s| {
        assert!(
            !s.spaces.iter().any(|sp| sp.id == cal),
            "never listed in the Vault"
        )
    });
    // Hugo invited: the calendar goes with the invitation.
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    sync(cx, &lea);
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert_eq!(calendar_of(s, &okey), Some(cal), "Hugo has the calendar")
    });
    let hugo_id = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.member);
    let lea_id = session(cx, &lea, |s| s.org.as_ref().unwrap().m.member);
    sync(cx, &lea);

    // Lea: an event with Hugo, Create invite on; a task for him.
    act(cx, lh, |w, cx| w.click("tab-Calendar", cx));
    act(cx, lh, |w, cx| w.click("new-work-arrow", cx));
    act(cx, lh, |w, cx| w.click("new-event", cx));
    act(cx, lh, |w, cx| {
        w.click("form-title", cx);
        w.input("Quarterly budget", cx);
    });
    lea.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(f) = s.agenda.form.as_mut()
        {
            f.people = vec![Person::Member(hugo_id)];
        }
    });
    act(cx, lh, |w, cx| {
        w.click("form-invite", cx);
        w.click("form-save", cx);
    });
    let event = session(cx, &lea, |s| {
        let e = s
            .agenda
            .events
            .iter()
            .find(|e| e.title == "Quarterly budget")
            .expect("created");
        assert_eq!(e.space, cal, "shared: in the organization's calendar");
        assert_eq!(e.author, Some(lea_id));
        assert!(e.invite);
        e.id
    });
    act(cx, lh, |w, cx| w.click("new-work-arrow", cx));
    act(cx, lh, |w, cx| w.click("new-task", cx));
    act(cx, lh, |w, cx| {
        w.click("form-title", cx);
        w.input("Navigation and footer", cx);
    });
    lea.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(f) = s.agenda.form.as_mut()
        {
            assert_eq!(f.kind, FormKind::Task);
            f.people = vec![Person::Member(hugo_id)];
        }
    });
    act(cx, lh, |w, cx| w.click("form-save", cx));
    // Lea's own lunch and a private appointment: what Hugo may see of her calendar.
    lea.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            let home = s.vault.home_space();
            let day = s.agenda.day;
            for (title, private) in [("Lunch with Camille", false), ("Dentist", true)] {
                let e = cleis_core::work::Event {
                    space: home,
                    title: title.into(),
                    day,
                    end_day: day,
                    start: Some(12 * 60),
                    end: Some(13 * 60),
                    private,
                    ..Default::default()
                };
                s.vault.put_event(&e).unwrap();
                s.agenda.events.push(e);
            }
        }
        a.publish_mirrors(cx);
    });
    sync(cx, &lea);
    sync(cx, &hugo);

    // Hugo: the event, the task given to him, the invitation in the bell; Lea's calendar.
    session(cx, &hugo, |s| {
        assert!(s.agenda.events.iter().any(|e| e.id == event));
        let k = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.title == "Navigation and footer")
            .expect("the task reached him");
        assert!(cleis_app::screens::agenda_org::my_task(s, k), "his to do");
        assert!(
            notes(s)
                .iter()
                .any(|n| matches!(n.kind, NoteKind::Invite(e) if e == event))
        );
        let m = s
            .agenda
            .mirrors
            .iter()
            .find(|m| m.member == lea_id)
            .expect("Lea's calendar published");
        assert!(m.items.iter().any(|i| i.title == "Lunch with Camille"));
        assert!(
            !m.items.iter().any(|i| i.title == "Dentist"),
            "private stays hidden"
        );
    });
    act(cx, hh, |w, cx| w.click("tab-Calendar", cx));
    act(cx, hh, |w, cx| w.click("bell", cx));
    act(cx, hh, |w, cx| w.click(format!("inv-yes-{event}"), cx));
    sync(cx, &hugo);
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let r = cleis_app::screens::agenda_org::reply_of(s, event, hugo_id).expect("answered");
        assert_eq!(r.answer, Answer::Yes);
        assert!(
            notes(s)
                .iter()
                .any(|n| matches!(n.kind, NoteKind::Answered(e, m) if e == event && m == hugo_id))
        );
    });
    // Right-click › Delete on Lea's side: gone for Hugo too.
    let card = session(cx, &lea, |s| {
        let e = s.agenda.events.iter().find(|e| e.id == event).unwrap();
        format!("ev-{}-{}", e.id, e.day)
    });
    let shown = window_has(cx, lh, &card);
    if shown {
        act(cx, lh, |w, cx| w.right_click(card.clone(), cx));
        act(cx, lh, |w, cx| w.click("cx-work-delete", cx));
    } else {
        lea.update(cx, |a, cx| a.delete_work(Some(event), None, cx));
    }
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(
            !s.agenda.events.iter().any(|e| e.id == event),
            "deleted for everyone"
        )
    });

    // A page of the Library written by both at once (D-151): nothing typed is lost.
    use cleis_core::library::{Block, BlockKind, NodeKind, PageDoc, Place};
    let page = cleis_core::PageId::new();
    let block = lea.update(cx, |a, _| {
        a.load_library();
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let doc = PageDoc::new(page, NodeKind::Page, "Kick-off", None);
        let b = doc
            .insert(
                Place::End,
                &Block::new(BlockKind::Text, "Agenda for Monday"),
            )
            .unwrap();
        s.library
            .nodes
            .insert(page, cleis_app::screens::library::Node::new(cal, doc));
        cleis_app::screens::library::save(s, page);
        b
    });
    sync(cx, &lea);
    hugo.update(cx, |a, _| a.load_library());
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert_eq!(s.library.nodes[&page].blocks[0].text, "Agenda for Monday")
    });
    // Apart: Lea at the start, Hugo at the end, then a block each.
    let b2 = block.clone();
    lea.update(cx, |a, cx| {
        a.lib_change(page, |d| d.set_text(&b2, "Draft: Agenda for Monday"), cx);
        a.lib_change(
            page,
            |d| d.insert(Place::End, &Block::new(BlockKind::Task, "Book the room")),
            cx,
        );
    });
    let b3 = block.clone();
    hugo.update(cx, |a, cx| {
        a.lib_change(page, |d| d.set_text(&b3, "Agenda for Monday, 10:00"), cx);
        a.lib_change(page, |d| d.set_title("Kick-off — Site redesign"), cx);
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    for app in [&lea, &hugo] {
        session(cx, app, |s| {
            let n = &s.library.nodes[&page];
            assert_eq!(n.blocks[0].text, "Draft: Agenda for Monday, 10:00");
            assert!(n.blocks.iter().any(|b| b.text == "Book the room"));
            assert_eq!(n.meta.title, "Kick-off — Site redesign");
        });
    }
}

/// 14/12/2026 (types retired): a field travels with the contact. Lea gives an organization
/// contact a field of her own; Hugo, who joins later, sees that field with its name and kind
/// (it came in the contact's `field_defs`, no shared list needed).
#[gpui_kit::test]
fn contact_field_travels_to_a_member(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    let okey = session(cx, &lea, |s| s.org.as_ref().unwrap().m.key());
    lea.update(cx, |a, cx| {
        a.org_new_contacts_space("Uncategorized".into(), true, cx)
    });
    sync(cx, &lea);
    let (cid, field) = lea.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let space = cleis_app::screens::contacts::unfiled_of(s, &okey).expect("its space");
        let field = cleis_core::column::contact_field_named(
            &mut s.columns,
            "Showreel",
            cleis_core::column::ColumnKind::Url,
        )
        .unwrap();
        a.save_columns(cx);
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut c = cleis_core::Contact::person(space, "Anouk", "Example");
        c.fields.insert(
            field.clone(),
            cleis_core::column::Value::Text("https://reel.example-studio.com".into()),
        );
        c.field_defs = cleis_core::column::field_defs_of(&s.columns, &c.fields);
        s.vault.put_contact(&c).unwrap();
        s.contacts.push(c.clone());
        (c.id, field)
    });
    sync(cx, &lea);
    // Hugo invited and joining.
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    sync(cx, &lea);
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let c = s
            .contacts
            .iter()
            .find(|c| c.id == cid)
            .expect("the contact reached Hugo");
        assert!(c.fields.contains_key(&field));
        let col = s
            .columns
            .iter()
            .find(|col| col.id == field)
            .expect("its field came with it");
        assert_eq!(col.name, "Showreel");
        assert!(matches!(col.kind, cleis_core::column::ColumnKind::Url));
        let shown = cleis_app::screens::contact_fields::shown_fields(s, c);
        assert!(shown.iter().any(|f| f.id == field), "shown on the contact");
    });
}

/// D-310 (Seamline S-18): what belongs to the organization is kept by its server, for every
/// member: one "Uncategorized" whoever makes it, the label colours outlive the folder they
/// were in, the columns reach the others, an item erased then put back is taken back.
#[gpui_kit::test]
fn what_the_organization_shares_is_kept_for_all(cx: &mut TestAppContext) {
    use cleis_app::screens::{agenda_org::calendar_of, contacts::unfiled_of};
    use cleis_core::column::{ColumnKind, ColumnScope, Table, Value, add_custom};
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    let okey = session(cx, &lea, |s| s.org.as_ref().unwrap().m.key());
    lea.update(cx, |a, cx| {
        a.org_new_contacts_space("Uncategorized".into(), true, cx)
    });
    sync(cx, &lea);
    let first = session(cx, &lea, |s| unfiled_of(s, &okey).expect("its space"));
    let only = |cx: &mut TestAppContext, u: &str| {
        session(cx, &lea, |s| {
            s.org
                .as_ref()
                .unwrap()
                .state
                .as_ref()
                .unwrap()
                .only
                .get(u)
                .copied()
        })
    };
    assert_eq!(only(cx, "unfiled"), Some(first));

    // Another computer makes it at the same time (this one does not know of it yet): refused by
    // the server, and the contact already typed in it goes to the one kept.
    let (second, cid) = lea.update(cx, |a, cx| {
        let s = a.session().unwrap();
        s.org.as_mut().unwrap().state.as_mut().unwrap().only.clear();
        let sp = a
            .org_new_contacts_space("Uncategorized".into(), true, cx)
            .unwrap();
        let s = a.session().unwrap();
        let mut c = cleis_core::Contact::person(sp, "Anouk", "Example");
        c.labels.insert("Client".into());
        s.vault.put_contact(&c).unwrap();
        s.contacts.push(c.clone());
        (sp, c.id)
    });
    assert_ne!(second, first);
    cx.run_until_parked();
    for _ in 0..3 {
        sync(cx, &lea);
    }
    session(cx, &lea, |s| {
        let c = s.contacts.iter().find(|c| c.id == cid).expect("kept");
        assert_eq!(c.space, first, "in the organization's own");
        assert_eq!(s.spaces.iter().filter(|x| x.unfiled).count(), 1);
        assert_eq!(s.vault.space_len(second), 0);
        assert!(s.org.as_ref().unwrap().refused_only.is_empty());
    });

    // A label's colour: in the common space (made for it), which cannot be deleted.
    lea.update(cx, |a, cx| a.set_contact_label_color("Client", "teal", cx));
    sync(cx, &lea);
    sync(cx, &lea);
    let cal = session(cx, &lea, |s| {
        calendar_of(s, &okey).expect("made for the colours")
    });
    assert_eq!(only(cx, "calendar"), Some(cal));
    session(cx, &lea, |s| {
        let x = s.shared_labels.iter().find(|x| x.space == cal).unwrap();
        assert_eq!(x.color("Client"), Some("teal"));
        assert!(cleis_app::org::is_kept_space(s, cal));
        assert!(!cleis_app::org::is_kept_space(s, first));
    });
    // A Cleis before 0.5.8 writes a colour in the folder: it joins the others.
    lea.update(cx, |a, _| {
        let s = a.session().unwrap();
        let mut old = cleis_core::contact::SharedLabels {
            space: first,
            ..Default::default()
        };
        old.set("VIP", "orange", 50);
        old.set("Client", "red", 50);
        s.vault.put_shared_labels(&old).unwrap();
        cleis_app::sync::reload(s).unwrap();
        let x = s.shared_labels.iter().find(|x| x.space == cal).unwrap();
        assert_eq!(x.color("VIP"), Some("orange"));
        assert_eq!(x.color("Client"), Some("teal"), "the later choice");
    });

    // A column of the organization's items.
    let general = lea
        .update(cx, |a, cx| a.org_new_space_quiet("General".into(), cx))
        .unwrap();
    sync(cx, &lea);
    let (eid, col) = lea.update(cx, |a, cx| {
        let s = a.session().unwrap();
        let col = add_custom(
            &mut s.columns,
            Table::Vault,
            "Contract",
            ColumnKind::Text,
            ColumnScope::AllSpaces,
        )
        .unwrap();
        let mut e = cleis_core::Entry::new(general, "Figma");
        e.fields.insert(col.clone(), Value::Text("C-12".into()));
        s.vault.put_entry(&e).unwrap();
        s.entries.push(e.clone());
        a.save_columns(cx);
        (e.id, col)
    });
    sync(cx, &lea);

    // Hugo invited and joining.
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    sync(cx, &lea);
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let c = s.columns.iter().find(|c| c.id == col).expect("the column");
        assert_eq!((c.name.as_str(), c.visible), ("Contract", false));
        assert!(
            s.shared_labels
                .iter()
                .any(|x| x.color("Client") == Some("teal"))
        );
    });
    // Renamed by Lea: renamed for Hugo.
    lea.update(cx, |a, cx| {
        let s = a.session().unwrap();
        s.columns.iter_mut().find(|c| c.id == col).unwrap().name = "Contract no.".into();
        a.save_columns(cx);
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let c = s.columns.iter().find(|c| c.id == col).unwrap();
        assert_eq!(c.name, "Contract no.");
    });

    // Erased for good by Lea, then put back (Ctrl+Z): the server takes it, Hugo has it again.
    let entry = session(cx, &lea, |s| {
        let e = s.entries.iter().find(|e| e.id == eid).unwrap().clone();
        s.vault.purge_entry(eid).unwrap();
        e
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(!s.entries.iter().any(|e| e.id == eid))
    });
    session(cx, &lea, |s| s.vault.put_entry(&entry).unwrap());
    sync(cx, &lea);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(s.entries.iter().any(|e| e.id == eid))
    });

    // The contacts folder deleted: the colours stay.
    lea.update(cx, |a, cx| a.org_delete_space(first, cx));
    cx.run_until_parked();
    sync(cx, &lea);
    sync(cx, &hugo);
    for app in [&lea, &hugo] {
        session(cx, app, |s| {
            assert!(!s.spaces.iter().any(|x| x.id == first));
            let x = s.shared_labels.iter().find(|x| x.space == cal).unwrap();
            assert_eq!(x.color("Client"), Some("teal"));
            assert_eq!(x.color("VIP"), Some("orange"));
        });
    }
}

/// D-305 (mockup 98): every space not reserved is every member's, admins included (an admin
/// left out of a contacts folder saw no contacts); Spaces cut by kind; a reserved space of
/// another stays apart.
#[gpui_kit::test]
fn every_space_not_reserved_reaches_admins(cx: &mut TestAppContext) {
    use cleis_core::org::{MemberChange, SUPER_ADMIN};
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    // Hugo made an admin, then spaces made afterwards: a contacts folder, a Vault space, a
    // Stack space, and Lea's reserved one.
    let hugo_id = session(cx, &hugo, |s| s.org.as_ref().unwrap().m.member);
    lea.update(cx, |a, cx| {
        a.org_member(
            MemberChange {
                member: hugo_id,
                role: Some(SUPER_ADMIN.into()),
                ..Default::default()
            },
            cx,
        );
        a.org_new_contacts_space("Suppliers".into(), false, cx);
        a.org_new_space(
            "Tools".into(),
            cleis_core::org::SpaceMode::EndToEnd,
            false,
            cx,
        );
        a.org_new_library_space("Projects".into(), false, cx);
        a.org_new_space(
            "Mine".into(),
            cleis_core::org::SpaceMode::EndToEnd,
            true,
            cx,
        );
    });
    cx.run_until_parked();
    for _ in 0..3 {
        sync(cx, &lea);
        sync(cx, &hugo);
    }
    session(cx, &hugo, |s| {
        assert!(
            s.spaces
                .iter()
                .any(|x| x.name == "Suppliers" && x.for_contacts),
            "the contacts folder reached the admin"
        );
        assert!(s.spaces.iter().any(|x| x.name == "Tools"));
        assert!(
            s.stack_spaces.iter().any(|x| x.name == "Projects"),
            "a Stack space, never in the Vault"
        );
        assert!(s.spaces.iter().all(|x| x.name != "Projects"));
        assert!(
            s.spaces.iter().all(|x| x.name != "Mine"),
            "reserved: not given"
        );
        let sections = cleis_app::screens::library::sections(s);
        assert!(
            sections.iter().any(|(_, n)| n == "Projects"),
            "a section of the Library"
        );
    });
    // Lea's Spaces: one table cut by kind.
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    for k in ["vault", "contacts"] {
        assert!(window_has(cx, lh, &format!("space-kind-{k}")), "{k}");
    }
    // 22/12/2026: no Stack part.
    assert!(!window_has(cx, lh, "space-kind-stack"));
    // Hugo's: Lea's reserved space apart, folded; Join greyed (it has an owner).
    act(cx, hh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, hh, |w, cx| w.click("set-Members", cx));
    reveal(cx, hh, "spaces-others");
    act(cx, hh, |w, cx| w.click("spaces-others", cx));
    let mine = session(cx, &lea, |s| {
        s.spaces.iter().find(|x| x.name == "Mine").unwrap().id
    });
    // Its rows below the fold of the page.
    act(cx, hh, |w, cx| {
        w.scroll(
            "settings-body",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-3000.))),
            cx,
        )
    });
    assert!(window_has(cx, hh, &format!("others-row-{mine}")));
    act(cx, hh, |w, cx| w.click(format!("join-{mine}"), cx));
    cx.run_until_parked();
    session(cx, &hugo, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        let sv = st.spaces.iter().find(|x| x.id == mine).unwrap();
        assert!(
            !sv.members.contains(&st.me.id),
            "only its owner adds members"
        );
    });
}

/// The server folder of "this computer" is one for the whole process (`host::use_dir`): the
/// tests that set it run one at a time (02/12/2026: they raced on the user's PC).
static HOST_DIR: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// D-181: the Super Admin moves the organization to a server on this computer; the old one
/// only says where it went, the app follows.
#[gpui_kit::test]
fn organization_moves_here(cx: &mut TestAppContext) {
    if cleis_app::host::server_exe().is_none() {
        assert!(
            std::env::var_os("CLEIS_REQUIRE_ALL").is_none(),
            "not run: seamline-server is not built"
        );
        eprintln!("skipped: seamline-server is not built");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let _host = HOST_DIR.lock().unwrap_or_else(|e| e.into_inner());
    cleis_app::host::use_dir(dir.path().join("moved"));
    let (addr, code) = server(dir.path().join("old"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    // An invitation given before the move (10/12/2026).
    act(cx, h, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, h, |w, cx| w.click("set-Members", cx));
    act(cx, h, |w, cx| w.click("invite", cx));
    act(cx, h, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &app, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, h, |w, cx| w.click("invite-done", cx));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.join.place = cleis_app::screens::org::OrgPlace::Here;
            if let Some(o) = s.org.as_mut() {
                o.ui.moving = Some(cleis_app::screens::org_move::MoveState::new());
            }
        }
        a.move_continue(cx);
        a.move_copy(cx);
    });
    let mut address = None;
    for _ in 0..100 {
        cx.run_until_parked();
        address = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.org.as_ref().and_then(|o| {
                let m = o.ui.moving.as_ref()?;
                assert!(m.error.is_none(), "{:?}", m.error);
                m.address.clone()
            }),
            _ => None,
        });
        if address.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let address = address.expect("copied");
    app.update(cx, |a, cx| a.move_switch(cx));
    cx.run_until_parked();
    sync(cx, &app);
    session(cx, &app, |s| {
        let o = s.org.as_ref().unwrap();
        assert_eq!(o.m.address, address);
        assert!(o.error.is_none(), "{:?}", o.error);
        assert_eq!(o.me().map(|m| m.name.as_str()), Some("Lea Martin"));
        // Hosted by this computer from now on (Settings › Server › Start with the system).
        assert_eq!(
            o.local.host_dir.as_deref(),
            Some(dir.path().join("moved").as_path())
        );
    });
    // The old place turns the app away and says where it went.
    let old = seamline_net::Client::new(&addr, seamline_net::Trust::FirstSight);
    let r = old.send("GET", "/v1/moved", None).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
    assert_eq!(v["to"], address.as_str());
    // 10/12/2026: Hugo joins with the old address; his app follows to the new one.
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        let o = s.org.as_ref().expect("joined");
        assert_eq!(o.m.address, address);
        assert_eq!(o.me().map(|m| m.name.as_str()), Some("Hugo Bernard"));
    });
    // Mockup 90: the move stays in Settings › Server, kept in Lea's vault; Hugo signed in to the
    // new place, so he has moved; Move… is off until the old place's last day.
    sync(cx, &app);
    session(cx, &app, |s| {
        let o = s.org.as_ref().unwrap();
        let rec = cleis_app::screens::org_move::under_way(s, &o.m.key()).expect("kept");
        assert_eq!(rec.to, address);
        assert_eq!(
            cleis_app::screens::org_move::load_records(&s.vault).get(&o.m.key()),
            Some(&rec)
        );
        let hugo = o
            .state
            .as_ref()
            .unwrap()
            .members
            .iter()
            .find(|m| m.name == "Hugo Bernard")
            .unwrap();
        assert!(hugo.last_sign_in.is_some_and(|t| t >= rec.at - 120));
        // Seamline 0.5.6 (D-300): the new place keeps the move too, for every Admin.
        let kept = o
            .state
            .as_ref()
            .unwrap()
            .moved_in
            .clone()
            .expect("kept by the new place");
        assert_eq!((kept.at, kept.until), (rec.at, rec.until));
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(o) = s.org.as_mut()
        {
            o.ui.moving = None;
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("set-Server", cx));
    assert!(window_has(cx, h, "move-card"));
    cleis_app::host::stop();
}

/// Scenario (mockup 57, D-187): the Super Admin sets Microsoft sign-in from Settings › Server;
/// Save writes the server's file and Microsoft becomes a sign-in method. No e-mail card any more
/// (D-195).
#[gpui_kit::test]
fn server_sign_in_set_from_settings(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = Tab::Settings;
            s.settings_page = "Server";
        }
        cx.notify();
    });
    let loaded = |cx: &mut TestAppContext| {
        session(cx, &app, |s| {
            s.org
                .as_ref()
                .and_then(|o| o.ui.sending.as_ref())
                .is_some_and(|u| u.view.is_some() && u.busy.is_none())
        })
    };
    for _ in 0..100 {
        act(cx, h, |_, _| {});
        if loaded(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(loaded(cx), "the server's sending settings are read");
    act(cx, h, |w, cx| {
        w.scroll(
            "org-sync",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-380.))),
            cx,
        )
    });
    assert!(!window_has(cx, h, "smtp-host"), "e-mail retired (D-195)");
    // Mockup 73d: Microsoft › Set up, its own registration under Advanced.
    assert!(!window_has(cx, h, "m-tenant"));
    act(cx, h, |w, cx| w.click("signin-add-microsoft", cx));
    assert!(
        window_has(cx, h, "signin-work"),
        "the work account's sign-in"
    );
    act(cx, h, |w, cx| w.click("signin-advanced", cx));
    act(cx, h, |w, cx| w.click("m-tenant", cx));
    act(cx, h, |w, cx| w.input("0000-tenant-example", cx));
    act(cx, h, |w, cx| w.click("m-id", cx));
    act(cx, h, |w, cx| w.input("1111-client-example", cx));
    act(cx, h, |w, cx| w.click("m-domains", cx));
    act(cx, h, |w, cx| w.input("example-studio.com", cx));
    act(cx, h, |w, cx| w.click("microsoft-save", cx));
    let saved = |cx: &mut TestAppContext| {
        session(cx, &app, |s| {
            s.org
                .as_ref()
                .and_then(|o| o.ui.sending.as_ref())
                .and_then(|u| u.view.as_ref())
                .is_some_and(|v| v.oidc.iter().any(|p| p.name == "microsoft"))
        })
    };
    for _ in 0..100 {
        act(cx, h, |_, _| {});
        if loaded(cx) && saved(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let file =
        std::fs::read_to_string(dir.path().join("srv").join("seamline-server.toml")).unwrap();
    assert!(file.contains("1111-client-example"), "{file}");
    assert!(
        file.contains("login.microsoftonline.com/0000-tenant-example/v2.0"),
        "{file}"
    );
    assert!(!file.contains("smtp"), "{file}");
    assert!(
        !window_has(cx, h, "m-tenant"),
        "the dialog closes once saved"
    );
    assert!(window_has(cx, h, "signin-row-microsoft"));
    sync(cx, &app);
    session(cx, &app, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        assert!(st.methods.contains(&cleis_core::org::Method::Microsoft));
        assert!(!st.methods.contains(&cleis_core::org::Method::Email));
    });
}

/// Publish my calendar (D-163, 03/12/2026): with an organization on a server, the switch of
/// Settings › Calendar turns on, the link is served by that server (`/cal/<token>.ics`), and the
/// organization serving it is kept whichever is shown; turned off, the link stops answering.
#[gpui_kit::test]
fn calendar_published_as_a_link(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            let home = s.vault.home_space();
            let day = s.agenda.day;
            let e = cleis_core::work::Event {
                space: home,
                title: "Studio visit".into(),
                day,
                end_day: day,
                start: Some(10 * 60),
                end: Some(11 * 60),
                ..Default::default()
            };
            s.vault.put_event(&e).unwrap();
            s.agenda.events.push(e);
            s.tab = Tab::Settings;
            s.settings_page = "Calendar";
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("set-publish", cx));
    cx.run_until_parked();
    let (token, org, key, m) = session(cx, &app, |s| {
        let p = &s.prefs.calendar.publish;
        let o = s.org.as_ref().unwrap();
        (p.token.clone(), p.org.clone(), o.m.key(), o.m.clone())
    });
    assert!(!token.is_empty(), "a link made");
    assert_eq!(org, key, "served by this organization");
    assert!(window_has(cx, h, "set-publish-link"));
    let get = |token: &str| {
        seamline_net::Client::new(&m.address, m.trust())
            .send("GET", &format!("/cal/{token}.ics"), None)
            .unwrap()
    };
    let r = get(&token);
    assert_eq!(r.status, 200);
    let body = String::from_utf8(r.body).unwrap();
    assert!(body.contains("BEGIN:VCALENDAR") && body.contains("BEGIN:VEVENT"));
    assert!(!body.contains("Studio visit"), "busy times only by default");
    // Turned off: the server forgets it.
    act(cx, h, |w, cx| w.click("set-publish", cx));
    cx.run_until_parked();
    assert_eq!(get(&token).status, 404);
}

/// Mockup 91 (S-13): an organization on a server keeps nothing on this computer: its item lives
/// in memory, the vault file never holds it; Sync & backups asks the server for its data and
/// makes a backup there (Back up now).
#[gpui_kit::test]
fn organization_kept_on_its_server_only(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let path = dir.path().join("lea.cleis");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    act(cx, h, |w, cx| w.click("new-space", cx));
    act(cx, h, |w, cx| {
        w.click("space-name", cx);
        w.input("General", cx);
        w.click("space-create", cx);
    });
    sync(cx, &app);
    let key = session(cx, &app, |s| s.org.as_ref().unwrap().m.key());
    let space = session(cx, &app, |s| {
        s.org.as_ref().unwrap().state.as_ref().unwrap().spaces[0].id
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            assert!(s.vault.is_volatile_org(&key));
            s.vault
                .put_entry(&cleis_core::Entry::new(space, "Example Hosting"))
                .unwrap();
        }
        cx.notify();
    });
    sync(cx, &app);
    let on_disk = || {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.query_row(
            "SELECT (SELECT count(*) FROM spaces WHERE org IS NOT NULL)
                  + (SELECT count(*) FROM records r JOIN spaces s ON s.id = r.space WHERE s.org IS NOT NULL)",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(
        on_disk(),
        0,
        "nothing of the organization in the vault file"
    );
    session(cx, &app, |s| {
        assert!(
            s.vault
                .entries()
                .unwrap()
                .iter()
                .any(|e| e.name == "Example Hosting")
        );
        assert!(!s.vault.org_has_dirty(&key).unwrap(), "sent to the server");
    });
    // Mockup 93, item 2: the Stack the server keeps as files, given with its storage.
    let stack = dir.path().join("srv").join("Stack").join("Team Films");
    std::fs::create_dir_all(&stack).unwrap();
    std::fs::write(stack.join("Brief.md"), b"# Brief").unwrap();
    // Sync & backups: the server's data, Back up now.
    app.update(cx, |a, cx| a.org_storage_view(cx));
    for _ in 0..100 {
        cx.run_until_parked();
        if session(cx, &app, |s| s.org.as_ref().unwrap().ui.storage.is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    session(cx, &app, |s| {
        let st = s.org.as_ref().unwrap().ui.storage.clone().unwrap();
        assert!(st.data_bytes > 0);
        let sp = st.stack.expect("the Stack folder");
        assert_eq!((sp.files, sp.bytes), (1, 7));
        assert!(st.backups.is_empty());
    });
    app.update(cx, |a, cx| a.org_storage_backup(cx));
    let mut made = 0;
    for _ in 0..200 {
        cx.run_until_parked();
        made = session(cx, &app, |s| {
            s.org
                .as_ref()
                .unwrap()
                .ui
                .storage
                .as_ref()
                .map_or(0, |st| st.backups.len())
        });
        if made > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(made, 1, "a backup made by the server");
    session(cx, &app, |s| {
        let b = &s.org.as_ref().unwrap().ui.storage.as_ref().unwrap().backups[0];
        assert_eq!(b.by.as_deref(), Some("Lea Martin"));
    });
    // Mockup 93: Move… the data: the server's machine read through the server (its disks, the
    // folders of one), then the data copied to an empty folder of the same machine; the
    // server keeps its address (here it does not start again: the copy and the pointer).
    seamline_server::relocate::hold_restart();
    let target = dir.path().join("disk2");
    std::fs::create_dir_all(&target).unwrap();
    let a2 = app.clone();
    act(cx, h, move |w, cx| {
        a2.update(cx, |a, cx| a.open_relocate(w, cx))
    });
    let listed = |cx: &mut TestAppContext| {
        session(cx, &app, |s| {
            s.org
                .as_ref()
                .unwrap()
                .ui
                .relocate
                .as_ref()
                .is_some_and(|b| {
                    b.folders.is_some() && b.server.as_ref().is_some_and(|sv| !sv.disks.is_empty())
                })
        })
    };
    for _ in 0..100 {
        cx.run_until_parked();
        if listed(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(listed(cx), "the server's disks and folders");
    assert!(window_has(cx, h, "data-dialog"));
    let shown = target.display().to_string();
    app.update(cx, |a, cx| a.browse_to(shown, cx));
    for _ in 0..100 {
        cx.run_until_parked();
        let ready = session(cx, &app, |s| {
            s.org
                .as_ref()
                .unwrap()
                .ui
                .relocate
                .as_ref()
                .is_some_and(|b| {
                    b.folders.as_ref().is_some_and(|f| f.is_empty()) && b.path.ends_with("disk2")
                })
        });
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app.update(cx, |a, cx| a.browse_use(cx));
    for _ in 0..200 {
        cx.run_until_parked();
        if target.join("server.db").exists()
            && session(cx, &app, |s| {
                s.org.as_ref().unwrap().ui.storage_busy.is_none()
            })
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(target.join("server.db").exists(), "the data copied there");
    assert!(
        dir.path()
            .join("srv")
            .join("seamline-data-moved.json")
            .exists(),
        "the old folder points to the new one"
    );
    assert!(!window_has(cx, h, "data-dialog"), "the dialog closed");
    // Mockup 93, items 10-11: a move made before Seamline 0.5.6 shows from the server's data alone (a
    // member last seen before this place held the organization), and People lists who has not
    // signed in since.
    let key = session(cx, &app, |s| s.org.as_ref().unwrap().m.key());
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            let o = s.org.as_mut().unwrap();
            let st = o.state.as_mut().unwrap();
            let now = cleis_core::now();
            st.here_since = Some(now - 3_600);
            let mut other = st.members[0].clone();
            other.id = cleis_core::MemberId::new();
            other.name = "Rob Example".into();
            other.last_sign_in = Some(now - 86_400);
            st.members.push(other);
        }
        cx.notify();
    });
    session(cx, &app, |s| {
        let r = cleis_app::screens::org_move::under_way(s, &key).expect("a move under way");
        assert_eq!(r.until, 0, "no last day for an earlier move");
        let o = s.org.as_ref().unwrap();
        let st = o.state.as_ref().unwrap();
        let show = cleis_app::screens::org::MemberShow::NotSince(r.at);
        let waiting: Vec<_> = st
            .members
            .iter()
            .filter(|m| show.keeps(m))
            .map(|m| m.name.clone())
            .collect();
        assert_eq!(waiting, vec!["Rob Example".to_owned()]);
    });
}

/// Mockups 58 (D-193): an invitation with every space that is not reserved, its code without
/// expiry; the member then adds a second computer with "Add a device": the same member there,
/// the space key wrapped to that computer by the first one.
#[gpui_kit::test]
fn member_adds_another_computer(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    let design = lea
        .update(cx, |a, cx| a.org_new_space_quiet("Design".into(), cx))
        .unwrap();
    sync(cx, &lea);
    // Invite: Design ticked by default, a code without expiry.
    act(cx, lh, |w, cx| {
        w.click("tab-Vault", cx);
        w.click("tab-Settings", cx)
    });
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    // D-305: every space not reserved goes with the invitation.
    assert!(session(cx, &lea, |s| {
        let o = s.org.as_ref().unwrap();
        cleis_app::screens::org::everyones(s, o, o.state.as_ref().unwrap()).contains(&design)
    }));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        w.click("inv-valid-3", cx);
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    sync(cx, &lea);
    session(cx, &lea, |s| {
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        assert_eq!(st.invites[0].expires, cleis_core::org::NO_EXPIRY);
    });
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);
    let hugo_id = session(cx, &hugo, |s| {
        assert!(s.vault.space_key(design).is_some(), "Design reached Hugo");
        s.org.as_ref().unwrap().m.member
    });
    // Hugo's own "Add a device" code.
    hugo.update(cx, |a, cx| a.open_device(hugo_id, cx));
    cx.run_until_parked();
    act(cx, hh, |w, cx| w.click("dev-create", cx));
    let dev_code = session(cx, &hugo, |s| {
        s.org
            .as_ref()
            .unwrap()
            .ui
            .device
            .as_ref()
            .unwrap()
            .code
            .clone()
    })
    .expect("a device code");
    act(cx, hh, |w, cx| w.click("dev-done", cx));
    // His laptop joins with it: the same member.
    let (dh, laptop) = open(cx, &dir.path().join("laptop.cleis"));
    cx.run_until_parked();
    first_launch(cx, dh, &addr, &dev_code, None);
    sync(cx, &laptop);
    sync(cx, &hugo);
    sync(cx, &laptop);
    session(cx, &laptop, |s| {
        let o = s.org.as_ref().unwrap();
        assert_eq!(o.m.member, hugo_id, "the same member");
        assert_eq!(o.state.as_ref().unwrap().me.devices, 1);
        assert!(s.vault.space_key(design).is_some(), "Design on the laptop");
    });
    // Hugo keeps his own copy.
    sync(cx, &hugo);
    session(cx, &hugo, |s| assert!(s.vault.space_key(design).is_some()));
}

/// Mockup 60a: the server's version in Settings › Server; Update when a newer one is known;
/// a version GitHub cannot give (here no network at all) is said, the server keeps its own.
#[gpui_kit::test]
fn server_update_asked_from_settings(cx: &mut TestAppContext) {
    // Never GitHub from a test: a place that answers nothing.
    seamline_server::selfupdate::set_api(Some("http://127.0.0.1:9/repos/none".into()));
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = Tab::Settings;
            s.settings_page = "Server";
        }
        cx.notify();
    });
    let version = |cx: &mut TestAppContext| {
        session(cx, &app, |s| {
            s.org
                .as_ref()
                .and_then(|o| o.ui.sending.as_ref())
                .and_then(|u| u.server_version.clone())
        })
    };
    for _ in 0..100 {
        act(cx, h, |_, _| {});
        if version(cx).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(version(cx).as_deref(), Some(seamline_server::VERSION));
    assert!(!window_has(cx, h, "server-update"), "nothing newer known");
    // 17/12/2026: the check asks Seamline's versions (a stand-in): a pre-release counts, a draft
    // never, nor a version whose server archive is not there (yet).
    let archive = |v: &str| {
        serde_json::json!([
            {"name": format!("Seamline-Server-{v}-abc1234.zip"), "browser_download_url": "z"},
            {"name": "SHA256SUMS", "browser_download_url": "s"},
        ])
    };
    *cleis_app::update::SEAMLINE_STAND_IN.lock().unwrap() = Some(serde_json::json!([
        {"tag_name": "v99.0.0", "draft": true, "prerelease": false, "html_url": "d", "assets": archive("99.0.0")},
        {"tag_name": "v98.0.0", "draft": false, "prerelease": false, "html_url": "e", "assets": []},
        {"tag_name": "v9.9.9-beta.1", "draft": false, "prerelease": true, "html_url": "p", "assets": archive("9.9.9-beta.1")},
    ]));
    act(cx, h, |w, cx| w.click("server-check", cx));
    for _ in 0..100 {
        act(cx, h, |_, _| {});
        if window_has(cx, h, "server-update") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    *cleis_app::update::SEAMLINE_STAND_IN.lock().unwrap() = None;
    assert!(
        window_has(cx, h, "server-update"),
        "the pre-release offered"
    );
    assert_eq!(
        cleis_app::screens::sending::latest_known(None),
        "9.9.9-beta.1"
    );
    cleis_app::screens::sending::set_server_latest(Some("9.9.9".into()));
    act(cx, h, |_, _| {});
    act(cx, h, |w, cx| w.click("server-update", cx));
    act(cx, h, |w, cx| w.click("server-update-go", cx));
    let failed = |cx: &mut TestAppContext| {
        session(cx, &app, |s| {
            s.org
                .as_ref()
                .and_then(|o| o.ui.sending.as_ref())
                .and_then(|u| u.updating.clone())
                .is_some_and(|u| u.2.is_some())
        })
    };
    for _ in 0..200 {
        act(cx, h, |_, _| {});
        if failed(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    cleis_app::screens::sending::set_server_latest(None);
    assert!(failed(cx), "said not updated");
    assert_eq!(version(cx).as_deref(), Some(seamline_server::VERSION));
    // Mockups 67b-67d: the panel shows the server's own log, Close hides it, a click on the
    // version's state shows it again.
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "srv-update-panel"));
    let log = session(cx, &app, |s| {
        s.org
            .as_ref()
            .and_then(|o| o.ui.sending.as_ref())
            .map(|u| u.log.clone())
            .unwrap_or_default()
    });
    assert!(log.iter().any(|l| l.contains("read on GitHub")), "{log:?}");
    act(cx, h, |w, cx| w.click("srv-update-close", cx));
    assert!(!window_has(cx, h, "srv-update-panel"));
    act(cx, h, |w, cx| w.click("server-update-failed", cx));
    assert!(window_has(cx, h, "srv-update-panel"));
}

/// Mockup 62 (D-200): the address in use stops answering: the sync goes on at another one that
/// answers with the same certificate; the menu of the Address row puts one first.
#[gpui_kit::test]
fn server_reached_at_another_address(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    // Nothing answers on port 1 of this machine.
    let dead = "127.0.0.1:1".to_owned();
    let (d2, a2) = (dead.clone(), addr.clone());
    app.update(cx, move |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(o) = s.org.as_mut()
        {
            o.m.address = d2;
            o.m.mine = vec![a2];
            o.token = None;
        }
        cx.notify();
    });
    sync(cx, &app);
    let (now, reach, mine) = session(cx, &app, |s| {
        let o = s.org.as_ref().unwrap();
        (o.m.address.clone(), o.ui.reach.clone(), o.m.mine.clone())
    });
    assert_eq!(now, addr, "switched to the one that answers");
    assert_eq!(reach.get(&dead), Some(&false));
    assert_eq!(reach.get(&addr), Some(&true));
    assert_eq!(mine, vec![addr.clone()]);
    // Use first, from the menu of the Address row.
    let d3 = dead.clone();
    app.update(cx, move |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            if let Some(o) = s.org.as_mut() {
                o.m.mine.push(d3);
            }
            s.tab = Tab::Settings;
            s.settings_page = "Server";
        }
        cx.notify();
    });
    act(cx, h, |_, _| {});
    act(cx, h, |w, cx| w.click("addr-more", cx));
    act(cx, h, |w, cx| w.click("addr-more-1", cx));
    act(cx, h, |w, cx| w.click("addr-first", cx));
    let now = session(cx, &app, |s| s.org.as_ref().unwrap().m.address.clone());
    assert_eq!(now, dead);
    // The next sync comes back to the one that answers.
    sync(cx, &app);
    let now = session(cx, &app, |s| s.org.as_ref().unwrap().m.address.clone());
    assert_eq!(now, addr);
}

/// A stand-in for Microsoft's sign-in and Graph (mockup 73d): the token (an ID token with the
/// tenant), `/me`, and the shared mailbox `team@example-studio.com` — its calendars, their
/// events, an event changed from Cleis.
struct FakeGraph {
    events: std::sync::Mutex<Vec<(String, serde_json::Value)>>,
    patched: std::sync::Mutex<Vec<(String, serde_json::Value)>>,
    paths: std::sync::Mutex<Vec<String>>,
}

fn fake_graph() -> (String, std::sync::Arc<FakeGraph>) {
    use std::io::{Read, Write};
    use std::sync::Arc;
    let st = Arc::new(FakeGraph {
        events: Default::default(),
        patched: Default::default(),
        paths: Default::default(),
    });
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let st2 = st.clone();
    std::thread::spawn(move || {
        for stream in l.incoming() {
            let Ok(mut stream) = stream else { continue };
            let st = st2.clone();
            std::thread::spawn(move || {
                let mut buf = vec![];
                let mut chunk = [0u8; 8192];
                let (head, body) = loop {
                    let n = stream.read(&mut chunk).unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..i]).to_string();
                        let len = head
                            .lines()
                            .find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.eq_ignore_ascii_case("content-length")
                                    .then(|| v.trim().parse::<usize>().ok())?
                            })
                            .unwrap_or(0);
                        while buf.len() < i + 4 + len {
                            let n = stream.read(&mut chunk).unwrap_or(0);
                            if n == 0 {
                                break;
                            }
                            buf.extend_from_slice(&chunk[..n]);
                        }
                        break (head, buf[i + 4..].to_vec());
                    }
                };
                let line = head.lines().next().unwrap_or_default().to_owned();
                let mut parts = line.split(' ');
                let method = parts.next().unwrap_or_default().to_owned();
                let target = parts.next().unwrap_or_default().to_owned();
                let path = target
                    .split('?')
                    .next()
                    .unwrap_or_default()
                    .replace("%40", "@");
                st.paths.lock().unwrap().push(format!("{method} {path}"));
                let id_token = {
                    use data_encoding::BASE64URL_NOPAD as B;
                    format!(
                        "{}.{}.sig",
                        B.encode(br#"{"alg":"RS256"}"#),
                        B.encode(br#"{"email":"lea@example-studio.com","tid":"tenant-0001"}"#)
                    )
                };
                let mbox = "/users/team@example-studio.com";
                let json = if path == "/token" {
                    serde_json::json!({"access_token": "t", "refresh_token": "r",
                        "expires_in": 3600, "id_token": id_token,
                        "scope": "Calendars.ReadWrite.Shared Contacts.ReadWrite.Shared"})
                } else if path == "/me" {
                    serde_json::json!({"mail": "lea@example-studio.com"})
                } else if path == format!("{mbox}/calendars") {
                    serde_json::json!({"value": [
                        {"id": "c1", "name": "Calendar", "hexColor": "#5b8def"},
                        {"id": "c2", "name": "Shoots", "hexColor": "#a77bf0"},
                    ]})
                } else if let Some(rest) = path.strip_prefix(&format!("{mbox}/calendars/")) {
                    let cal = rest.split('/').next().unwrap_or_default();
                    let v: Vec<_> = st
                        .events
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|(c, _)| c == cal)
                        .map(|(_, e)| e.clone())
                        .collect();
                    serde_json::json!({ "value": v })
                } else if let Some(id) = path.strip_prefix(&format!("{mbox}/events/")) {
                    let change: serde_json::Value =
                        serde_json::from_slice(&body).unwrap_or_default();
                    st.patched
                        .lock()
                        .unwrap()
                        .push((id.to_owned(), change.clone()));
                    let mut all = st.events.lock().unwrap();
                    if let Some((_, e)) = all.iter_mut().find(|(_, e)| e["id"] == id) {
                        for (k, v) in change.as_object().into_iter().flatten() {
                            e[k] = v.clone();
                        }
                        e["changeKey"] = "k2".into();
                    }
                    serde_json::json!({"id": id, "changeKey": "k2"})
                } else if path.starts_with(&format!("{mbox}/contact")) {
                    serde_json::json!({"value": []})
                } else {
                    serde_json::json!({})
                };
                let b = json.to_string();
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",
                        b.len()
                    )
                    .as_bytes(),
                );
            });
        }
    });
    (base, st)
}

/// Scenario (mockup 73d): the Super Admin sets Microsoft from Settings › Server with a work
/// account — one sign-in, nothing typed: the tenant and the domain come from it. The shared
/// mailbox team@ is entered; Save writes the server's file and keeps the mailbox, whose
/// contacts are synced. Its calendars are no longer read (request of 15/12/2026): none is
/// asked of Graph, and an event read from them before is taken out at the sync.
#[gpui_kit::test]
fn work_account_and_shared_mailbox(cx: &mut TestAppContext) {
    let (base, graph) = fake_graph();
    let today = cleis_app::screens::agenda::today();
    let iso = |d: i64, h: u32| format!("{}T{h:02}:00:00.0000000", cleis_core::work::iso(d));
    *graph.events.lock().unwrap() = vec![
        (
            "c1".into(),
            serde_json::json!({"id": "e1", "changeKey": "k1", "subject": "Weekly meeting",
                "start": {"dateTime": iso(today, 9), "timeZone": "UTC"},
                "end": {"dateTime": iso(today, 10), "timeZone": "UTC"},
                "isAllDay": false, "type": "singleInstance"}),
        ),
        (
            "c2".into(),
            serde_json::json!({"id": "e2", "changeKey": "k1", "subject": "Dentist",
                "sensitivity": "private",
                "start": {"dateTime": iso(today, 0), "timeZone": "UTC"},
                "end": {"dateTime": iso(today + 1, 0), "timeZone": "UTC"},
                "isAllDay": true, "type": "singleInstance"}),
        ),
    ];
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    app.update(cx, |a, _| {
        a.cloud_hosts = cleis_app::cloud::CloudHosts::stand_in(&base);
    });
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    // A contacts folder of the organization (linked by Contacts → Organization contacts).
    app.update(cx, |a, cx| {
        a.org_new_contacts_space("Clients".into(), false, cx)
    })
    .unwrap();
    sync(cx, &app);
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = Tab::Settings;
            s.settings_page = "Server";
        }
        cx.notify();
    });
    let until =
        |cx: &mut TestAppContext, what: &str, f: &dyn Fn(&cleis_app::app::Session) -> bool| {
            for _ in 0..150 {
                act(cx, h, |_, _| {});
                if session(cx, &app, |s| f(s)) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            panic!("{what}");
        };
    until(cx, "settings read", &|s| {
        s.org
            .as_ref()
            .and_then(|o| o.ui.sending.as_ref())
            .is_some_and(|u| u.view.is_some())
    });
    act(cx, h, |w, cx| {
        w.scroll(
            "org-sync",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-380.))),
            cx,
        )
    });
    act(cx, h, |w, cx| w.click("signin-add-microsoft", cx));
    // Sign in with a work account: the browser comes back.
    // Never parked between the click and the browser's answer (the wait would run out).
    cx.update_window(h.into(), |_, w, cx| w.click("signin-work", cx))
        .unwrap();
    let url = app.read_with(cx, |a, _| a.outlook_url.clone().expect("Microsoft's page"));
    assert!(url.contains("Calendars.ReadWrite.Shared"), "{url}");
    let q: std::collections::HashMap<String, String> = url
        .split_once('?')
        .unwrap()
        .1
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| {
            let mut out = vec![];
            let b = v.as_bytes();
            let mut i = 0;
            while i < b.len() {
                if b[i] == b'%' && i + 2 < b.len() {
                    out.push(u8::from_str_radix(&v[i + 1..i + 3], 16).unwrap());
                    i += 3;
                } else {
                    out.push(b[i]);
                    i += 1;
                }
            }
            (k.to_owned(), String::from_utf8(out).unwrap())
        })
        .collect();
    let (state, redirect) = (q["state"].clone(), q["redirect_uri"].clone());
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(redirect.trim_start_matches("http://")).unwrap();
        let _ = s.write_all(
            format!("GET /?code=abc&state={state} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes(),
        );
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
    });
    until(cx, "signed in", &|s| {
        s.org
            .as_ref()
            .and_then(|o| o.ui.sending.as_ref())
            .is_some_and(|u| u.work.is_some())
    });
    assert!(window_has(cx, h, "signin-account"));
    // The shared mailbox: entered, nothing read of it before Save.
    act(cx, h, |w, cx| w.click("signin-shared", cx));
    act(cx, h, |w, cx| w.input("team@example-studio.com", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    assert!(
        !window_has(cx, h, "signin-cal-on"),
        "no calendars to choose"
    );
    // An event read from the mailbox's calendars by an earlier version.
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        // Kept in the vault's own space: where it is matters not, its calendar key does.
        let space = s.vault.spaces().unwrap()[0].id;
        let mut e = cleis_core::work::Event {
            id: cleis_core::EventId::new(),
            space,
            title: "Old mailbox event".into(),
            day: today,
            end_day: today,
            ..Default::default()
        };
        e.outside = Some(cleis_core::outside::OutsideRef {
            calendar: "mbox:team@example-studio.com:c1".into(),
            id: "old".into(),
            ..Default::default()
        });
        s.vault.put_event(&e).unwrap();
        s.agenda.events.push(e);
    });
    act(cx, h, |w, cx| w.click("microsoft-save", cx));
    until(cx, "mailbox synced", &|s| {
        !s.mailbox.busy
            && s.vault
                .mailboxes()
                .unwrap()
                .pop()
                .is_some_and(|m| m.last_at > 0)
    });
    let file =
        std::fs::read_to_string(dir.path().join("srv").join("seamline-server.toml")).unwrap();
    assert!(
        file.contains("login.microsoftonline.com/tenant-0001/v2.0"),
        "{file}"
    );
    assert!(file.contains("cleis-test-microsoft"), "{file}");
    assert!(file.contains("example-studio.com"), "{file}");
    session(cx, &app, |s| {
        let m = s.vault.mailboxes().unwrap().pop().unwrap();
        assert_eq!(m.shared, "team@example-studio.com");
        assert_eq!(m.tenant, "tenant-0001");
        assert_eq!(m.last_error, None);
        assert!(
            !s.agenda.events.iter().any(|e| e
                .outside
                .as_ref()
                .is_some_and(|r| cleis_core::mailbox::is_mailbox_calendar(&r.calendar))),
            "the mailbox's old events taken out"
        );
        assert!(
            !s.vault.events().unwrap().iter().any(|e| e
                .outside
                .as_ref()
                .is_some_and(|r| cleis_core::mailbox::is_mailbox_calendar(&r.calendar))),
            "and erased"
        );
    });
    let paths = graph.paths.lock().unwrap().clone();
    assert!(
        paths
            .iter()
            .any(|p| p.contains("/users/team@example-studio.com/contact")),
        "the shared mailbox's contacts, not the account's: {paths:?}"
    );
    assert!(
        !paths
            .iter()
            .any(|p| p.contains("/users/team@example-studio.com/calendar")),
        "its calendars are not read: {paths:?}"
    );
    // 22/12/2026 (user's report): disconnected then connected again, the server takes the new
    // sign-in (the same id was refused at every sync, "erased on the server", then lost).
    let connect = |cx: &mut TestAppContext, token: &str| {
        let g = cleis_app::cloud::Grant {
            token: token.into(),
            refresh: "again".into(),
            expires: cleis_core::now() + 3600,
            ..Default::default()
        };
        let api = base.clone();
        app.update(cx, |a, cx| {
            a.session().unwrap().mailbox.chosen = Some(Default::default());
            a.mailbox_adopt(
                cleis_core::mailbox::Service::Outlook,
                g,
                "lea@example-studio.com".into(),
                api,
                cx,
            )
        });
    };
    sync(cx, &app);
    app.update(cx, |a, cx| a.mailbox_disconnect(cx));
    sync(cx, &app);
    connect(cx, "second");
    sync(cx, &app);
    session(cx, &app, |s| {
        let all = s.vault.mailboxes().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].token, "second");
        assert!(
            !s.client_log
                .lines
                .iter()
                .any(|l| l.message.contains("not taken by the server")),
            "taken by the server"
        );
    });
}

/// Mockup 93, item 8: + Network folder gives the server a copy to a share of the local
/// network (SMB); the server writes a test file there before it keeps it. Needs a share:
/// `CLEIS_SMB_TEST='host,share/folder,user,password'` (a Samba of this machine).
#[gpui_kit::test]
#[ignore]
fn organization_copied_to_a_network_folder(cx: &mut TestAppContext) {
    let Ok(spec) = std::env::var("CLEIS_SMB_TEST") else {
        return;
    };
    let v: Vec<String> = spec.split(',').map(str::to_owned).collect();
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    let a2 = app.clone();
    act(cx, h, move |w, cx| {
        a2.update(cx, |a, cx| {
            a.open_org_backup_place(cleis_app::sync::Provider::Smb, w, cx)
        })
    });
    for (id, val) in [
        ("smb-host", &v[0]),
        ("smb-share", &v[1]),
        ("smb-user", &v[2]),
        ("smb-pass", &v[3]),
    ] {
        let val = val.clone();
        act(cx, h, move |w, cx| {
            w.click(id, cx);
            w.input(&val, cx);
        });
    }
    act(cx, h, |w, cx| w.click("place-connect", cx));
    let copied = |cx: &mut TestAppContext| {
        session(cx, &app, |s| {
            s.place.is_none()
                && s.org
                    .as_ref()
                    .unwrap()
                    .ui
                    .storage
                    .as_ref()
                    .is_some_and(|st| st.copies.iter().any(|c| c.kind == "smb"))
        })
    };
    for _ in 0..200 {
        cx.run_until_parked();
        if copied(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let why = session(cx, &app, |s| {
        (
            s.place.as_ref().and_then(|d| d.error.clone()),
            s.org.as_ref().unwrap().ui.storage_error.clone(),
        )
    });
    assert!(copied(cx), "the copy kept by the server: {why:?}");
}

/// D-303 (Seamline S-15): an organization kept on its server only has its Stack there: a page
/// written as Markdown in the server's `Stack` folder (never on this computer), changed on
/// the server's machine and merged into the page, renamed in Cleis and moved there.
#[gpui_kit::test]
fn organization_stack_kept_by_its_server(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, NodeKind, PageDoc, Place};
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("srv"));
    let (h, app) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &addr, &code, Some("Lea Martin"));
    sync(cx, &app);
    act(cx, h, |w, cx| w.click("new-space", cx));
    act(cx, h, |w, cx| {
        w.click("space-name", cx);
        w.input("General", cx);
        w.click("space-create", cx);
    });
    sync(cx, &app);
    let key = session(cx, &app, |s| s.org.as_ref().unwrap().m.key());
    let space = session(cx, &app, |s| {
        let o = s.org.as_ref().unwrap();
        o.state
            .as_ref()
            .unwrap()
            .spaces
            .iter()
            .find(|x| o.space_name(x.id) == "General")
            .unwrap()
            .id
    });
    let here = dir.path().join("here").join("Stack");
    let page = cleis_core::PageId::new();
    let h2 = here.clone();
    app.update(cx, |a, _| {
        a.load_library();
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        assert!(s.vault.is_volatile_org(&key));
        s.stack.stand_in = Some(h2);
        let doc = PageDoc::new(page, NodeKind::Page, "Brief", None);
        doc.insert(Place::End, &Block::new(BlockKind::Text, "Shoot on Monday"))
            .unwrap();
        s.library
            .nodes
            .insert(page, cleis_app::screens::library::Node::new(space, doc));
        cleis_app::screens::library::save(s, page);
    });
    sync(cx, &app);
    let stack = dir.path().join("srv").join("Stack");
    let find = |name: &str| -> Option<PathBuf> {
        fn walk(d: &Path, name: &str) -> Option<PathBuf> {
            for e in std::fs::read_dir(d).ok()?.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if let Some(f) = walk(&p, name) {
                        return Some(f);
                    }
                } else if e.file_name().to_string_lossy() == name {
                    return Some(p);
                }
            }
            None
        }
        walk(&stack, name)
    };
    // Rounds until `done` (the server's index read again at once).
    let rounds = |cx: &mut TestAppContext, done: &dyn Fn(&mut TestAppContext) -> bool| {
        for _ in 0..300 {
            app.update(cx, |a, cx| {
                if let Phase::Main(s) = &mut a.phase {
                    for r in s.stack.remote.values_mut() {
                        r.read = None;
                    }
                }
                a.stack_org_tick(cx);
            });
            cx.run_until_parked();
            if done(cx) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("not done");
    };
    rounds(cx, &|_| {
        find("Brief.md")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .is_some_and(|t| t.contains("Shoot on Monday"))
    });
    assert!(
        !here.join("General").exists(),
        "nothing of it on this computer"
    );
    // Changed on the server's machine: taken back into the page.
    let file = find("Brief.md").unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("Monday", "Tuesday")).unwrap();
    rounds(cx, &|cx| {
        session(cx, &app, |s| {
            s.library.nodes[&page]
                .blocks
                .iter()
                .any(|b| b.text == "Shoot on Tuesday")
        })
    });
    // Renamed in Cleis: written under its new name, the old file gone.
    app.update(cx, |a, cx| {
        a.lib_change(page, |d| d.set_title("Brief v2"), cx)
    });
    rounds(cx, &|_| {
        find("Brief v2.md").is_some() && find("Brief.md").is_none()
    });
    let t = std::fs::read_to_string(find("Brief v2.md").unwrap()).unwrap();
    assert!(t.contains("Shoot on Tuesday"), "{t}");
}

/// Audit of 22/12/2026: a space re-encrypted with the pieces of its files, while another member
/// changes something in it: nothing is lost, everything opens under the new key. A space made
/// while the server does not answer waits for it, with what was put in it.
#[gpui_kit::test]
fn space_reencrypted_with_its_files_and_made_offline(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    let general = lea
        .update(cx, |a, cx| a.org_new_space_quiet("General".into(), cx))
        .unwrap();
    sync(cx, &lea);

    // Hugo invited and joining.
    act(cx, lh, |w, cx| w.click("tab-Settings", cx));
    act(cx, lh, |w, cx| w.click("set-Members", cx));
    act(cx, lh, |w, cx| w.click("invite", cx));
    act(cx, lh, |w, cx| {
        w.click("inv-email", cx);
        w.input("hugo@example-studio.com", cx);
        w.click("inv-name", cx);
        w.input("Hugo Bernard", cx);
        w.click("inv-send", cx);
    });
    let hugo_code = session(cx, &lea, |s| {
        s.org.as_ref().unwrap().ui.invite_code.clone().unwrap()
    });
    act(cx, lh, |w, cx| w.click("invite-done", cx));
    sync(cx, &lea);
    let (hh, hugo) = open(cx, &dir.path().join("hugo.cleis"));
    cx.run_until_parked();
    first_launch(cx, hh, &addr, &hugo_code, None);
    sync(cx, &hugo);
    sync(cx, &lea);
    sync(cx, &hugo);

    // An item, and a file of two pieces.
    let file = cleis_core::PageId::new();
    let bytes = |n: u8| vec![n; 1 << 20];
    let item = lea.update(cx, |a, _| {
        let s = a.session().unwrap();
        let mut e = cleis_core::Entry::new(general, "Figma");
        e.username = "before".into();
        s.vault.put_entry(&e).unwrap();
        let k = s.vault.blob_key(general).unwrap();
        for n in 0..2u32 {
            let sealed = k.seal(file, n, &bytes(n as u8 + 1)).unwrap();
            s.vault.put_sealed_blob(general, file, n, &sealed).unwrap();
        }
        e
    });
    sync(cx, &lea);
    sync(cx, &hugo);
    assert!(session(cx, &hugo, |s| s
        .entries
        .iter()
        .any(|e| e.id == item.id)));
    assert!(session(cx, &hugo, |s| s
        .vault
        .is_volatile_org(&s.org.as_ref().unwrap().m.key())));

    // Hugo changes the item; before it is sent, Lea re-encrypts the space.
    hugo.update(cx, |a, _| {
        let s = a.session().unwrap();
        let mut e = item.clone();
        e.username = "changed by Hugo".into();
        s.vault.put_entry(&e).unwrap();
    });
    let old = session(cx, &lea, |s| {
        *s.vault.space_key(general).unwrap().as_bytes()
    });
    lea.update(cx, |a, cx| {
        a.org_rekey(general, cleis_core::org::SpaceMode::EndToEnd, cx)
    });
    cx.run_until_parked();
    session(cx, &lea, |s| {
        assert_eq!(s.toast.as_deref(), Some("Re-encrypted"));
        assert_ne!(*s.vault.space_key(general).unwrap().as_bytes(), old);
        assert_eq!(s.vault.pieces_missing(file, 2).unwrap().len(), 2);
    });
    for _ in 0..3 {
        sync(cx, &hugo);
        sync(cx, &lea);
    }
    for app in [&hugo, &lea] {
        session(cx, app, |s| {
            assert_ne!(*s.vault.space_key(general).unwrap().as_bytes(), old);
            let e = s.entries.iter().find(|e| e.id == item.id).expect("there");
            assert_eq!(e.username, "changed by Hugo");
            assert!(!s.vault.space_unsent(general).unwrap());
        });
    }
    // The file opens for both, read again on the server.
    for app in [&hugo, &lea] {
        let conn = app
            .update(cx, |a, _| {
                let k = a.active_org_key().unwrap();
                a.in_org(&k, |a| a.org_conn())
            })
            .flatten()
            .unwrap();
        let mut conn = conn;
        for n in 0..2u32 {
            let id = format!("{file}.{n}");
            let got: Vec<cleis_core::org::Row> = conn
                .call("/v1/pieces", &cleis_core::org::Pieces { ids: vec![id] })
                .unwrap();
            session(cx, app, |s| {
                let k = s.vault.blob_key(general).unwrap();
                assert!(k.open(file, n, &got[0].sealed).unwrap() == bytes(n as u8 + 1));
            });
        }
    }

    // The server does not answer: the space and what is put in it wait.
    lea.update(cx, |a, _| {
        a.session().unwrap().org.as_mut().unwrap().m.address = "127.0.0.1:1".into();
    });
    let made = lea
        .update(cx, |a, cx| a.org_new_space_quiet("Studio".into(), cx))
        .unwrap();
    let late = cleis_core::Entry::new(made, "Typed meanwhile");
    lea.update(cx, |a, _| {
        a.session().unwrap().vault.put_entry(&late).unwrap()
    });
    cx.run_until_parked();
    sync(cx, &lea);
    session(cx, &lea, |s| assert_eq!(s.vault.space_len(made), 1, "kept"));
    lea.update(cx, |a, _| {
        a.session().unwrap().org.as_mut().unwrap().m.address = addr.clone();
    });
    for _ in 0..2 {
        sync(cx, &lea);
        cx.run_until_parked();
    }
    sync(cx, &hugo);
    sync(cx, &hugo);
    session(cx, &hugo, |s| {
        assert!(s.entries.iter().any(|e| e.id == late.id), "sent at last")
    });
}

/// 22/12/2026 (S-20, D-313): the organization's backup written as it comes from the server and
/// sent back as it is read, whatever its size; checked before anything is sent; the server
/// takes its state.
#[gpui_kit::test]
fn organization_backup_written_and_sent_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    let (lh, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, lh, &addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    let general = lea
        .update(cx, |a, cx| a.org_new_space_quiet("General".into(), cx))
        .expect("made");
    let id = lea.update(cx, |a, _| {
        let s = a.session().unwrap();
        let mut e = cleis_core::Entry::new(general, "Router");
        // More than one piece of the backup's file.
        e.notes = (0..6_000_000u32)
            .map(|i| char::from(b'a' + (i.wrapping_mul(2_654_435_761) >> 27) as u8 % 26))
            .collect();
        s.vault.put_entry(&e).unwrap();
        s.entries.push(e.clone());
        e.id
    });
    sync(cx, &lea);
    lea.update(cx, |a, cx| a.org_backup_now(cx));
    cx.run_until_parked();
    let file = session(cx, &lea, |s| {
        let m = &s.org.as_ref().unwrap().m;
        let list = cleis_app::org::org_backups(&s.vault.path().unwrap(), m);
        assert_eq!(list.len(), 1, "{:?}", s.toast);
        assert!(list[0].1 > 4 << 20, "{}", list[0].1);
        assert!(std::fs::read(&list[0].0).unwrap().starts_with(b"CLEISORG2"));
        list[0].0.clone()
    });
    // A second item, not in the backup.
    lea.update(cx, |a, _| {
        let s = a.session().unwrap();
        let e = cleis_core::Entry::new(general, "Made since");
        s.vault.put_entry(&e).unwrap();
        s.entries.push(e);
    });
    sync(cx, &lea);
    // Cut short: nothing is sent.
    let cut = dir.path().join("cut.cleisorg");
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&cut, &bytes[..bytes.len() - 100]).unwrap();
    let said = |cx: &mut TestAppContext| session(cx, &lea, |s| s.toast.clone().unwrap_or_default());
    lea.update(cx, |a, cx| a.org_restore_backup(cut, cx));
    cx.run_until_parked();
    assert!(said(cx).contains("cut short"), "{}", said(cx));
    lea.update(cx, |a, cx| a.org_verify_backup(file.clone(), cx));
    cx.run_until_parked();
    assert!(said(cx).contains("Backup readable"), "{}", said(cx));
    lea.update(cx, |a, cx| a.org_restore_backup(file, cx));
    cx.run_until_parked();
    assert_eq!(said(cx), "Organization restored");
    sync(cx, &lea);
    // Another computer reads what the server has now.
    session(cx, &lea, |s| {
        let e = s.entries.iter().find(|e| e.id == id).expect("there");
        assert_eq!(e.notes.len(), 6_000_000);
    });
}

/// A server that can be stopped and started again at the same address.
struct Stoppable {
    dir: PathBuf,
    addr: String,
    stop: Option<(
        tokio::sync::oneshot::Sender<()>,
        std::thread::JoinHandle<()>,
    )>,
}

impl Stoppable {
    fn start(&mut self) {
        let app = seamline_server::App::open(&self.dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let at = self.addr.clone();
        let t = std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async move {
                let l = tokio::net::TcpListener::bind(&at).await.unwrap();
                tx.send(l.local_addr().unwrap().to_string()).unwrap();
                tokio::select! {
                    r = seamline_server::serve(app, l, std::future::pending()) => r.unwrap(),
                    _ = stopped => {}
                }
            });
            rt.shutdown_timeout(std::time::Duration::from_secs(1));
        });
        self.addr = rx.recv().unwrap();
        self.stop = Some((stop, t));
    }
    fn stop(&mut self) {
        let (stop, t) = self.stop.take().unwrap();
        stop.send(()).unwrap();
        t.join().unwrap();
    }
}

/// Scenario (22/12/2026, mockup 99 B): an organization kept on its server only. Quit with nothing
/// waiting: at once. With a contact and an item not sent: sent, then Cleis quits by itself. The
/// server stopped: the question, with what would be lost; Escape stays; a line opens its item;
/// Try again asks again; the server back, Cleis quits by itself. The lock button asks the same;
/// Lock anyway gives them up. After inactivity: locked at once, sent once the server answers.
#[gpui_kit::test]
fn quitting_sends_what_waits_or_asks(cx: &mut TestAppContext) {
    use cleis_app::screens::leaving::Leave;
    let dir = tempfile::tempdir().unwrap();
    let sdir = dir.path().join("server");
    let code = seamline_server::App::init(&sdir, "Example Studio", &[]).unwrap();
    let mut srv = Stoppable {
        dir: sdir.clone(),
        addr: "127.0.0.1:0".into(),
        stop: None,
    };
    srv.start();
    let (h, lea) = open(cx, &dir.path().join("lea.cleis"));
    cx.run_until_parked();
    first_launch(cx, h, &srv.addr, &code, Some("Lea Martin"));
    sync(cx, &lea);
    let general = lea
        .update(cx, |a, cx| a.org_new_space_quiet("General".into(), cx))
        .expect("made");
    for _ in 0..3 {
        sync(cx, &lea);
    }
    let add = |cx: &mut TestAppContext, name: &str| {
        lea.update(cx, |a, _| {
            let s = a.session().unwrap();
            let e = cleis_core::Entry::new(general, name);
            s.vault.put_entry(&e).unwrap();
            s.entries.push(e.clone());
            s.refilter();
            e.id
        })
    };
    // Time goes on ten times a second.
    let pass = |cx: &mut TestAppContext, tenths: u32| {
        for _ in 0..tenths {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(100));
            cx.run_until_parked();
        }
    };
    let quit = |cx: &mut TestAppContext| {
        lea.update(cx, |a, cx| a.leave(Leave::Quit, cx));
        cx.run_until_parked();
    };
    let gone = |cx: &mut TestAppContext| lea.update(cx, |a, _| std::mem::take(&mut a.parted));
    assert_eq!(lea.read_with(cx, |a, _| a.unsent()), 0);
    // Locking takes the whole of Cleis.
    lea.update(cx, |a, cx| a.update_prefs(|p| p.lock_parts = false, cx));
    quit(cx);
    assert!(gone(cx), "nothing waits: at once");

    add(cx, "Example Hosting");
    assert_eq!(lea.read_with(cx, |a, _| a.unsent()), 1);
    quit(cx);
    pass(cx, 3);
    assert!(gone(cx), "sent, then closed by itself");
    assert!(!window_has(cx, h, "leave-dialog"));
    assert_eq!(lea.read_with(cx, |a, _| a.unsent()), 0);

    srv.stop();
    let one = add(cx, "Example Router");
    add(cx, "Example Printer");
    quit(cx);
    pass(cx, 12);
    assert!(!gone(cx));
    assert!(window_has(cx, h, "leave-anyway") && window_has(cx, h, "leave-line-1"));
    lea.read_with(cx, |a, _| {
        let p = a.parting.as_ref().unwrap();
        assert!(p.failed && p.count == 2);
        assert_eq!(p.lines[0].title, "Example Router");
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(!window_has(cx, h, "leave-dialog"));
    pass(cx, 20);
    assert!(!gone(cx) && !window_has(cx, h, "leave-dialog"), "it stays");

    // A line opens what it names.
    quit(cx);
    pass(cx, 12);
    act(cx, h, |w, cx| w.click("leave-line-0", cx));
    assert_eq!(session(cx, &lea, |s| s.selected), Some(one));
    assert!(!window_has(cx, h, "leave-dialog"));

    // Tried again in vain, then the server is back.
    quit(cx);
    pass(cx, 12);
    act(cx, h, |w, cx| w.click("leave-again", cx));
    pass(cx, 12);
    assert!(window_has(cx, h, "leave-anyway") && !gone(cx));
    srv.start();
    act(cx, h, |w, cx| w.click("leave-again", cx));
    pass(cx, 5);
    assert!(gone(cx));
    assert!(!window_has(cx, h, "leave-dialog"));

    // Inactivity: locked at once, what waited sent once the server answers.
    srv.stop();
    add(cx, "Made before the lock");
    act(cx, h, |w, cx| {
        lea.update(cx, |a, cx| a.lock_by(false, w, cx))
    });
    lea.read_with(cx, |a, _| {
        assert!(matches!(a.phase, Phase::Unlock(_)));
        assert_eq!(a.unsent(), 1);
    });
    // Quit from there: asked, without a word of what the vault holds.
    quit(cx);
    let asked = |cx: &mut TestAppContext| {
        for _ in 0..100 {
            pass(cx, 1);
            if window_has(cx, h, "leave-anyway") {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        false
    };
    assert!(asked(cx));
    assert!(!window_has(cx, h, "leave-line-0"));
    srv.start();
    act(cx, h, |w, cx| w.click("leave-again", cx));
    let mut done = false;
    for _ in 0..200 {
        pass(cx, 10);
        done = gone(cx);
        if done {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(done, "sent from the locked vault");
    assert_eq!(lea.read_with(cx, |a, _| a.unsent()), 0);
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input("correct horse battery staple", cx);
        w.press("enter", cx);
    });
    for _ in 0..3 {
        sync(cx, &lea);
    }
    let names = |cx: &mut TestAppContext| {
        session(cx, &lea, |s| {
            s.entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>()
        })
    };
    assert!(names(cx).contains(&"Made before the lock".to_owned()));

    // The lock button: the same question; given up.
    srv.stop();
    add(cx, "Given up");
    act(cx, h, |w, cx| {
        lea.update(cx, |a, cx| a.lock_by(true, w, cx))
    });
    pass(cx, 12);
    assert!(window_has(cx, h, "leave-anyway"));
    lea.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));
    act(cx, h, |w, cx| w.click("leave-anyway", cx));
    lea.read_with(cx, |a, _| {
        assert!(matches!(a.phase, Phase::Unlock(_)));
        assert_eq!(a.unsent(), 0);
    });
}
