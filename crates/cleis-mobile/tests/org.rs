//! The phone in an organization (D-285, mockups 78e, 78h): the vault a computer keeps carries its
//! membership; the phone signs in to the same server with the vault's keys, takes what the
//! computer added to the organization's space and sends what it changed there.

use cleis_app::app::{CleisApp, Phase as DeskPhase};
use cleis_mobile::app::{MobileApp, Phase};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowHandle, WindowOptions,
    base::Root, px, size,
};
use std::path::{Path, PathBuf};

const PASSWORD: &str = "correct horse battery staple";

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

fn act(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App),
) {
    cx.update_window(h.into(), |_, w, cx| f(w, cx)).unwrap();
    cx.run_until_parked();
}

fn desktop(cx: &mut TestAppContext, path: &Path) -> (WindowHandle<Root>, Entity<CleisApp>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        cleis_app::theme::apply(&cleis_app::theme::Appearance::default(), cx);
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

fn phone(cx: &mut TestAppContext, path: &Path) -> (WindowHandle<Root>, Entity<MobileApp>) {
    cx.update(|cx| {
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(390.), px(844.)),
            })),
            ..Default::default()
        };
        let path = path.to_owned();
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| MobileApp::new(path, window, cx))
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    })
}

fn desk_sync(cx: &mut TestAppContext, app: &Entity<CleisApp>) {
    for _ in 0..4 {
        app.update(cx, |a, cx| a.org_sync(None, cx));
        cx.run_until_parked();
    }
}

fn phone_sync(cx: &mut TestAppContext, app: &Entity<MobileApp>) {
    for _ in 0..3 {
        app.update(cx, |a, cx| a.org_sync(0, cx));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn phone_syncs_with_the_organization(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    // Lea's computer: the organization's first member, a space and an item in it.
    let lea_path = dir.path().join("lea.cleis");
    let (lh, lea) = desktop(cx, &lea_path);
    cx.run_until_parked();
    act(cx, lh, |w, cx| w.click("org-server", cx));
    act(cx, lh, |w, cx| {
        w.click("org-address", cx);
        w.input(&addr, cx);
        w.click("org-code", cx);
        w.input(&code, cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    act(cx, lh, |w, cx| {
        w.click("org-name", cx);
        w.input("Lea Martin", cx);
        w.click("org-email", cx);
        w.input("lea@example-studio.com", cx);
        w.click("new-password", cx);
        w.input(PASSWORD, cx);
        w.click("confirm-password", cx);
        w.input(PASSWORD, cx);
        w.click("create", cx);
    });
    act(cx, lh, |w, cx| w.click("recovery-key-done", cx));
    desk_sync(cx, &lea);
    let general = lea
        .update(cx, |a, cx| a.org_new_space_quiet("General".into(), cx))
        .expect("a space");
    desk_sync(cx, &lea);
    let figma = lea.update(cx, |a, _| {
        let DeskPhase::Main(s) = &mut a.phase else {
            panic!("locked")
        };
        let mut e = cleis_core::Entry::new(general, "Figma");
        e.username = "design@example-studio.com".into();
        s.vault.put_entry(&e).unwrap();
        e.id
    });
    desk_sync(cx, &lea);
    // The phone opens a copy of the same vault (as from its place).
    let phone_path = dir.path().join("phone").join("vault.cleis");
    std::fs::create_dir_all(phone_path.parent().unwrap()).unwrap();
    lea.update(cx, |a, _| {
        let DeskPhase::Main(s) = &a.phase else {
            panic!()
        };
        s.vault.copy_to(&phone_path).unwrap();
    });
    // Lea adds another item after the copy: the phone gets it from the server.
    let slack = lea.update(cx, |a, _| {
        let DeskPhase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = cleis_core::Entry::new(general, "Slack");
        s.vault.put_entry(&e).unwrap();
        e.id
    });
    desk_sync(cx, &lea);
    let (ph, app) = phone(cx, &phone_path);
    cx.run_until_parked();
    act(cx, ph, |w, cx| {
        w.click("m-password", cx);
        w.input(PASSWORD, cx);
        w.click("m-unlock", cx);
    });
    for _ in 0..100 {
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        cx.run_until_parked();
    }
    let orgs = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.orgs.iter().map(|o| o.m.name.clone()).collect::<Vec<_>>(),
        _ => panic!("locked"),
    });
    assert_eq!(
        orgs,
        ["Example Studio"],
        "the membership came with the vault"
    );
    phone_sync(cx, &app);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let o = &s.orgs[0];
        assert_eq!(o.error, None);
        assert!(o.last_ok.is_some());
        assert!(s.entries.iter().any(|e| e.id == figma));
        assert!(
            s.entries.iter().any(|e| e.id == slack),
            "the item added after the copy came from the server"
        );
        assert!(
            s.spaces
                .iter()
                .any(|(id, n)| *id == general && n == "General")
        );
    });
    // The phone renames an item of the space; Lea's computer gets it.
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut e = s.entries.iter().find(|e| e.id == slack).unwrap().clone();
        e.name = "Slack (studio)".into();
        e.touch(None);
        s.vault.put_entry(&e).unwrap();
    });
    phone_sync(cx, &app);
    desk_sync(cx, &lea);
    let name = lea.read_with(cx, |a, _| {
        let DeskPhase::Main(s) = &a.phase else {
            panic!()
        };
        s.vault
            .entries()
            .unwrap()
            .into_iter()
            .find(|e| e.id == slack)
            .unwrap()
            .name
            .clone()
    });
    assert_eq!(name, "Slack (studio)");
    // More lists the organization.
    act(cx, ph, |w, cx| {
        w.click("m-tab-More", cx);
        w.click("m-more-org-0", cx);
    });
    let shown = cx
        .update_window(ph.into(), |_, w, _| w.try_find("m-org-status").is_some())
        .unwrap();
    assert!(shown);
}

/// 78d "Join an organization": on the first launch, the server's address and the invitation
/// code; a new vault made on the phone, the organization joined with its keys, then synced.
#[gpui_kit::test]
fn phone_joins_by_invitation(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (addr, code) = server(dir.path().join("server"));
    cx.update(gpui_kit::init);
    let path = dir.path().join("phone").join("vault.cleis");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let (h, app) = phone(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("m-join-org", cx));
    act(cx, h, |w, cx| {
        w.click("m-join-address-box", cx);
        w.input(&addr, cx);
        w.click("m-join-code-box", cx);
        w.input(&code, cx);
        w.click("m-join-name-box", cx);
        w.input("Lea Martin", cx);
        w.click("m-join-email-box", cx);
        w.input("lea@example-studio.com", cx);
        w.click("m-join-password-box", cx);
        w.input(PASSWORD, cx);
    });
    act(cx, h, |w, cx| w.click("m-join-go", cx));
    for _ in 0..300 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert!(path.exists(), "a vault made on the phone");
    let name = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.orgs.first().map(|o| o.m.name.clone()),
        _ => None,
    });
    assert_eq!(name.as_deref(), Some("Example Studio"));
    for _ in 0..3 {
        app.update(cx, |a, cx| a.org_sync(0, cx));
        for _ in 0..50 {
            cx.run_until_parked();
            if app.read_with(cx, |a, _| match &a.phase {
                Phase::Main(s) => !s.orgs[0].busy,
                _ => true,
            }) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    let (ok, members) = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => (s.orgs[0].error.clone(), s.orgs[0].members.len()),
        _ => (Some("closed".into()), 0),
    });
    assert_eq!(ok, None);
    assert_eq!(members, 1, "the phone is the organization's first member");

    // 78h: its admin on the phone: members, spaces, the activity asked of the server.
    act(cx, h, |w, cx| w.click("m-tab-More", cx));
    act(cx, h, |w, cx| w.click("m-more-org-0", cx));
    act(cx, h, |w, cx| w.click("m-admin-members", cx));
    let me = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.orgs[0].m.member,
        _ => panic!(),
    });
    let has = |cx: &mut TestAppContext, id: String| {
        cx.update_window(h.into(), move |_, w, _| w.try_find(id).is_some())
            .unwrap()
    };
    assert!(has(cx, format!("m-member-{me}")));
    act(cx, h, |w, cx| w.click("m-admin-back", cx));
    act(cx, h, |w, cx| w.click("m-admin-activity", cx));
    for _ in 0..50 {
        cx.run_until_parked();
        if app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.activity.is_some()),
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let events = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.activity.as_ref().map_or(0, |(_, e)| e.len()),
        _ => 0,
    });
    assert!(events > 0, "the organization's activity");
    assert!(has(cx, "m-event-0".into()));
}
