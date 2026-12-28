//! End-to-end scenarios run against the real window tree (headless GPUI test platform).

use cleis_app::app::{CleisApp, Phase, Tab};
use cleis_app::theme;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowHandle, WindowOptions,
    base::Root, px, size,
};
use std::path::Path;

fn open(cx: &mut TestAppContext, path: &Path) -> (WindowHandle<Root>, Entity<CleisApp>) {
    open_sized(cx, path, 1440., 900.)
}

fn open_sized(
    cx: &mut TestAppContext,
    path: &Path,
    w: f32,
    h: f32,
) -> (WindowHandle<Root>, Entity<CleisApp>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        // Animations at their end state: elements are where the test clicks.
        cx.set_reduce_motion(true);
        theme::apply(&theme::Appearance::default(), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(w), px(h)),
            })),
            ..Default::default()
        };
        let path = path.to_owned();
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| {
                let mut a = CleisApp::new(path, None, window, cx);
                // Never take the machine's real shortcuts or type into its windows.
                a.no_shortcuts = true;
                a.autofill.dry_run = Some(vec![]);
                a
            })
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    })
}

/// The lists without their folder lines (Preferences › Lists, 0.2.4).
fn no_folder_lines(cx: &mut TestAppContext, app: &Entity<CleisApp>) {
    app.update(cx, |a, cx| a.update_prefs(|p| p.folder_lines = false, cx));
    cx.run_until_parked();
}

fn act(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App),
) {
    cx.update_window(h.into(), |_, w, cx| f(w, cx)).unwrap();
    cx.run_until_parked();
}

/// Scenario: open an existing vault, mistype the password, unlock, search, copy, lock.
#[gpui_kit::test]
fn unlock_search_copy_lock(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Unlock(_))));

    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input("not the password", cx);
        w.click("unlock", cx);
    });
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Unlock(u) => assert_eq!(u.error.as_deref(), Some("Wrong password")),
        _ => panic!("should still be locked"),
    });

    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let figma = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert_eq!(s.visible.len(), 14);
            assert_eq!(s.tab, Tab::Vault);
            s.entries.iter().find(|e| e.name == "Figma").unwrap().id
        }
        _ => panic!("should be unlocked"),
    });

    act(cx, h, |w, cx| {
        w.click("search", cx);
        w.input("fig", cx);
    });
    // 03/12/2026: a search opens nothing by itself; Enter opens the first item found.
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert_eq!(s.visible.len(), 1);
            assert_eq!(s.selected, None);
        }
        _ => unreachable!(),
    });
    act(cx, h, |w, cx| w.press("enter", cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => assert_eq!(s.selected, Some(figma)),
        _ => unreachable!(),
    });

    act(cx, h, |w, cx| w.click(format!("cu-{figma}"), cx));
    let clip = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(clip.as_deref(), Some("design@example-studio.com"));

    // Ctrl+L locks from anywhere in the main window (tooltip of the lock button).
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    act(cx, h, |w, cx| {
        if w.try_find("lock").is_some() {
            w.click("lock", cx);
        }
    });
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Unlock(_))));
}

/// Scenario (28/11/2026): the default columns, a click on the open item closes it, the total
/// at the bottom right switches between the year and the month.
#[gpui_kit::test]
fn deselect_and_total_period(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let figma = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let shown: Vec<&str> = {
            let mut c: Vec<_> = s
                .columns
                .iter()
                .filter(|c| c.visible && c.table == cleis_core::column::Table::Vault)
                .collect();
            c.sort_by_key(|c| c.order);
            c.iter().map(|c| c.id.0.as_str()).collect()
        };
        assert_eq!(
            shown,
            [
                "name",
                "username",
                "password",
                "totp",
                "website",
                "subscription",
                "price",
                "renewal"
            ]
        );
        s.entries.iter().find(|e| e.name == "Figma").unwrap().id
    });
    let selected = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.selected
        })
    };
    act(cx, h, |w, cx| w.click(format!("row-{figma}"), cx));
    assert_eq!(selected(cx), Some(figma));
    assert!(window_has(cx, h, "edit-website"));
    act(cx, h, |w, cx| w.click(format!("row-{figma}"), cx));
    assert_eq!(selected(cx), None, "a click on the open item closes it");
    assert!(!window_has(cx, h, "edit-website"));
    act(cx, h, |w, cx| w.click(format!("row-{figma}"), cx));
    assert_eq!(selected(cx), Some(figma));

    // The total: per year, then per month, kept in the preferences.
    let monthly = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs.total_monthly
        })
    };
    assert!(!monthly(cx));
    act(cx, h, |w, cx| w.click("total-cost", cx));
    assert!(monthly(cx));
    act(cx, h, |w, cx| w.click("total-cost", cx));
    assert!(!monthly(cx));
}

/// Scenario (D-120 to D-123, mockups 53a–53e): a second subscription on Figma, named, priced,
/// the first removed; "Renew soon" no longer offered by hand; two items of the same name on one
/// line, unfolded and folded again (remembered), the grouping turned off.
#[gpui_kit::test]
fn subscriptions_and_groups(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let figma = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries.iter().find(|e| e.name == "Figma").unwrap().id
    });
    let entry = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.entries.iter().find(|e| e.id == figma).unwrap().clone()
        })
    };
    act(cx, h, |w, cx| w.click(format!("row-{figma}"), cx));
    // The state menu: no "Renew soon" to choose.
    act(cx, h, |w, cx| w.click("sub-state", cx));
    assert!(window_has(cx, h, "sub-Active") && !window_has(cx, h, "sub-Renew soon"));
    act(cx, h, |w, cx| w.click("sub-state", cx));
    assert!(!window_has(cx, h, "plan-1"));

    // A second subscription: its name box takes the keyboard.
    settings_bottom(cx, h, "plan-0");
    act(cx, h, |w, cx| w.click("add-field", cx));
    act(cx, h, |w, cx| w.click("af-subscription", cx));
    assert!(window_has(cx, h, "plan-1") && window_has(cx, h, "plan-remove-0"));
    act(cx, h, |w, cx| {
        w.input("example-studio.com", cx);
        w.press("enter", cx);
    });
    settings_bottom(cx, h, "plan-1");
    act(cx, h, |w, cx| {
        w.click("edit-Price-1", cx);
        w.input("€120 / year", cx);
        w.press("enter", cx);
    });
    let e = entry(cx);
    assert_eq!(e.more_plans.len(), 1);
    assert_eq!(e.more_plans[0].name, "example-studio.com");
    assert_eq!(e.more_plans[0].price.as_ref().unwrap().cents, 12_000);
    let (total, _) = e.yearly_cents_total().unwrap();
    assert_eq!(
        total,
        1500 * 12 * 4 + 12_000,
        "Figma's 4 licenses and the domain"
    );
    assert!(window_has(cx, h, "plans-total"));
    // Kept in the vault file.
    let saved = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap()
        .entries()
        .unwrap();
    assert_eq!(
        saved
            .iter()
            .find(|x| x.id == figma)
            .unwrap()
            .more_plans
            .len(),
        1
    );
    // The first removed: the domain takes its place, with its name.
    act(cx, h, |w, cx| w.click("plan-remove-0", cx));
    let e = entry(cx);
    assert_eq!(
        (e.plan_name.as_str(), e.more_plans.len()),
        ("example-studio.com", 0)
    );
    assert_eq!(e.price.as_ref().unwrap().cents, 12_000);
    assert!(!window_has(cx, h, "plan-1") && !window_has(cx, h, "plan-remove-0"));

    // Two items named Figma in the same folder: one line, folded.
    let twin = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut t = cleis_core::Entry::new(e.space, "figma");
        t.username = "studio@example-studio.com".into();
        s.vault.put_entry(&t).unwrap();
        let id = t.id;
        s.entries.push(t);
        s.selected = None;
        s.refilter();
        cx.notify();
        id
    });
    cx.run_until_parked();
    let key = cleis_app::screens::main::group_key(&e);
    let grp = format!("grp-{key}");
    assert!(window_has(cx, h, &grp));
    assert!(!window_has(cx, h, &format!("row-{twin}")), "folded");
    act(cx, h, |w, cx| w.click(grp.clone(), cx));
    assert!(
        window_has(cx, h, &format!("row-{twin}")) && window_has(cx, h, &format!("row-{figma}"))
    );
    let open = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs.open_groups.contains(&key)
        })
    };
    assert!(open(cx), "remembered");
    // One of its items open: folding the group closes its panel too (16/12/2026). The group
    // has just unfolded: its height animates in real time (D-190), let it settle first.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(400));
    act(cx, h, |_, _| {});
    act(cx, h, |w, cx| w.click(format!("row-{twin}"), cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.selected == Some(twin),
        _ => false,
    }));
    act(cx, h, |w, cx| w.click(grp.clone(), cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.selected.is_none(),
        _ => false,
    }));
    // 16/12/2026: its items fade out first.
    assert!(!open(cx) && window_has(cx, h, &format!("row-{twin}")));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(!window_has(cx, h, &format!("row-{twin}")));
    // Preferences › Appearance: the grouping off, each item on its own line.
    app.update(cx, |a, cx| a.update_prefs(|p| p.group_names = false, cx));
    cx.run_until_parked();
    assert!(!window_has(cx, h, &grp) && window_has(cx, h, &format!("row-{twin}")));
}

/// D-211: the vault made in a folder of one's choice, picked before Create vault.
#[gpui_kit::test]
fn first_vault_in_a_chosen_folder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (h, app) = open(cx, &dir.path().join("default").join("vault.cleis"));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("local-only", cx));
    assert!(window_has(cx, h, "first-place-label"));
    let chosen = dir.path().join("Documents");
    std::fs::create_dir_all(&chosen).unwrap();
    let c = chosen.clone();
    app.update(cx, move |a, cx| a.set_vault_place(c, cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, "first-place-path"));
    let pw = "a long enough password";
    act(cx, h, |w, cx| {
        w.click("new-password", cx);
        w.input(pw, cx);
        w.click("confirm-password", cx);
        w.input(pw, cx);
        w.click("create", cx);
    });
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));
    assert!(chosen.join("vault.cleis").exists());
    assert!(!dir.path().join("default").join("vault.cleis").exists());
    app.read_with(cx, |a, _| assert_eq!(a.path, chosen.join("vault.cleis")));
    // Settings › Sync & backups shows where it is.
    act(cx, h, |w, cx| w.click("recovery-key-done", cx));
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    assert!(window_has(cx, h, "vault-move"));
}

/// D-314 (mockup 100): one folder kept on three computers by another program. The first makes its
/// vault there: Cleis works on this computer and leaves a copy in the folder; the others find it
/// and use it; what each changes reaches the others.
#[gpui_kit::test]
fn one_synchronized_folder_for_every_computer(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let shared = dir.path().join("SynologyDrive").join("Cleis");
    std::fs::create_dir_all(&shared).unwrap();
    let file = shared.join("vault.cleis");
    let pw = "a long enough password";
    let name = |app: &Entity<CleisApp>, cx: &mut TestAppContext, n: &'static str| {
        app.update(cx, |a, cx| {
            let Phase::Main(s) = &mut a.phase else {
                panic!()
            };
            let sp = s.vault.home_space();
            s.vault.put_entry(&cleis_core::Entry::new(sp, n)).unwrap();
            cleis_app::sync::reload(s).unwrap();
            a.sync_now(cx);
        });
        cx.run_until_parked();
    };
    let names = |app: &Entity<CleisApp>, cx: &mut TestAppContext| -> Vec<String> {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            assert_eq!(s.sync.last_error, None);
            let mut v: Vec<String> = s.entries.iter().map(|e| e.name.clone()).collect();
            v.sort();
            v
        })
    };
    // 1. The first computer.
    let first = dir.path().join("mac/vault.cleis");
    let (h, a) = open(cx, &first);
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("local-only", cx));
    let d = shared.clone();
    a.update(cx, move |a, cx| a.set_vault_place(d, cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, "first-place-synced"));
    a.read_with(cx, |a, _| {
        let Phase::Welcome(w) = &a.phase else {
            panic!()
        };
        assert!(w.synced && w.there.is_none());
    });
    act(cx, h, |w, cx| {
        w.click("new-password", cx);
        w.input(pw, cx);
        w.click("confirm-password", cx);
        w.input(pw, cx);
        w.click("create", cx);
    });
    a.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(a.path, first);
        assert_eq!(s.sync.place.as_deref(), Some(file.as_path()));
    });
    assert!(first.exists() && file.exists());
    assert!(!cleis_app::folders::in_use_elsewhere(&file));
    name(&a, cx, "Example Wiki");
    // 2. The second goes through "New vault": the one there is offered instead.
    let second = dir.path().join("pc/vault.cleis");
    let (h2, b) = open(cx, &second);
    cx.run_until_parked();
    act(cx, h2, |w, cx| w.click("local-only", cx));
    let d = shared.clone();
    b.update(cx, move |a, cx| a.set_vault_place(d, cx));
    cx.run_until_parked();
    assert!(window_has(cx, h2, "first-place-there") && !window_has(cx, h2, "create"));
    act(cx, h2, |w, cx| w.click("use-there", cx));
    assert!(window_has(cx, h2, "found-0") && !window_has(cx, h2, "local-only"));
    act(cx, h2, |w, cx| {
        w.click("restore-password", cx);
        w.input(pw, cx);
        w.click("restore-go", cx);
    });
    assert_eq!(names(&b, cx), ["Example Wiki"]);
    // 3. The third chooses "I already have a vault", its parent folder, a double beside the file.
    std::fs::write(
        shared.join("vault_PC_Dec-26-101500-2026_Conflict.cleis"),
        b"put aside",
    )
    .unwrap();
    let third = dir.path().join("laptop/vault.cleis");
    let (h3, c) = open(cx, &third);
    cx.run_until_parked();
    act(cx, h3, |w, cx| w.click("have-vault", cx));
    let up = dir.path().join("SynologyDrive");
    c.update(cx, move |a, cx| a.restore_found(up, cx));
    cx.run_until_parked();
    c.read_with(cx, |a, _| {
        let Phase::Welcome(w) = &a.phase else {
            panic!()
        };
        let r = w.restore.as_ref().unwrap();
        assert_eq!(r.found.len(), 2);
        assert_eq!(r.found[r.chosen], file);
    });
    act(cx, h3, |w, cx| {
        w.click("restore-password", cx);
        w.input(pw, cx);
        w.click("restore-go", cx);
    });
    // Each its own change, made before any of them sees the others'.
    name(&c, cx, "Laptop's");
    name(&b, cx, "PC's");
    name(&a, cx, "Mac's");
    for x in [&a, &b, &c, &a] {
        x.update(cx, |a, cx| a.sync_now(cx));
        cx.run_until_parked();
    }
    let all = ["Example Wiki", "Laptop's", "Mac's", "PC's"];
    for x in [&a, &b, &c] {
        assert_eq!(names(x, cx), all);
    }
}

/// D-314: the vault another computer works in, inside the shared folder: not written from here.
/// Once that computer keeps its own copy, the same file is used, and both stay in step (the
/// computer linked to it before has nothing to change).
#[gpui_kit::test]
fn vault_in_use_waits_until_kept_there(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let shared = dir.path().join("Dropbox/Cleis");
    std::fs::create_dir_all(&shared).unwrap();
    let live = shared.join("vault.cleis");
    cleis_app::demo::create(&live).unwrap();
    // A computer linked to that very file by an earlier version.
    let linked = dir.path().join("old/vault.cleis");
    std::fs::create_dir_all(linked.parent().unwrap()).unwrap();
    std::fs::copy(&live, &linked).unwrap();
    // The one that works in it, with its own files beside.
    cleis_app::sync::save_config(&live, &Default::default());
    {
        let v = cleis_store::LockedVault::open(&live)
            .unwrap()
            .unlock(cleis_app::demo::PASSWORD)
            .unwrap();
        v.put_entry(&cleis_core::Entry::new(
            v.home_space(),
            "Written on the Mac",
        ))
        .unwrap();
    }
    let path = dir.path().join("pc/vault.cleis");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("have-vault", cx));
    let d = shared.clone();
    app.update(cx, move |a, cx| a.restore_found(d, cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, "have-in-use"));
    assert!(!window_has(cx, h, "restore-go") && !window_has(cx, h, "restore-password"));
    let before = std::fs::read(&live).unwrap();
    // On the Mac: Keep a copy here.
    let home = dir.path().join("mac");
    std::fs::create_dir_all(&home).unwrap();
    let k = cleis_app::folders::keep_here(&live, &home, cleis_core::now()).unwrap();
    k.settle(&shared, &home);
    assert_eq!(std::fs::read(&live).unwrap().len(), before.len());
    // Looked at again when drawn ("Look again" draws it).
    app.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("restore-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("restore-go", cx);
    });
    let unlock = |p: &std::path::Path| {
        cleis_store::LockedVault::open(p)
            .unwrap()
            .unlock(cleis_app::demo::PASSWORD)
            .unwrap()
    };
    let (mut mac, mut old) = (unlock(&k.vault), unlock(&linked));
    old.put_entry(&cleis_core::Entry::new(
        old.home_space(),
        "Written on the old one",
    ))
    .unwrap();
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.vault
            .put_entry(&cleis_core::Entry::new(
                s.vault.home_space(),
                "Written on the PC",
            ))
            .unwrap();
        a.sync_now(cx);
    });
    cx.run_until_parked();
    for v in [&mut old, &mut mac] {
        v.sync_with(&live).unwrap();
    }
    app.update(cx, |a, cx| a.sync_now(cx));
    cx.run_until_parked();
    old.sync_with(&live).unwrap();
    let wrote = |v: &cleis_store::Vault| {
        v.entries()
            .unwrap()
            .iter()
            .filter(|e| e.name.starts_with("Written on"))
            .count()
    };
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(wrote(&s.vault), 3);
    });
    assert_eq!((wrote(&old), wrote(&mac)), (3, 3));
}

/// D-314: Add a place, for a computer that has a vault already: refused while another computer
/// works in the folder's own, taken once it does not.
#[gpui_kit::test]
fn a_place_in_use_elsewhere_is_not_added(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pc/vault.cleis");
    let shared = dir.path().join("SynologyDrive");
    for d in [path.parent().unwrap(), &shared] {
        std::fs::create_dir_all(d).unwrap();
    }
    cleis_app::demo::create(&path).unwrap();
    std::fs::copy(&path, shared.join("vault.cleis")).unwrap();
    let device = shared.join("vault.cleis.device");
    std::fs::write(&device, b"the mac").unwrap();
    let before = std::fs::read(shared.join("vault.cleis")).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("unlock", cx);
    });
    let add = |cx: &mut TestAppContext| {
        app.update(cx, |a, cx| {
            a.set_sync_folder(&shared, cleis_app::sync::Provider::Folder, cx)
        });
        cx.run_until_parked();
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.sync.place.clone()
        })
    };
    assert_eq!(add(cx), None);
    assert_eq!(std::fs::read(shared.join("vault.cleis")).unwrap(), before);
    std::fs::remove_file(&device).unwrap();
    assert_eq!(add(cx), Some(shared.join("vault.cleis")));
}

/// D-314: Settings › Sync & backups says that the vault is worked in inside a synchronized
/// folder; moving a vault into one keeps a copy in step there instead.
#[gpui_kit::test]
fn vault_in_a_synchronized_folder_said_and_not_moved_there(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Dropbox/demo.cleis");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("unlock", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    assert!(window_has(cx, h, "vault-synced"));
    let to = dir.path().join("SynologyDrive");
    std::fs::create_dir_all(&to).unwrap();
    let d = to.clone();
    app.update(cx, move |a, cx| a.ask_vault_move(d, cx));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(a.path, path);
        assert_eq!(s.sync.place, Some(to.join("demo.cleis")));
    });
    assert!(to.join("demo.cleis").exists());
}

/// Scenario: first launch creates a vault, then the vault survives a restart.
#[gpui_kit::test]
fn first_launch_creates_vault(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub").join("vault.cleis");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Welcome(_))));
    // Mockups 40: the three options alone; one chosen, they move up and the opening appears;
    // a click on an option brings them back down.
    assert!(!window_has(cx, h, "new-password"));
    act(cx, h, |w, cx| w.click("local-only", cx));
    assert!(window_has(cx, h, "new-password"));
    act(cx, h, |w, cx| w.click("org-server", cx));
    assert!(!window_has(cx, h, "new-password"));
    // Up, "Sign in" takes the click on its whole card (beside its providers too); a provider's
    // button keeps its own click, even greyed.
    // (A build without Google's client secret: its button only says so.)
    app.update(cx, |a, _| a.cloud_hosts.google.secret = String::new());
    act(cx, h, |w, cx| w.click("local-only", cx));
    act(cx, h, |w, cx| w.click("signin-google", cx));
    assert!(window_has(cx, h, "new-password"));
    app.read_with(cx, |a, _| assert!(a.cloud.is_none()));
    act(cx, h, |w, cx| {
        w.click_at("sign-in-card", gpui_kit::point(px(400.), px(66.)), cx)
    });
    assert!(!window_has(cx, h, "new-password"));

    act(cx, h, |w, cx| {
        w.click("local-only", cx);
        w.click("new-password", cx);
        w.input("short", cx);
        w.click("confirm-password", cx);
        w.input("short", cx);
        w.click("create", cx);
    });
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Welcome(wl) => assert_eq!(wl.error.as_deref(), Some("At least 10 characters")),
        _ => panic!(),
    });

    let pw = "a long enough password";
    act(cx, h, |w, cx| {
        // Select what was typed before and replace it, as a person would.
        w.click("new-password", cx);
        w.press("ctrl-a", cx);
        w.input(pw, cx);
        w.click("confirm-password", cx);
        w.press("ctrl-a", cx);
        w.input(pw, cx);
        w.click("create", cx);
    });
    app.read_with(cx, |a, _| {
        assert!(
            matches!(a.phase, Phase::Main(_)),
            "vault should be created and open"
        )
    });
    assert!(path.exists());
    // The recovery key is shown once (D-76).
    act(cx, h, |w, cx| w.click("recovery-key-done", cx));
    // Mockup 66a: a new vault has no local calendar.
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.calendar.no_local);
    });

    // New item, favourite, then preferences persist across lock/unlock.
    act(cx, h, |w, cx| w.click("new-item", cx));
    act(cx, h, |w, cx| w.click("fav", cx));
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    // The tabs are on the Navigation page (D-176).
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    reveal(cx, h, "tab-contacts");
    act(cx, h, |w, cx| w.click("tab-contacts", cx));
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.click("lock", cx));
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(pw, cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert_eq!(s.entries.len(), 1);
            assert!(s.entries[0].favorite);
            assert!(
                !s.prefs.tabs.contacts,
                "the Contacts tab switch should be saved"
            );
        }
        Phase::Unlock(u) => panic!("should be unlocked: error={:?} busy={}", u.error, u.busy),
        _ => panic!("welcome?"),
    });
}

/// Scenarios of screens 16 and 17: settings of Autofill, then Quick Access over a desktop app
/// that is not linked yet; the first fill links it, the link shows in Settings and can be removed.
#[gpui_kit::test]
fn autofill_settings_and_quick_access(cx: &mut TestAppContext) {
    use cleis_autofill::{Foreground, WindowRef};
    use cleis_core::autofill::{Context, Reason};
    use cleis_core::settings::{FillMethod, TypingSpeed};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Autofill", cx));
    act(cx, h, |w, cx| w.click("method-Typing", cx));
    act(cx, h, |w, cx| w.click("speed-Slow", cx));
    // Mockup 38: the system-wide shortcuts are in Settings › Shortcuts.
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Shortcuts", cx));
    reveal(cx, h, "qa-keys");
    act(cx, h, |w, cx| w.click("qa-keys", cx));
    act(cx, h, |w, cx| w.press("ctrl-shift-k", cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            let af = &s.prefs.autofill;
            assert_eq!(af.method, FillMethod::Type);
            assert_eq!(af.typing_speed, TypingSpeed::Slow);
            assert_eq!(af.quick_access.keys, "Ctrl+Shift+K");
            assert_eq!(s.recording, None);
        }
        _ => panic!("locked"),
    });
    act(cx, h, |w, cx| w.click("set-Autofill", cx));

    let fg = Foreground {
        window: WindowRef(42),
        monitor: None,
        context: Context {
            program: "figma.exe".into(),
            app_name: "Figma".into(),
            title: "Figma".into(),
            url: None,
        },
    };
    let figma = app.read_with(cx, |a, _| {
        let items = cleis_app::screens::quick_access::items(a, &fg, "");
        assert_eq!(items[0].name, "Figma");
        assert_eq!(items[0].matched, Some(Reason::Name));
        assert!(items.len() >= 14, "every item stays reachable by search");
        items[0].id
    });
    let fg2 = fg.clone();
    app.update(cx, |a, cx| a.open_quick_access(fg2, cx));
    cx.run_until_parked();
    let qa = app
        .read_with(cx, |a, _| a.autofill.quick_access)
        .expect("Quick Access window");
    let qa = qa.downcast::<Root>().expect("root");
    act(cx, qa, |w, cx| w.press("enter", cx));
    app.read_with(cx, |a, _| {
        assert_eq!(a.autofill.dry_run.as_deref(), Some(&[(figma, None)][..]));
        assert!(a.autofill.quick_access.is_none(), "closes after filling");
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.entries.iter().find(|e| e.id == figma).unwrap();
        assert_eq!(e.linked_apps[0].program, "figma.exe");
        let items = cleis_app::screens::quick_access::items(a, &fg, "");
        assert_eq!(items[0].matched, Some(Reason::Linked));
    });

    // Search narrows the list; Shift+Enter types.
    let fg3 = fg.clone();
    app.update(cx, |a, cx| a.open_quick_access(fg3, cx));
    cx.run_until_parked();
    let qa = app.read_with(cx, |a, _| a.autofill.quick_access).unwrap();
    let qa = qa.downcast::<Root>().unwrap();
    act(cx, qa, |w, cx| w.input("slack", cx));
    act(cx, qa, |w, cx| w.press("shift-enter", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let slack = s.entries.iter().find(|e| e.name == "Slack").unwrap().id;
        let log = a.autofill.dry_run.as_ref().unwrap();
        assert_eq!(log.last(), Some(&(slack, Some(FillMethod::Type))));
    });

    // The link appears in Settings › Autofill and can be removed.
    act(cx, h, |w, cx| w.click("unlink-0", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.entries.iter().all(|e| e.linked_apps.is_empty()));
    });
}

/// Inspector editing (screen 01): new item, typed fields saved to the vault file, a refused
/// value left unsaved with its message, trash, restore, and deleting for good after confirming.
#[gpui_kit::test]
fn edit_item_trash_restore_purge(cx: &mut TestAppContext) {
    use cleis_core::Subscription;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });

    // New item: the name box is focused with its text selected.
    act(cx, h, |w, cx| w.click("new-item", cx));
    act(cx, h, |w, cx| {
        w.input("Example Bank", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| {
        w.click("edit-username", cx);
        w.input("ines@example-studio.com", cx);
        w.press("enter", cx);
    });
    // D-119 (mockups 52a, 52b): a new item shows the essentials; the subscription is added.
    for hidden in ["edit-Licenses", "edit-totp", "recovery", "license"] {
        assert!(!window_has(cx, h, hidden), "{hidden} hidden at first");
    }
    act(cx, h, |w, cx| w.click("add-field", cx));
    act(cx, h, |w, cx| w.click("af-subscription", cx));
    assert!(!window_has(cx, h, "af-subscription"), "the menu closed");
    act(cx, h, |w, cx| {
        w.click("edit-Licenses", cx);
        w.input("three", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| {
        w.click("edit-Price", cx);
        w.input("€12,50/mo", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("sub-state", cx));
    act(cx, h, |w, cx| w.click("sub-Active", cx));
    let id = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s
            .entries
            .iter()
            .find(|e| e.name == "Example Bank")
            .expect("renamed");
        assert_eq!(e.username, "ines@example-studio.com");
        assert_eq!(e.licenses, None, "refused value not written");
        assert_eq!(e.subscription, Subscription::Active);
        assert_eq!(e.price.as_ref().unwrap().yearly_cents(), 15_000);
        let ed = s.editor.as_ref().unwrap();
        assert!(ed.errors.contains_key(&cleis_core::edit::Field::Licenses));
        e.id
    });
    // Written to the file, not only in memory.
    let reopened = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap();
    let saved = reopened.entries().unwrap();
    let e = saved.iter().find(|e| e.id == id).unwrap();
    assert_eq!(e.username, "ines@example-studio.com");
    drop(reopened);

    // Trash, restore, trash again, delete for good after confirming.
    act(cx, h, |w, cx| w.click("more", cx));
    act(cx, h, |w, cx| w.click("menu-trash", cx));
    act(cx, h, |w, cx| w.click("f-trash", cx));
    act(cx, h, |w, cx| w.hover("trash-row-0", cx));
    act(cx, h, |w, cx| w.click("restore-0", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.entries.iter().any(|e| e.id == id));
        assert!(s.trash.is_empty());
    });
    act(cx, h, |w, cx| w.click("f-all", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.selected, Some(id), "the restored item stays selected");
    });
    act(cx, h, |w, cx| w.click("more", cx));
    act(cx, h, |w, cx| w.click("menu-trash", cx));
    act(cx, h, |w, cx| w.click("f-trash", cx));
    act(cx, h, |w, cx| w.hover("trash-row-0", cx));
    act(cx, h, |w, cx| w.click("purge-0", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.trash.is_empty());
        assert!(s.entries.iter().all(|e| e.id != id));
    });
    let reopened = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap();
    assert!(
        reopened
            .trashed_entries()
            .unwrap()
            .iter()
            .all(|e| e.id != id)
    );
}

/// Scenario (screen 02): add a "Cancellation date" date column for all spaces, fill it in the
/// inspector (a wrong date is refused), hide a column, then delete the new column.
#[gpui_kit::test]
fn custom_column_add_fill_hide_delete(cx: &mut TestAppContext) {
    use cleis_core::column::{Table, Value};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("columns", cx));
    act(cx, h, |w, cx| w.click("col-new", cx));
    act(cx, h, |w, cx| {
        w.input("Cancellation date", cx);
        w.click("kind-Date", cx);
        w.click("col-create", cx);
    });
    let col = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .columns
            .iter()
            .find(|c| c.name == "Cancellation date")
            .expect("created");
        assert!(c.visible && !c.builtin);
        assert!(s.columns_menu.as_ref().unwrap().creating.is_none());
        c.id.clone()
    });
    // Hide "Username"; drag "Price" onto "Password" (it takes its place).
    act(cx, h, |w, cx| w.click("col-username", cx));
    act(cx, h, |w, cx| w.drag_to("col-price", "col-password", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let mut v: Vec<_> = s
            .columns
            .iter()
            .filter(|c| c.table == Table::Vault)
            .collect();
        v.sort_by_key(|c| c.order);
        let names: Vec<&str> = v.iter().map(|c| c.id.0.as_str()).take(4).collect();
        assert_eq!(names, ["name", "username", "price", "password"]);
    });

    // Fill the new field of the selected item.
    let figma = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries.iter().find(|e| e.name == "Figma").unwrap().id
    });
    app.update(cx, |a, cx| {
        if let Some(s) = a.session() {
            s.columns_menu = None;
            s.selected = Some(figma);
        }
        cx.notify();
    });
    cx.run_until_parked();
    let field: &'static str = format!("custom-{}", col.0).leak();
    // Empty in Figma: added from "Add a field" (mockup 52b), its box takes the keyboard.
    assert!(!window_has(cx, h, field));
    act(cx, h, |w, cx| w.click("add-field", cx));
    act(cx, h, |w, cx| w.click(format!("af-col-{}", col.0), cx));
    act(cx, h, |w, cx| {
        w.input("31/02/2026x", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.editor.as_ref().unwrap().custom_errors.contains_key(&col));
    });
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("2027-01-15", cx);
        w.press("enter", cx);
    });
    let reopened = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap();
    let e = reopened
        .entries()
        .unwrap()
        .into_iter()
        .find(|e| e.id == figma)
        .unwrap();
    assert_eq!(e.fields.get(&col), Some(&Value::Date("2027-01-15".into())));
    let cols = reopened.vault_columns().unwrap();
    assert!(!cols.iter().find(|c| c.id.0 == "username").unwrap().visible);
    assert!(cols.iter().any(|c| c.id == col && c.table == Table::Vault));
    drop(reopened);

    // Delete the column.
    act(cx, h, |w, cx| w.click("columns", cx));
    let del = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let mut v: Vec<_> = s
            .columns
            .iter()
            .filter(|c| c.table == Table::Vault)
            .collect();
        v.sort_by_key(|c| c.order);
        let i = v
            .iter()
            .filter(|c| c.visible)
            .position(|c| c.id == col)
            .unwrap();
        format!("col-del-{i}")
    });
    let del: &'static str = del.leak();
    let row: &'static str = format!("col-{}", col.0).leak();
    act(cx, h, |w, cx| w.hover(row, cx));
    act(cx, h, |w, cx| w.click(del, cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.columns.iter().all(|c| c.id != col));
    });
}

/// Scenario (screen 14): import a Notion CSV export into the vault; a Cleis column picked twice
/// leaves the first file column skipped; an item already in the vault is not imported again.
#[gpui_kit::test]
fn import_notion_csv(cx: &mut TestAppContext) {
    use cleis_core::import_csv::Target;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let csv = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../design/tools/notion-export.csv");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let before = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries.len(),
        _ => panic!(),
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Import & export", cx));
    app.update(cx, |a, cx| a.load_import(&csv, cx));
    cx.run_until_parked();
    // Into Design, where Figma already is.
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            s.import.space = s
                .spaces
                .iter()
                .find(|sp| sp.name == "Design")
                .map(|sp| sp.id);
        }
    });

    // Skip heads the menu; the menu scrolls under the wheel, not the page (09/12/2026).
    act(cx, h, |w, cx| w.click("map-0", cx));
    assert!(window_has(cx, h, "map-0-0"));
    let page = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            (
                s.scrolls.handle("import-map-menu").offset().y,
                s.scrolls.handle("settings-body").offset().y,
            )
        })
    };
    let (menu0, page0) = page(cx);
    act(cx, h, |w, cx| {
        w.scroll(
            "map-0-3",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-200.))),
            cx,
        )
    });
    let (menu1, page1) = page(cx);
    assert!(menu1 < menu0, "the menu scrolled: {menu0:?} -> {menu1:?}");
    assert_eq!(page1, page0, "the page stayed");
    act(cx, h, |w, cx| w.press("escape", cx));
    if window_has(cx, h, "map-0-0") {
        act(cx, h, |w, cx| w.click("map-0", cx));
    }

    // "En +" → Name: "Site/app" (Name) becomes Skip; then back.
    act(cx, h, |w, cx| w.click("map-8", cx));
    act(cx, h, |w, cx| w.click("map-8-1", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let m = &s.import.file.as_ref().unwrap().mappings;
        assert_eq!(m[8].target, Target::Name);
        assert_eq!(m[0].target, Target::Skip);
    });
    act(cx, h, |w, cx| w.click("map-0", cx));
    act(cx, h, |w, cx| w.click("map-0-1", cx));
    act(cx, h, |w, cx| w.click("map-8", cx));
    act(cx, h, |w, cx| w.click("map-8-5", cx)); // Notes
    act(cx, h, |w, cx| w.click("import-continue", cx));
    act(cx, h, |w, cx| w.click("import-run", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.entries.len(), before + 5, "Figma already there, skipped");
        assert_eq!(s.tab, Tab::Vault);
        let e = s
            .entries
            .iter()
            .find(|e| e.name == "Example Hosting")
            .unwrap();
        assert_eq!(e.price.as_ref().unwrap().yearly_cents(), 11_988);
        assert!(s.entries.iter().any(|e| e.name == "example-status.com"));
    });
    let saved = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap()
        .entries()
        .unwrap();
    assert_eq!(saved.len(), before + 5);
}

/// Scenario (D-102): a file with a "Department / category" column, a column Cleis does not know
/// and two logins in one row. Banking (a folder the vault has) gets its item, Travel is made;
/// the unknown column lands in Notes; the row with two logins gives two items.
#[gpui_kit::test]
fn import_departments_and_several_logins(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let csv = dir.path().join("team.csv");
    std::fs::write(
        &csv,
        "Name,Department / category,Email,Password,Contract n°\n\
Example Rail,Travel,\"lea@example-rail.com; hugo@example-rail.com\",\"Rail-1;Rail-2\",R-77\n\
Example Bank Pro,Banking,pro@example-bank.com,Bank-Pro-2026,\n",
    )
    .unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Import & export", cx));
    app.update(cx, |a, cx| a.load_import(&csv, cx));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("import-continue", cx));
    // One folder to make: Travel (Banking is there).
    assert!(window_has(cx, h, "import-new-folders"));
    act(cx, h, |w, cx| w.click("import-run", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let travel = s
            .spaces
            .iter()
            .find(|sp| sp.name == "Travel")
            .expect("Travel made");
        let banking = s.spaces.iter().find(|sp| sp.name == "Banking").unwrap();
        assert_eq!(
            s.spaces.iter().filter(|sp| sp.name == "Banking").count(),
            1,
            "Banking not made twice"
        );
        let rail: Vec<_> = s
            .entries
            .iter()
            .filter(|e| e.name == "Example Rail")
            .collect();
        assert_eq!(rail.len(), 2);
        assert!(rail.iter().all(|e| e.space == travel.id));
        let mut logins: Vec<(&str, &str)> = rail
            .iter()
            .map(|e| (e.username.as_str(), e.password.as_str()))
            .collect();
        logins.sort();
        assert_eq!(
            logins,
            vec![
                ("hugo@example-rail.com", "Rail-2"),
                ("lea@example-rail.com", "Rail-1")
            ]
        );
        assert_eq!(rail[0].notes, "Contract n°: R-77");
        let bank = s
            .entries
            .iter()
            .find(|e| e.name == "Example Bank Pro")
            .unwrap();
        assert_eq!(bank.space, banking.id);
    });
}

/// Scenario (mockups 47e–47g, D-102): recovery keys pasted into an item, one marked used, the
/// column counts them; then the Trash's right-click empties it, after asking.
#[gpui_kit::test]
fn recovery_keys_and_trash_menu(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let id = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries[s.visible[0]].id,
        _ => panic!(),
    });
    let codes = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let e = s.entries.iter().find(|e| e.id == id).unwrap();
            (e.recovery.len(), e.recovery_left())
        })
    };
    // (The demo item may hold codes already.)
    let (n0, (left0, _)) = codes(cx);
    act(cx, h, |w, cx| w.click(format!("row-{id}"), cx));
    // D-119: shown when the item holds codes, otherwise added from "Add a field", which opens
    // the paste box at once.
    if window_has(cx, h, "recovery-add") {
        act(cx, h, |w, cx| w.click("recovery-add", cx));
    } else {
        act(cx, h, |w, cx| w.click("add-field", cx));
        act(cx, h, |w, cx| w.click("af-recovery", cx));
    }
    act(cx, h, |w, cx| {
        w.input("1. r4tq-1kd9\n2. v8bn-3sz0\n3. h6wl-5ce2", cx)
    });
    act(cx, h, |w, cx| w.click("recovery-save", cx));
    assert_eq!(codes(cx), (n0 + 3, (left0 + 3, n0 + 3)));
    assert!(window_has(cx, h, &format!("rc-row-{}", n0 + 2)));
    act(cx, h, |w, cx| w.click(format!("rc-used-{}", n0 + 1), cx));
    assert_eq!(codes(cx), (n0 + 3, (left0 + 2, n0 + 3)));
    // Kept in the vault file.
    let saved = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap()
        .entries()
        .unwrap();
    let e = saved.iter().find(|e| e.id == id).unwrap();
    assert!(e.recovery[n0 + 1].used && e.recovery[n0].code == "r4tq-1kd9");

    // D-119 (mockup 52c): license keys, pasted one per line, masked, copied, removed.
    assert!(!window_has(cx, h, "license"));
    act(cx, h, |w, cx| w.click("add-field", cx));
    act(cx, h, |w, cx| w.click("af-license", cx));
    act(cx, h, |w, cx| {
        w.input(
            "1. KT4WQ-9XB2M-7HD3P-2LZQ8\n2. 7HD3P-KT4WQ-9XB2M-2LZQ8\n3. QZ8L2-P3DH7",
            cx,
        )
    });
    act(cx, h, |w, cx| w.click("license-save", cx));
    let keys = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.entries
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .license_keys
                .clone()
        })
    };
    assert_eq!(keys(cx).len(), 3);
    act(cx, h, |w, cx| {
        w.hover("lk-row-0", cx);
        w.click("lk-copy-0", cx);
    });
    let clip = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(clip.as_deref(), Some("KT4WQ-9XB2M-7HD3P-2LZQ8"));
    act(cx, h, |w, cx| {
        w.hover("lk-row-2", cx);
        w.click("lk-remove-2", cx);
    });
    assert_eq!(
        keys(cx),
        ["KT4WQ-9XB2M-7HD3P-2LZQ8", "7HD3P-KT4WQ-9XB2M-2LZQ8"]
    );
    act(cx, h, |w, cx| w.click("license-show", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.editor.as_ref().unwrap().license_shown);
    });
    let saved = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap()
        .entries()
        .unwrap();
    assert_eq!(
        saved
            .iter()
            .find(|e| e.id == id)
            .unwrap()
            .license_keys
            .len(),
        2
    );
    // The menu offers only what is still hidden (the panel scrolled to its end).
    settings_bottom(cx, h, "license");
    act(cx, h, |w, cx| w.click("add-field", cx));
    assert!(!window_has(cx, h, "af-license") && !window_has(cx, h, "af-recovery"));
    act(cx, h, |w, cx| w.click("add-field", cx));
    // The column is among the vault's (a new built-in one).
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.columns.iter().any(|c| c.id.0 == "recovery"));
    });

    // 47e: right-click on Trash; empty asks first.
    app.update(cx, |a, cx| a.trash_entry(id, cx));
    act(cx, h, |w, cx| w.right_click("f-trash", cx));
    act(cx, h, |w, cx| w.click("cx-trash-empty", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.trash.is_empty());
    });
}

/// Scenario (screens 20, 21): edit a contact in the inspector (a wrong email is refused), add a
/// phone and a label, merge the duplicate, then delete a contact after confirming.
#[gpui_kit::test]
fn contacts_edit_merge_delete(cx: &mut TestAppContext) {
    use cleis_app::screens::contacts::ContactFilter;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let (camille, dup, total) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.given == "Camille").unwrap().id;
        let d = s.contacts.iter().find(|c| c.given == "C.").unwrap().id;
        (c, d, s.contacts.len())
    });
    let row: &'static str = format!("c-{camille}").leak();
    act(cx, h, |w, cx| contact_click(w, row, cx));
    act(cx, h, |w, cx| {
        w.click("edit-email-0", cx);
        w.press("ctrl-a", cx);
        w.input("camille at example", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let ed = s.contacts_ui.editor.as_ref().unwrap();
        assert!(!ed.errors.is_empty(), "refused email shows an error");
        let c = s.contacts.iter().find(|c| c.id == camille).unwrap();
        assert_eq!(c.emails[0].value, "camille@example-print.com");
    });
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("camille@example-print.com", cx);
        w.press("enter", cx);
    });
    // New phone row: the cursor is put in it.
    act(cx, h, |w, cx| w.click("add-phone", cx));
    act(cx, h, |w, cx| {
        w.input("+33 6 99 00 77 88", cx);
        w.press("enter", cx);
    });
    // Mockup 48e: the type opens the list of the types, the current one checked.
    act(cx, h, |w, cx| w.click("kind-phone-1", cx));
    assert!(window_has(cx, h, "kind-phone-1-2"));
    act(cx, h, |w, cx| w.click("kind-phone-1-2", cx));
    assert!(!window_has(cx, h, "kind-phone-1-2"), "the list closes");
    // 0.2.4: typed as it comes, kept in the country's format (France: pairs).
    act(cx, h, |w, cx| {
        w.click("edit-phone-1", cx);
        w.press("ctrl-a", cx);
        w.input("0699007788", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, cx| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == camille).unwrap();
        assert_eq!(c.phones[1].value, "06 99 00 77 88");
        // The box shows it so too.
        let ed = s.contacts_ui.editor.as_ref().unwrap();
        let shown = ed
            .inputs
            .get(&cleis_core::contact_edit::Field::Phone(1))
            .map(|i| i.read(cx).value().to_string());
        assert_eq!(shown.as_deref(), Some("06 99 00 77 88"));
    });
    act(cx, h, |w, cx| {
        w.click("edit-phone-1", cx);
        w.press("ctrl-a", cx);
        w.input("+41791234567", cx);
        w.press("enter", cx);
    });
    // D-252: the labels at the bottom of the contact.
    act(cx, h, |w, cx| {
        w.scroll(
            "contact-body",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-3000.))),
            cx,
        )
    });
    act(cx, h, |w, cx| w.click("add-label", cx));
    act(cx, h, |w, cx| {
        w.input("VIP", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == camille).unwrap();
        assert_eq!(c.phones.len(), 2);
        assert_eq!(
            c.phones[1].value, "+41 79 123 45 67",
            "Switzerland: its own groups"
        );
        assert_eq!(c.phones[1].label, "Home", "chosen in the list");
        assert!(c.labels.contains("VIP"));
    });

    // Merge & fix: the first group is open, Camille kept.
    act(cx, h, |w, cx| w.click("cf-merge", cx));
    act(cx, h, |w, cx| w.click("merge-0", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.contacts.iter().all(|c| c.id != dup));
        assert_eq!(s.contacts.len(), total - 1);
        let c = s.contacts.iter().find(|c| c.id == camille).unwrap();
        assert!(c.phones.iter().any(|p| p.value == "+33 6 99 00 12 35"));
    });

    // Delete, after confirming. 28/11/2026: Camille is still open, a click on her row
    // closes her, another opens her again.
    act(cx, h, |w, cx| w.click("cf-all", cx));
    let open = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.selected_contact
        })
    };
    assert_eq!(open(cx), Some(camille));
    act(cx, h, |w, cx| contact_click(w, row, cx));
    assert_eq!(open(cx), None, "a click on the open contact closes it");
    assert!(!window_has(cx, h, "contact-more"));
    act(cx, h, |w, cx| contact_click(w, row, cx));
    assert_eq!(open(cx), Some(camille));
    act(cx, h, |w, cx| w.click("contact-more", cx));
    // To the trash at once (30/11/2026), as in the Vault.
    act(cx, h, |w, cx| w.click("cm-delete", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.contacts.iter().all(|c| c.id != camille));
        assert!(s.contact_trash.iter().any(|c| c.id == camille));
        assert_eq!(s.contacts_ui.filter, ContactFilter::All);
    });
    let saved = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap()
        .contacts()
        .unwrap();
    assert_eq!(saved.len(), total - 2);
}

/// Scenario (screens 05, 06): turn the opening code on (a wrong code is refused), lock, unlock:
/// the code is asked; a recovery code works once. Then change the master password.
#[gpui_kit::test]
fn security_open_code_and_password(cx: &mut TestAppContext) {
    use cleis_app::screens::security::SecDialog;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    let unlock = |cx: &mut TestAppContext, pw: &'static str| {
        act(cx, h, |w, cx| {
            w.click("master-password", cx);
            w.input(pw, cx);
            w.press("enter", cx);
        });
    };
    unlock(cx, cleis_app::demo::PASSWORD);
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    reveal(cx, h, "open-code");
    act(cx, h, |w, cx| w.click("open-code", cx));
    act(cx, h, |w, cx| {
        w.input("000000", cx);
        w.click("code-ok", cx);
    });
    let code = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let Some(SecDialog::SetupCode { code, error, .. }) = &s.security.dialog else {
            panic!("setup dialog still open")
        };
        assert!(error.is_some());
        code.clone()
    });
    let now = cleis_core::now();
    let good: &'static str = code.totp("x").code_at(now).leak();
    act(cx, h, |w, cx| {
        w.click("code-check", cx);
        w.press("ctrl-a", cx);
        w.input(good, cx);
        w.click("code-ok", cx);
    });
    act(cx, h, |w, cx| w.click("recovery-done", cx));
    // Lock (Ctrl+L), unlock: the code is asked.
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    act(cx, h, |w, cx| {
        if w.try_find("lock").is_some() {
            w.click("lock", cx);
        }
    });
    app.read_with(cx, |a, _| {
        assert!(matches!(a.phase, Phase::Unlock(_)), "locked")
    });
    unlock(cx, cleis_app::demo::PASSWORD);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.gate.is_some(), "code asked after the password");
    });
    let recovery: &'static str = code.recovery[0].clone().leak();
    act(cx, h, |w, cx| {
        w.input(recovery, cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.gate.is_none());
        assert_eq!(s.prefs.open_code.as_ref().unwrap().recovery.len(), 7);
    });

    // Change the master password.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("chpw", cx));
    act(cx, h, |w, cx| {
        w.input("wrong current", cx);
        w.click("pw-new", cx);
        w.input("A-new long pass 2026", cx);
        w.click("pw-confirm", cx);
        w.input("A-new long pass 2026", cx);
        w.click("chpw-ok", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let Some(SecDialog::ChangePassword { error, .. }) = &s.security.dialog else {
            panic!()
        };
        assert_eq!(error.as_deref(), Some("Wrong current password"));
    });
    act(cx, h, |w, cx| {
        w.click("pw-current", cx);
        w.press("ctrl-a", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("chpw-ok", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.security.dialog.is_none());
        assert!(s.prefs.password_changed.is_some());
    });
    assert!(
        cleis_store::LockedVault::open(&path)
            .unwrap()
            .unlock("A-new long pass 2026")
            .is_ok()
    );
}

/// Scenario (screen 23): choose a sync folder (a copy is made), another device adds an item to
/// that copy, Sync now brings it; Back up now makes a dated copy.
#[gpui_kit::test]
fn sync_folder_and_backup(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    let place_dir = dir.path().join("OneDrive/Cleis");
    std::fs::create_dir_all(&place_dir).unwrap();
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, cx| {
        a.set_sync_folder(&place_dir, cleis_app::sync::Provider::OneDrive, cx)
    });
    let place = place_dir.join("demo.cleis");
    assert!(place.exists(), "copy made in the place");
    // Here, a setting changed (D-225).
    app.update(cx, |a, cx| {
        a.update_prefs(|p| p.lock_after_mins = Some(7), cx)
    });
    std::thread::sleep(std::time::Duration::from_millis(5));
    // The other device: an item, and another setting changed there a moment later.
    {
        let v = cleis_store::LockedVault::open(&place)
            .unwrap()
            .unlock(cleis_app::demo::PASSWORD)
            .unwrap();
        v.put_entry(&cleis_core::Entry::new(v.home_space(), "Example Wiki"))
            .unwrap();
        let mut p = v.preferences().unwrap();
        p.start_in = "calendar".into();
        v.set_preferences(&mut p).unwrap();
    }
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    act(cx, h, |w, cx| w.click("sync-now", cx));
    act(cx, h, |w, cx| w.click("backup-now", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.entries.iter().any(|e| e.name == "Example Wiki"));
        assert!(s.sync.last_error.is_none());
        // Both settings kept, each from the computer that changed it.
        assert_eq!(s.prefs.lock_after_mins, Some(7));
        assert_eq!(s.prefs.start_in, "calendar");
    });
    assert_eq!(cleis_app::sync::backups(&path).len(), 1);
    // The place's settings stay on this device, beside the vault.
    assert!(cleis_app::sync::config_path(&path).exists());
}

/// Scenario (screen 22): on a new computer, restore the vault from a OneDrive folder; a wrong
/// password leaves nothing behind.
#[gpui_kit::test]
fn restore_from_folder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let place_dir = dir.path().join("OneDrive/Cleis");
    std::fs::create_dir_all(&place_dir).unwrap();
    cleis_app::demo::create(&place_dir.join("vault.cleis")).unwrap();
    let path = dir.path().join("new-pc/vault.cleis");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("have-vault", cx));
    app.update(cx, |a, cx| a.restore_found(place_dir.clone(), cx));
    act(cx, h, |w, cx| {
        w.click("restore-password", cx);
        w.input("not it", cx);
        w.click("restore-go", cx);
    });
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Welcome(w) => assert!(w.restore.as_ref().unwrap().error.is_some()),
        _ => panic!("still on the restore screen"),
    });
    assert!(!path.exists());
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("restore-go", cx);
    });
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert_eq!(s.entries.len(), 14);
            assert_eq!(
                s.sync.place.as_deref(),
                Some(place_dir.join("vault.cleis").as_path())
            );
        }
        _ => panic!("restored"),
    });
}

/// Scenario (screen 12): filter the report on reused passwords, then "Change" one: the vault opens
/// on it with a new password, the old one kept in its history.
#[gpui_kit::test]
fn health_change_weak_password(cx: &mut TestAppContext) {
    use cleis_app::screens::health::IssueKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    act(cx, h, |w, cx| w.click("st-reused", cx));
    let (id, old) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.health.only, IssueKind::Reused);
        let (findings, _) = cleis_core::health::scan(
            &s.entries,
            &cleis_core::health::Policy::default(),
            cleis_core::now(),
        );
        let f = findings
            .iter()
            .find(|f| {
                f.issues
                    .iter()
                    .any(|i| matches!(i, cleis_core::health::Issue::Reused { .. }))
            })
            .expect("the demo reuses a password");
        let e = s.entries.iter().find(|e| e.id == f.entry).unwrap();
        (e.id, e.password.clone())
    });
    // Mockup 77a: the shared password is one line; unfolded, each item has its own.
    let reused: Vec<_> = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let pw = s
            .entries
            .iter()
            .find(|e| e.id == id)
            .unwrap()
            .password
            .clone();
        s.entries
            .iter()
            .filter(|e| e.password == pw)
            .map(|e| e.id)
            .collect()
    });
    let line = reused
        .iter()
        .find(|x| window_has(cx, h, &format!("hline-{x}")))
        .copied()
        .unwrap();
    act(cx, h, |w, cx| w.click(format!("hline-{line}"), cx));
    // Its password in the report, masked; its eye shows it, the heading's eye all of them.
    let revealed = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            (s.health.revealed.contains(&id), s.health.reveal_all)
        })
    };
    act(cx, h, |w, cx| w.click(format!("health-eye-{id}"), cx));
    assert_eq!(revealed(cx), (true, false));
    act(cx, h, |w, cx| w.click("health-eye-all", cx));
    assert_eq!(revealed(cx), (false, true));
    act(cx, h, |w, cx| w.click("health-eye-all", cx));
    assert_eq!(revealed(cx), (false, false));
    // Mockup 43a, D-140: "Change" opens the item in the Vault, a new password proposed under its
    // box; nothing changes before Apply. Cancel leaves it as it was.
    let fix: &'static str = format!("fix-{id}").leak();
    act(cx, h, |w, cx| w.click(fix, cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, Tab::Vault);
        assert_eq!(s.selected, Some(id));
    });
    assert!(
        window_has(cx, h, "health-change"),
        "the card under the password"
    );
    let proposed = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            app.update(cx, |a, cx| {
                a.session()
                    .and_then(|s| s.health.change.as_ref().map(|(_, f)| f.clone()))
                    .map(|f| f.read(cx).value().to_string())
            })
        })
    };
    let first = proposed(cx).expect("the card is open");
    assert_eq!(first.chars().count(), 20);
    let unchanged = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.entries
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .password
                .clone()
        })
    };
    assert_eq!(unchanged(cx), old);
    act(cx, h, |w, cx| w.click("health-shuffle", cx));
    assert_ne!(proposed(cx).unwrap(), first, "another one");
    act(cx, h, |w, cx| w.click("health-change-cancel", cx));
    assert!(proposed(cx).is_none());
    assert_eq!(unchanged(cx), old);
    // Again, edited by hand, then applied: the item has it, the old one in its history.
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    act(cx, h, |w, cx| w.click(fix, cx));
    act(cx, h, |w, cx| {
        w.click("health-new-password", cx);
        w.press("ctrl-a", cx);
        w.input("my-own-Long-passphrase-2026", cx);
        w.click("health-change-apply", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, Tab::Vault);
        assert!(s.health.change.is_none());
        let e = s.entries.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.password, "my-own-Long-passphrase-2026");
        assert_eq!(e.password_history.last().unwrap().password, old);
    });
}

/// Scenario (screen 01b): filter the vault on active subscriptions with a 2FA code, switch to
/// cards and back, clear the filters.
#[gpui_kit::test]
fn vault_filter_and_cards(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("filter", cx));
    act(cx, h, |w, cx| w.click("vf-active", cx));
    act(cx, h, |w, cx| w.click("vf-2fa-true", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.visible.is_empty());
        assert!(s.visible.iter().all(|i| {
            let e = &s.entries[*i];
            e.subscription == cleis_core::Subscription::Active && e.totp.is_some()
        }));
    });
    // Audit U-2: a click outside closes the menu (it stays open for several choices inside).
    act(cx, h, |w, cx| w.click("vview-Cards", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.filter_menu && !s.vault_cards);
    });
    act(cx, h, |w, cx| w.click("vview-Cards", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.vault_cards);
    });
    act(cx, h, |w, cx| w.click("vview-Table", cx));
    act(cx, h, |w, cx| w.click("filter", cx));
    act(cx, h, |w, cx| w.click("vf-clear", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.visible.len(), s.entries.len());
    });
}

/// Scenario (screen 20 + 02): the Columns menu of the contacts adds a "Contract end" date
/// column; the inspector writes it; "Company" is hidden.
#[gpui_kit::test]
fn contact_columns(cx: &mut TestAppContext) {
    use cleis_core::column::{Table, Value};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    act(cx, h, |w, cx| w.click("contact-columns", cx));
    act(cx, h, |w, cx| w.click("col-company", cx));
    // Website (also a vault column): the contacts' one appears, the vault's stays as it was.
    let vault_web = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let of = |t| {
                s.columns
                    .iter()
                    .find(|c| c.table == t && c.id.0 == "website")
                    .unwrap()
                    .visible
            };
            (of(Table::Vault), of(Table::Contacts))
        })
    };
    let (vault_before, contacts_before) = vault_web(cx);
    act(cx, h, |w, cx| w.click("col-website", cx));
    assert_eq!(vault_web(cx), (vault_before, !contacts_before));
    act(cx, h, |w, cx| w.click("col-new", cx));
    act(cx, h, |w, cx| {
        w.input("Contract end", cx);
        w.click("kind-Date", cx);
        w.click("col-create", cx);
    });
    let (col, first) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .columns
            .iter()
            .find(|c| c.name == "Contract end")
            .expect("created");
        assert_eq!(c.table, Table::Contacts);
        assert!(
            !s.columns
                .iter()
                .find(|c| c.table == Table::Contacts && c.id.0 == "company")
                .unwrap()
                .visible
        );
        (
            c.id.clone(),
            cleis_app::screens::contacts::listed(s).first().unwrap().id,
        )
    });
    // The first contact opens (nothing opens by itself).
    app.update(cx, |a, cx| {
        if let Some(s) = a.session() {
            s.selected_contact = Some(first);
        }
        cx.notify();
    });
    cx.run_until_parked();
    app.update(cx, |a, cx| {
        if let Some(s) = a.session() {
            s.columns_menu = None;
        }
        cx.notify();
    });
    cx.run_until_parked();
    // 14/12/2026: a field is shown on a contact once added to it (chosen per person).
    app.update(cx, |a, cx| a.show_contact_field(col.clone(), cx));
    cx.run_until_parked();
    let field: &'static str = format!("ccustom-{}", col.0).leak();
    act(cx, h, |w, cx| {
        w.click(field, cx);
        w.input("2027-06-30", cx);
        w.press("enter", cx);
    });
    let saved = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap();
    let c = saved
        .contacts()
        .unwrap()
        .into_iter()
        .find(|c| c.id == first)
        .unwrap();
    assert_eq!(c.fields.get(&col), Some(&Value::Date("2027-06-30".into())));
    assert!(saved.contact_columns().unwrap().iter().any(|c| c.id == col));
}

/// Scenario (screen 20, D-161): contacts imported from a Google Contacts CSV into the Clients
/// folder: the columns are recognised, a column Cleis has no field for becomes a custom field,
/// a contact already in Cleis is left out; then a French Outlook export (semicolons,
/// Windows-1252) and an Apple vCard.
#[gpui_kit::test]
fn import_contacts_csv(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let csv = dir.path().join("contacts.csv");
    std::fs::write(
        &csv,
        "First Name,Last Name,E-mail 1 - Label,E-mail 1 - Value,Phone 1 - Value,Organization Name,Shoe size\n\
Hana,Example,* Work,hana@example-films.com,+33 1 99 00 44 55,Example Films,38\n\
Yann,Sample,,yann@example-legal.com,,Example Legal,\n\
Camille,Dubois,,camille@example-print.com,,Example Print,\n",
    )
    .unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let clients = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.spaces.iter().find(|sp| sp.name == "Clients").unwrap().id
    });
    let folder: &'static str = format!("cf-folder-{clients}").leak();
    act(cx, h, |w, cx| w.click(folder, cx));
    act(cx, h, |w, cx| w.click("cf-import", cx));
    assert!(window_has(cx, h, "cimport-choose"));
    app.update(cx, |a, cx| a.load_contacts_file(&csv, cx));
    cx.run_until_parked();
    // Step 2: the columns, the unknown one going to the notes (10/12/2026: no field made
    // unless chosen), then chosen as a field of its name.
    assert!(window_has(cx, h, "cmap-6"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let Some(cleis_app::screens::contact_import::Loaded::Csv { preview, .. }) =
            &s.contacts_ui.import.file
        else {
            panic!()
        };
        assert_eq!(
            preview.mappings[6].target,
            cleis_core::import_contacts::Target::NoteLine("Shoe size".into())
        );
    });
    app.update(cx, |a, cx| {
        a.set_contact_mapping(
            6,
            cleis_core::import_contacts::Target::Field("Shoe size".into()),
            cx,
        )
    });
    // The phone column left out by hand (its menu: its Google target, a line of the notes, a
    // field of its name, Not imported…), then given back.
    act(cx, h, |w, cx| w.click("cmap-4", cx));
    assert!(window_has(cx, h, "cmap-4-3"));
    act(cx, h, |w, cx| w.click("cmap-4-3", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let Some(cleis_app::screens::contact_import::Loaded::Csv { preview, .. }) =
            &s.contacts_ui.import.file
        else {
            panic!()
        };
        assert_eq!(
            preview.mappings[4].target,
            cleis_core::import_contacts::Target::Skip
        );
    });
    app.update(cx, |a, cx| {
        a.set_contact_mapping(
            4,
            cleis_core::import_contacts::Target::Phone {
                label: "Work".into(),
                group: None,
            },
            cx,
        )
    });
    act(cx, h, |w, cx| w.click("cimport-next", cx));
    // Step 3: Camille Dubois is already in Cleis (same address).
    assert!(window_has(cx, h, "cimport-keep"));
    act(cx, h, |w, cx| w.click("cimport-run", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let new: Vec<_> = s.contacts.iter().filter(|c| c.space == clients).collect();
        assert_eq!(new.len(), 2);
        let hana = new
            .iter()
            .find(|c| c.display_name() == "Hana Example")
            .unwrap();
        assert_eq!(hana.company, "Example Films");
        assert_eq!(hana.phones[0].label, "Work");
        let col = s
            .columns
            .iter()
            .find(|c| c.name == "Shoe size")
            .expect("custom field made");
        assert_eq!(
            hana.fields.get(&col.id),
            Some(&cleis_core::column::Value::Number(38.))
        );
        assert_eq!(
            s.contacts_ui.filter,
            cleis_app::screens::contacts::ContactFilter::Folder(clients)
        );
    });

    // A French Outlook export: semicolons, Windows-1252 (é = 0xE9).
    let fr = dir.path().join("outlook.csv");
    let mut bytes = b"Pr\xe9nom;Nom;Soci\xe9t\xe9;Adresse de messagerie;T\xe9l\xe9phone mobile;Anniversaire\r\n".to_vec();
    bytes.extend(b"Ren\xe9e;Fontaine;;lea.f@example-design.com;+33 6 99 00 54 18;23/04/1991\r\n");
    std::fs::write(&fr, bytes).unwrap();
    act(cx, h, |w, cx| w.click("cf-import", cx));
    app.update(cx, |a, cx| a.load_contacts_file(&fr, cx));
    act(cx, h, |w, cx| w.click("cimport-next", cx));
    act(cx, h, |w, cx| w.click("cimport-run", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let lea = s
            .contacts
            .iter()
            .find(|c| {
                c.emails
                    .iter()
                    .any(|e| e.value == "lea.f@example-design.com")
            })
            .unwrap();
        assert_eq!(lea.given, "Renée");
        assert_eq!(lea.phones[0].label, "Mobile");
        let b = lea.birthday.unwrap();
        assert_eq!((b.day, b.month, b.year), (23, 4, Some(1991)));
    });

    // An Apple vCard goes straight to the review.
    let vcf = dir.path().join("card.vcf");
    std::fs::write(
        &vcf,
        "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Example;Noor;;;\r\nFN:Noor Example\r\nitem1.TEL:+33 6 99 00 77 01\r\nitem1.X-ABLabel:_$!<Mobile>!$_\r\nX-SOCIALPROFILE;type=linkedin:https://example-social.com/noor\r\nEND:VCARD\r\n",
    )
    .unwrap();
    act(cx, h, |w, cx| w.click("cf-import", cx));
    app.update(cx, |a, cx| a.load_contacts_file(&vcf, cx));
    assert!(window_has(cx, h, "cimport-run"));
    act(cx, h, |w, cx| w.click("cimport-run", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let noor = s
            .contacts
            .iter()
            .find(|c| c.display_name() == "Noor Example")
            .unwrap();
        assert_eq!(noor.phones[0].label, "Mobile");
        assert_eq!(noor.fields.len(), 1);
    });
}

/// Whether an element with this id is drawn.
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

/// Personal folders (D-62): a folder is made from the sidebar, an item moved into it from the
/// inspector menu, the folder renamed, then deleted: its item goes back to My vault.
#[gpui_kit::test]
fn personal_folders(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let folders = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.spaces.len(),
            _ => panic!(),
        })
    };
    let before = folders(cx);
    // Mockup 37a: "+" makes a row named in place. Esc: nothing made.
    act(cx, h, |w, cx| w.click("new-folder-v", cx));
    assert!(window_has(cx, h, "folder-edit"));
    act(cx, h, |w, cx| {
        w.input("Draft", cx);
        w.press("escape", cx);
    });
    assert!(!window_has(cx, h, "folder-edit"));
    assert_eq!(folders(cx), before);
    // Left empty, a click elsewhere: nothing made either.
    act(cx, h, |w, cx| w.click("new-folder-v", cx));
    act(cx, h, |w, cx| w.click("f-all", cx));
    assert!(!window_has(cx, h, "folder-edit"));
    assert_eq!(folders(cx), before);
    // A name, then Enter: kept.
    act(cx, h, |w, cx| w.click("new-folder-v", cx));
    act(cx, h, |w, cx| {
        w.input("Savings", cx);
        w.press("enter", cx);
    });
    assert_eq!(folders(cx), before + 1);
    let (bank, home, dropbox) = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            let b = s
                .spaces
                .iter()
                .find(|x| x.name == "Savings")
                .expect("folder")
                .id;
            assert_eq!(
                s.filter,
                cleis_app::app::Filter::Space(b),
                "the new folder is shown"
            );
            let d = s.entries.iter().find(|e| e.name == "Dropbox").unwrap().id;
            (b, s.vault.home_space(), d)
        }
        _ => panic!(),
    });
    // Move Dropbox (in My vault) to Banking from the inspector's menu.
    act(cx, h, |w, cx| w.click(format!("sp-{home}"), cx));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.selected = Some(dropbox);
        }
        cx.notify();
    });
    cx.run_until_parked();
    // Mockup 81a: moved from the folder line.
    act(cx, h, |w, cx| w.click("edit-folder", cx));
    act(cx, h, |w, cx| w.click(format!("folder-to-{bank}"), cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert_eq!(
                s.entries.iter().find(|e| e.id == dropbox).unwrap().space,
                bank
            )
        }
        _ => panic!(),
    });
    // Rename from its menu (the name is selected: typing replaces it), then by a double-click
    // (mockup 37b) kept by a click elsewhere; Esc keeps the old name.
    act(cx, h, |w, cx| w.hover(format!("sp-{bank}"), cx));
    act(cx, h, |w, cx| w.click(format!("fmore-{bank}"), cx));
    act(cx, h, |w, cx| w.click("cx-rename", cx));
    act(cx, h, |w, cx| {
        w.input("Home", cx);
        w.press("enter", cx);
    });
    let name_of = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.spaces.iter().find(|x| x.id == bank).unwrap().name.clone(),
            _ => panic!(),
        })
    };
    assert_eq!(name_of(cx), "Home");
    act(cx, h, |w, cx| w.double_click(format!("pfw-{bank}"), cx));
    assert!(window_has(cx, h, "folder-edit"));
    act(cx, h, |w, cx| {
        w.input("Old", cx);
        w.press("escape", cx);
    });
    assert_eq!(name_of(cx), "Home");
    act(cx, h, |w, cx| w.double_click(format!("pfw-{bank}"), cx));
    act(cx, h, |w, cx| {
        w.input("House", cx);
        w.click("f-all", cx);
    });
    assert_eq!(name_of(cx), "House");
    act(cx, h, |w, cx| w.hover(format!("sp-{bank}"), cx));
    act(cx, h, |w, cx| w.click(format!("fmore-{bank}"), cx));
    act(cx, h, |w, cx| w.click("cx-delete-folder", cx));
    act(cx, h, |w, cx| w.click("folder-ok", cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert!(s.spaces.iter().all(|x| x.id != bank));
            assert_eq!(
                s.entries.iter().find(|e| e.id == dropbox).unwrap().space,
                home
            );
            assert_eq!(s.entries.len(), 14, "nothing lost");
        }
        _ => panic!(),
    });
}

/// The file of the fake repository: its sha and bytes.
type RepoFile = std::sync::Arc<std::sync::Mutex<Option<(String, Vec<u8>)>>>;

/// A stand-in for GitHub's contents API on 127.0.0.1: one file, its sha checked on writes.
fn fake_github() -> (String, RepoFile) {
    let (addr, file, _, _) = fake_github_account(true);
    (addr, file)
}

/// How the stand-in GitHub behaves as a GitHub App (D-101).
#[derive(Default)]
struct GhApp {
    /// `POST /user/repos` refused (403), as GitHub does to most app tokens.
    refuse_create: std::sync::atomic::AtomicBool,
    /// Cleis installed on `cleis-vault`: the token sees the repository only then.
    installed: std::sync::atomic::AtomicBool,
    /// Tokens that end at once (`expires_in: 1`) with a refresh token.
    expiring: std::sync::atomic::AtomicBool,
    /// Tokens renewed with `grant_type=refresh_token`.
    refreshes: std::sync::atomic::AtomicU32,
}

/// [`fake_github`] whose account has the repository `cleis-vault` or not: made by
/// `POST /user/repos` (the flag says whether it exists).
fn fake_github_account(
    repo: bool,
) -> (
    String,
    RepoFile,
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    RepoFile,
) {
    let app = GhApp::default();
    app.installed
        .store(repo, std::sync::atomic::Ordering::SeqCst);
    let (addr, file, has_repo, key, _) = fake_github_app(repo, app);
    (addr, file, has_repo, key)
}

fn fake_github_app(
    repo: bool,
    app: GhApp,
) -> (
    String,
    RepoFile,
    std::sync::Arc<std::sync::atomic::AtomicBool>,
    RepoFile,
    std::sync::Arc<GhApp>,
) {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::atomic::Ordering;
    let app = std::sync::Arc::new(app);
    let gh = app.clone();
    let file: RepoFile = Default::default();
    let has_repo = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(repo));
    let made = has_repo.clone();
    // The account key beside the vault (D-96).
    let keyfile: RepoFile = Default::default();
    let kf = keyfile.clone();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let f = file.clone();
    std::thread::spawn(move || {
        let mut n = 0u32;
        for stream in l.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut r = BufReader::new(stream.try_clone().unwrap());
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let (mut len, mut chunked, mut accept, mut auth) =
                    (0usize, false, String::new(), String::new());
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    let h = h.trim_end().to_owned();
                    if h.is_empty() {
                        break;
                    }
                    let (k, v) = h.split_once(':').unwrap();
                    match k.to_ascii_lowercase().as_str() {
                        "content-length" => len = v.trim().parse().unwrap(),
                        "transfer-encoding" => chunked = v.contains("chunked"),
                        "accept" => accept = v.trim().into(),
                        "authorization" => auth = v.trim().into(),
                        _ => {}
                    }
                }
                let mut body = vec![];
                if chunked {
                    loop {
                        let mut sz = String::new();
                        r.read_line(&mut sz).unwrap();
                        let n = usize::from_str_radix(sz.trim(), 16).unwrap();
                        let mut b = vec![0; n + 2];
                        r.read_exact(&mut b).unwrap();
                        if n == 0 {
                            break;
                        }
                        body.extend_from_slice(&b[..n]);
                    }
                } else {
                    body.resize(len, 0);
                    r.read_exact(&mut body).unwrap();
                }
                let is_key =
                    line.contains("/api/v3/repos/lea-example/cleis-vault/contents/vault.key");
                let path_ok = is_key
                    || line.contains("/api/v3/repos/lea-example/cleis-vault/contents/vault.cleis");
                let f = if is_key { kf.clone() } else { f.clone() };
                // Sign in with GitHub (37n): the device flow, the account, its repository.
                let device = if line.contains("/login/device/code") {
                    Some(
                        r#"{"device_code":"dc","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":900,"interval":5}"#,
                    )
                } else if line.contains("/login/oauth/access_token") {
                    let renew = String::from_utf8_lossy(&body).contains("grant_type=refresh_token");
                    if renew {
                        gh.refreshes.fetch_add(1, Ordering::SeqCst);
                        Some(
                            r#"{"access_token":"github_pat_example","expires_in":28800,"refresh_token":"ghr_next","token_type":"bearer"}"#,
                        )
                    } else if gh.expiring.load(Ordering::SeqCst) {
                        Some(
                            r#"{"access_token":"github_pat_example","expires_in":1,"refresh_token":"ghr_first","token_type":"bearer"}"#,
                        )
                    } else {
                        Some(r#"{"access_token":"github_pat_example","token_type":"bearer"}"#)
                    }
                } else if line.contains("/api/v3/user ") {
                    Some(r#"{"login":"lea-example"}"#)
                } else if line.contains("/api/v3/user/installations ") {
                    Some(if gh.installed.load(Ordering::SeqCst) {
                        r#"{"total_count":1,"installations":[{"id":7,"app_slug":"cleis-sync"}]}"#
                    } else {
                        r#"{"total_count":0,"installations":[]}"#
                    })
                } else if line.contains("/api/v3/repos/lea-example/cleis-vault ")
                    && made.load(Ordering::SeqCst)
                    && gh.installed.load(Ordering::SeqCst)
                {
                    Some(r#"{"default_branch":"main","private":true}"#)
                } else {
                    None
                };
                let (status, out): (u16, Vec<u8>) = if let Some(d) = device {
                    (200, d.as_bytes().to_vec())
                } else if line.starts_with("POST /api/v3/user/repos ")
                    && gh.refuse_create.load(Ordering::SeqCst)
                {
                    (
                        403,
                        br#"{"message":"Resource not accessible by integration"}"#.to_vec(),
                    )
                } else if line.starts_with("POST /api/v3/user/repos ")
                    && auth == "Bearer github_pat_example"
                {
                    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    assert_eq!(
                        (v["name"].as_str(), v["private"].as_bool()),
                        (Some("cleis-vault"), Some(true))
                    );
                    made.store(true, Ordering::SeqCst);
                    gh.installed.store(true, Ordering::SeqCst);
                    (
                        201,
                        br#"{"full_name":"lea-example/cleis-vault","default_branch":"main","private":true}"#.to_vec(),
                    )
                } else if auth != "Bearer github_pat_example" {
                    (401, br#"{"message":"Bad credentials"}"#.to_vec())
                } else if !path_ok
                    || !made.load(Ordering::SeqCst)
                    || !gh.installed.load(Ordering::SeqCst)
                {
                    (404, br#"{"message":"Not Found"}"#.to_vec())
                } else if line.starts_with("DELETE") {
                    *f.lock().unwrap() = None;
                    (200, b"{}".to_vec())
                } else if line.starts_with("GET") {
                    match &*f.lock().unwrap() {
                        None => (404, br#"{"message":"Not Found"}"#.to_vec()),
                        Some((sha, bytes)) if accept.contains("raw") => (200, bytes.clone()),
                        Some((sha, _)) => (
                            200,
                            format!(r#"{{"type":"file","sha":"{sha}"}}"#).into_bytes(),
                        ),
                    }
                } else {
                    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    let mut cur = f.lock().unwrap();
                    let given = v["sha"].as_str().map(str::to_owned);
                    if given != cur.as_ref().map(|c| c.0.clone()) {
                        (409, br#"{"message":"does not match"}"#.to_vec())
                    } else {
                        use data_encoding::BASE64;
                        n += 1;
                        let bytes = BASE64
                            .decode(v["content"].as_str().unwrap().as_bytes())
                            .unwrap();
                        *cur = Some((format!("sha{n}"), bytes));
                        (200, b"{}".to_vec())
                    }
                };
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nContent-Type: application/json\r\n\r\n",
                    out.len()
                );
                if stream
                    .write_all(head.as_bytes())
                    .and_then(|_| stream.write_all(&out))
                    .is_err()
                {
                    break;
                }
            }
        }
    });
    (addr, file, has_repo, keyfile, app)
}

/// Scenario (mockup 23b, D-65): sync with a file in a GitHub repository; another device's copy
/// sent meanwhile is merged, not overwritten.
#[gpui_kit::test]
fn sync_github_place(cx: &mut TestAppContext) {
    let (addr, file) = fake_github();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    act(cx, h, |w, cx| w.click("place-add", cx));
    act(cx, h, |w, cx| w.click("add-github", cx));
    act(cx, h, |w, cx| {
        w.click("gh-repo", cx);
        w.input(&format!("{addr}/lea-example/cleis-vault"), cx);
        w.click("gh-path", cx);
        w.press("ctrl-a", cx);
        w.input("vault.cleis", cx);
        w.click("gh-token", cx);
        w.input("github_pat_wrong", cx);
        w.click("place-connect", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let d = s.place.as_ref().expect("dialog stays");
        assert!(d.error.as_ref().unwrap().contains("token"), "{:?}", d.error);
    });
    act(cx, h, |w, cx| {
        w.click("gh-token", cx);
        w.press("ctrl-a", cx);
        w.input("github_pat_example", cx);
        w.click("place-connect", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.place.is_none());
        assert!(s.sync.last_error.is_none(), "{:?}", s.sync.last_error);
        assert_eq!(s.sync.provider, cleis_app::sync::Provider::GitHub);
    });
    let (sha, bytes) = file.lock().unwrap().clone().expect("copy sent");
    // The other device adds an item and sends its copy.
    let other = dir.path().join("other.cleis");
    std::fs::write(&other, &bytes).unwrap();
    {
        let v = cleis_store::LockedVault::open(&other)
            .unwrap()
            .unlock(cleis_app::demo::PASSWORD)
            .unwrap();
        v.put_entry(&cleis_core::Entry::new(v.home_space(), "Example Wiki"))
            .unwrap();
    }
    *file.lock().unwrap() = Some((format!("{sha}-other"), std::fs::read(&other).unwrap()));
    // This device: a change of its own, then a sync.
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.vault
            .put_entry(&cleis_core::Entry::new(
                s.vault.home_space(),
                "Example Notes",
            ))
            .unwrap();
    });
    act(cx, h, |w, cx| w.click("sync-now", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.sync.last_error.is_none(), "{:?}", s.sync.last_error);
        assert!(s.entries.iter().any(|e| e.name == "Example Wiki"));
    });
    // The repository's copy has both.
    let (_, bytes) = file.lock().unwrap().clone().unwrap();
    std::fs::write(&other, &bytes).unwrap();
    let v = cleis_store::LockedVault::open(&other)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap();
    let names: Vec<String> = v
        .entries()
        .unwrap()
        .iter()
        .map(|e| e.name.clone())
        .collect();
    assert!(names.contains(&"Example Wiki".to_owned()));
    assert!(names.contains(&"Example Notes".to_owned()));
}

/// Audit S-9: biometric unlock is gone; a device key left by an earlier build is erased when
/// the vault opens.
#[gpui_kit::test]
fn biometric_key_left_is_erased(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let bio = dir.path().join("demo.cleis.bio");
    std::fs::write(&bio, b"{}").unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));
    assert!(!bio.exists());
}

/// Scenario (mockups 33, 34): right-click an item, Escape closes the menu, Duplicate from the
/// menu, Delete key to the trash, Move to ▸ a folder, Ctrl+D; a question is cancelled by
/// Escape and Enter.
#[gpui_kit::test]
fn context_menu_and_shortcuts(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let (figma, banking, count) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (
            s.entries.iter().find(|e| e.name == "Figma").unwrap().id,
            s.spaces.iter().find(|x| x.name == "Banking").unwrap().id,
            s.entries.len(),
        )
    });
    let main = |cx: &mut TestAppContext, f: &dyn Fn(&cleis_app::app::Session)| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            f(s)
        })
    };

    // Only a left click opens an item: the right-clicked row keeps the selection as it was
    // (mockup 37o), outlined while its menu is open.
    let first = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.selected,
        _ => None,
    });
    assert_ne!(first, Some(figma));
    act(cx, h, |w, cx| w.right_click(format!("row-{figma}"), cx));
    main(cx, &|s| {
        assert!(s.ctx.is_some());
        assert_eq!(s.selected, first);
        assert!(s.aimed(cleis_app::screens::ctx::CtxTarget::Entry(figma)));
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    main(cx, &|s| assert!(s.ctx.is_none()));

    act(cx, h, |w, cx| w.right_click(format!("row-{figma}"), cx));
    act(cx, h, |w, cx| w.click("cx-duplicate", cx));
    main(cx, &|s| {
        assert!(s.ctx.is_none());
        assert_eq!(s.entries.len(), count + 1);
        assert_eq!(s.selected_entry().unwrap().name, "Figma copy");
    });
    // The copy is selected and no box has the keyboard: Delete moves it to the trash.
    act(cx, h, |w, cx| w.press("delete", cx));
    main(cx, &|s| {
        assert_eq!(s.entries.len(), count);
        assert!(s.trash.iter().any(|e| e.name == "Figma copy"));
    });

    act(cx, h, |w, cx| w.right_click(format!("row-{figma}"), cx));
    act(cx, h, |w, cx| w.click("cx-move", cx));
    act(cx, h, |w, cx| w.click(format!("cx-move-{banking}"), cx));
    main(cx, &|s| {
        let e = s.entries.iter().find(|e| e.name == "Figma").unwrap();
        assert_eq!(e.space, banking);
    });

    // With a row's menu open, its keys act on that row: Ctrl+D duplicates Figma.
    act(cx, h, |w, cx| w.right_click(format!("row-{figma}"), cx));
    act(cx, h, |w, cx| w.press("ctrl-d", cx));
    main(cx, &|s| {
        assert!(s.ctx.is_none());
        assert_eq!(s.entries.len(), count + 1);
        assert_eq!(s.selected_entry().unwrap().name, "Figma copy");
    });
    // Audit U-3: arrows move through the list; Ctrl+N makes a new item.
    let before = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.selected,
        _ => None,
    });
    act(cx, h, |w, cx| w.press("up", cx));
    main(cx, &|s| assert!(s.selected.is_some()));
    let after = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.selected,
        _ => None,
    });
    assert_ne!(before, after);
    act(cx, h, |w, cx| w.press("ctrl-n", cx));
    main(cx, &|s| assert_eq!(s.entries.len(), count + 2));

    // A question: Escape cancels it, and Enter too (Cancel holds the focus).
    app.update(cx, |a, cx| {
        a.ask_action(cleis_app::app::ConfirmAction::RotateKey, cx)
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    main(cx, &|s| assert!(s.confirm.is_none()));
    app.update(cx, |a, cx| {
        a.ask_action(cleis_app::app::ConfirmAction::RotateKey, cx)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.press("enter", cx));
    main(cx, &|s| assert!(s.confirm.is_none()));
}

/// Scenario (mockups 32 to 32c, D-69): Preferences › Vaults puts the personal vault in its own
/// tab, renamed "Personal"; with two organizations each has its tab, its sidebar and its items,
/// and an answer for the organization not shown reaches it, not the one shown.
#[gpui_kit::test]
fn vault_tabs_and_two_organizations(cx: &mut TestAppContext) {
    use cleis_app::app::Scope;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // These scenarios read the list in one sort: no folder lines (0.2.4).
    no_folder_lines(cx, &app);
    let read = |cx: &mut TestAppContext, f: &dyn Fn(&cleis_app::app::Session)| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            f(s)
        })
    };
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::second_org(s);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    reveal(cx, h, "vault-tabs");
    act(cx, h, |w, cx| w.click("vault-tabs", cx));
    read(cx, &|s| {
        assert!(s.prefs.vault_tabs);
        assert_eq!(s.scope, Scope::Personal);
    });
    act(cx, h, |w, cx| {
        w.click("vault-name", cx);
        w.press("ctrl-a", cx);
        w.input("Personal", cx);
        w.press("enter", cx);
    });
    read(cx, &|s| assert_eq!(s.personal_name(), "Personal"));

    act(cx, h, |w, cx| w.click("tab-vault-personal", cx));
    read(cx, &|s| {
        assert_eq!(s.tab, Tab::Vault);
        assert!(!s.visible.is_empty());
        assert!(
            s.visible
                .iter()
                .all(|i| !s.is_org_space(s.entries[*i].space))
        );
    });

    let (studio, acme) = read_keys(cx, &app);
    act(cx, h, |w, cx| w.click(format!("tab-vault-{acme}"), cx));
    read(cx, &|s| {
        assert_eq!(s.org.as_ref().unwrap().m.key(), acme);
        let names: Vec<&str> = s
            .visible
            .iter()
            .map(|i| s.entries[*i].name.as_str())
            .collect();
        assert_eq!(names, ["Acme portal", "Jira", "Shared drive"]);
    });
    // An item of Acme stays in Acme: Example Studio's spaces are refused.
    let (jira, design) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (
            s.entries.iter().find(|e| e.name == "Jira").unwrap().id,
            s.spaces.iter().find(|x| x.name == "Design").unwrap().id,
        )
    });
    app.update(cx, |a, cx| a.move_entry(jira, design, cx));
    read(cx, &|s| {
        let e = s.entries.iter().find(|e| e.name == "Jira").unwrap();
        assert_ne!(e.space, design);
    });
    // Work for Example Studio runs with it in place, then Acme is shown again.
    let seen = app.update(cx, |a, _| a.in_org(&studio, |a| a.active_org_key()));
    assert_eq!(seen.flatten().as_deref(), Some(studio.as_str()));
    read(cx, &|s| assert_eq!(s.org.as_ref().unwrap().m.key(), acme));

    // Settings: one group per organization; a page of the other one shows it.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click(format!("set-{studio}-Members"), cx));
    read(cx, &|s| {
        assert_eq!(s.org.as_ref().unwrap().m.key(), studio);
        assert_eq!(s.settings_page, "Members");
    });

    // Off again: one Vault tab with everything.
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    reveal(cx, h, "vault-tabs");
    act(cx, h, |w, cx| w.click("vault-tabs", cx));
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    read(cx, &|s| {
        assert_eq!(s.scope, Scope::All);
        assert_eq!(s.visible.len(), s.entries.len());
    });
}

fn read_keys(cx: &mut TestAppContext, app: &Entity<CleisApp>) -> (String, String) {
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let key = |n: &str| {
            s.all_orgs()
                .find(|o| o.m.name == n)
                .map(|o| o.m.key())
                .unwrap()
        };
        (key("Example Studio"), key("Acme Partners"))
    })
}

/// Scenario (mockup 32e): Health filtered by vault — the personal vault, then one organization;
/// a space of another vault is dropped from the filter.
#[gpui_kit::test]
fn health_by_vault(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::second_org(s);
    });
    let (_, acme) = read_keys(cx, &app);
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    let banking = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.spaces.iter().find(|x| x.name == "Banking").unwrap().id
    });
    // Mockup 77b: Where ticks vaults and spaces; each one in force is a chip, Clear unticks.
    use cleis_app::screens::health::WherePick;
    act(cx, h, |w, cx| w.click("health-where", cx));
    act(cx, h, |w, cx| w.click(format!("hs-{banking}"), cx));
    act(cx, h, |w, cx| w.click("hv-personal", cx));
    let places = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.health.places.clone()
        })
    };
    assert_eq!(
        places(cx),
        vec![
            WherePick::Space(banking),
            WherePick::Vault(cleis_app::app::Scope::Personal)
        ]
    );
    act(cx, h, |w, cx| w.click(format!("hv-{acme}"), cx));
    assert!(places(cx).contains(&WherePick::Vault(cleis_app::app::Scope::Org(acme.clone()))));
    act(cx, h, |w, cx| w.click("health-where", cx));
    assert!(window_has(cx, h, "hchip-where"));
    act(cx, h, |w, cx| w.click("hchip-clear", cx));
    assert!(places(cx).is_empty());
    assert!(!window_has(cx, h, "hchip-where"));
}

/// Audit L-6: the server's address is changed on Settings › Server (its key stays pinned);
/// L-18: Activity can be hidden from Preferences › Tabs.
#[gpui_kit::test]
fn server_address_and_activity_tab(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Server", cx));
    act(cx, h, |w, cx| w.click("server-address-value", cx));
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("not an address", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("10.0.0.20:8443", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let o = s.org.as_ref().unwrap();
        assert_eq!(o.m.address, "10.0.0.20:8443");
        assert!(o.ui.address.is_none());
        assert!(!o.m.pins.is_empty(), "same key, still pinned");
    });

    act(cx, h, |w, cx| w.click("set-Preferences", cx));

    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    reveal(cx, h, "tab-activity");
    act(cx, h, |w, cx| w.click("tab-activity", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.prefs.tabs.activity);
    });
}

/// Scenario (26/11/2026): a click below the rows lets go of the item and closes its panel, the
/// panel's "×" too; "My vault" lists the whole personal vault, its folders included; "Saved"
/// leaves after 1.5 s.
#[gpui_kit::test]
fn deselect_close_and_personal_section(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let read = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            (s.selected, s.visible.len(), s.toast.clone())
        })
    };
    let (figma, home) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (
            s.entries.iter().find(|e| e.name == "Figma").unwrap().id,
            s.vault.home_space(),
        )
    });
    act(cx, h, |w, cx| {
        w.click_at(
            format!("row-{figma}"),
            gpui_kit::point(px(30.), px(10.)),
            cx,
        )
    });
    assert_eq!(read(cx).0, Some(figma));
    // Far below the last row.
    act(cx, h, |w, cx| {
        w.click_at("entries-void", gpui_kit::point(px(400.), px(700.)), cx)
    });
    assert_eq!(read(cx).0, None);
    act(cx, h, |w, cx| {
        w.click_at(
            format!("row-{figma}"),
            gpui_kit::point(px(30.), px(10.)),
            cx,
        )
    });
    act(cx, h, |w, cx| w.click("close-inspector", cx));
    assert_eq!(read(cx).0, None);

    // A personal item put in a folder still shows under "My vault".
    let banking = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let banking = s.spaces.iter().find(|x| x.name == "Banking").unwrap().id;
        let mut e = cleis_core::Entry::new(banking, "Bank card");
        e.touch(None);
        s.vault.put_entry(&e).unwrap();
        s.entries.push(e);
        s.refilter();
        cx.notify();
        banking
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click(format!("sp-{home}"), cx));
    let personal = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.filter, cleis_app::app::Filter::Personal);
        s.visible
            .iter()
            .map(|i| s.entries[*i].space)
            .collect::<Vec<_>>()
    });
    assert!(personal.contains(&home) && personal.contains(&banking));

    // "Saved" goes after 1.5 s.
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries[s.visible[0]].id
    });
    act(cx, h, |w, cx| {
        w.click_at(
            format!("row-{first}"),
            gpui_kit::point(px(30.), px(10.)),
            cx,
        )
    });
    act(cx, h, |w, cx| w.click("fav", cx));
    assert!(read(cx).2.is_some());
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1600));
    cx.run_until_parked();
    assert_eq!(read(cx).2, None);
}

/// Sidebar in sections (mockups 35, 35f, 35j): an organization's name lists all of it; the
/// shortcuts are chosen per vault, or the same everywhere; customize shows the hidden ones.
#[gpui_kit::test]
fn sidebar_sections_and_shortcuts(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // These scenarios read the list in one sort: no folder lines (0.2.4).
    no_folder_lines(cx, &app);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::second_org(s);
    });
    cx.run_until_parked();
    let (studio, acme) = read_keys(cx, &app);
    // The organization's section: every item of its spaces, none of the other.
    act(cx, h, |w, cx| w.click(format!("org-{acme}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(matches!(s.filter, cleis_app::app::Filter::Org(_)));
        let names: Vec<&str> = s
            .visible
            .iter()
            .map(|i| s.entries[*i].name.as_str())
            .collect();
        assert_eq!(names, ["Acme portal", "Jira", "Shared drive"]);
    });

    // Vault tabs on: Renew soon (off by default since 27/11/2026) shown in the personal vault only.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    reveal(cx, h, "vault-tabs");
    act(cx, h, |w, cx| w.click("vault-tabs", cx));
    reveal(cx, h, "sc-personal-2");
    act(cx, h, |w, cx| w.click("sc-personal-2", cx));
    act(cx, h, |w, cx| w.click("tab-vault-personal", cx));
    let has = |cx: &mut TestAppContext, id: &str| {
        let id = gpui_kit::SharedString::from(id.to_owned());
        cx.update_window(h.into(), move |_, w, _| w.try_find(id).is_some())
            .unwrap()
    };
    assert!(has(cx, "f-all"));
    assert!(has(cx, "f-renew"));
    act(cx, h, |w, cx| w.click(format!("tab-vault-{studio}"), cx));
    assert!(!has(cx, "f-renew"));

    // Customize: the hidden shortcut comes back with its eye; shown again from there.
    act(cx, h, |w, cx| w.click(format!("tab-vault-{studio}"), cx));
    act(cx, h, |w, cx| w.click("customize", cx));
    assert!(has(cx, "f-renew"));
    act(cx, h, |w, cx| w.click("f-renew-eye", cx));
    act(cx, h, |w, cx| w.click("customize", cx));
    assert!(has(cx, "f-renew"));

    // The same everywhere: one choice for every vault.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    settings_bottom(cx, h, "settings-body");
    reveal(cx, h, "shortcuts-same");
    act(cx, h, |w, cx| w.click("shortcuts-same", cx));
    act(cx, h, |w, cx| w.click("sc-all-1", cx));
    act(cx, h, |w, cx| w.click(format!("tab-vault-{acme}"), cx));
    assert!(!has(cx, "f-fav"));
    act(cx, h, |w, cx| w.click("tab-vault-personal", cx));
    assert!(!has(cx, "f-fav"));
}

/// Void menus (mockups 35, 35b): sort the list, switch to cards, hide a shortcut, customize.
#[gpui_kit::test]
fn void_menus_and_sort(cx: &mut TestAppContext) {
    use cleis_core::settings::SortBy;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // These scenarios read the list in one sort: no folder lines (0.2.4).
    no_folder_lines(cx, &app);
    let names = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.visible
                .iter()
                .map(|i| s.entries[*i].name.clone())
                .collect::<Vec<_>>()
        })
    };
    let by_name = names(cx);
    act(cx, h, |w, cx| void_right(w, "entries-void", cx));
    act(cx, h, |w, cx| w.click("cx-sort", cx));
    act(cx, h, |w, cx| w.click("cx-sort-Price", cx));
    let prices = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.sort_by, SortBy::Price);
        assert!(s.ctx.is_none());
        s.visible
            .iter()
            .map(|i| s.entries[*i].price.as_ref().map_or(0, |m| m.yearly_cents()))
            .collect::<Vec<_>>()
    });
    assert!(prices.windows(2).all(|w| w[0] >= w[1]), "{prices:?}");

    // My order starts from what was shown, then follows the order kept.
    act(cx, h, |w, cx| void_right(w, "entries-void", cx));
    act(cx, h, |w, cx| w.click("cx-sort", cx));
    act(cx, h, |w, cx| w.click("cx-sort-Manual", cx));
    let mine = names(cx);
    assert_ne!(mine, by_name);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.sort_by, SortBy::Manual);
        assert_eq!(s.prefs.item_order.len(), s.visible.len());
    });

    // Show as cards, and back from the cards' void.
    act(cx, h, |w, cx| void_right(w, "entries-void", cx));
    act(cx, h, |w, cx| w.click("cx-view", cx));
    act(cx, h, |w, cx| void_right(w, "vault-cards", cx));
    act(cx, h, |w, cx| w.click("cx-view", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.vault_cards);
    });

    // The sidebar: a tick keeps the menu open; Customize.
    act(cx, h, |w, cx| void_right(w, "sidebar", cx));
    act(cx, h, |w, cx| w.click("cx-sc-1", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.ctx.is_some());
        assert_eq!(s.prefs.shortcuts.of("all"), [true, false, false]);
    });
    act(cx, h, |w, cx| w.click("cx-customize", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.customize && s.ctx.is_none());
    });
}

/// D-269: a click on a contact's row near its left end: with Trades shown the table is wider
/// than the test window and the middle of a row lies under an open inspector.
fn contact_click(w: &mut gpui_kit::Window, id: impl Into<String>, cx: &mut gpui_kit::App) {
    w.click_at(
        gpui_kit::SharedString::from(id.into()),
        gpui_kit::point(px(48.), px(14.)),
        cx,
    );
}

/// A right-click far down an element, below its rows.
fn void_right(w: &mut gpui_kit::Window, id: &str, cx: &mut gpui_kit::App) {
    w.click_with_options(
        gpui_kit::SharedString::from(id.to_owned()),
        gpui_kit::test::ClickOptions::new()
            .with_button(gpui_kit::MouseButton::Right)
            .with_offset(gpui_kit::point(px(60.), px(600.))),
        cx,
    );
}

/// Drag and drop (mockups 35c to 35f): an item onto a folder, a folder before another, an item
/// before another while customizing, a column's edge; the cross of customize mode.
#[gpui_kit::test]
fn drag_drop_resize_customize(cx: &mut TestAppContext) {
    use cleis_core::settings::SortBy;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // These scenarios read the list in one sort: no folder lines (0.2.4).
    no_folder_lines(cx, &app);
    let (item, space) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let item = |n: &str| s.entries.iter().find(|e| e.name == n).unwrap().id;
        let space = |n: &str| s.spaces.iter().find(|x| x.name == n).unwrap().id;
        (
            [
                item("Dropbox"),
                item("Webflow"),
                item("Canva"),
                item("Slack"),
            ],
            [space("Banking"), space("Dev"), space("General")],
        )
    });
    let [dropbox, webflow, canva, slack] = item;
    let [banking, dev, general] = space;

    // An item onto a folder: it moves into it.
    act(cx, h, |w, cx| {
        w.drag_to(format!("row-{dropbox}"), format!("pfw-{banking}"), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.entries.iter().find(|e| e.id == dropbox).unwrap().space,
            banking
        );
    });

    // A folder onto another: it takes its place.
    act(cx, h, |w, cx| {
        w.drag_to(format!("pfw-{dev}"), format!("pfw-{general}"), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let o = &s.prefs.space_order;
        let at = |id| o.iter().position(|x| *x == id).unwrap();
        // Dragged down, it lands just after the folder it was dropped on.
        assert_eq!(at(dev), at(general) + 1, "{o:?}");
    });

    // Sorted by name, rows do not take each other's place; while customizing they do.
    act(cx, h, |w, cx| {
        w.drag_to(format!("row-{webflow}"), format!("row-{canva}"), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.sort_by, SortBy::Name);
    });
    act(cx, h, |w, cx| w.click("customize", cx));
    act(cx, h, |w, cx| {
        w.drag_to(format!("row-{webflow}"), format!("row-{canva}"), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.sort_by, SortBy::Manual);
        let shown: Vec<_> = s.visible.iter().map(|i| s.entries[*i].id).collect();
        let at = |id| shown.iter().position(|x| *x == id).unwrap();
        assert_eq!(at(webflow) + 1, at(canva));
    });
    // The cross moves the item to the trash; Done leaves.
    act(cx, h, |w, cx| w.click(format!("rm-item-{slack}"), cx));
    act(cx, h, |w, cx| w.click("customize-done", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.customize);
        assert!(s.entries.iter().all(|e| e.id != slack));
        assert!(s.trash.iter().any(|e| e.id == slack));
    });

    // A column's edge: dragged wider, then fitted to its longest name.
    let name_width = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            assert!(s.resize.is_none());
            s.columns
                .iter()
                .find(|c| c.table == cleis_core::column::Table::Vault && c.id.0 == "name")
                .unwrap()
                .width
        })
    };
    act(cx, h, |w, cx| {
        w.drag_to("colgrip-name", "colgrip-password", cx)
    });
    let wide = name_width(cx).expect("kept");
    assert!(wide > 300, "{wide}");
    act(cx, h, |w, cx| w.double_click("colgrip-name", cx));
    let fit = name_width(cx).expect("kept");
    assert!(fit < wide && fit >= 150, "{fit}");
}

/// Dates (mockup 35g): the renewal picked in the calendar, one year from today, then cleared.
#[gpui_kit::test]
fn renewal_calendar(cx: &mut TestAppContext) {
    use chrono::{Datelike, Months};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let figma = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries.iter().find(|e| e.name == "Figma").unwrap().id
    });
    act(cx, h, |w, cx| {
        w.click_at(
            format!("row-{figma}"),
            gpui_kit::point(px(30.), px(10.)),
            cx,
        )
    });
    let renewal = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.entries
                .iter()
                .find(|e| e.id == figma)
                .unwrap()
                .renewal
                .clone()
        })
    };
    let today = chrono::Local::now().date_naive();
    act(cx, h, |w, cx| w.click("cal-open-renewal", cx));
    let month = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.calendar.as_ref().map(|c| (c.year, c.month))
        })
    };
    // It opens on the month of the renewal; the next one is shown after a click.
    let (y, m) = month(cx).unwrap();

    act(cx, h, |w, cx| w.click("cal-next", cx));
    let shown = chrono::NaiveDate::from_ymd_opt(y, m, 1).unwrap() + Months::new(1);
    assert_eq!(month(cx), Some((shown.year(), shown.month())));
    let day = shown.with_day(15).unwrap();
    act(cx, h, |w, cx| {
        w.click(format!("cal-{}", day.format("%Y-%m-%d")), cx)
    });
    assert_eq!(renewal(cx), Some(day.format("%Y-%m-%d").to_string()));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.calendar.is_none());
    });
    act(cx, h, |w, cx| w.click("cal-open-renewal", cx));
    act(cx, h, |w, cx| w.click("cal-year", cx));
    let year = today + Months::new(12);
    assert_eq!(renewal(cx), Some(year.format("%Y-%m-%d").to_string()));
    act(cx, h, |w, cx| w.click("cal-open-renewal", cx));
    act(cx, h, |w, cx| w.click("cal-clear", cx));
    assert_eq!(renewal(cx), None);
}

/// Opening Cleis (D-76, mockups 35h, 35i): created to open with nothing to type, the recovery key
/// shown once; locked, it opens with one click or the recovery key; a master password set again
/// brings the password back on this computer.
#[gpui_kit::test]
fn opening_without_password(cx: &mut TestAppContext) {
    use cleis_app::opening::Mode;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vault.cleis");
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("local-only", cx));
    act(cx, h, |w, cx| w.click("first-opening-Nothing", cx));
    act(cx, h, |w, cx| w.click("create", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else {
            panic!("created and open")
        };
        assert_eq!(s.opening, Mode::Nothing);
        assert!(!s.vault.has_password().unwrap());
        // D-96: no password, no recovery key forced.
        assert!(s.security.dialog.is_none());
        assert!(s.vault.recovery_saved().unwrap().is_none());
    });
    assert_eq!(cleis_app::opening::mode(&path), Mode::Nothing);
    // One made later (Settings › Account) opens it too.
    let key = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.vault.new_recovery_key().unwrap().to_string()
    });

    // Locked: one click opens it; no password box.
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.click("lock", cx));
    let has_box = cx
        .update_window(h.into(), |_, w, _| w.try_find("master-password").is_some())
        .unwrap();
    assert!(!has_box);
    act(cx, h, |w, cx| w.click("unlock-device", cx));
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));

    // The recovery key opens it too (typed in lower case).
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.click("lock", cx));
    act(cx, h, |w, cx| w.click("use-recovery", cx));
    act(cx, h, |w, cx| {
        w.click("recovery-key", cx);
        w.input("WRONG", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Unlock(u) = &a.phase else { panic!() };
        assert_eq!(u.error.as_deref(), Some("Wrong recovery key"));
    });
    act(cx, h, |w, cx| {
        w.click("recovery-key", cx);
        w.input(&key.to_lowercase(), cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));

    // Back to the master password: set first, then this computer's key goes.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("opening-Password", cx));
    let pw = "a long enough password";
    act(cx, h, |w, cx| {
        w.click("pw-new", cx);
        w.input(pw, cx);
        w.click("pw-confirm", cx);
        w.input(pw, cx);
        w.click("chpw-ok", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.vault.has_password().unwrap());
        assert_eq!(s.opening, Mode::Password);
    });
    assert_eq!(cleis_app::opening::mode(&path), Mode::Password);
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.click("lock", cx));
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(pw, cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));
}

/// D-98: an organization no longer rules how Cleis opens: joining one leaves "Nothing" as it was,
/// and Settings › Account offers every way.
#[gpui_kit::test]
fn organization_does_not_rule_opening(cx: &mut TestAppContext) {
    use cleis_app::opening::Mode;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("opening-Nothing", cx));
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        if let Some(st) = s.org.as_mut().and_then(|o| o.state.as_mut()) {
            st.policy.access.on = true;
        }
        assert_eq!(s.opening, Mode::Nothing);
        assert_eq!(s.lock_after(), s.prefs.lock_after_mins);
    });
    cx.run_until_parked();
    assert_eq!(cleis_app::opening::mode(&path), Mode::Nothing);
    assert!(!window_has(cx, h, "unlock-rule"));
}

/// Scenario (mockup 36): the last swatch opens the wheel; a click on the wheel picks a colour
/// shown but not saved; Escape puts the saved accent back; a colour typed in the field and "Use"
/// make it the accent, ringed on the last swatch.
#[gpui_kit::test]
fn own_accent_colour(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let accent = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            (
                s.prefs.accent.clone(),
                s.wheel.as_ref().map(|w| w.hex_text()),
            )
        })
    };
    let before = accent(cx).0;
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("accent-own", cx));
    assert!(accent(cx).1.is_some());
    // The top of the wheel: red.
    act(cx, h, |w, cx| {
        w.click_at("wheel-area", gpui_kit::point(px(108.), px(4.)), cx)
    });
    let (saved, shown) = accent(cx);
    assert_eq!(saved, before);
    let shown = shown.unwrap();
    // Red: the strongest channel is red (the brightness kept from the bronze default, D-81).
    let ch = |i: usize| u8::from_str_radix(&shown[i..i + 2], 16).unwrap();
    assert!(ch(1) > ch(3) && ch(1) > ch(5), "{shown}");
    act(cx, h, |w, cx| w.press("escape", cx));
    assert_eq!(accent(cx), (before.clone(), None));

    act(cx, h, |w, cx| w.click("accent-own", cx));
    act(cx, h, |w, cx| {
        w.click("wheel-hex", cx);
        w.press("ctrl-a", cx);
        w.input("#3366CC", cx);
    });
    assert_eq!(accent(cx).1.as_deref(), Some("#3366cc"));
    act(cx, h, |w, cx| w.click("wheel-use", cx));
    assert_eq!(accent(cx), (Some("#3366cc".into()), None));
}

/// Scenario (mockup 36e): a picture becomes a contact's photo (centred square, 256 px JPEG),
/// shown in place of the initials; the avatar's menu removes it.
#[gpui_kit::test]
fn contact_photo(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // A wide picture: only its centre is kept.
    let pic = dir.path().join("wide.png");
    image::RgbImage::from_pixel(600, 300, image::Rgb([40, 120, 200]))
        .save(&pic)
        .unwrap();
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let emma = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts.iter().find(|c| c.given == "Emma").unwrap().id
    });
    act(cx, h, |w, cx| {
        w.click_at(format!("c-{emma}"), gpui_kit::point(px(30.), px(10.)), cx)
    });
    app.update(cx, |a, cx| a.contact_photo_from(emma, &pic, cx));
    let photo = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.contacts
                .iter()
                .find(|c| c.id == emma)
                .unwrap()
                .photo
                .clone()
        })
    };
    let url = photo(cx).unwrap();
    let (kind, bytes) = cleis_core::contact::photo_bytes(&url).unwrap();
    assert_eq!(kind, "jpeg");
    let img = image::load_from_memory(&bytes).unwrap();
    assert_eq!((img.width(), img.height()), (256, 256));
    // Kept in the vault.
    let stored = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.contacts().unwrap()
    });
    assert_eq!(
        stored.iter().find(|c| c.id == emma).unwrap().photo,
        Some(url)
    );

    act(cx, h, |w, cx| w.click("contact-photo", cx));
    act(cx, h, |w, cx| w.click("cm-photo-remove", cx));
    assert_eq!(photo(cx), None);
}

/// Scenario (mockups 36b, 36d, D-80): Settings › Account, GitHub: the GitHub place opens to sign
/// in once chosen (Microsoft and Google: tests/cloud.rs). A new computer: "Sign in" › GitHub opens the
/// restore with the GitHub place.
#[gpui_kit::test]
fn account_sign_in(cx: &mut TestAppContext) {
    let (addr, file) = fake_github();
    let hosts = cleis_app::github_login::Hosts {
        web: addr.clone(),
        api: format!("{addr}/api/v3"),
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| a.github_hosts = hosts.clone());
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    // Choosing an account does not sign in yet; "Sign in" goes to the one chosen (D-104).
    act(cx, h, |w, cx| w.click("acc-microsoft", cx));
    app.read_with(cx, |a, _| assert!(a.github.is_none() && a.cloud.is_none()));
    act(cx, h, |w, cx| w.click("acc-github", cx));
    app.read_with(cx, |a, _| assert!(a.github.is_none()));
    // GitHub (37n): the code to type on github.com.
    act(cx, h, |w, cx| w.click("acc-signin", cx));
    app.read_with(cx, |a, _| assert!(a.github.is_some()));
    act(cx, h, |w, cx| w.click("gh-cancel", cx));
    app.read_with(cx, |a, _| assert!(a.github.is_none()));

    // A new computer (36d): Sign in › GitHub, then the vault already on the account comes.
    let (h2, app2) = open(cx, &dir.path().join("new/vault.cleis"));
    app2.update(cx, |a, _| a.github_hosts = hosts.clone());
    cx.run_until_parked();
    *file.lock().unwrap() = Some(("sha0".into(), std::fs::read(&path).unwrap()));
    act(cx, h2, |w, cx| w.click("signin-github", cx));
    for _ in 0..20 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        if app2.read_with(cx, |a, _| a.github.is_none()) {
            break;
        }
    }
    for _ in 0..20 {
        cx.run_until_parked();
        let found = app2.read_with(cx, |a, _| match &a.phase {
            Phase::Welcome(w) => w.restore.as_ref().is_some_and(|r| !r.found.is_empty()),
            _ => false,
        });
        if found {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app2.read_with(cx, |a, _| {
        let Phase::Welcome(w) = &a.phase else {
            panic!()
        };
        let r = w.restore.as_ref().expect("restore");
        assert_eq!(r.provider, Some(cleis_app::sync::Provider::GitHub));
        assert_eq!(r.found.len(), 1, "the vault of the account, ready to open");
    });
}

/// Scrolls the settings page to its bottom (the sections below the window), over `over`.
/// A settings page moved down by `by` pixels, the pointer over `over`.
fn settings_down(cx: &mut TestAppContext, h: WindowHandle<Root>, over: &'static str, by: f32) {
    act(cx, h, |w, cx| {
        w.scroll(
            over,
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-by))),
            cx,
        )
    });
}

fn settings_bottom(cx: &mut TestAppContext, h: WindowHandle<Root>, over: &'static str) {
    act(cx, h, |w, cx| {
        w.scroll(
            over,
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-4000.))),
            cx,
        )
    });
}

/// Feedback on 0.2.2 (27/11/2026): shortcuts per vault in the single Vault tab (37i, 37j), Start
/// in a vault tab (37k), the password box's menu (37o).
#[gpui_kit::test]
fn split_shortcuts_start_in_and_password_menu(cx: &mut TestAppContext) {
    use cleis_app::app::{Filter, Scope};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    cx.run_until_parked();
    let studio = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.org_tabs()[0].0.clone()
    });
    // One Vault tab: one set at the top until "Same for every vault" is switched off.
    assert!(window_has(cx, h, "f-all"));
    assert!(!window_has(cx, h, "fv-personal-1"));
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    settings_bottom(cx, h, "settings-body");
    reveal(cx, h, "shortcuts-same");
    act(cx, h, |w, cx| w.click("shortcuts-same", cx));
    // Per vault: All items is the vault's own name, so only two tags each.
    assert!(window_has(cx, h, "sc-personal-1"));
    assert!(!window_has(cx, h, "sc-personal-0"));
    act(cx, h, |w, cx| w.click(format!("sc-{studio}-2"), cx));
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    assert!(!window_has(cx, h, "f-all"));
    assert!(window_has(cx, h, "fv-personal-1"));
    assert!(!window_has(cx, h, "fv-personal-2"));
    assert!(window_has(cx, h, format!("fv-{studio}-2").as_str()));
    // A vault's Favorites list only that vault's favorites.
    act(cx, h, |w, cx| w.click("fv-personal-1", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.filter, Filter::FavoritesOf(0));
        assert!(
            s.visible
                .iter()
                .all(|i| s.entries[*i].favorite && s.in_vault(0, s.entries[*i].space))
        );
    });

    // Start in: with vault tabs, the organization's tab is offered and used at the next unlock.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    // The tabs' rows (Library since 30/11/2026) put the switch lower: down to it.
    settings_down(cx, h, "settings-body", -4000.);
    settings_down(cx, h, "settings-body", 300.);
    reveal(cx, h, "vault-tabs");
    act(cx, h, |w, cx| w.click("vault-tabs", cx));
    // Startup is on the General page (D-176).
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Startup", cx));
    reveal(cx, h, "start");
    act(cx, h, |w, cx| w.click("start", cx));
    assert!(window_has(cx, h, format!("start-vault:{studio}").as_str()));
    act(cx, h, |w, cx| w.click("start-vault:personal", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.start_in, "vault:personal");
    });
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        // The demo organization lives in memory only: without an organization there is one vault
        // and no tab of its own (27/11/2026), whatever the setting.
        assert!(s.prefs.vault_tabs && !s.vault_tabs());
        assert_eq!(s.scope, Scope::All);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    cx.run_until_parked();

    // The password box's own menu: Generate keeps the old one in History.
    act(cx, h, |w, cx| w.click("tab-vault-personal", cx));
    let (id, before) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s
            .visible
            .iter()
            .map(|i| &s.entries[*i])
            .find(|e| !e.password.is_empty())
            .unwrap();
        (e.id, e.password.clone())
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.selected = Some(id);
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.right_click("password-box", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(matches!(
            s.ctx.as_ref().map(|m| m.target),
            Some(cleis_app::screens::ctx::CtxTarget::PasswordField(x)) if x == id
        ));
    });
    // D-184: through the card (see it, change it on the site, Apply).
    act(cx, h, |w, cx| w.click("cx-pw-gen", cx));
    assert!(window_has(cx, h, "health-change"));
    act(cx, h, |w, cx| w.click("health-change-apply", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.entries.iter().find(|e| e.id == id).unwrap();
        assert_ne!(e.password, before);
        assert!(e.password_history.iter().any(|h| h.password == before));
        assert!(s.ctx.is_none());
    });
}

/// Mockups 37l, 37m: all backups deleted; then the account, with a wrong then the right master
/// password: back to the first launch, nothing left beside the vault.
#[gpui_kit::test]
fn delete_backups_and_account(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let backups = dir.path().join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    std::fs::write(backups.join("demo-2026-11-27-101010.cleis"), b"x").unwrap();
    std::fs::write(dir.path().join("demo.cleis.sync.json"), b"{}").unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    settings_bottom(cx, h, "kit");
    act(cx, h, |w, cx| w.click("erase-backups", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 0);
    assert!(path.exists());

    // The account is deleted from Settings › Account (D-176), its last card.
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("sub-Delete", cx));
    reveal(cx, h, "erase-account");
    act(cx, h, |w, cx| w.click("erase-account", cx));
    act(cx, h, |w, cx| {
        w.input("not it", cx);
        w.click("erase-ok", cx);
    });
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.erase.as_ref().expect("still asked");
        assert!(e.error.is_some() && !e.busy);
    });
    assert!(path.exists());
    act(cx, h, |w, cx| {
        w.click("erase-password", cx);
        w.press("ctrl-a", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("erase-ok", cx);
    });
    cx.run_until_parked();
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Welcome(_))));
    assert!(!path.exists());
    assert!(!dir.path().join("demo.cleis.sync.json").exists());
    assert!(!backups.exists());
}

/// Mockup 37n: Settings › Account › Sign in: the code, then the account's repository becomes the
/// sync place with the token GitHub gave (nothing typed but the code, on GitHub).
#[gpui_kit::test]
fn sign_in_with_github(cx: &mut TestAppContext) {
    let (addr, file) = fake_github();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| {
        a.github_hosts = cleis_app::github_login::Hosts {
            web: addr.clone(),
            api: format!("{addr}/api/v3"),
        };
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("acc-github", cx));
    act(cx, h, |w, cx| w.click("acc-signin", cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let g = a.github.as_ref().expect("dialog");
        assert_eq!(g.code.as_ref().unwrap().user_code, "WDJB-MJHT");
    });
    // GitHub's interval passes: the code was typed there.
    for _ in 0..20 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        if app.read_with(cx, |a, _| a.github.is_none()) {
            break;
        }
    }
    app.read_with(cx, |a, _| {
        assert!(
            a.github.is_none(),
            "{:?}",
            a.github.as_ref().and_then(|g| g.error.clone())
        );
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.sync.provider, cleis_app::sync::Provider::GitHub);
        assert!(matches!(
            &s.sync.remote,
            Some(cleis_app::remote::RemotePlace::GitHub { repo, path, .. })
                if repo == "lea-example/cleis-vault" && path == "vault.cleis"
        ));
    });
    for _ in 0..20 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        if file.lock().unwrap().is_some() {
            break;
        }
    }
    assert!(file.lock().unwrap().is_some(), "the vault was sent");
}

/// Mockups 37e-37g: a PIN for the personal vault, typed twice in its boxes; at the next unlock,
/// a wrong PIN is counted, the right one opens; the master password stays the other way in.
#[gpui_kit::test]
fn pin_for_my_vault(cx: &mut TestAppContext) {
    use cleis_app::opening::Mode;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("opening-Pin", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            s.pin_setup.is_some(),
            "dialog state; opening {:?}",
            s.opening
        );
    });
    assert!(window_has(cx, h, "pin-dialog"));
    // Two different PINs: refused, the second boxes emptied.
    act(cx, h, |w, cx| {
        w.input("123456", cx);
        w.input("654321", cx);
    });
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let d = s.pin_setup.as_ref().unwrap();
        assert!(d.error.is_some() && d.confirm.value.is_empty());
    });
    act(cx, h, |w, cx| w.input("123456", cx));
    for _ in 0..50 {
        cx.run_until_parked();
        if app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.pin_setup.is_none()),
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.pin_setup.is_none());
        assert_eq!(s.opening, Mode::Pin);
    });
    assert_eq!(cleis_app::opening::mode(&path), Mode::Pin);
    assert!(window_has(cx, h, "pin-len-4") && window_has(cx, h, "pin-tries"));

    // Locked: the boxes have the keyboard.
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    assert!(window_has(cx, h, "unlock-pin"));
    act(cx, h, |w, cx| w.input("000000", cx));
    for _ in 0..50 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(&a.phase, Phase::Unlock(u) if !u.busy)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app.read_with(cx, |a, _| {
        let Phase::Unlock(u) = &a.phase else { panic!() };
        assert!(u.error.as_ref().unwrap().contains('4'), "{:?}", u.error);
    });
    act(cx, h, |w, cx| {
        w.click("unlock-pin", cx);
        w.input("123456", cx);
    });
    for _ in 0..50 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));
    assert_eq!(cleis_app::opening::pin_info(&path).unwrap().tries_left, 5);

    // The master password is still the other way in.
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    act(cx, h, |w, cx| w.click("pin-other", cx));
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    for _ in 0..50 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));
}

/// Mockup 38: a shortcut inside Cleis changed by pressing the new keys, used at once, marked when
/// it clashes, put back; Backspace leaves one without keys.
#[gpui_kit::test]
fn keyboard_shortcuts(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let count = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.entries.len(),
            _ => 0,
        })
    };
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Shortcuts", cx));
    // Duplicate on Ctrl+Shift+D.
    act(cx, h, |w, cx| w.click("duplicate-keys", cx));
    act(cx, h, |w, cx| w.press("ctrl-shift-d", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.app_key("duplicate"), "Ctrl+Shift+D");
        assert!(s.recording.is_none());
    });
    assert!(window_has(cx, h, "duplicate-reset"));
    // Lock on Ctrl+D... taken by nothing now: no clash. Then Copy password on Ctrl+L: clash.
    act(cx, h, |w, cx| w.click("copy_pass-keys", cx));
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    assert!(window_has(cx, h, "lock-clash") && window_has(cx, h, "copy_pass-clash"));
    act(cx, h, |w, cx| w.click("copy_pass-reset", cx));
    assert!(!window_has(cx, h, "lock-clash"));
    // Backspace: no keys.
    act(cx, h, |w, cx| w.click("copy_totp-keys", cx));
    act(cx, h, |w, cx| w.press("backspace", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.app_key("copy_totp"), "");
    });
    // The new keys work in the vault; the old ones no longer.
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    let first = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries[s.visible[0]].id,
        _ => panic!(),
    });
    act(cx, h, |w, cx| w.click(format!("row-{first}"), cx));
    let n = count(cx);
    act(cx, h, |w, cx| w.press("ctrl-d", cx));
    assert_eq!(count(cx), n);
    act(cx, h, |w, cx| w.press("ctrl-shift-d", cx));
    assert_eq!(count(cx), n + 1);
}

/// Scenario (mockup 37r): a new computer, Restore › GitHub, but the account has no vault yet.
/// The dialog names the account and offers to make the vault here: once made (its recovery
/// key put away), the private repository is made on the account and the vault sent to it.
#[gpui_kit::test]
fn github_without_vault_creates_one(cx: &mut TestAppContext) {
    use std::sync::atomic::Ordering;
    let (addr, file, has_repo, _) = fake_github_account(false);
    let hosts = cleis_app::github_login::Hosts {
        web: addr.clone(),
        api: format!("{addr}/api/v3"),
    };
    let dir = tempfile::tempdir().unwrap();
    let (h, app) = open(cx, &dir.path().join("new/vault.cleis"));
    app.update(cx, |a, _| a.github_hosts = hosts.clone());
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("signin-github", cx));
    // While the code waits, "Sign in" is the option shown chosen (mockup 40a).
    assert!(window_has(cx, h, "github-dialog"));
    let mut seen = false;
    for _ in 0..30 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        if app.read_with(cx, |a, _| a.github_after.is_some()) {
            seen = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // Mockup 40b: no dialog, the card goes on to the creation with the account kept.
    assert!(seen, "signed in, no vault on the account");
    app.read_with(cx, |a, _| {
        assert!(a.github.is_none());
        let Phase::Welcome(w) = &a.phase else {
            panic!()
        };
        assert!(w.restore.is_none());
        assert_eq!(w.choice, Some(cleis_app::screens::welcome::Start::Account));
    });
    assert!(window_has(cx, h, "signed-as") && window_has(cx, h, "create"));
    // Restoring does not make a repository on its own.
    assert!(!has_repo.load(Ordering::SeqCst));
    act(cx, h, |w, cx| {
        w.click("new-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("confirm-password", cx);
        w.input("correct horse battery staple", cx);
        w.click("create", cx);
    });
    for _ in 0..100 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // Nothing sent before the recovery key is put away.
    assert!(!has_repo.load(Ordering::SeqCst));
    act(cx, h, |w, cx| w.click("recovery-key-done", cx));
    for _ in 0..100 {
        cx.run_until_parked();
        if file.lock().unwrap().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        has_repo.load(Ordering::SeqCst),
        "the private repository was made"
    );
    assert!(file.lock().unwrap().is_some(), "the vault was sent");
    app.read_with(cx, |a, _| {
        assert!(a.github.is_none() && a.github_after.is_none());
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.sync.provider, cleis_app::sync::Provider::GitHub);
        assert!(s.sync.remote.is_some());
    });
}

/// Scenario (mockups 41a, 41b, D-101): signed in with the GitHub App, Cleis may not make the
/// repository: "Create on GitHub", then "Install on GitHub"; once the person did both on GitHub,
/// Cleis sees the repository by itself and syncs. Its token ends after hours: renewed with the
/// refresh token, no client secret, and kept for the next times.
#[gpui_kit::test]
fn github_app_setup_then_token_renewed(cx: &mut TestAppContext) {
    use std::sync::atomic::Ordering;
    let gh = GhApp::default();
    gh.refuse_create.store(true, Ordering::SeqCst);
    gh.expiring.store(true, Ordering::SeqCst);
    let (addr, file, has_repo, _, gh) = fake_github_app(false, gh);
    let hosts = cleis_app::github_login::Hosts {
        web: addr.clone(),
        api: format!("{addr}/api/v3"),
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| a.github_hosts = hosts.clone());
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("acc-github", cx));
    act(cx, h, |w, cx| w.click("acc-signin", cx));
    let setup = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            a.github.as_ref().and_then(|g| g.setup.as_ref()).is_some()
        })
    };
    for _ in 0..30 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        if setup(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        setup(cx),
        "GitHub refused to make the repository: the steps show"
    );
    // 41a: to make on GitHub first; the install step waits for it.
    assert!(window_has(cx, h, "gh-create") && !window_has(cx, h, "gh-install"));
    act(cx, h, |w, cx| w.click("gh-create", cx));
    assert!(window_has(cx, h, "gh-step-install") && !window_has(cx, h, "gh-create"));
    assert!(!window_has(cx, h, "gh-waiting"));
    act(cx, h, |w, cx| w.click("gh-install", cx));
    assert!(window_has(cx, h, "gh-waiting"));
    // Nothing yet on GitHub: still waiting.
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(6));
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    assert!(setup(cx));
    // The person makes the repository and installs Cleis on it: Cleis goes on by itself.
    has_repo.store(true, Ordering::SeqCst);
    gh.installed.store(true, Ordering::SeqCst);
    for _ in 0..60 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        if file.lock().unwrap().is_some() && gh.refreshes.load(Ordering::SeqCst) > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert!(file.lock().unwrap().is_some(), "the vault was sent");
    assert!(
        gh.refreshes.load(Ordering::SeqCst) >= 1,
        "the token ending, it was renewed"
    );
    app.read_with(cx, |a, _| {
        assert!(a.github.is_none());
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.sync.remote.is_some());
        let sec = s.sync.secret(&s.vault);
        assert_eq!(sec.refresh, "ghr_next", "the next refresh token kept");
        assert!(sec.expires > cleis_core::now() + 3600);
    });
}

/// Scenario (mockups 46a–46d, D-101): no account signed in, the picture at the top right still
/// opens its menu: "Edit profile" sets the name and e-mail kept in Cleis, "Sign in to sync…"
/// leads to Account. With the Website column shown, the selected row opens its site.
#[gpui_kit::test]
fn profile_menu_and_site_link(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // 46a: the menu, signed in to nothing.
    act(cx, h, |w, cx| w.click("acc-avatar", cx));
    assert!(window_has(cx, h, "account-menu"));
    assert!(window_has(cx, h, "acc-menu-signin") && !window_has(cx, h, "acc-menu-signout"));
    act(cx, h, |w, cx| w.click("acc-menu-signin", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.settings_page, "Account");
        assert!(!s.account_menu);
    });
    // 46c: the profile edited from the picture; Cancel keeps nothing.
    act(cx, h, |w, cx| w.click("acc-avatar", cx));
    act(cx, h, |w, cx| w.click("acc-menu-profile", cx));
    assert!(window_has(cx, h, "profile-card"));
    act(cx, h, |w, cx| w.click("profile-me-cancel", cx));
    assert!(!window_has(cx, h, "profile-card"));
    act(cx, h, |w, cx| w.click("acc-avatar", cx));
    act(cx, h, |w, cx| w.click("acc-menu-profile", cx));
    act(cx, h, |w, cx| {
        w.click("profile-me-name", cx);
        w.press("ctrl-a", cx);
        w.input("Camille Example", cx);
        w.click("profile-me-email", cx);
        w.press("ctrl-a", cx);
        w.input("not-an-address", cx);
        w.click("profile-me-save", cx);
    });
    // A wrong address is said, the card stays.
    assert!(window_has(cx, h, "profile-card"));
    act(cx, h, |w, cx| {
        w.click("profile-me-email", cx);
        w.press("ctrl-a", cx);
        w.input("camille@example-studio.com", cx);
        w.click("profile-me-save", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.profile_edit.is_none());
        assert_eq!(s.prefs.profile.name, "Camille Example");
        assert_eq!(s.prefs.profile.email, "camille@example-studio.com");
        assert_eq!(cleis_app::screens::profile::effective(s).initials(), "CE");
    });
    // No e-mail: saved all the same (optional, 27/11/2026).
    act(cx, h, |w, cx| w.click("acc-avatar", cx));
    act(cx, h, |w, cx| w.click("acc-menu-profile", cx));
    act(cx, h, |w, cx| {
        w.click("profile-me-email", cx);
        w.press("ctrl-a", cx);
        w.press("backspace", cx);
        w.click("profile-me-save", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.profile_edit.is_none(), "saved without an e-mail");
        assert_eq!(s.prefs.profile.email, "");
    });

    // 46d: the Website column; the selected row's button opens its address.
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    let (id, url) = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        for c in s.columns.iter_mut() {
            // Few columns: the button within the window.
            c.visible = matches!(c.id.0.as_str(), "name" | "website");
        }
        let e = s
            .visible
            .iter()
            .map(|i| &s.entries[*i])
            .find(|e| !e.urls.is_empty())
            .unwrap();
        (e.id, e.urls[0].clone())
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click(format!("row-{id}"), cx));
    act(cx, h, |w, cx| w.click(format!("ow-{id}"), cx));
    app.read_with(cx, |a, _| {
        let want = if url.contains("://") {
            url.clone()
        } else {
            format!("https://{url}")
        };
        assert_eq!(a.opened, vec![want]);
        // The click opened the site, not the row's panel again.
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.selected, Some(id));
    });
}

/// Scenario (27/11/2026): the mouse's side buttons and Alt+← / Alt+→ go back and forward
/// through the views: tabs, settings pages, the item open in the panel.
#[gpui_kit::test]
fn back_and_forward_through_views(cx: &mut TestAppContext) {
    use cleis_app::app::Tab;
    use gpui_kit::test::ClickOptions;
    use gpui_kit::{MouseButton, NavigationDirection};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let view = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (s.tab, s.settings_page, s.selected),
            _ => panic!(),
        })
    };
    let figma = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries.iter().find(|e| e.name == "Figma").unwrap().id,
        _ => panic!(),
    });
    let start = view(cx);
    // On its name (the middle of the row holds copy buttons).
    act(cx, h, |w, cx| {
        w.click_at(
            format!("row-{figma}"),
            gpui_kit::point(gpui_kit::px(40.), gpui_kit::px(12.)),
            cx,
        )
    });
    assert_eq!(view(cx).2, Some(figma));
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Autofill", cx));
    assert_eq!(view(cx).1, "Autofill");
    // Thumb button "back": the settings page before, then the vault with Figma open.
    let back = ClickOptions::new().with_button(MouseButton::Navigate(NavigationDirection::Back));
    act(cx, h, |w, cx| {
        w.click_with_options("set-Autofill", back, cx)
    });
    let v = view(cx);
    assert_eq!((v.0, v.1), (Tab::Settings, start.1));
    act(cx, h, |w, cx| w.press("alt-left", cx));
    assert_eq!(view(cx), (Tab::Vault, start.1, Some(figma)));
    act(cx, h, |w, cx| w.press("alt-left", cx));
    assert_eq!(view(cx), start);
    // Forward again, by the other thumb button and Alt+→.
    let fwd = ClickOptions::new().with_button(MouseButton::Navigate(NavigationDirection::Forward));
    act(cx, h, |w, cx| w.click_with_options("tab-Vault", fwd, cx));
    assert_eq!(view(cx).2, Some(figma));
    act(cx, h, |w, cx| w.press("alt-right", cx));
    act(cx, h, |w, cx| w.press("alt-right", cx));
    assert_eq!(view(cx).1, "Autofill");
    // Nothing ahead: Alt+→ changes nothing.
    act(cx, h, |w, cx| w.press("alt-right", cx));
    assert_eq!(view(cx).1, "Autofill");
}

/// Scenario (mockups 39a, 39b, 27/11/2026): Settings › Account holds what Security and Profile
/// were, Delete account at the bottom, Revoke access only when signed in; no "own tab" choice
/// without an organization; Sync & backups does not offer the place already connected.
#[gpui_kit::test]
fn account_page_holds_security(cx: &mut TestAppContext) {
    let (addr, _file) = fake_github();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| {
        a.github_hosts = cleis_app::github_login::Hosts {
            web: addr.clone(),
            api: format!("{addr}/api/v3"),
        }
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    assert!(!window_has(cx, h, "set-Security") && !window_has(cx, h, "set-Profile"));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    assert!(window_has(cx, h, "opening-Pin") && window_has(cx, h, "open-code"));
    assert!(
        !window_has(cx, h, "acc-revoke"),
        "nothing to revoke while local"
    );
    reveal(cx, h, "erase-account");
    assert!(window_has(cx, h, "erase-account"));
    // One vault: no tab of its own to offer.
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    assert!(!window_has(cx, h, "vault-tabs"));
    // Signed in to GitHub: Revoke access appears; Sync & backups no longer offers GitHub.
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("acc-github", cx));
    act(cx, h, |w, cx| w.click("acc-signin", cx));
    for _ in 0..30 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(6));
        cx.run_until_parked();
        if app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.sync.remote.is_some()),
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(window_has(cx, h, "acc-revoke"));
    // Mockup 40d: the account's picture at the top right, its menu.
    act(cx, h, |w, cx| w.click("acc-avatar", cx));
    assert!(window_has(cx, h, "account-menu"));
    act(cx, h, |w, cx| w.click("acc-menu-account", cx));
    assert!(!window_has(cx, h, "account-menu"));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.sync.place.is_some(), "connected");
    });
    // Mockup 49f: one line to add another place (a copy of this one).
    assert!(window_has(cx, h, "place-add") && window_has(cx, h, "sync-place"));
    // Revoke: GitHub forgotten here (then GitHub's page is opened).
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("acc-revoke", cx));
    act(cx, h, |w, cx| w.press("tab", cx));
    app.update(cx, |a, cx| a.revoke_github(cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.sync.remote.is_none() && s.sync.place.is_none());
    });
}

/// Scenario (D-96, 27/11/2026): a vault made without a password while signed in to GitHub keeps
/// its key in the account and asks for no recovery key; a new computer signs in and opens it with
/// nothing to type. Once a password is set, the key leaves the account.
#[gpui_kit::test]
fn no_password_opens_on_a_new_computer(cx: &mut TestAppContext) {
    let (addr, file, _repo, key) = fake_github_account(false);
    let hosts = cleis_app::github_login::Hosts {
        web: addr.clone(),
        api: format!("{addr}/api/v3"),
    };
    let dir = tempfile::tempdir().unwrap();
    let wait = |cx: &mut TestAppContext, done: &dyn Fn(&mut TestAppContext) -> bool| {
        for _ in 0..60 {
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(6));
            cx.run_until_parked();
            if done(cx) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    };
    // First computer: GitHub, no vault on the account, "Nothing" to open it.
    let (h, app) = open(cx, &dir.path().join("a/vault.cleis"));
    app.update(cx, |a, _| a.github_hosts = hosts.clone());
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("signin-github", cx));
    wait(cx, &|cx| app.read_with(cx, |a, _| a.github_after.is_some()));
    act(cx, h, |w, cx| w.click("first-opening-Nothing", cx));
    act(cx, h, |w, cx| w.click("create", cx));
    wait(cx, &|_| {
        key.lock().unwrap().is_some() && file.lock().unwrap().is_some()
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.security.dialog.is_none(), "no recovery key forced");
        assert!(s.vault.recovery_saved().unwrap().is_none());
        assert!(s.sync.key_sent);
    });
    assert!(file.lock().unwrap().is_some(), "the vault was sent");
    assert!(
        key.lock().unwrap().is_some(),
        "its key is kept in the account"
    );

    // A new computer: Sign in › GitHub, the vault opens with nothing to type.
    let (h2, app2) = open(cx, &dir.path().join("b/vault.cleis"));
    app2.update(cx, |a, _| a.github_hosts = hosts.clone());
    cx.run_until_parked();
    act(cx, h2, |w, cx| w.click("signin-github", cx));
    wait(cx, &|cx| {
        app2.read_with(cx, |a, _| {
            matches!(&a.phase, Phase::Welcome(w) if w.restore.as_ref().is_some_and(|r| r.account_key.is_some()))
        })
    });
    assert!(!window_has(cx, h2, "restore-password"), "nothing to type");
    act(cx, h2, |w, cx| w.click("restore-go", cx));
    wait(cx, &|cx| {
        app2.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_)))
    });
    app2.read_with(cx, |a, _| assert!(matches!(a.phase, Phase::Main(_))));
}

/// 27/11/2026: a box is saved when it is left (or Enter, or the editing ends), never at each key;
/// a reload brought by a sync keeps the box being typed in, and its keyboard.
#[gpui_kit::test]
fn edits_saved_when_left(cx: &mut TestAppContext) {
    use cleis_core::edit::Field;
    use gpui_kit::Focusable as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("new-item", cx));
    act(cx, h, |w, cx| {
        w.input("Example Bank", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| {
        w.click("edit-username", cx);
        w.input("ines", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    let saved = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .vault
                .entries()
                .unwrap()
                .into_iter()
                .find(|e| e.name == "Example Bank")
                .map(|e| (e.username.clone(), e.urls.join(" "))),
            _ => None,
        })
        .unwrap()
    };
    assert_eq!(saved(cx).0, "", "not saved while typing");
    // A sync's reload: the box stays, with the keyboard.
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            cleis_app::sync::reload(s).unwrap();
        }
    });
    cx.run_until_parked();
    let focused = cx
        .update_window(h.into(), |_, w, cx| {
            app.update(cx, |a, cx| {
                let Phase::Main(s) = &a.phase else { panic!() };
                s.editor.as_ref().is_some_and(|ed| {
                    ed.inputs[&Field::Username]
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(w)
                })
            })
        })
        .unwrap();
    assert!(focused, "the box kept the keyboard");
    // Left for another box: saved.
    // A box hears it lost the keyboard only in an active window (as on a desktop).
    act(cx, h, |w, _| w.activate_window());
    act(cx, h, |w, cx| w.click("edit-website", cx));
    assert_eq!(saved(cx).0, "ines");
    // Typed, then another item chosen: saved too.
    act(cx, h, |w, cx| w.input("example-bank.com", cx));
    let other = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries.iter().find(|e| e.name == "Figma").unwrap().id,
        _ => panic!(),
    });
    act(cx, h, |w, cx| {
        w.click_at(
            format!("row-{other}"),
            gpui_kit::point(gpui_kit::px(30.), gpui_kit::px(10.)),
            cx,
        )
    });
    assert!(saved(cx).1.contains("example-bank.com"));
}

/// 27/11/2026 (mockups 44, 45): what is made goes where the list is. In the organization's section
/// (or one of its folders) New password lands in it, its logo stands at the top right; Contacts
/// has its sections too, Uncategorized among the shortcuts, and the shortcuts' grid hides them.
#[gpui_kit::test]
fn organization_view_targets(cx: &mut TestAppContext) {
    use cleis_app::screens::contacts::ContactFilter;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    cx.run_until_parked();
    let key = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.org.as_ref().unwrap().m.key(),
        _ => panic!(),
    });
    let in_view = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => cleis_app::screens::org::org_in_view(s).is_some(),
            _ => false,
        })
    };
    assert!(!in_view(cx), "the profile at first");
    // The organization's section: New password goes to one of its spaces.
    act(cx, h, |w, cx| w.click(format!("org-{key}"), cx));
    assert!(in_view(cx));
    act(cx, h, |w, cx| w.click("new-item", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.selected_entry().expect("made and selected");
        let o = s
            .org_of(e.space)
            .expect("in the organization, not My vault");
        assert_eq!(o.m.key(), key);
    });
    // One of its folders: still its logo.
    let design = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.spaces.iter().find(|x| x.name == "Design").unwrap().id,
        _ => panic!(),
    });
    act(cx, h, |w, cx| w.click(format!("sp-{design}"), cx));
    assert!(in_view(cx));
    // My vault: the profile again, and New password stays personal.
    let home = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.vault.home_space(),
        _ => panic!(),
    });
    act(cx, h, |w, cx| w.click(format!("sp-{home}"), cx));
    assert!(!in_view(cx));
    act(cx, h, |w, cx| w.click("new-item", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.selected_entry().unwrap().space, home);
    });

    // Contacts: the organization's section lists only its contacts, its logo at the top right.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    act(cx, h, |w, cx| w.click(format!("cf-org-{key}"), cx));
    assert!(in_view(cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.contacts_ui.filter, ContactFilter::Org(key.clone()));
    });
    // Its import goes into the organization, not My contacts (09/12/2026).
    act(cx, h, |w, cx| w.click("cf-import", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let sp = cleis_app::screens::contact_import::chosen_folder(s).unwrap();
        assert_eq!(s.org_of(sp).map(|o| o.m.key()), Some(key.clone()));
    });
    act(cx, h, |w, cx| w.click(format!("cf-org-{key}"), cx));
    // My contacts: a new contact is personal.
    act(cx, h, |w, cx| w.click("cf-mine", cx));
    assert!(!in_view(cx));
    act(cx, h, |w, cx| w.click("new-contact", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .contacts
            .iter()
            .find(|c| Some(c.id) == s.selected_contact)
            .unwrap();
        assert!(s.org_of(c.space).is_none());
    });
    // Uncategorized, among the shortcuts: the new contact is in it (no folder of its own).
    act(cx, h, |w, cx| w.click("cf-unfiled", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.contacts_ui.filter, ContactFilter::Uncategorized);
    });
    // The grid of Preferences hides Birthdays soon.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    settings_bottom(cx, h, "settings-body");
    reveal(cx, h, "sc-contacts-2");
    act(cx, h, |w, cx| w.click("sc-contacts-2", cx));
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    assert!(!window_has(cx, h, "cf-bday"));
    assert!(window_has(cx, h, "cf-unfiled"));
}

/// 0.2.4: a click on the edge of a box (its padding, beside the text) lets the keys in, in the
/// vault's search, the contacts' search and an inspector box.
#[gpui_kit::test]
fn box_edge_takes_the_keys(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // Top-left corner of the box, in its padding: not on the text.
    let corner = gpui_kit::point(px(3.), px(3.));
    act(cx, h, |w, cx| {
        w.click_at("search", corner, cx);
        w.input("figm", cx);
    });
    app.read_with(cx, |a, cx| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.search.read(cx).value().to_string(), "figm");
        assert_eq!(s.visible.len(), 1);
    });
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    act(cx, h, |w, cx| {
        w.click_at("contact-search", corner, cx);
        w.input("camille", cx);
    });
    app.read_with(cx, |a, cx| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let st = s.contacts_ui.search.as_ref().unwrap();
        assert_eq!(st.read(cx).value().to_string(), "camille");
    });
}

/// 0.2.4, D-183: in a window too narrow for every column, the columns get narrower in
/// proportion to their width, never under their minimum (a price under its chip, 02/12/2026);
/// past that the table scrolls sideways, so the last ones stay within reach (vault and
/// contacts, with and without the panel).
#[gpui_kit::test]
fn columns_fit_a_narrow_window(cx: &mut TestAppContext) {
    use cleis_core::column::Table;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open_sized(cx, &path, 1000., 760.);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // Every column shown, in both tables.
    app.update(cx, |a, cx| {
        if let Some(s) = a.session() {
            for c in s.columns.iter_mut() {
                c.visible = true;
            }
            s.selected = None;
        }
        cx.notify();
    });
    cx.run_until_parked();
    let edges = |cx: &mut TestAppContext, table: Table| -> Vec<(String, f32, f32)> {
        let ids: Vec<String> = app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_core::column::visible_columns(&s.columns, table, None)
                .iter()
                .map(|c| c.id.0.clone())
                .collect()
        });
        cx.update_window(h.into(), |_, w, _| {
            ids.iter()
                .map(|id| {
                    let b = w
                        .find(gpui_kit::SharedString::from(format!("colgrip-{id}")))
                        .bounds();
                    (id.clone(), f32::from(b.left()), f32::from(b.right()))
                })
                .collect()
        })
        .unwrap()
    };
    let scrolls = |cx: &mut TestAppContext, key: &'static str| -> f32 {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            f32::from(s.scrolls.handle(key).max_offset().x)
        })
    };
    let check = |cols: &[(String, f32, f32)], right: f32, sideways: f32, what: &str| {
        assert!(cols.len() >= 8, "{what}: {cols:?}");
        // Still in their order, none narrower than its minimum (56 px at least, 3/4 of its
        // width).
        for pair in cols.windows(2) {
            assert!(pair[1].2 - pair[0].2 >= 41.5, "{what}: {pair:?}");
        }
        // Past the table's right edge: the table scrolls that far.
        let last = cols.last().unwrap().2;
        if last > right + 0.5 {
            assert!(
                sideways + right + 0.5 >= last,
                "{what}: {last} past {right} + {sideways}"
            );
        }
    };
    let x = scrolls(cx, "vault-x");
    check(&edges(cx, Table::Vault), 1000., x, "vault");
    // With the panel open, the table ends where the panel starts.
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries[s.visible[0]].id
    });
    app.update(cx, |a, cx| {
        if let Some(s) = a.session() {
            s.selected = Some(first);
        }
        cx.notify();
    });
    cx.run_until_parked();
    let panel = cx
        .update_window(h.into(), |_, w, _| {
            f32::from(w.find("edit-name").bounds().left())
        })
        .unwrap();
    let x = scrolls(cx, "vault-x");
    assert!(x > 0., "the table scrolls beside the panel");
    check(&edges(cx, Table::Vault), panel, x, "vault with the panel");
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let x = scrolls(cx, "contacts-x");
    check(&edges(cx, Table::Contacts), 1000., x, "contacts");
}

/// Mockups 48a, 48l (0.2.4): All items and a vault list their items folder by folder, a line
/// before each folder (the vault's name before it in All items); Favorites does not; the line
/// goes with Preferences › Lists › Folder lines.
#[gpui_kit::test]
fn folder_lines_in_the_lists(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let spaces_in_order = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let mut seen: Vec<cleis_core::SpaceId> = vec![];
            for i in &s.visible {
                let sp = s.entries[*i].space;
                if seen.last() != Some(&sp) {
                    assert!(!seen.contains(&sp), "a folder's items together");
                    seen.push(sp);
                }
            }
            seen
        })
    };
    let all = spaces_in_order(cx);
    let lines = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.folder_lines());
        cleis_app::screens::main::vault_rows(s)
            .iter()
            .filter(|r| matches!(r, cleis_app::screens::main::ListRow::Folder(..)))
            .count()
    });
    assert_eq!(lines, all.len());
    // The personal vault first.
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.is_org_space(all[0]));
    });
    let first = all[0];
    assert!(window_has(cx, h, &format!("fline-{first}")));
    // Favorites: no lines.
    act(cx, h, |w, cx| w.click("f-fav", cx));
    assert!(!window_has(cx, h, &format!("fline-{first}")));
    act(cx, h, |w, cx| w.click("f-all", cx));
    assert!(window_has(cx, h, &format!("fline-{first}")));
    // Turned off in Preferences: the list goes back to one sort.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("folder-lines", cx));
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    assert!(!window_has(cx, h, &format!("fline-{first}")));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.prefs.folder_lines && !s.folder_lines());
    });
    // Contacts: the same, by folder.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("folder-lines", cx));
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(cleis_app::screens::contacts::folder_lines(s));
        let list = cleis_app::screens::contacts::listed(s);
        let mut seen: Vec<cleis_core::SpaceId> = vec![];
        for c in list {
            if seen.last() != Some(&c.space) {
                assert!(!seen.contains(&c.space), "a folder's contacts together");
                seen.push(c.space);
            }
        }
    });
}

/// 0.2.4: the search box's clear button (mockup 48c), Esc in the box; the full star of a
/// favorite after its name; the price's period button (mockup 48h); the birthday's calendar
/// (mockup 48f); a folder's icon (mockup 48g).
#[gpui_kit::test]
fn search_star_period_birthday_icon(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let total = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.visible.len()
    });
    assert!(
        !window_has(cx, h, "search-clear"),
        "no × while the box is empty"
    );
    act(cx, h, |w, cx| {
        w.click("search", cx);
        w.input("figm", cx);
    });
    let shown = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.visible.len()
        })
    };
    assert_eq!(shown(cx), 1);
    act(cx, h, |w, cx| w.click("search-clear", cx));
    assert_eq!(shown(cx), total, "× empties the search");
    act(cx, h, |w, cx| {
        w.click("search", cx);
        w.input("figm", cx);
        w.press("escape", cx);
    });
    assert_eq!(shown(cx), total, "Esc too");

    // A favorite: the full star after its name.
    let fav = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries.iter().find(|e| e.favorite).unwrap().id
    });
    assert!(window_has(cx, h, &format!("rfav-{fav}")));

    // The period of a price: month and year in turn, the yearly cost follows.
    let (id, cents) = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = s
            .entries
            .iter()
            .find(|e| {
                e.price
                    .as_ref()
                    .is_some_and(|p| p.period == Some(cleis_core::money::Period::Month))
            })
            .unwrap();
        let r = (e.id, e.price.as_ref().unwrap().cents);
        s.selected = Some(r.0);
        cx.notify();
        r
    });
    cx.run_until_parked();
    let period = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let p = s
                .entries
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .price
                .clone()
                .unwrap();
            (p.period, p.yearly_cents(), p.cents)
        })
    };
    act(cx, h, |w, cx| w.click("price-period", cx));
    assert_eq!(
        period(cx),
        (Some(cleis_core::money::Period::Year), cents, cents)
    );
    act(cx, h, |w, cx| w.click("price-period", cx));
    assert_eq!(
        period(cx),
        (Some(cleis_core::money::Period::Month), cents * 12, cents)
    );

    // A folder's icon, from its menu; Default puts the folder back.
    let banking = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.spaces.iter().find(|x| x.name == "Banking").unwrap().id
    });
    act(cx, h, |w, cx| w.right_click(format!("sp-{banking}"), cx));
    act(cx, h, |w, cx| w.click("cx-icon", cx));
    act(cx, h, |w, cx| w.click("cx-icon-bank", cx));
    let icon = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.spaces
                .iter()
                .find(|x| x.id == banking)
                .unwrap()
                .icon
                .clone()
        })
    };
    assert_eq!(icon(cx).as_deref(), Some("bank"));
    // Kept in the vault: there after a reload.
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let kept = s.vault.spaces().unwrap();
        assert_eq!(
            kept.iter()
                .find(|x| x.id == banking)
                .unwrap()
                .icon
                .as_deref(),
            Some("bank")
        );
    });
    act(cx, h, |w, cx| w.right_click(format!("sp-{banking}"), cx));
    act(cx, h, |w, cx| w.click("cx-icon", cx));
    act(cx, h, |w, cx| w.click("cx-icon-default", cx));
    assert_eq!(icon(cx), None);

    // A contact's birthday from the calendar; then without its year.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let camille = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts.iter().find(|c| c.given == "Camille").unwrap().id
    });
    act(cx, h, |w, cx| contact_click(w, format!("c-{camille}"), cx));
    act(cx, h, |w, cx| w.click("cal-open-birthday", cx));
    let month = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.calendar.as_ref().expect("the calendar opens");
        (c.year, c.month)
    });
    act(cx, h, |w, cx| {
        w.click(format!("cal-{:04}-{:02}-14", month.0, month.1), cx)
    });
    let born = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.contacts
                .iter()
                .find(|c| c.id == camille)
                .unwrap()
                .birthday
        })
    };
    let b = born(cx).unwrap();
    assert_eq!(
        (b.year, u32::from(b.month), b.day),
        (Some(month.0), month.1, 14)
    );
    act(cx, h, |w, cx| w.click("cal-open-birthday", cx));
    act(cx, h, |w, cx| w.click("cal-no-year", cx));
    let b = born(cx).unwrap();
    assert_eq!((b.year, u32::from(b.month), b.day), (None, month.1, 14));
}

/// Mockup 48j: the wheel pressed in a long list leaves an anchor; the pointer below it scrolls
/// the list down; any click (or Esc) stops it.
#[gpui_kit::test]
fn middle_click_scrolls(cx: &mut TestAppContext) {
    use gpui_kit::test::ClickOptions;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open_sized(cx, &path, 1200., 360.);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let offset = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            f32::from(s.scrolls.list.0.borrow().base_handle.offset().y)
        })
    };
    assert_eq!(offset(cx), 0.);
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries[s.visible[0]].id
    });
    act(cx, h, |w, cx| {
        w.click_with_options(
            format!("row-{first}"),
            ClickOptions::new().with_button(gpui_kit::MouseButton::Middle),
            cx,
        )
    });
    app.read_with(cx, |a, _| assert!(a.autoscroll.is_some(), "the anchor"));
    // The pointer further down: the list scrolls down, frame after frame.
    app.update(cx, |a, _| {
        let at = a.autoscroll.as_ref().unwrap().origin;
        a.autoscroll_move(gpui_kit::point(at.x, at.y + gpui_kit::px(150.)));
    });
    for _ in 0..20 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
    }
    let down = offset(cx);
    assert!(down < -20., "scrolled down: {down}");
    // Esc stops it.
    act(cx, h, |w, cx| w.press("escape", cx));
    app.read_with(cx, |a, _| assert!(a.autoscroll.is_none()));
    for _ in 0..5 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
    }
    assert_eq!(offset(cx), down, "no more scrolling");
}

/// Scenario (mockups 49a, 49c, 49d, 49e, 49i, 28/11/2026): the filter shows favorites, then items
/// with recovery keys; one vault, so its folder lines name no vault; Preferences in three cards
/// with Start in › My vault (one Vault tab) used at the next unlock; the backups list shows the 5
/// latest, the others on demand, and one is deleted after a confirmation.
#[gpui_kit::test]
fn show_filters_preferences_and_backups(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    let unlock = |cx: &mut TestAppContext| {
        act(cx, h, |w, cx| {
            w.click("master-password", cx);
            w.input(cleis_app::demo::PASSWORD, cx);
            w.press("enter", cx);
        })
    };
    unlock(cx);
    act(cx, h, |w, cx| w.click("filter", cx));
    act(cx, h, |w, cx| w.click("vf-fav", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.visible.is_empty());
        assert!(s.visible.iter().all(|i| s.entries[*i].favorite));
        assert_eq!(s.vault_filter.count(), 1);
    });
    act(cx, h, |w, cx| w.click("vf-fav", cx));
    act(cx, h, |w, cx| w.click("vf-recovery", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let want = s.entries.iter().filter(|e| !e.recovery.is_empty()).count();
        assert!(want > 0);
        assert_eq!(s.visible.len(), want);
        // One vault only: the folder lines do not name it (mockup 49c).
        assert!(!s.mixes_vaults(s.visible.iter().map(|i| s.entries[*i].space)));
    });
    act(cx, h, |w, cx| w.click("vf-clear", cx));

    // Preferences: Appearance (with the folder lines, language, currency), Startup, Navigation.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    for id in ["folder-lines", "lang", "currency", "start"] {
        assert!(window_has(cx, h, id), "{id}");
    }
    // Lot 74 (D-249): the tabs and the sidebar's shortcuts back on General, under it; each card
    // of a page is a sub-section under its name, a click goes to it and outlines it.
    assert!(window_has(cx, h, "navigation-title"));
    assert!(window_has(cx, h, "sub-Appearance") && window_has(cx, h, "sub-Updates"));
    act(cx, h, |w, cx| w.click("sub-Startup", cx));
    assert_eq!(cleis_app::ui::subs::flashing().as_deref(), Some("Startup"));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    // Request of 15/12/2026, 11:21: a part's cards are one sub-section, its head's name.
    act(cx, h, |w, cx| w.click("sub-Navigation", cx));
    assert!(window_has(cx, h, "navigation-title") && window_has(cx, h, "sub-Shortcuts"));
    assert!(!window_has(cx, h, "sub-Sidebar shortcuts") && !window_has(cx, h, "sub-Tabs"));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    // 02/12/2026: the Notifications card grew a line; Startup is brought into view first.
    act(cx, h, |w, cx| w.click("sub-Startup", cx));
    reveal(cx, h, "start");
    act(cx, h, |w, cx| w.click("start", cx));
    assert!(window_has(cx, h, "start-vault:personal"));
    act(cx, h, |w, cx| w.click("start-vault:personal", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.start_in, "vault:personal");
    });

    // Backups: 7 dated copies; the 5 latest shown, "Show 2 more", one deleted.
    let bdir = cleis_app::sync::backups_dir(&path);
    std::fs::create_dir_all(&bdir).unwrap();
    for d in 1..=7 {
        std::fs::copy(&path, bdir.join(format!("vault-2026-11-0{d}-090000.cleis"))).unwrap();
    }
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    assert!(window_has(cx, h, "del-backup-4") && !window_has(cx, h, "del-backup-5"));
    act(cx, h, |w, cx| w.click("backups-more", cx));
    assert!(window_has(cx, h, "del-backup-6"));
    // The bin shows on the row's hover (mockup 50f).
    act(cx, h, |w, cx| w.hover("backup-row-0", cx));
    act(cx, h, |w, cx| w.click("del-backup-0", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    let left = cleis_app::sync::backups(&path);
    assert_eq!(left.len(), 6);
    assert!(
        !bdir.join("vault-2026-11-07-090000.cleis").exists(),
        "the latest one went"
    );

    // Next unlock: My vault's section.
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    unlock(cx);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.filter, cleis_app::app::Filter::Personal);
    });
}

/// Mockup 81a: an item's folder chosen from its inspector, and a folder made from a name typed
/// there, the item put in it.
#[gpui_kit::test]
fn item_folder_chosen_and_made_from_the_inspector(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (h, app) = unlocked_with(cx, &dir.path().join("demo.cleis"), "Dropbox");
    let space_of = |cx: &mut TestAppContext, name: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let e = s.entries.iter().find(|e| e.name == "Dropbox").unwrap();
            let sp = s.spaces.iter().find(|sp| sp.id == e.space).unwrap();
            assert_eq!(s.selected, Some(e.id), "the inspector stays open");
            sp.name == name
        })
    };
    let banking = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.spaces.iter().find(|sp| sp.name == "Banking").unwrap().id
    });
    act(cx, h, |w, cx| w.click("edit-folder", cx));
    assert!(window_has(cx, h, "folder-search"));
    act(cx, h, |w, cx| w.click(format!("folder-to-{banking}"), cx));
    assert!(space_of(cx, "Banking"));
    assert!(!window_has(cx, h, "folder-search"), "the list closed");
    // A name that is not there: made, the item in it.
    act(cx, h, |w, cx| w.click("edit-folder", cx));
    act(cx, h, |w, cx| w.input("Compta", cx));
    assert!(!window_has(cx, h, &format!("folder-to-{banking}")));
    act(cx, h, |w, cx| w.click("folder-make-0", cx));
    assert!(space_of(cx, "Compta"));
    // More (…) no longer moves: the folder line does.
    act(cx, h, |w, cx| w.click("more", cx));
    assert!(!window_has(cx, h, &format!("menu-move-{banking}")));
}

/// The demo unlocked, `name` selected (its inspector open).
fn unlocked_with(
    cx: &mut TestAppContext,
    path: &Path,
    name: &str,
) -> (WindowHandle<Root>, Entity<CleisApp>) {
    cleis_app::demo::create(path).unwrap();
    let (h, app) = open(cx, path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let name = name.to_owned();
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.selected = s.entries.iter().find(|e| e.name == name).map(|e| e.id);
        cx.notify();
    });
    cx.run_until_parked();
    (h, app)
}

fn sign_in_of(
    cx: &mut TestAppContext,
    app: &Entity<CleisApp>,
    name: &str,
) -> Option<cleis_core::SignIn> {
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries
            .iter()
            .find(|e| e.name == name)
            .unwrap()
            .sign_in
            .clone()
    })
}

/// Scenario (28/11/2026, D-113, mockup 50b): Dropbox signs in with Google, its chip in the
/// password's place and out of the health report; a label made (LinkedIn, green), recoloured,
/// renamed; another made with one's own colour on the wheel (Okta), deleted with the item going
/// back to Password; Password chosen again.
#[gpui_kit::test]
fn sign_in_labels(cx: &mut TestAppContext) {
    use cleis_core::SignIn;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    let (h, app) = unlocked_with(cx, &path, "Dropbox");
    let id = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.selected.unwrap()
    });
    let cell: &'static str = format!("sign-{id}").leak();
    assert!(window_has(cx, h, "password-box") && window_has(cx, h, "sign-in"));
    assert!(!window_has(cx, h, cell));
    let reused = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let (_, sum) = cleis_core::health::scan(
                &s.entries,
                &cleis_core::health::Policy::default(),
                cleis_core::now(),
            );
            sum.reused
        })
    };
    assert_eq!(reused(cx), 3, "Notion, Slack and Dropbox share a password");

    // Google, from the presets: the chip replaces the password, here and in the list.
    act(cx, h, |w, cx| w.click("sign-in", cx));
    assert!(window_has(cx, h, "sign-password") && window_has(cx, h, "sign-new"));
    act(cx, h, |w, cx| w.click("sign-l-0", cx));
    assert_eq!(
        sign_in_of(cx, &app, "Dropbox"),
        Some(SignIn::new("Google", "#e5683c"))
    );
    assert!(!window_has(cx, h, "sign-l-0"), "the menu closed");
    assert!(!window_has(cx, h, "password-box"));
    assert!(window_has(cx, h, cell));
    assert_eq!(reused(cx), 2, "Dropbox's password no longer counts");

    // A label made: LinkedIn, green.
    act(cx, h, |w, cx| w.click("sign-in", cx));
    act(cx, h, |w, cx| w.click("sign-new", cx));
    act(cx, h, |w, cx| w.input("LinkedIn", cx));
    act(cx, h, |w, cx| w.click("sign-new-sw-ok", cx));
    act(cx, h, |w, cx| w.click("sign-add", cx));
    assert_eq!(
        sign_in_of(cx, &app, "Dropbox"),
        Some(SignIn::new("LinkedIn", "ok"))
    );
    let own = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs
                .sign_in_labels
                .clone()
                .unwrap_or_default()
                .into_iter()
                .map(|l| (l.label, l.color))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(own(cx).len(), 6, "the presets, then LinkedIn");
    assert_eq!(own(cx)[5], ("LinkedIn".into(), "ok".into()));

    // Recoloured (red), then renamed: the item follows.
    act(cx, h, |w, cx| w.click("sign-in", cx));
    act(cx, h, |w, cx| w.hover("sign-l-5", cx));
    act(cx, h, |w, cx| w.click("sign-more-5", cx));
    act(cx, h, |w, cx| w.click("sign-sw-danger", cx));
    assert_eq!(
        sign_in_of(cx, &app, "Dropbox"),
        Some(SignIn::new("LinkedIn", "danger"))
    );
    act(cx, h, |w, cx| w.click("sign-rename-start", cx));
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("LinkedIn Sales", cx);
        w.press("enter", cx);
    });
    assert_eq!(
        sign_in_of(cx, &app, "Dropbox"),
        Some(SignIn::new("LinkedIn Sales", "danger"))
    );
    assert_eq!(own(cx)[5], ("LinkedIn Sales".into(), "danger".into()));

    // One's own colour on the wheel (typed in its field), kept by "Use", then added.
    act(cx, h, |w, cx| w.click("sign-new", cx));
    act(cx, h, |w, cx| w.input("Okta", cx));
    act(cx, h, |w, cx| w.click("sign-new-sw-own", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.wheel.as_ref().map(|w| w.target.clone()),
            Some(cleis_app::screens::wheel::WheelFor::NewLabel)
        );
    });
    act(cx, h, |w, cx| {
        w.click("wheel-hex", cx);
        w.press("ctrl-a", cx);
        w.input("#7C5CFF", cx);
    });
    act(cx, h, |w, cx| w.click("wheel-use", cx));
    act(cx, h, |w, cx| w.click("sign-add", cx));
    assert_eq!(
        sign_in_of(cx, &app, "Dropbox"),
        Some(SignIn::new("Okta", "#7c5cff"))
    );
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.wheel.is_none());
        // The accent was never touched.
        assert_eq!(
            s.prefs.accent.as_deref(),
            Some(cleis_core::settings::DEFAULT_ACCENT)
        );
    });

    // Deleted while used: asked, then the item goes back to its password.
    act(cx, h, |w, cx| w.click("sign-in", cx));
    act(cx, h, |w, cx| w.hover("sign-l-6", cx));
    act(cx, h, |w, cx| w.click("sign-more-6", cx));
    act(cx, h, |w, cx| w.click("sign-delete", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    // The click on the question's button reaches nothing below it (the row there).
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.entries.iter().find(|e| Some(e.id) == s.selected).unwrap();
        assert_eq!(e.name, "Dropbox");
    });
    assert_eq!(sign_in_of(cx, &app, "Dropbox"), None);
    assert!(own(cx).iter().all(|(l, _)| l != "Okta"));
    assert!(window_has(cx, h, "password-box"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.entries.iter().find(|e| e.name == "Dropbox").unwrap();
        assert_eq!(e.password, "Studio2024", "the password was kept all along");
    });

    // Google again, then Password.
    act(cx, h, |w, cx| w.click("sign-in", cx));
    assert!(window_has(cx, h, "sign-l-0"), "the menu opened again");
    act(cx, h, |w, cx| w.click("sign-l-0", cx));
    assert!(sign_in_of(cx, &app, "Dropbox").is_some());
    act(cx, h, |w, cx| w.click("sign-in", cx));
    act(cx, h, |w, cx| w.click("sign-password", cx));
    assert_eq!(sign_in_of(cx, &app, "Dropbox"), None);

    // Kept: the vault opened again shows the label on the demo's Google items.
    let saved = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_app::demo::PASSWORD)
        .unwrap();
    let canva = saved
        .entries()
        .unwrap()
        .into_iter()
        .find(|e| e.name == "Canva")
        .unwrap();
    assert_eq!(canva.sign_in, Some(SignIn::new("Google", "#e5683c")));
}

/// Scenario (28/11/2026, D-114, mockups 50d, 50e): a password typed in Health lists the items
/// using it (in the vault chosen), shown in clear on request; one nobody uses says so; × brings
/// the report back.
#[gpui_kit::test]
fn health_find_a_password(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    let (h, app) = unlocked_with(cx, &path, "Figma");
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    assert!(window_has(cx, h, "health-list"));
    let ids: Vec<String> = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        ["Notion", "Slack", "Dropbox", "Figma"]
            .iter()
            .map(|n| {
                s.entries
                    .iter()
                    .find(|e| e.name == *n)
                    .unwrap()
                    .id
                    .to_string()
            })
            .collect()
    });
    let fix = |i: usize| -> &'static str { format!("fix-{}", ids[i]).leak() };
    act(cx, h, |w, cx| {
        w.click("health-find", cx);
        w.input("Studio2024", cx);
    });
    assert!(window_has(cx, h, "health-found"));
    assert!(!window_has(cx, h, "health-list"), "the report gives way");
    for i in 0..3 {
        assert!(window_has(cx, h, fix(i)), "{i}");
    }
    assert!(!window_has(cx, h, fix(3)));
    act(cx, h, |w, cx| w.click("health-find-show", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.health.find_shown);
    });
    // Only My vault: Dropbox alone.
    act(cx, h, |w, cx| w.click("health-where", cx));
    act(cx, h, |w, cx| w.click("hv-personal", cx));
    assert!(window_has(cx, h, fix(2)) && !window_has(cx, h, fix(0)));
    act(cx, h, |w, cx| w.click("hw-all", cx));
    // "Change" works from here too.
    act(cx, h, |w, cx| w.click(fix(1), cx));
    act(cx, h, |w, cx| w.click("health-change-apply", cx));
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    act(cx, h, |w, cx| w.click("health-find-clear", cx));
    assert!(window_has(cx, h, "health-list"));
    act(cx, h, |w, cx| {
        w.click("health-find", cx);
        w.input("Studio2024", cx);
    });
    assert!(!window_has(cx, h, fix(1)), "Slack's password was changed");
    act(cx, h, |w, cx| w.click("health-find-clear", cx));
    act(cx, h, |w, cx| {
        w.click("health-find", cx);
        w.input("Not-used-anywhere-7", cx);
    });
    assert!(window_has(cx, h, "health-found-none"));
}

/// Scenario (28/11/2026, D-115, mockup 50f): the organization's Sync & backups under its name;
/// the 5 latest backups, the others under "Show 3 more"; one deleted (asked); My account's page
/// no longer switches to the organization.
#[gpui_kit::test]
fn organization_sync_page(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    let (h, app) = unlocked_with(cx, &path, "Figma");
    let bdir = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        // Mockup 91: an organization on a server shows the server's backups; these local
        // ones belong to an organization in a shared folder.
        s.org.as_mut().unwrap().m.address = cleis_app::org::FOLDER.into();
        cleis_app::org::org_backups_dir(&path, &s.org.as_ref().unwrap().m)
    });
    std::fs::create_dir_all(&bdir).unwrap();
    for d in 0..8u64 {
        let f = bdir.join(format!("org-2026-11-2{d}-030000.cleisorg"));
        std::fs::copy(&path, &f).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(d * 86_400))
            .unwrap();
    }
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    assert!(
        !window_has(cx, h, "org-backup-now"),
        "My account's page only"
    );
    act(cx, h, |w, cx| w.click("set-Server", cx));
    act(cx, h, |w, cx| w.click("sub-Sync & backups", cx));
    assert!(window_has(cx, h, "org-sync-page") && window_has(cx, h, "org-backup-now"));
    assert!(window_has(cx, h, "obk-restore-4") && !window_has(cx, h, "obk-restore-5"));
    reveal(cx, h, "obk-more");
    act(cx, h, |w, cx| w.click("obk-more", cx));
    assert!(window_has(cx, h, "obk-restore-7"));
    act(cx, h, |w, cx| w.hover("obk-row-0", cx));
    reveal(cx, h, "obk-del-0");
    act(cx, h, |w, cx| w.click("obk-del-0", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    let left = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::org::org_backups(&path, &s.org.as_ref().unwrap().m)
    });
    assert_eq!(left.len(), 7);
    assert!(
        !bdir.join("org-2026-11-20-030000.cleisorg").exists(),
        "the latest went"
    );
}

static AX_OK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn fake_ax() -> bool {
    AX_OK.load(std::sync::atomic::Ordering::SeqCst)
}

/// Scenario (28/11/2026, a Mac): without Accessibility, Autofill goes off at unlock; switched
/// on, it stays off and the permission's row pulses; once the permission works, Autofill turns
/// on by itself.
#[gpui_kit::test]
fn autofill_waits_for_accessibility(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    app.update(cx, |a, _| {
        a.ax_needed = true;
        a.ax_allowed = fake_ax;
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let state = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            (s.prefs.autofill.enabled, s.ax_attention)
        })
    };
    assert_eq!(state(cx), (false, false), "off without the permission");
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Autofill", cx));
    assert!(window_has(cx, h, "ax-allow"));
    act(cx, h, |w, cx| w.click("af-on", cx));
    assert_eq!(state(cx), (false, true), "still off, the row pulses");
    assert!(window_has(cx, h, "ax-row"));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(
        state(cx),
        (false, true),
        "nothing changes while it is not allowed"
    );
    AX_OK.store(true, std::sync::atomic::Ordering::SeqCst);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(state(cx), (true, false), "on by itself once allowed");
    assert!(!window_has(cx, h, "ax-allow"));
    act(cx, h, |w, cx| w.click("af-on", cx));
    assert_eq!(state(cx), (false, false));
    act(cx, h, |w, cx| w.click("af-on", cx));
    assert_eq!(state(cx), (true, false), "allowed: on at once");

    // 03/12/2026: a start where it does not work turns Autofill off and checks every 3 s;
    // it comes back on by itself once allowed.
    AX_OK.store(false, std::sync::atomic::Ordering::SeqCst);
    app.update(cx, |a, cx| a.check_accessibility(cx));
    cx.run_until_parked();
    let off_by_us = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs.autofill.ax_off
        })
    };
    assert_eq!(state(cx), (false, false));
    assert!(off_by_us(cx));
    AX_OK.store(true, std::sync::atomic::Ordering::SeqCst);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(state(cx), (true, false), "back on by itself");
    assert!(!off_by_us(cx));

    // Allow alone (the switch untouched): on once the permission works.
    act(cx, h, |w, cx| w.click("af-on", cx));
    AX_OK.store(false, std::sync::atomic::Ordering::SeqCst);
    app.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(window_has(cx, h, "ax-allow"));
    act(cx, h, |w, cx| w.click("ax-allow", cx));
    AX_OK.store(true, std::sync::atomic::Ordering::SeqCst);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(
        state(cx),
        (true, false),
        "Allow turns Autofill on once it works"
    );
}

fn stand_in_hello(_: &[u8]) -> Result<zeroize::Zeroizing<[u8; 32]>, String> {
    Ok(zeroize::Zeroizing::new([7u8; 32]))
}

/// Scenario (28/11/2026): Cleis locked, opened by Windows Hello / Touch ID on this computer;
/// "Fill best match" in an app linked to Figma asks Hello, fills, and Cleis is locked again.
#[gpui_kit::test]
fn fill_while_locked_with_hello(cx: &mut TestAppContext) {
    use cleis_autofill::hotkeys::Shortcut;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    let (h, app) = unlocked_with(cx, &path, "Figma");
    cleis_app::opening::set_hello_stand_in(Some(stand_in_hello));
    let figma = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let challenge = cleis_app::opening::new_challenge();
        cleis_app::opening::set_hello(&path, &s.vault, challenge, &[7u8; 32]).unwrap();
        let id = s.entries.iter().find(|e| e.name == "Figma").unwrap().id;
        a.update_entry(
            id,
            |e| {
                e.linked_apps.push(cleis_core::LinkedApp {
                    program: "examplefigma.exe".into(),
                    display_name: "Figma".into(),
                })
            },
            cx,
        );
        id
    });
    whole_lock(cx, &app);
    act(cx, h, |w, cx| w.press("ctrl-l", cx));
    app.read_with(cx, |a, _| {
        let Phase::Unlock(u) = &a.phase else {
            panic!("locked")
        };
        assert_eq!(u.mode, cleis_app::opening::Mode::Hello);
    });
    let fg = cleis_autofill::Foreground {
        window: cleis_autofill::WindowRef(1),
        monitor: None,
        context: cleis_core::autofill::Context {
            program: "examplefigma.exe".into(),
            title: "Figma".into(),
            app_name: "Figma".into(),
            url: None,
        },
    };
    let taken = app.update(cx, |a, cx| {
        a.fill_while_locked(Shortcut::FillBestMatch, fg, cx)
    });
    assert!(taken);
    for _ in 0..50 {
        cx.run_until_parked();
        let done = app.read_with(cx, |a, _| {
            a.autofill.dry_run.as_ref().is_some_and(|l| !l.is_empty())
                && matches!(a.phase, Phase::Unlock(_))
        });
        if done {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    app.read_with(cx, |a, _| {
        let log = a.autofill.dry_run.as_ref().unwrap();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].0, figma, "Figma filled");
        assert!(matches!(a.phase, Phase::Unlock(_)), "locked again");
        assert!(!a.autofill.relock);
    });
    // Brought in front while locked: Hello is asked by itself, without a click on Unlock.
    cx.update_window(h.into(), |_, window, cx| {
        app.update(cx, |a, cx| a.window_activation(true, window, cx))
    })
    .unwrap();
    for _ in 0..50 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))),
        "opened by Hello"
    );
    cleis_app::opening::set_hello_stand_in(None);
}

/// Calendar (0.3.0, mockups Cal-NewMenu, Cal-New, Cal-MyTasks): "+ New ▾" › Event, filled and
/// created; opened again, renamed, deleted; a time that cannot be read is refused; a task with a
/// duration, done from My Tasks, a subtask added and ticked; the month and the weekends.
#[gpui_kit::test]
fn calendar_events_and_tasks(cx: &mut TestAppContext) {
    use cleis_core::work::Colour;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let (events0, tasks0) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, Tab::Calendar);
        assert!(!s.agenda.events.is_empty(), "the demo's week");
        (s.agenda.events.len(), s.agenda.tasks.len())
    });

    // "+ New ▾": the arrow opens the menu (59e); Event opens the form.
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    assert!(window_has(cx, h, "new-event"));
    act(cx, h, |w, cx| w.click("new-event", cx));
    assert!(window_has(cx, h, "work-form"));
    // An hour long whatever the time of the run (after 22:00, a new event ends at 23:55).
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let f = s.agenda.form.as_mut().unwrap();
        f.start = 10 * 60;
        f.end = 11 * 60;
    });
    // The time boxes turn like a timer: typed, ↑ ↓, the minutes by 5; a new start moves the
    // end with it.
    act(cx, h, |w, cx| {
        w.click("form-title", cx);
        w.input("Grading review — Example Hotels", cx);
        w.click("spin-start-h", cx);
        w.press("1", cx);
        w.press("4", cx);
        w.press("0", cx);
        w.press("0", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().unwrap();
        assert_eq!(
            (f.start, f.end),
            (14 * 60, 15 * 60),
            "the hour kept with the start"
        );
    });
    // One block (30/11/2026): its arrows show over it; one turns the minutes, which roll.
    act(cx, h, |w, cx| w.hover("spin-start-block", cx));
    act(cx, h, |w, cx| w.click("spin-start-m-up", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().unwrap();
        assert_eq!(f.start, 14 * 60 + 5);
        assert!(f.spins.rolled.is_some_and(|r| r.1));
    });
    act(cx, h, |w, cx| w.click("spin-start-m-down", cx));
    act(cx, h, |w, cx| {
        w.click("spin-end-m", cx);
        w.press("down", cx);
        w.press("down", cx);
        w.click("spin-end-h", cx);
        w.press("down", cx);
        w.press("down", cx);
        w.click("form-save", cx);
    });
    // An end before the start: said in the form, nothing saved.
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().expect("still open");
        assert_eq!(f.end, 13 * 60 + 50);
        assert!(f.error.is_some());
        assert_eq!(s.agenda.events.len(), events0);
    });
    act(cx, h, |w, cx| {
        w.click("spin-end-h", cx);
        w.press("1", cx);
        w.press("5", cx);
        w.click("spin-end-m", cx);
        w.press("3", cx);
        w.press("0", cx);
        w.click("colour-Teal", cx);
        w.click("form-reminder", cx);
        w.click("form-invite", cx);
        w.click("form-save", cx);
    });
    let id = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.form.is_none());
        let e = s
            .agenda
            .events
            .iter()
            .find(|e| e.title == "Grading review — Example Hotels")
            .expect("created");
        assert_eq!((e.start, e.end), (Some(14 * 60), Some(15 * 60 + 30)));
        assert_eq!(e.colour, Colour::Teal);
        assert_eq!(e.reminder, Some(15));
        assert!(e.invite);
        // Kept in the vault, sealed with the rest.
        assert!(s.vault.events().unwrap().iter().any(|x| x.id == e.id));
        e.id
    });

    // A left click on its card shows it on the right (29/11/2026); right-click › Edit opens
    // it again; renamed, then deleted.
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.agenda.events.iter().find(|e| e.id == id).unwrap();
        format!("ev-{}-{}", e.id, e.day)
    });
    act(cx, h, |w, cx| {
        w.click(gpui_kit::SharedString::from(card.clone()), cx)
    });
    assert!(window_has(cx, h, "work-detail"));
    assert!(
        !window_has(cx, h, "work-form"),
        "a click shows, it does not edit"
    );
    act(cx, h, |w, cx| {
        w.right_click(gpui_kit::SharedString::from(card), cx)
    });
    act(cx, h, |w, cx| w.click("cx-work-open", cx));
    act(cx, h, |w, cx| {
        w.click("form-title", cx);
        w.press("ctrl-a", cx);
        w.input("Grading review", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.agenda.events.iter().find(|e| e.id == id).unwrap();
        assert_eq!(e.title, "Grading review");
        assert_eq!(s.agenda.events.len(), events0 + 1);
    });
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.agenda.events.iter().find(|e| e.id == id).unwrap();
        format!("ev-{}-{}", e.id, e.day)
    });
    act(cx, h, |w, cx| {
        w.right_click(gpui_kit::SharedString::from(card), cx)
    });
    act(cx, h, |w, cx| w.click("cx-work-open", cx));
    act(cx, h, |w, cx| w.click("form-delete", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.agenda.events.len(), events0);
        assert!(!s.vault.events().unwrap().iter().any(|x| x.id == id));
    });

    // A task: "+ New ▾" › Task, a duration.
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.click("new-task", cx));
    act(cx, h, |w, cx| {
        w.click("form-title", cx);
        w.input("Shoot the lobby", cx);
        w.click("spin-duration-h", cx);
        w.press("up", cx);
        w.press("up", cx);
        w.press("up", cx);
        w.press("up", cx);
        w.click("form-save", cx);
    });
    let task = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.agenda.tasks.len(), tasks0 + 1);
        let k = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.title == "Shoot the lobby")
            .unwrap();
        assert_eq!(k.duration, Some(240));
        assert!(k.day.is_some());
        k.id
    });

    // Its edge dragged two days on: over three days (D-148 follow-up, 29/11/2026).
    app.update(cx, |a, cx| {
        let day = match &a.phase {
            Phase::Main(s) => s
                .agenda
                .tasks
                .iter()
                .find(|k| k.id == task)
                .unwrap()
                .day
                .unwrap(),
            _ => unreachable!(),
        };
        let d = cleis_app::screens::agenda_org::CardDrag {
            event: None,
            task: Some(task),
            edge: cleis_app::screens::agenda_org::Edge::End,
            title: "Shoot the lobby".into(),
            sub: "".into(),
            colour: None,
        };
        a.drop_card(&d, day + 2, cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let k = s
            .vault
            .tasks()
            .unwrap()
            .into_iter()
            .find(|k| k.id == task)
            .unwrap();
        assert_eq!(k.span(), 2);
    });
    // Right-click › Delete on an event's card.
    let (doomed, card) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s
            .agenda
            .events
            .iter()
            .find(|e| e.title == "Call Camille Dubois")
            .unwrap();
        (e.id, format!("ev-{}-{}", e.id, e.day))
    });
    act(cx, h, |w, cx| {
        w.right_click(gpui_kit::SharedString::from(card.clone()), cx)
    });
    act(cx, h, |w, cx| w.click("cx-work-delete", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.agenda.events.iter().any(|e| e.id == doomed));
        assert!(!s.vault.events().unwrap().iter().any(|e| e.id == doomed));
    });
    // Ctrl+Z puts it back; again, the task's three days go back to one.
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.vault.events().unwrap().iter().any(|e| e.id == doomed));
        let k = s
            .vault
            .tasks()
            .unwrap()
            .into_iter()
            .find(|k| k.id == task)
            .unwrap();
        assert_eq!(k.span(), 0);
    });
    // Right-click beside the cards of a day: a new task that day (the shown day with the
    // fewest cards, so the click falls beside them).
    let day = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let _ = doomed;
        let busy = |d: i64| {
            s.agenda
                .events
                .iter()
                .filter(|e| e.day <= d && e.end_day >= d)
                .count()
                + s.agenda.tasks.iter().filter(|k| k.day == Some(d)).count()
        };
        cleis_app::screens::agenda::shown_days(s)
            .into_iter()
            .min_by_key(|d| busy(*d))
            .unwrap()
    });
    act(cx, h, |w, cx| {
        w.right_click(gpui_kit::SharedString::from(format!("drop-{day}")), cx)
    });
    act(cx, h, |w, cx| w.click("cx-day-task", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().expect("the form");
        assert_eq!(f.day, Some(day));
    });
    act(cx, h, |w, cx| w.click("form-cancel", cx));

    // My Tasks (the panel on the right, 30/11/2026): a task clicked widens it, its subtasks
    // beside the list; done, a subtask added and ticked.
    assert!(
        !window_has(cx, h, "side-my-tasks"),
        "no button in the sidebar"
    );
    assert!(window_has(cx, h, "panel-my-tasks"));
    act(cx, h, |w, cx| w.click("tasks-span-week", cx));
    act(cx, h, |w, cx| {
        w.click(gpui_kit::SharedString::from(format!("task-{task}")), cx)
    });
    assert!(window_has(cx, h, "task-detail"));
    assert!(
        window_has(cx, h, &format!("task-{task}")),
        "the list stays beside the subtasks"
    );
    act(cx, h, |w, cx| w.click("sub-add", cx));
    act(cx, h, |w, cx| {
        w.click("sub-input", cx);
        w.input("Wide shot", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("sub-0", cx));
    reveal(cx, h, "detail-done");
    act(cx, h, |w, cx| w.click("detail-done", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let k = s
            .vault
            .tasks()
            .unwrap()
            .into_iter()
            .find(|k| k.id == task)
            .unwrap();
        assert_eq!(k.subtasks.len(), 1);
        assert!(k.subtasks[0].done);
        assert!(k.done.is_some());
        assert!(s.prefs.calendar.panel);
    });

    // My Tasks keeps its view and its own span between tabs; the grid keeps its span.
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.calendar.panel);
        assert_eq!(s.prefs.calendar.tasks_span, "week");
        assert_eq!(s.prefs.calendar.span, "week");
    });
    // The month, the weekends: kept in the preferences.
    act(cx, h, |w, cx| {
        w.click("cal-span", cx);
        w.click("span-month", cx)
    });
    act(cx, h, |w, cx| {
        w.click("cal-filter", cx);
        w.click("cal-filter-weekends", cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.calendar.span, "month");
        assert!(s.prefs.calendar.weekends);
        let saved = s.vault.saved_preferences().unwrap().unwrap();
        assert!(saved.calendar.weekends);
    });
    // Esc closes "+ New ▾"; so does a click beside it.
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(!window_has(cx, h, "new-event"));
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    assert!(window_has(cx, h, "new-event"));
    act(cx, h, |w, cx| {
        w.click("cal-filter", cx);
        w.click("cal-filter-weekends", cx)
    });
    assert!(!window_has(cx, h, "new-event"));
}

/// Scenario (D-151): the Library — a page from the sidebar's menu, typed in with "/" and
/// Markdown shortcuts, an emoji, renamed, a favourite; a Project Table with its options, a row,
/// its values, a board, the row's page with a task of the calendar; the trash.
#[gpui_kit::test]
fn library_pages_and_tables(cx: &mut TestAppContext) {
    use cleis_core::library::{BlockKind, Cell, NodeKind};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, Tab::Library);
        let home = s.vault.home_space();
        assert!(
            cleis_app::screens::library::sections(s)
                .iter()
                .any(|x| x.0 == home)
        );
        home
    });
    let lib = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .map(|(id, n)| (*id, n.meta.title.clone(), n.meta.kind))
                .collect::<Vec<_>>()
        })
    };

    // Right-click the section › New page: a blank page at once (D-153), its title typed, Enter
    // goes to its first line.
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    assert!(
        !window_has(cx, h, "lib-new-dialog"),
        "no dialog for a blank page"
    );
    act(cx, h, |w, cx| w.input("Kick-off", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = lib(cx)
        .into_iter()
        .find(|x| x.1 == "Kick-off")
        .expect("made")
        .0;
    // Typed: "# " makes a heading, "/" opens the menu, Enter picks, Enter goes on.
    act(cx, h, |w, cx| w.input("# Agenda", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("/task", cx));
    assert!(window_has(cx, h, "lib-slash"));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| {
        w.input("Call the printer", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.input("Book the room", cx));
    let blocks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page]
                .blocks
                .iter()
                .map(|b| (b.kind, b.text.clone()))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        blocks(cx),
        vec![
            (BlockKind::H1, "Agenda".to_string()),
            (BlockKind::Task, "Call the printer".to_string()),
            (BlockKind::Task, "Book the room".to_string()),
        ]
    );
    // Saved in the vault.
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (_, _, bytes) = s
            .vault
            .pages()
            .unwrap()
            .into_iter()
            .find(|x| x.0 == page)
            .unwrap();
        let d = cleis_core::library::PageDoc::from_bytes(page, &bytes).unwrap();
        assert_eq!(d.blocks().len(), 3);
    });
    // Ctrl+Z, then Ctrl+Shift+Z: undone, then done again.
    let before = blocks(cx);
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_ne!(blocks(cx), before, "undone");
    act(cx, h, |w, cx| w.press("ctrl-shift-z", cx));
    assert_eq!(blocks(cx), before, "done again");

    // An emoji for the page, found by a French word.
    act(cx, h, |w, cx| w.click("lib-page-icon", cx));
    assert!(window_has(cx, h, "lib-icon-picker"));
    assert!(window_has(cx, h, "lib-ico-folder"), "Cleis icons first");
    act(cx, h, |w, cx| w.click("lib-ico-seg", cx));
    act(cx, h, |w, cx| w.input("dossier", cx));
    act(cx, h, |w, cx| w.click("lib-emoji-0", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.library.nodes[&page].meta.icon.as_deref(),
            Some("emoji:📁")
        );
    });
    // Renamed and put in the favourites from its menu.
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-rename", cx));
    act(cx, h, |w, cx| {
        w.input("Kick-off notes", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-fav", cx));
    assert!(window_has(cx, h, &format!("lib-fav-{page}")));
    // A box ticked in a menu leaves it open (charter 6).
    act(cx, h, |w, cx| w.press("escape", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.nodes[&page].meta.title, "Kick-off notes");
        assert!(s.prefs.library.favorites.contains(&page.to_string()));
    });

    // A Project Table, an element of the page ("/", D-153): made at once with its usual columns
    // (D-154), shown in the page, under it in the tree.
    act(cx, h, |w, cx| w.click("lib-page-end", cx));
    act(cx, h, |w, cx| w.input("/project", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    assert!(!window_has(cx, h, "lib-options"), "no options asked");
    let table = lib(cx)
        .into_iter()
        .find(|x| x.2 == NodeKind::Table)
        .expect("table made")
        .0;
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&table];
        assert_eq!(n.meta.parent, Some(page));
        assert_eq!(s.library.open, Some(page), "the page stays open");
        assert!(s.library.nodes[&page].blocks.iter().any(|b| {
            b.kind == BlockKind::TableView
                && b.target.as_deref()
                    == Some(cleis_core::library::Target::Page(table).key().as_str())
        }));
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.click(format!("lib-node-{table}"), cx));
    // Its settings: an Amount column added, named Budget; a label of Status coloured.
    act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    act(cx, h, |w, cx| w.click("lib-set-add", cx));
    act(cx, h, |w, cx| w.click("lib-add-field-money", cx));
    act(cx, h, |w, cx| {
        w.input("Budget", cx);
        w.press("enter", cx);
    });
    let budget = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&table]
            .fields
            .iter()
            .find(|f| f.name == "Budget")
            .expect("Budget added")
            .id
            .clone()
    });
    act(cx, h, |w, cx| w.click("lib-set-open-status", cx));
    let (todo, tone_id) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.library.nodes[&table]
            .fields
            .iter()
            .find(|f| f.id == "status")
            .unwrap();
        let cleis_core::library::FieldKind::Choice { options } = &f.kind else {
            panic!()
        };
        (
            options[0].id.clone(),
            format!("lib-set-tone-{}-danger", options[0].id),
        )
    });
    act(cx, h, |w, cx| w.click(tone_id, cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.library.nodes[&table]
            .fields
            .iter()
            .find(|f| f.id == "status")
            .unwrap();
        let cleis_core::library::FieldKind::Choice { options } = &f.kind else {
            panic!()
        };
        let o = options.iter().find(|o| o.id == todo).unwrap();
        assert_eq!(o.tone.as_deref(), Some("danger"));
    });
    act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    let rows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::library::rows_of(&s.library, table)
        })
    };
    // Request of 15/12/2026, 11:40: a row added, Ctrl+Z at once in its title's box takes it
    // back.
    let before = rows(cx).len();
    act(cx, h, |w, cx| w.click("lib-row-new", cx));
    assert_eq!(rows(cx).len(), before + 1);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(rows(cx).len(), before, "Ctrl+Z took the new row back");
    // A row: its title typed, a status picked, a due date, an amount.
    act(cx, h, |w, cx| w.click("lib-row-new", cx));
    act(cx, h, |w, cx| {
        w.input("Site redesign", cx);
        w.press("enter", cx);
    });
    let row = rows(cx)[0];
    let today = cleis_app::screens::agenda::today();
    act(cx, h, |w, cx| w.click(format!("lib-cell-{row}-status"), cx));
    act(cx, h, |w, cx| w.click("lib-pick-opt-In progress", cx));
    act(cx, h, |w, cx| w.click(format!("lib-cell-{row}-due"), cx));
    act(cx, h, |w, cx| w.click(format!("lib-pick-day-{today}"), cx));
    let in_progress = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let r = &s.library.nodes[&row];
        assert_eq!(r.meta.title, "Site redesign");
        assert_eq!(r.cells.get("due"), Some(&Cell::Date(today)));
        let Some(Cell::Choice(c)) = r.cells.get("status") else {
            panic!("status set")
        };
        c.clone()
    });
    // A board by status: the row's card in its column.
    act(cx, h, |w, cx| w.click("lib-view-add", cx));
    act(cx, h, |w, cx| w.click("lib-view-new-Board", cx));
    assert!(window_has(cx, h, &format!("lib-col-{in_progress}")));
    assert!(window_has(cx, h, &format!("lib-card-{row}")));
    // The row's page: its values at the top, a task of the calendar added to it.
    act(cx, h, |w, cx| w.click(format!("lib-card-{row}"), cx));
    // A task from the page (D-154): its day and its length are asked, to place it.
    act(cx, h, |w, cx| w.click(format!("lib-task-add-{row}"), cx));
    act(cx, h, |w, cx| w.input("Wireframes of the home", cx));
    act(cx, h, |w, cx| w.click("form-save", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().expect("still open: no day yet");
        assert!(f.error.is_some());
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(f) = s.agenda.form.as_mut()
        {
            f.day = Some(cleis_app::screens::agenda::today());
            f.duration = 90;
        }
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("form-save", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.open, Some(row));
        let k = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.title == "Wireframes of the home")
            .expect("in the calendar");
        assert_eq!(k.page, Some(row));
        assert_eq!(k.duration, Some(90));
        assert!(k.day.is_some());
    });
    assert!(
        window_has(cx, h, &format!("lib-cell-{row}-status")),
        "values on its page"
    );
    // An amount typed on the row's page (the table is wider than the test's window).
    act(cx, h, |w, cx| {
        w.click(format!("lib-cell-{row}-{budget}"), cx)
    });
    act(cx, h, |w, cx| {
        w.input("1200", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let r = &s.library.nodes[&row];
        assert!(matches!(r.cells.get(&budget), Some(Cell::Money(m)) if m.cents == 120_000));
    });

    // The trash: moved there, restored, then erased for good.
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-trash", cx));
    assert!(!window_has(cx, h, &format!("lib-node-{page}")));
    act(cx, h, |w, cx| w.click("lib-trash", cx));
    act(cx, h, |w, cx| w.hover(format!("lib-trashed-{page}"), cx));
    act(cx, h, |w, cx| w.click(format!("lib-restore-{page}"), cx));
    assert!(window_has(cx, h, &format!("lib-node-{page}")));
    // Chosen in the tree, Backspace (or Del) sends it to the trash (08/12/2026).
    act(cx, h, |w, cx| w.click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.press("backspace", cx));
    assert!(!window_has(cx, h, &format!("lib-node-{page}")));
    act(cx, h, |w, cx| w.click("lib-trash", cx));
    act(cx, h, |w, cx| w.hover(format!("lib-trashed-{page}"), cx));
    act(cx, h, |w, cx| w.click(format!("lib-erase-{page}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.library.nodes.contains_key(&page));
        assert!(!s.vault.pages().unwrap().iter().any(|x| x.0 == page));
        // The table was under the page: gone with it.
        assert!(!s.vault.pages().unwrap().iter().any(|x| x.0 == row));
    });
}

/// Scenario (D-152): Bitwarden's JSON export imported like its CSV — logins with their two
/// addresses and 2FA, a secure note, its folder made in the personal vault.
#[gpui_kit::test]
fn import_bitwarden_json(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let json = dir.path().join("bitwarden_export.json");
    std::fs::write(
        &json,
        r#"{"encrypted": false,
            "folders": [{"id": "f1", "name": "Streaming"}],
            "items": [
              {"id": "1", "folderId": "f1", "type": 1, "name": "Example Stream",
               "login": {"uris": [{"uri": "https://example-stream.com"},
                                  {"uri": "https://tv.example-stream.com"}],
                         "username": "lea@example-studio.com", "password": "Demo-stream-7!",
                         "totp": "JBSWY3DPEHPK3PXP"}},
              {"id": "2", "folderId": "f1", "type": 2, "name": "Example Stream PIN",
               "notes": "Parental PIN 0000", "secureNote": {"type": 0}}
            ]}"#,
    )
    .unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Import & export", cx));
    app.update(cx, |a, cx| a.load_import(&json, cx));
    cx.run_until_parked();
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            assert!(s.import.error.is_none(), "{:?}", s.import.error);
            s.import.space = Some(s.vault.home_space());
        }
    });
    act(cx, h, |w, cx| w.click("import-continue", cx));
    act(cx, h, |w, cx| w.click("import-run", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s
            .entries
            .iter()
            .find(|e| e.name == "Example Stream")
            .expect("imported");
        assert_eq!(e.username, "lea@example-studio.com");
        assert_eq!(e.urls.len(), 2);
        assert!(e.totp.is_some());
        let note = s
            .entries
            .iter()
            .find(|e| e.name == "Example Stream PIN")
            .expect("the note");
        assert!(note.notes.contains("Parental PIN"));
        assert!(
            s.spaces.iter().any(|sp| sp.name == "Streaming"),
            "its folder made"
        );
    });
}

/// Scenario (14/12/2026): passwords imported from a KeePass XML export and from an HTML table
/// (KeePass' HTML export): both read into the same steps as a CSV, their groups as folders.
#[gpui_kit::test]
fn import_xml_and_html_exports(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let xml = dir.path().join("keepass.xml");
    std::fs::write(
        &xml,
        r#"<?xml version="1.0" encoding="utf-8" standalone="yes"?>
<KeePassFile><Root><Group><Name>Database</Name>
 <Group><Name>Shops</Name>
  <Entry><String><Key>Title</Key><Value>Example Shop</Value></String>
   <String><Key>UserName</Key><Value>lea@example-shop.com</Value></String>
   <String><Key>Password</Key><Value>Shop-2026!</Value></String>
   <String><Key>URL</Key><Value>https://example-shop.com</Value></String></Entry>
 </Group></Group></Root></KeePassFile>"#,
    )
    .unwrap();
    let html = dir.path().join("keepass.html");
    std::fs::write(
        &html,
        "<!DOCTYPE html><html><body><h2>Forums</h2><table>\
<tr><th>Title</th><th>User Name</th><th>Password</th><th>URL</th></tr>\
<tr><td>Example Forum</td><td>hugo</td><td>Forum&amp;1</td>\
<td>https://forum.example-shop.com</td></tr></table></body></html>",
    )
    .unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    for file in [&xml, &html] {
        // The import done, the Vault is shown: back to Settings for the next file.
        act(cx, h, |w, cx| w.click("tab-Settings", cx));
        act(cx, h, |w, cx| w.click("set-Import & export", cx));
        app.update(cx, |a, cx| a.load_import(file, cx));
        cx.run_until_parked();
        app.update(cx, |a, _| {
            if let Phase::Main(s) = &mut a.phase {
                assert!(s.import.error.is_none(), "{:?}", s.import.error);
                s.import.space = Some(s.vault.home_space());
            }
        });
        act(cx, h, |w, cx| w.click("import-continue", cx));
        act(cx, h, |w, cx| w.click("import-run", cx));
    }
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let shop = s
            .entries
            .iter()
            .find(|e| e.name == "Example Shop")
            .expect("from the XML");
        assert_eq!(shop.username, "lea@example-shop.com");
        let forum = s
            .entries
            .iter()
            .find(|e| e.name == "Example Forum")
            .expect("from the HTML");
        assert_eq!(forum.username, "hugo");
        assert!(s.spaces.iter().any(|sp| sp.name == "Shops"));
        assert!(s.spaces.iter().any(|sp| sp.name == "Forums"));
    });
}

/// Library › right-click › Import from Notion…: a "Markdown & CSV" export (a zip holding the
/// zip of its part, as Notion makes large ones) becomes pages, a table and its rows (D-152).
#[gpui_kit::test]
fn import_notion_export(cx: &mut TestAppContext) {
    use cleis_core::library::{BlockKind, NodeKind};
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let id = "0123456789abcdef0123456789abcdef";
    let zip_of = |files: &[(String, Vec<u8>)]| {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (n, b) in files {
            z.start_file(n.as_str(), o).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    };
    let part = zip_of(&[
        (
            format!("Team wiki {id}.md"),
            b"# Team wiki\n\n- [ ] Read the guide\n\n## Links\n\nSee [Clients](Clients%20x.md)."
                .to_vec(),
        ),
        (
            format!("Team wiki {id}/Clients {id}.csv"),
            "Name,Stage,Since\nExample Studio,Active,\"March 2, 2026\"\nExample Films,Active,\"May 9, 2026\"\nExample Print,Lead,\"June 1, 2026\"\n"
                .as_bytes()
                .to_vec(),
        ),
        (
            format!("Team wiki {id}/Clients {id}/Example Studio {id}.md"),
            b"# Example Studio\n\nStage: Active\nSince: March 2, 2026\n\nMain contact: front desk."
                .to_vec(),
        ),
    ]);
    let outer = zip_of(&[("Export-Part-1.zip".to_owned(), part)]);
    let file = dir.path().join("notion-export.zip");
    std::fs::write(&file, outer).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    // The menu offers it.
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    assert!(window_has(cx, h, "cx-lib-notion"));
    act(cx, h, |w, cx| w.press("escape", cx));
    // The file prompt is the system's: its answer is given here.
    let files = cleis_app::screens::library::notion_files(&[file]).unwrap();
    assert_eq!(files.len(), 3);
    app.update(cx, |a, cx| a.import_notion(space, None, &files, cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let find = |t: &str| {
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == t)
                .map(|(id, n)| (*id, n))
                .unwrap_or_else(|| panic!("{t} imported"))
        };
        let (wiki, w) = find("Team wiki");
        assert_eq!(s.library.open, Some(wiki), "the page imported is open");
        assert_eq!(w.space, space);
        assert_eq!(w.blocks[0].kind, BlockKind::Task);
        assert!(w.blocks.iter().any(|b| b.text == "See Clients."));
        let (table, tn) = find("Clients");
        assert_eq!(tn.meta.kind, NodeKind::Table);
        assert_eq!(tn.meta.parent, Some(wiki));
        assert_eq!(tn.fields.len(), 3);
        assert_eq!(tn.fields[1].kind.key(), "choice");
        assert_eq!(tn.fields[2].kind.key(), "date");
        let (_, row) = find("Example Studio");
        assert_eq!(row.meta.parent, Some(table));
        assert_eq!(row.blocks.len(), 1, "its properties are values");
        // Saved: the vault holds them.
        let saved = s.vault.pages().unwrap();
        assert!(saved.iter().any(|(id, _, _)| *id == wiki));
        assert!(saved.iter().any(|(id, _, _)| *id == table));
    });
    // Shown in the sidebar.
    assert!(window_has(
        cx,
        h,
        &format!(
            "lib-node-{}",
            app.read_with(cx, |a, _| {
                let Phase::Main(s) = &a.phase else { panic!() };
                s.library.open.unwrap()
            })
        )
    ));
    // A social media planning exported from Notion (09/12/2026): the template's table, networks
    // as tags, the names no member has in a column of their own.
    let planning = dir.path().join("Planning Edito RS.csv");
    std::fs::write(
        &planning,
        "Sujet,Date,Personne,Réseau,Contenu,Texte,État\nTeaser,25/09/2025,Fab,\"Instagram, LinkedIn\",Reel,Soon,Publié\n",
    )
    .unwrap();
    let files = cleis_app::screens::library::notion_files(&[planning]).unwrap();
    app.update(cx, |a, cx| a.import_notion(space, None, &files, cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (_, t) = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Planning Edito RS")
            .expect("the planning imported");
        assert_eq!(t.meta.icon.as_deref(), Some("cleis:megaphone"));
        let network = t.fields.iter().find(|f| f.id == "network").unwrap();
        assert_eq!(network.kind.key(), "multi");
        assert!(t.fields.iter().any(|f| f.name.ends_with("(names)")));
        let row = s
            .library
            .nodes
            .values()
            .find(|n| n.meta.title == "Teaser")
            .unwrap();
        assert!(matches!(row.cells.get("network"), Some(cleis_core::library::Cell::Choices(c)) if c.len() == 2));
    });
}

/// Scenario (D-153): text typed is shown as it will look — `**hi**` becomes bold as it closes,
/// Ctrl+B and the bar over a selection, a colour; a simple table from "/"; Ctrl+A twice and
/// Delete; a page dragged into another makes a link; the mouse's back button returns to the
/// page before; the emoji picker's categories and skin tones.
#[gpui_kit::test]
fn library_rich_text_and_tables(cx: &mut TestAppContext) {
    use cleis_core::library::BlockKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Bike", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let blocks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page].blocks.clone()
        })
    };
    let typed = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, cx| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .editing
                .as_ref()
                .map(|e| e.input.read(cx).value().to_string())
                .unwrap_or_default()
        })
    };
    // Markdown typed: the marks go as the bold closes; the box never shows them.
    act(cx, h, |w, cx| w.input("say **hi**", cx));
    assert_eq!(typed(cx), "say hi");
    assert_eq!(blocks(cx)[0].text, "say **hi**");
    // Typing on after the bold goes on in bold, as in Notion.
    act(cx, h, |w, cx| w.input("!", cx));
    assert_eq!(blocks(cx)[0].text, "say **hi!**");
    // Ctrl+B on a selection; the bar over it, its italic, a colour.
    act(cx, h, |w, cx| {
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.input("make this bold", cx));
    let input = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.editing.as_ref().unwrap().input.clone()
    });
    cx.update(|cx| input.update(cx, |i, cx| i.set_selected_range(5..9, cx)));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.press("ctrl-b", cx));
    assert_eq!(blocks(cx)[1].text, "make **this** bold");
    assert_eq!(typed(cx), "make this bold");
    assert!(
        window_has(cx, h, "lib-text-bar"),
        "the bar over a selection"
    );
    act(cx, h, |w, cx| w.click("tb-italic", cx));
    assert_eq!(blocks(cx)[1].text, "make ***this*** bold");
    act(cx, h, |w, cx| w.click("tb-color", cx));
    act(cx, h, |w, cx| w.click("tb-color-9", cx));
    assert_eq!(blocks(cx)[1].text, "make ***<c:red>this</c>*** bold");
    // Text size (mockup 75b): the whole block, from the bar's menu.
    act(cx, h, |w, cx| w.click("tb-size", cx));
    act(cx, h, |w, cx| w.click("tb-size-2", cx));
    let sized = blocks(cx)[1].text.clone();
    assert!(
        sized.starts_with("<sz:l>make ") && sized.ends_with(" bold</sz>"),
        "{sized}"
    );
    act(cx, h, |w, cx| w.click("tb-size", cx));
    act(cx, h, |w, cx| w.click("tb-size-0", cx));
    assert_eq!(blocks(cx)[1].text, "make ***<c:red>this</c>*** bold");
    // "/table": a simple table, typed cell after cell with Tab; a row from its menu.
    act(cx, h, |w, cx| w.press("end", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("/table", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let grid = blocks(cx)
        .into_iter()
        .find(|b| b.kind == BlockKind::Grid)
        .expect("a table");
    assert_eq!(grid.children.len(), 3);
    act(cx, h, |w, cx| w.input("Model", cx));
    act(cx, h, |w, cx| w.press("tab", cx));
    act(cx, h, |w, cx| w.input("Giant", cx));
    let grid = blocks(cx)
        .into_iter()
        .find(|b| b.kind == BlockKind::Grid)
        .unwrap();
    assert_eq!(grid.children[0].children[0].text, "Model");
    assert_eq!(grid.children[0].children[1].text, "Giant");
    act(cx, h, |w, cx| {
        w.right_click(format!("grid-cell-{}-0-0", grid.id), cx)
    });
    act(cx, h, |w, cx| w.click("cx-grid-row-below", cx));
    let grid = blocks(cx)
        .into_iter()
        .find(|b| b.kind == BlockKind::Grid)
        .unwrap();
    assert_eq!(grid.children.len(), 4);
    assert_eq!(grid.children[0].children[0].text, "Model");
    // Ctrl+A in a cell selects its text; again: every block; Delete takes them away.
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("ctrl-a", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.library.blocks_selected.is_empty());
    });
    act(cx, h, |w, cx| w.press("backspace", cx));
    assert!(blocks(cx).is_empty());
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert!(!blocks(cx).is_empty(), "Ctrl+Z brings them back");

    // Another page; dragged into the first one (its drop): a link to it.
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Parts", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    let other = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    assert_ne!(other, page);
    // Back with the mouse's side button: the page before.
    act(cx, h, |w, cx| w.press("alt-left", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.open, Some(page), "back to the page before");
    });
    app.update(cx, |a, cx| {
        let d = cleis_app::screens::library::PageDrag {
            id: other,
            title: String::new(),
            tile: false,
        };
        a.drop_page_link(page, None, &d, cx)
    });
    assert!(blocks(cx).iter().any(|b| b.kind == BlockKind::Link
        && b.target.as_deref() == Some(cleis_core::library::Target::Page(other).key().as_str())));
    // Dragged above the first one in the sidebar: before it.
    app.update(cx, |a, cx| a.move_page_beside(other, page, false, cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let kids = cleis_app::screens::library::children(&s.library, space, None);
        let (i, j) = (
            kids.iter().position(|x| *x == other).unwrap(),
            kids.iter().position(|x| *x == page).unwrap(),
        );
        assert!(i < j, "dragged above");
    });

    // The emoji picker: Windows' categories, a skin tone for people.
    act(cx, h, |w, cx| w.click("lib-page-icon", cx));
    act(cx, h, |w, cx| w.click("lib-ico-seg", cx));
    assert!(window_has(cx, h, "lib-emoji-cat-1"));
    act(cx, h, |w, cx| w.click("lib-emoji-tone", cx));
    act(cx, h, |w, cx| w.click("lib-emoji-tone-3", cx));
    act(cx, h, |w, cx| w.input("wave", cx));
    act(cx, h, |w, cx| w.click("lib-emoji-0", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.library.skin_tone, 3);
        assert_eq!(
            s.library.nodes[&page].meta.icon.as_deref(),
            Some("emoji:👋🏽")
        );
    });
}

/// 22/12/2026 (user's request): the Trades and Labels columns are as wide as the fullest
/// contact shown; their chips are never cut.
#[gpui_kit::test]
fn trades_and_labels_columns_show_every_chip(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let id = app.update(cx, |a, cx| {
        let s = a.session().unwrap();
        for c in s.columns.iter_mut() {
            if matches!(c.id.0.as_str(), "trades" | "labels") {
                c.visible = true;
                c.width = Some(80);
            }
        }
        let id = s.contacts[0].id;
        for c in s.contacts.iter_mut() {
            c.trades.clear();
            c.labels.clear();
        }
        let c = &mut s.contacts[0];
        for n in [
            "Director of photography",
            "Sound engineer",
            "Colourist",
            "Editor",
        ] {
            c.trades.insert(n.into());
        }
        cx.notify();
        id
    });
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    cx.run_until_parked();
    let one = app.read_with(cx, |a, _| {
        let cleis_app::app::Phase::Main(s) = &a.phase else {
            panic!()
        };
        s.contacts_ui.tags_w.get()
    });
    assert!(one.0 > 300., "{one:?}");
    let _ = id;
    let head = cx
        .update_window(h.into(), |_, w, _| w.find("chead-trades").bounds())
        .unwrap();
    assert!(
        f32::from(head.size.width) >= one.0 - 1.,
        "{head:?} for {one:?}"
    );
}

/// 22/12/2026 (user's request): a file dragged from the page into the media folder shown in it,
/// then a tile dragged out of the folder back into the page: moved each time, never lost nor
/// shown twice; one Ctrl+Z takes it back.
#[gpui_kit::test]
fn files_dragged_in_and_out_of_a_media_folder(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, NodeKind, Place, Target};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Shots", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    // A line and a file in the page, then a media folder in it.
    let src = tempfile::tempdir().unwrap();
    std::fs::write(src.path().join("list.txt"), "One").unwrap();
    act(cx, h, |w, cx| w.input("Takes", cx));
    app.update(cx, |a, cx| {
        a.import_paths(space, Some(page), vec![src.path().join("list.txt")], cx)
    });
    cx.run_until_parked();
    let folder = app.update(cx, |a, cx| {
        a.stop_editing(cx);
        let folder = {
            let s = a.session().unwrap();
            let id = cleis_core::PageId::new();
            let d = cleis_core::library::PageDoc::new(id, NodeKind::Folder, "Rushes", Some(page));
            d.set_media(true).unwrap();
            s.library
                .nodes
                .insert(id, cleis_app::screens::library::Node::new(space, d));
            id
        };
        let mut b = Block::new(BlockKind::Folder, "");
        b.target = Some(Target::Page(folder).key());
        a.lib_change(page, |d| d.insert(Place::End, &b), cx);
        folder
    });
    cx.run_until_parked();
    let state = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let files: Vec<(String, Option<cleis_core::PageId>, bool)> = s
                .library
                .nodes
                .values()
                .filter(|n| n.meta.title == "list.txt")
                .map(|n| {
                    (
                        n.meta.title.clone(),
                        n.meta.parent,
                        n.meta.trashed.is_some(),
                    )
                })
                .collect();
            (s.library.nodes[&page].blocks.clone(), files)
        })
    };
    let (blocks, files) = state(cx);
    let file = blocks
        .iter()
        .find(|b| b.kind == BlockKind::File)
        .expect("a file in the page")
        .clone();
    let shown = blocks.iter().find(|b| b.kind == BlockKind::Folder).unwrap();
    assert!(files.iter().any(|f| f.0 == "list.txt" && f.1 == Some(page)));
    let (from, to) = (
        format!("blk-file-{}", file.id),
        format!("blk-folder-body-{}", shown.id),
    );
    act(cx, h, |w, cx| w.drag_to(from, to, cx));
    cx.run_until_parked();
    let (blocks, files) = state(cx);
    let f = files.iter().find(|f| f.0 == "list.txt").unwrap();
    assert_eq!((f.1, f.2), (Some(folder), false), "in the folder");
    assert!(!blocks.iter().any(|b| b.kind == BlockKind::File));

    // Out of it: its tile on the page's first line.
    let id = match file.target.as_deref().and_then(Target::parse) {
        Some(Target::Page(p)) => p,
        _ => panic!(),
    };
    let first = blocks[0].id.clone();
    let over = format!("blk-text-{first}");
    act(cx, h, |w, cx| w.drag_to(format!("lib-tile-{id}"), over, cx));
    cx.run_until_parked();
    let (blocks, files) = state(cx);
    let f = files.iter().find(|f| f.0 == "list.txt").unwrap();
    assert_eq!((f.1, f.2), (Some(page), false), "the page's again");
    assert_eq!(
        blocks.iter().filter(|b| b.kind == BlockKind::File).count(),
        1
    );
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    cx.run_until_parked();
    let (blocks, files) = state(cx);
    let f = files.iter().find(|f| f.0 == "list.txt").unwrap();
    assert_eq!((f.1, f.2), (Some(folder), false), "one Ctrl+Z");
    assert!(!blocks.iter().any(|b| b.kind == BlockKind::File));
}

/// 22/12/2026 (user's report): "/" in a callout puts a heading, a toggle, a list, a file in it
/// (it turned the callout itself into them); blocks are dragged into a callout, a quote, a
/// block of code; an empty last line leaves the callout.
#[gpui_kit::test]
fn callouts_quotes_and_code_take_blocks(cx: &mut TestAppContext) {
    use cleis_app::screens::page_blocks::Side;
    use cleis_core::library::{Block, BlockKind, Place};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Notes", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let blocks = |cx: &mut TestAppContext| -> Vec<Block> {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page].blocks.clone()
        })
    };
    let kinds = |v: &[Block]| v.iter().map(|b| b.kind).collect::<Vec<_>>();
    let typed = |cx: &mut TestAppContext, text: &'static str| {
        act(cx, h, |w, cx| w.input(text, cx));
        act(cx, h, |w, cx| w.press("enter", cx));
    };
    typed(cx, "/callout");
    assert_eq!(kinds(&blocks(cx)), [BlockKind::Callout]);
    typed(cx, "/heading 1");
    let b = blocks(cx);
    assert_eq!(kinds(&b), [BlockKind::Callout], "still a callout");
    assert_eq!(kinds(&b[0].children), [BlockKind::H1]);
    typed(cx, "Plan");
    typed(cx, "/toggle");
    act(cx, h, |w, cx| w.input("Steps", cx));
    let b = blocks(cx);
    assert_eq!(kinds(&b[0].children), [BlockKind::H1, BlockKind::Toggle]);
    assert_eq!(b[0].children[0].text, "Plan");
    assert_eq!(b[0].children[1].text, "Steps");
    assert!(window_has(
        cx,
        h,
        &format!("blk-text-{}", b[0].children[0].id)
    ));

    // Blocks beside it, then dragged in: a bullet in the callout, a quote's, code's lines.
    let ids = app.update(cx, |a, cx| {
        let mut ids = vec![];
        for (k, text) in [
            (BlockKind::Quote, "Said"),
            (BlockKind::Code, "let a = 1;"),
            (BlockKind::Bullet, "One"),
            (BlockKind::Text, "Two **bold**"),
            (BlockKind::Divider, ""),
        ] {
            let b = Block::new(k, text);
            ids.push(b.id.clone());
            a.lib_change(page, |d| d.insert(Place::End, &b), cx);
        }
        a.stop_editing(cx);
        cx.notify();
        ids
    });
    cx.run_until_parked();
    let drag = |cx: &mut TestAppContext, from: &str, over: &str| {
        let text = format!("blk-text-{from}");
        let (from, over) = (format!("blk-grip-{from}"), format!("blk-text-{over}"));
        act(cx, h, |w, cx| w.hover(text, cx));
        act(cx, h, |w, cx| w.drag_to(from, over, cx));
        cx.run_until_parked();
    };
    let (quote, code, one, two, line) = (&ids[0], &ids[1], &ids[2], &ids[3], &ids[4]);
    drag(cx, one, quote);
    let b = blocks(cx);
    let q = b.iter().find(|x| &x.id == quote).unwrap();
    assert_eq!(kinds(&q.children), [BlockKind::Bullet], "in the quote");
    drag(cx, two, code);
    let b = blocks(cx);
    let c = b.iter().find(|x| &x.id == code).unwrap();
    assert_eq!(c.text, "let a = 1;\nTwo bold", "its text joins the code");
    assert!(!b.iter().any(|x| &x.id == two));
    // A line has no text: never put in the code, never lost. In the callout, last of what it
    // holds.
    app.update(cx, |a, cx| {
        let d = cleis_app::screens::page_blocks::BlockDrag {
            page,
            block: line.clone(),
            label: String::new(),
            copy: Block::new(BlockKind::Divider, ""),
            all: vec![{
                let mut b = Block::new(BlockKind::Divider, "");
                b.id = line.clone();
                b
            }],
        };
        let to = {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page].blocks[0].id.clone()
        };
        a.drop_blocks(page, &d, code, Side::In, cx);
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.library.nodes[&page].blocks.iter().any(|x| &x.id == line));
        a.drop_blocks(page, &d, &to, Side::In, cx);
    });
    cx.run_until_parked();
    let b = blocks(cx);
    assert_eq!(
        kinds(&b[0].children),
        [BlockKind::H1, BlockKind::Toggle, BlockKind::Divider]
    );
    // After a last block without text, a place to write; Enter on the empty line leaves.
    let held = format!("blk-held-end-{}", b[0].id);
    act(cx, h, |w, cx| w.click(held, cx));
    act(cx, h, |w, cx| w.input("Last", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let b = blocks(cx);
    assert_eq!(b[0].children.len(), 5, "a new line in it");
    act(cx, h, |w, cx| w.press("enter", cx));
    let b = blocks(cx);
    assert_eq!(b[0].children.len(), 4);
    assert_eq!(b[1].kind, BlockKind::Text, "out of it");

    // A file of the computer dropped in it.
    let src = tempfile::tempdir().unwrap();
    std::fs::write(src.path().join("notes.txt"), "Hello").unwrap();
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let to = s.library.nodes[&page].blocks[0].id.clone();
        s.library.files.drop_at = Some((page, to, Side::In));
        a.import_paths(space, Some(page), vec![src.path().join("notes.txt")], cx);
    });
    cx.run_until_parked();
    let b = blocks(cx);
    assert_eq!(b[0].children.last().unwrap().kind, BlockKind::File);

    // Turned into text: what it held is after it.
    let first = b[0].id.clone();
    let held = b[0].children.len();
    app.update(cx, |a, cx| {
        a.lib_change(page, |d| d.set_kind(&first, BlockKind::Text), cx);
    });
    let after = blocks(cx);
    assert!(after[0].children.is_empty());
    assert_eq!(after.len(), b.len() + held);
}

/// Scenario (D-155, as in Notion): the margin's "+" opens the menu in a new line (its "/" goes
/// when it closes unused); Escape selects the block typed in; handles clicked with Shift select
/// several blocks, dragged together; Ctrl+D and Ctrl+Shift+arrows on them; a click on nothing
/// ends the typing; an address pasted over a selection links it, the link's box applies as it is
/// typed; lines pasted become blocks; "@" names a contact and an item of the vault, a click on
/// the mention opens it; a table's views reordered by dragging their tabs.
#[gpui_kit::test]
fn library_blocks_selection_mentions_and_links(cx: &mut TestAppContext) {
    use cleis_core::library::BlockKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Notes", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let blocks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page].blocks.clone()
        })
    };
    let selected = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.blocks_selected.clone()
        })
    };
    let editing = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.editing.as_ref().map(|e| e.block.clone())
        })
    };
    act(cx, h, |w, cx| w.input("One", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("Two", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("Three", cx));
    let ids: Vec<String> = blocks(cx).iter().map(|b| b.id.clone()).collect();
    assert_eq!(ids.len(), 3);

    // "+" beside "One": a line under it, "/" typed, the menu open; Escape: the "/" goes.
    act(cx, h, |w, cx| w.hover(format!("blk-text-{}", ids[0]), cx));
    act(cx, h, |w, cx| w.click(format!("blk-add-{}", ids[0]), cx));
    assert!(window_has(cx, h, "lib-slash"));
    let b = blocks(cx);
    assert_eq!(b.len(), 4);
    assert_eq!(b[1].text, "/");
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(!window_has(cx, h, "lib-slash"));
    assert_eq!(blocks(cx)[1].text, "", "the + 's / went with its menu");
    // Escape again: the typing ends, the block is selected; Delete takes it away.
    act(cx, h, |w, cx| w.press("escape", cx));
    assert_eq!(editing(cx), None);
    assert_eq!(selected(cx).len(), 1);
    act(cx, h, |w, cx| w.press("delete", cx));
    assert_eq!(blocks(cx).len(), 3);

    // Handles: a click selects one, Shift+click the ones between.
    act(cx, h, |w, cx| w.hover(format!("blk-text-{}", ids[1]), cx));
    act(cx, h, |w, cx| w.click(format!("blk-grip-{}", ids[1]), cx));
    assert_eq!(selected(cx), vec![ids[1].clone()]);
    act(cx, h, |w, cx| w.hover(format!("blk-text-{}", ids[2]), cx));
    act(cx, h, |w, cx| {
        w.click_with_modifiers(
            format!("blk-grip-{}", ids[2]),
            gpui_kit::Modifiers::shift(),
            cx,
        )
    });
    assert_eq!(selected(cx), vec![ids[1].clone(), ids[2].clone()]);
    // Dragged above "One": both go, in their order.
    act(cx, h, |w, cx| {
        let from = w.find(format!("blk-grip-{}", ids[2])).bounds().center();
        let one = w.find(format!("blk-text-{}", ids[0])).bounds();
        let to = gpui_kit::point(one.center().x, one.top() + gpui_kit::px(3.));
        w.drag(from, to, cx)
    });
    let order: Vec<String> = blocks(cx).iter().map(|b| b.text.clone()).collect();
    assert_eq!(order, ["Two", "Three", "One"]);
    // Ctrl+D: copies of both, after them.
    act(cx, h, |w, cx| w.press("ctrl-d", cx));
    let order: Vec<String> = blocks(cx).iter().map(|b| b.text.clone()).collect();
    assert_eq!(order, ["Two", "Three", "Two", "Three", "One"]);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(blocks(cx).len(), 3);
    let order: Vec<String> = blocks(cx).iter().map(|b| b.text.clone()).collect();
    assert_eq!(order, ["Two", "Three", "One"], "Ctrl+Z: only the copies go");
    // One block: Ctrl+Shift+Up moves it, the arrows go to the next, Enter types in it.
    act(cx, h, |w, cx| w.press("escape", cx));
    let now: Vec<String> = blocks(cx).iter().map(|b| b.id.clone()).collect();
    act(cx, h, |w, cx| w.hover(format!("blk-text-{}", now[2]), cx));
    act(cx, h, |w, cx| w.click(format!("blk-grip-{}", now[2]), cx));
    act(cx, h, |w, cx| w.press("ctrl-shift-up", cx));
    let order: Vec<String> = blocks(cx).iter().map(|b| b.id.clone()).collect();
    assert_eq!(order, [now[0].clone(), now[2].clone(), now[1].clone()]);
    act(cx, h, |w, cx| w.press("down", cx));
    assert_eq!(selected(cx), vec![now[1].clone()]);
    act(cx, h, |w, cx| w.press("enter", cx));
    assert_eq!(editing(cx), Some(now[1].clone()));
    // Ctrl+A twice: every block, all moved by one handle.
    act(cx, h, |w, cx| w.press("ctrl-a", cx));
    act(cx, h, |w, cx| w.press("ctrl-a", cx));
    assert_eq!(selected(cx).len(), 3);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&page];
        let all =
            cleis_app::screens::page_blocks::selected_in(&n.blocks, &s.library.blocks_selected);
        assert_eq!(all.len(), 3, "a drag of any handle carries the three");
    });
    act(cx, h, |w, cx| w.press("escape", cx));

    // A click on nothing: the typing ends.
    act(cx, h, |w, cx| {
        w.click_at(
            "lib-page-scroll",
            gpui_kit::point(gpui_kit::px(4.), gpui_kit::px(4.)),
            cx,
        )
    });
    assert_eq!(editing(cx), None);

    // An address pasted over a selection: a link; the link's box applies as it is typed.
    act(cx, h, |w, cx| w.click(format!("blk-text-{}", ids[0]), cx));
    let input = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.editing.as_ref().unwrap().input.clone()
    });
    cx.update(|cx| input.update(cx, |i, cx| i.set_selected_range(0..3, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
            "https://example-site.com/a".into(),
        ))
    });
    act(cx, h, |w, cx| w.press("ctrl-v", cx));
    let one = |cx: &mut TestAppContext| {
        blocks(cx)
            .into_iter()
            .find(|b| b.id == ids[0])
            .unwrap()
            .text
    };
    assert_eq!(one(cx), "[One](https://example-site.com/a)");
    cx.update(|cx| input.update(cx, |i, cx| i.set_selected_range(0..3, cx)));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.press("ctrl-k", cx));
    act(cx, h, |w, cx| w.press("ctrl-a", cx));
    act(cx, h, |w, cx| w.input("example-docs.com", cx));
    assert_eq!(
        one(cx),
        "[One](https://example-docs.com)",
        "applied without Enter"
    );
    act(cx, h, |w, cx| w.press("enter", cx));

    // Lines pasted: blocks.
    cx.update(|cx| input.update(cx, |i, cx| i.set_selected_range(3..3, cx)));
    cx.run_until_parked();
    cx.update(|cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
            " more\n- a point\n## A part".into(),
        ))
    });
    act(cx, h, |w, cx| w.press("ctrl-v", cx));
    let b = blocks(cx);
    let at = b.iter().position(|x| x.id == ids[0]).unwrap();
    assert!(b[at].text.ends_with(" more"), "{:?}", b[at].text);
    assert_eq!(b[at + 1].kind, BlockKind::Bullet);
    assert_eq!(b[at + 2].kind, BlockKind::H2);

    // "@": a contact, an item of the vault.
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.click(format!("blk-text-{}", ids[2]), cx));
    act(cx, h, |w, cx| w.press("end", cx));
    act(cx, h, |w, cx| w.input(" with @", cx));
    act(cx, h, |w, cx| w.input("cam", cx));
    assert!(window_has(cx, h, "lib-slash"));
    act(cx, h, |w, cx| w.press("enter", cx));
    let three = |cx: &mut TestAppContext| {
        blocks(cx)
            .into_iter()
            .find(|b| b.id == ids[2])
            .unwrap()
            .text
    };
    let camille = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts
            .iter()
            .find(|c| c.given == "Camille")
            .unwrap()
            .clone()
    });
    let t = three(cx);
    assert!(
        t.starts_with(&format!("Three with [{}](", camille.display_name()))
            && t.contains(&format!("contact:{})", camille.id)),
        "{t}"
    );
    act(cx, h, |w, cx| w.input("and @", cx));
    act(cx, h, |w, cx| w.input("dropb", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let dropbox = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries.iter().find(|e| e.name == "Dropbox").unwrap().id
    });
    assert!(
        three(cx).contains(&format!("entry:{dropbox})")),
        "{}",
        three(cx)
    );
    // Outside the box, a click on the mention opens the contact.
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| {
        w.click_at(
            format!("blk-text-{}", ids[2]),
            gpui_kit::point(gpui_kit::px(100.), gpui_kit::px(10.)),
            cx,
        )
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, Tab::Contacts);
        assert_eq!(s.selected_contact, Some(camille.id));
    });
    // The item of the vault, followed: the Vault, the item selected.
    let tg = cleis_core::library::Target::Entry(dropbox);
    cx.update_window(h.into(), |_, w, cx| {
        app.update(cx, |a, cx| a.follow(tg, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, Tab::Vault);
        assert_eq!(s.selected, Some(dropbox));
    });

    // A table's views: the last tab dragged before the first.
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.hover("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.click("cx-lib-tpl-project_page", cx));
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.kind == cleis_core::library::NodeKind::Table && n.views.len() > 1)
            .map(|(id, _)| *id)
            .expect("a demo table with views")
    });
    cx.update_window(h.into(), |_, w, cx| {
        app.update(cx, |a, cx| a.open_page(table, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
    let views = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&table]
                .views
                .iter()
                .map(|v| v.id.clone())
                .collect::<Vec<_>>()
        })
    };
    let before = views(cx);
    let last = before.last().unwrap().clone();
    act(cx, h, |w, cx| {
        let from = w.find(format!("lib-view-{last}")).bounds().center();
        let first = w.find(format!("lib-view-{}", before[0])).bounds();
        let to = gpui_kit::point(first.origin.x + gpui_kit::px(4.), first.center().y);
        w.drag(from, to, cx)
    });
    let after = views(cx);
    assert_eq!(after.len(), before.len());
    assert_eq!(after[0], last, "{before:?} → {after:?}");
    // 17/12/2026: the wheel over the tabs goes to the next view, then back.
    let shown = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs.library.views.get(&table.to_string()).cloned()
        })
    };
    let wheel = |cx: &mut TestAppContext, y: f32| {
        act(cx, h, |w, cx| {
            w.scroll(
                format!("lib-views-x-{table}"),
                gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., y)),
                cx,
            )
        })
    };
    let first = shown(cx).unwrap_or_else(|| after[0].clone());
    wheel(cx, -1.);
    let next = shown(cx).expect("a view picked");
    assert_ne!(next, first, "the wheel went to another view");
    wheel(cx, 1.);
    assert_eq!(shown(cx), Some(first), "and back");
}

/// Scenario (D-156): "#" names a project (a row of a project table) in a page; the Project of a
/// task is chosen among the same projects; a mention's card shows under the pointer.
#[gpui_kit::test]
fn projects_by_hash_and_in_the_task_form(cx: &mut TestAppContext) {
    use cleis_core::library::NodeKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let home = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    // A project page with its table of projects; a project in it.
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{home}"), cx));
    act(cx, h, |w, cx| w.hover("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.click("cx-lib-tpl-project_page", cx));
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.kind == NodeKind::Table)
            .map(|(id, _)| *id)
            .unwrap()
    });
    let row = app
        .update(cx, |a, cx| {
            let r = a.new_row(table, vec![], cx)?;
            a.lib_change(r, |d| d.set_title("Rebrand"), cx);
            Some(r)
        })
        .unwrap();
    cx.run_until_parked();
    // A page: "#reb" lists it; Enter names it.
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{home}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Plan", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    act(cx, h, |w, cx| w.input("See #", cx));
    act(cx, h, |w, cx| w.input("reb", cx));
    assert!(window_has(cx, h, "mention-0"));
    act(cx, h, |w, cx| w.press("enter", cx));
    let text = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page].blocks[0].text.clone()
    });
    assert!(text.starts_with("See [Rebrand]("), "{text}");
    assert!(text.contains(&format!("page:{row})")), "{text}");
    // "# " at the start of a line stays a heading's shortcut.
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("#", cx));
    assert!(!window_has(cx, h, "lib-slash"));
    act(cx, h, |w, cx| w.input(" Part", cx));
    let kinds: Vec<_> = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page]
            .blocks
            .iter()
            .map(|b| b.kind)
            .collect()
    });
    assert_eq!(kinds[1], cleis_core::library::BlockKind::H1);
    // Its card: the project, its table.
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::page_blocks::mention_card(s, cleis_core::library::Target::Page(row))
            .map(|c| (c.title, c.lines))
    });
    let (title, lines) = card.expect("a card");
    assert_eq!(title, "Rebrand");
    assert!(lines.iter().any(|(k, _)| *k == "In"));

    // The Calendar: a new task, its Project chosen among the same projects.
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    cx.update_window(h.into(), |_, w, cx| {
        app.update(cx, |a, cx| {
            a.open_new_on(cleis_app::screens::agenda::FormKind::Task, None, w, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.input("Brief the team", cx));
    act(cx, h, |w, cx| w.click("form-project", cx));
    act(cx, h, |w, cx| w.input("rebr", cx));
    assert!(!window_has(cx, h, "project-none"), "no None line");
    act(cx, h, |w, cx| w.click("project-0", cx));
    // The project chosen, clicked again in the menu, is taken off; chosen again.
    act(cx, h, |w, cx| w.click("form-project", cx));
    assert!(window_has(cx, h, "project-off"), "its × under the pointer");
    act(cx, h, |w, cx| w.click("project-0", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.agenda.form.as_ref().unwrap().page, None);
    });
    act(cx, h, |w, cx| w.click("form-project", cx));
    act(cx, h, |w, cx| w.input("rebr", cx));
    act(cx, h, |w, cx| w.click("project-0", cx));
    act(cx, h, |w, cx| w.click("form-save", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let k = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.title == "Brief the team")
            .expect("saved");
        assert_eq!(k.page, Some(row));
    });
}

/// Scenario (D-154): a template from the right-click is made at once (the Project page with its
/// table of projects); a task of the calendar tied to a page; the Library's trash emptied from
/// its right-click; a simple table's column widened; the Vault's and the Library's sections
/// folded from their icon.
#[gpui_kit::test]
fn library_templates_trash_and_folds(cx: &mut TestAppContext) {
    use cleis_core::library::{BlockKind, NodeKind};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // The Vault: My vault folded from its icon, its folders gone; unfolded again.
    let home = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.click(format!("sp-{home}-fold"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.folded_sections.contains(&format!("sp-{home}")));
    });
    act(cx, h, |w, cx| w.click(format!("sp-{home}-fold"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.folded_sections.is_empty());
    });

    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let lib = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .map(|(id, n)| (*id, n.meta.title.clone(), n.meta.kind, n.meta.parent))
                .collect::<Vec<_>>()
        })
    };
    let before = lib(cx).len();
    // Right-click › New page › Project page: made at once, its table under it, shown in it.
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{home}"), cx));
    act(cx, h, |w, cx| w.hover("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.click("cx-lib-tpl-project_page", cx));
    assert!(!window_has(cx, h, "lib-new-dialog"));
    assert!(!window_has(cx, h, "lib-options"));
    let all = lib(cx);
    assert_eq!(all.len(), before + 2, "the page and its table");
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let table = all
        .iter()
        .find(|x| x.2 == NodeKind::Table && x.3 == Some(page))
        .expect("its table")
        .0;
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            s.library.nodes[&page]
                .blocks
                .iter()
                .any(|b| b.kind == BlockKind::TableView
                    && b.target.as_deref()
                        == Some(cleis_core::library::Target::Page(table).key().as_str()))
        );
    });
    // A task of the calendar tied to the page from its Tasks block.
    let task = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .tasks
            .iter()
            .find(|k| k.page.is_none() && k.done.is_none())
            .map(|k| (k.id, k.title.clone()))
            .unwrap()
    });
    act(cx, h, |w, cx| w.click(format!("lib-task-link-{page}"), cx));
    act(cx, h, |w, cx| w.input(&task.1, cx));
    act(cx, h, |w, cx| {
        w.click(format!("lib-task-pick-{}", task.0), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let k = s.agenda.tasks.iter().find(|k| k.id == task.0).unwrap();
        assert_eq!(k.page, Some(page));
    });
    assert!(window_has(cx, h, &format!("lib-task-{}", task.0)));
    // A simple table: its first column widened by dragging its edge.
    app.update(cx, |a, cx| {
        let g = cleis_core::library::PageDoc::new_grid(2, 2);
        let gid = g.id.clone();
        a.lib_change(page, |d| d.insert(cleis_core::library::Place::End, &g), cx);
        if let Phase::Main(s) = &mut a.phase {
            s.library.grid_resize = Some((page, gid, 0, 100., vec![180., 180.], 180.));
        }
        a.grid_resize_move(160., cx);
        a.grid_resize_end(cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let g = s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Grid)
            .unwrap();
        assert_eq!(g.view.as_deref(), Some("240,180"));
    });
    // A Library section folded from its icon (mockup 84d: it holds pages).
    act(cx, h, |w, cx| w.click(format!("lib-sec-{home}-fold"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.folded_sections.contains(&format!("lib-sec-{home}")));
    });
    act(cx, h, |w, cx| w.click(format!("lib-sec-{home}-fold"), cx));
    // The page to the trash, then the trash emptied from its right-click.
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-trash", cx));
    act(cx, h, |w, cx| w.right_click("lib-trash", cx));
    act(cx, h, |w, cx| w.click("cx-libtrash-empty", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.library.nodes.contains_key(&page));
        assert!(!s.library.nodes.contains_key(&table), "its table with it");
    });
}

/// A small PDF of `pages` pages (a blue square on each), its cross-reference table computed.
fn tiny_pdf(pages: usize) -> Vec<u8> {
    let content = b"0 0 1 rg 20 20 100 100 re f\n";
    let mut objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {pages} >>",
            (0..pages)
                .map(|i| format!("{} 0 R", 4 + i))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        format!(
            "<< /Length {} >>\nstream\n{}endstream",
            content.len(),
            String::from_utf8_lossy(content)
        ),
    ];
    for _ in 0..pages {
        objs.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 3 0 R >>".into());
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut at = vec![];
    for (i, o) in objs.iter().enumerate() {
        at.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for a in at {
        out.extend_from_slice(format!("{a:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// Scenario (D-157, lot 4): files and a folder dropped on a page are kept encrypted in pieces of
/// 4 MiB, shown as blocks in the page and in the folder's list; the viewer shows an image, a PDF's
/// pages, a text, a spreadsheet and a Word document, the arrows going from one to the next; a
/// file's block shown as a line; the protection set on a folder from its right-click and in
/// Settings › Library files, what is under it following; the trash emptied: the pieces erased.
#[gpui_kit::test]
fn library_files_upload_view_and_protect(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::{Content, UploadTo, protection_of, sealed_of};
    use cleis_core::library::{BlockKind, NodeKind, Protection, Target};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    // The files dropped: an image, a PDF, a text, a sheet, a Word document, 9 MiB of data (three
    // pieces) and a folder with one file in it.
    let src = tempfile::tempdir().unwrap();
    let mut png = vec![];
    image::RgbaImage::from_pixel(8, 6, image::Rgba([40, 120, 220, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    std::fs::write(src.path().join("photo.png"), &png).unwrap();
    std::fs::write(src.path().join("brief.pdf"), tiny_pdf(3)).unwrap();
    std::fs::write(src.path().join("notes.txt"), "Kick-off on Monday\nRoom 2").unwrap();
    std::fs::write(
        src.path().join("budget.csv"),
        "Item,Cost\nPrint,120\nVenue,800\n",
    )
    .unwrap();
    let mut docx = vec![];
    {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut docx));
        z.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        std::io::Write::write_all(
            &mut z,
            br#"<w:document><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Contract</w:t></w:r></w:p><w:p><w:r><w:t>Signed by both.</w:t></w:r></w:p></w:body></w:document>"#,
        )
        .unwrap();
        z.finish().unwrap();
    }
    std::fs::write(src.path().join("contract.docx"), &docx).unwrap();
    let big: Vec<u8> = (0..9u32 << 20)
        .map(|i| (i.wrapping_mul(2654435761) >> 24) as u8)
        .collect();
    std::fs::write(src.path().join("data.bin"), &big).unwrap();
    std::fs::create_dir(src.path().join("Papers")).unwrap();
    std::fs::write(src.path().join("Papers").join("id.txt"), "ID card").unwrap();
    std::fs::write(src.path().join(".hidden"), "not taken").unwrap();

    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Kick-off", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let names = [
        "brief.pdf",
        "budget.csv",
        "contract.docx",
        "data.bin",
        "notes.txt",
        "photo.png",
        "Papers",
        ".hidden",
    ];
    let paths = names.iter().map(|n| src.path().join(n)).collect();
    app.update(cx, |a, cx| {
        a.upload_paths(
            UploadTo {
                space,
                parent: Some(page),
                blocks: Some((page, None)),
            },
            paths,
            cx,
        )
    });
    cx.run_until_parked();
    // Seven files and a folder under the page; the hidden file left out; the six dropped on the
    // page shown in it, in their order, the folder's file not.
    let (files, folder, blocks) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let mut files = std::collections::HashMap::new();
        let mut folder = None;
        for (id, n) in &s.library.nodes {
            match n.meta.kind {
                NodeKind::File => {
                    files.insert(n.meta.title.clone(), *id);
                }
                NodeKind::Folder if n.meta.title == "Papers" => folder = Some(*id),
                _ => {}
            }
        }
        assert!(
            s.library.files.uploads.is_empty(),
            "the uploads line is gone"
        );
        (
            files,
            folder.unwrap(),
            s.library.nodes[&page].blocks.clone(),
        )
    });
    assert_eq!(files.len(), 7, "{files:?}");
    assert!(!files.contains_key(".hidden"));
    let id_card = files["id.txt"];
    let file_blocks: Vec<_> = blocks
        .iter()
        .filter(|b| b.kind == BlockKind::File)
        .map(|b| b.target.clone().unwrap())
        .collect();
    let want: Vec<String> = names[..6]
        .iter()
        .map(|n| Target::Page(files[*n]).key())
        .collect();
    assert_eq!(file_blocks, want);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.nodes[&id_card].meta.parent, Some(folder));
        assert_eq!(s.library.nodes[&folder].meta.parent, Some(page));
        // 9 MiB: three pieces, each sealed (not the plain bytes), read back whole and checked.
        let data = files["data.bin"];
        let info = s.library.nodes[&data].meta.file.clone().unwrap();
        assert_eq!((info.size, info.chunks), (big.len() as u64, 3));
        let (_, sealed) = s.vault.sealed_blob(data, 0).unwrap().unwrap();
        assert!(!sealed.windows(64).any(|w| w == &big[..64]));
        let back = cleis_app::screens::lib_files::open_sealed(sealed_of(s, data).unwrap()).unwrap();
        assert!(back == big);
    });

    // The viewer: the image first, then the arrows through the page's files (their order).
    let content = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.files.viewer.as_ref().map(|v| {
                let what = match &v.content {
                    Content::Loading => "loading".to_string(),
                    Content::Image(_) => "image".into(),
                    Content::Pdf(p, n) => format!("pdf {}/{n}", p.len()),
                    Content::Text(t) => format!("text {t}"),
                    Content::Sheet(sh) => format!("sheet {}", sh[0].1.len()),
                    Content::Word(d) => format!("doc {}", d.doc.blocks.len()),
                    Content::Slides(d) => format!("deck {}", d.deck.slides.len()),
                    Content::Media(d) => format!("media {:.1}", d.info.duration),
                    Content::System => "system".into(),
                    Content::Error(e) => format!("error {e}"),
                    Content::PdfText(_) => "pdf text".into(),
                };
                (v.file, what)
            })
        })
    };
    let block_of = |name: &str| {
        let key = Target::Page(files[name]).key();
        blocks
            .iter()
            .find(|b| b.target.as_deref() == Some(key.as_str()))
            .unwrap()
            .id
            .clone()
    };
    // 03/12/2026: only the picture opens it.
    let pic = block_of("photo.png");
    cx.run_until_parked();
    let target = if window_has(cx, h, &format!("blk-img-box-{pic}")) {
        format!("blk-img-box-{pic}")
    } else {
        format!("blk-file-{pic}")
    };
    let corner = gpui_kit::point(gpui_kit::px(6.), gpui_kit::px(6.));
    // Down the page to the picture (the test window is small).
    act(cx, h, |w, cx| {
        w.scroll(
            "lib-page-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-400.))),
            cx,
        )
    });
    act(cx, h, |w, cx| w.click_at(target.clone(), corner, cx));
    cx.run_until_parked();
    assert_eq!(content(cx), Some((files["photo.png"], "image".into())));
    assert!(window_has(cx, h, "lib-viewer"));
    // A window over the page; ⤢ makes it the whole window, and back.
    assert!(window_has(cx, h, "viewer-window"));
    // The window grows to the whole view (a spring, 03/12/2026), then back.
    let widths = |cx: &mut TestAppContext| {
        cx.update_window(h.into(), |_, w, _| {
            let all = f32::from(w.find("lib-viewer").bounds().size.width);
            let win = f32::from(w.find("viewer-window").bounds().size.width);
            (win, all)
        })
        .unwrap()
    };
    let (small, all) = widths(cx);
    assert!(small < all - 40., "{small} {all}");
    act(cx, h, |w, cx| w.click("viewer-full", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    let (wide, all) = widths(cx);
    assert!((wide - all).abs() < 1., "{wide} {all}");
    act(cx, h, |w, cx| w.click("viewer-full", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    assert!((widths(cx).0 - small).abs() < 1.);
    // Zoom by its slider, then fitted to the view again.
    let zoom = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.library.files.viewer.as_ref().and_then(|v| v.zoom),
            _ => None,
        })
    };
    assert_eq!(zoom(cx), None, "fitted by default");
    act(cx, h, |w, cx| {
        let b = w.find("viewer-zoom").bounds();
        let from = b.center();
        let to = gpui_kit::point(b.origin.x + b.size.width - gpui_kit::px(2.), from.y);
        w.drag(from, to, cx)
    });
    assert!(zoom(cx).is_some_and(|z| z > 3.), "{:?}", zoom(cx));
    act(cx, h, |w, cx| w.click("viewer-fit", cx));
    assert_eq!(zoom(cx), None);
    // The photo is the last of the page's files: → stays on it, ← goes back through the others.
    act(cx, h, |w, cx| w.press("right", cx));
    assert_eq!(content(cx).unwrap().0, files["photo.png"]);
    let mut seen = std::collections::HashMap::new();
    for _ in 0..5 {
        act(cx, h, |w, cx| w.press("left", cx));
        cx.run_until_parked();
        let (f, what) = content(cx).unwrap();
        seen.insert(f, what);
    }
    assert_eq!(seen[&files["brief.pdf"]], "pdf 3/3");
    assert_eq!(seen[&files["notes.txt"]], "text Kick-off on Monday\nRoom 2");
    assert_eq!(seen[&files["budget.csv"]], "sheet 3");
    assert_eq!(seen[&files["contract.docx"]], "doc 2");
    assert_eq!(
        seen[&files["data.bin"]], "system",
        "no viewer: the computer's app"
    );
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(content(cx).is_none());
    assert!(!window_has(cx, h, "lib-viewer"));
    // A click beside the document closes it too (03/12/2026).
    let target = if window_has(cx, h, &format!("blk-img-box-{pic}")) {
        format!("blk-img-box-{pic}")
    } else {
        format!("blk-file-{pic}")
    };
    act(cx, h, |w, cx| w.click_at(target, corner, cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, "lib-viewer"));
    act(cx, h, |w, cx| {
        w.click_at(
            "lib-viewer",
            gpui_kit::point(gpui_kit::px(8.), gpui_kit::px(8.)),
            cx,
        )
    });
    assert!(content(cx).is_none(), "the veil closes it");
    cx.run_until_parked();
    let menu_before = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.ctx.is_some(),
        _ => false,
    });
    assert!(!menu_before);

    // An image made narrower by its right edge: its width kept with its block.
    let photo = block_of("photo.png");
    cx.run_until_parked();
    act(cx, h, |w, cx| w.hover(format!("blk-img-box-{photo}"), cx));
    act(cx, h, |w, cx| {
        let edge = w.find(format!("blk-img-edge-{photo}")).bounds();
        let from = edge.center();
        let to = gpui_kit::point(from.x - gpui_kit::px(120.), from.y);
        w.drag(from, to, cx)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.render_frame(cx));
    let (view, shown) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let b = s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.id == photo)
            .unwrap()
            .clone();
        (b.view.clone(), s.library.files.resizing.clone())
    });
    assert!(shown.is_none(), "the drag ended");
    let w: f32 = view
        .as_deref()
        .and_then(|v| v.strip_prefix("w:"))
        .and_then(|v| v.parse().ok())
        .expect("a width kept");
    assert!((80. ..1000.).contains(&w), "{w}");
    // Mockup 59l: centred on its line from the bar over it; its width kept.
    act(cx, h, |w, cx| w.hover(format!("blk-img-box-{photo}"), cx));
    act(cx, h, |w, cx| w.click(format!("blk-align-c-{photo}"), cx));
    let view = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.id == photo)
            .and_then(|b| b.view.clone())
    });
    assert_eq!(
        cleis_app::screens::lib_files::img_view(view.as_deref()),
        (Some(w), 'c'),
        "{view:?}"
    );
    assert!(content(cx).is_none(), "the bar does not open the viewer");
    // Dragged sideways to the right third of the line: placed right.
    act(cx, h, |w, cx| {
        let pic = w.find(format!("blk-img-box-{photo}")).bounds();
        let line = w.find(format!("blk-file-{photo}")).bounds();
        let from = pic.center();
        let to = gpui_kit::point(line.origin.x + line.size.width - gpui_kit::px(10.), from.y);
        w.drag(from, to, cx)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.render_frame(cx));
    let view = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.id == photo)
            .and_then(|b| b.view.clone())
    });
    assert_eq!(
        cleis_app::screens::lib_files::img_view(view.as_deref()).1,
        'r',
        "{view:?}"
    );
    assert!(content(cx).is_none(), "a drag does not open the viewer");

    // A file's block shown as a line, then its preview again (its right-click).
    assert!(content(cx).is_none(), "no viewer open after the drag");
    // Back up the page (scrolled down to the picture above).
    act(cx, h, |w, cx| {
        w.scroll(
            "lib-page-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(400.))),
            cx,
        )
    });
    let pdf_block = block_of("brief.pdf");
    let view_of = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page]
                .blocks
                .iter()
                .find(|b| b.id == pdf_block)
                .unwrap()
                .view
                .clone()
        })
    };
    act(cx, h, |w, cx| {
        w.right_click(format!("blk-file-{pdf_block}"), cx)
    });
    cx.run_until_parked();
    // Mockup 64j: a file put in a page is a card; Show as › Thumbnail, then Preview; the next
    // file put in a page takes the last one chosen.
    assert_eq!(view_of(cx).as_deref(), Some("card"));
    act(cx, h, |w, cx| w.click("cx-blk-file-thumb", cx));
    assert_eq!(view_of(cx).as_deref(), Some("thumb"));
    act(cx, h, |w, cx| {
        w.right_click(format!("blk-file-{pdf_block}"), cx)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("cx-blk-file-preview", cx));
    assert_eq!(view_of(cx).as_deref(), None);
    let kept = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.prefs.library.file_show.clone(),
        _ => String::new(),
    });
    assert_eq!(kept, "preview");

    // Dropped above the page's first block (the line drawn there): it comes first.
    std::fs::write(src.path().join("cover.png"), &png).unwrap();
    let first = blocks[0].id.clone();
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.library.files.drop_at = Some((page, first, cleis_app::screens::page_blocks::Side::Above));
        a.import_paths(space, Some(page), vec![src.path().join("cover.png")], cx);
    });
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let b0 = &s.library.nodes[&page].blocks[0];
        assert_eq!(b0.kind, BlockKind::File);
        let Some(Target::Page(f)) = b0.target.as_deref().and_then(Target::parse) else {
            panic!()
        };
        assert_eq!(s.library.nodes[&f].meta.title, "cover.png");
    });

    // A file's block deleted: the file goes to the trash, out of the viewer's list; Ctrl+Z
    // brings both back; deleted again, the emptied trash erases its pieces (D-157).
    let notes = files["notes.txt"];
    let trashed = |cx: &mut TestAppContext, id| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&id].meta.trashed.is_some()
        })
    };
    // Down to it: the cover above pushes it below the test window.
    let notes_block = format!("blk-file-{}", block_of("notes.txt"));
    for _ in 0..8 {
        let seen = cx
            .update_window(h.into(), {
                let id = gpui_kit::SharedString::from(notes_block.clone());
                move |_, w, _| w.try_find(id).is_some_and(|e| e.visible())
            })
            .unwrap();
        if seen {
            break;
        }
        act(cx, h, |w, cx| {
            w.scroll(
                "lib-page-scroll",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(-150.),
                )),
                cx,
            )
        });
    }
    // Mockup 75d: a text file is a window on it now, taller: all of it in sight.
    act(cx, h, |w, cx| {
        w.scroll(
            "lib-page-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-300.))),
            cx,
        )
    });
    act(cx, h, |w, cx| w.right_click(notes_block.clone(), cx));
    act(cx, h, |w, cx| w.click("cx-blk-delete", cx));
    assert!(
        trashed(cx, notes),
        "its block gone, the file is in the trash"
    );
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let list = cleis_app::screens::lib_files::siblings(s, files["photo.png"]);
        assert!(!list.contains(&notes) && list.len() == 6, "{list:?}");
    });
    app.update(cx, |a, cx| {
        a.lib_undo(false, cx);
    });
    assert!(!trashed(cx, notes), "Ctrl+Z: back with its block");
    // Down to it: the cover above pushes it below the test window.
    let notes_block = format!("blk-file-{}", block_of("notes.txt"));
    for _ in 0..8 {
        let seen = cx
            .update_window(h.into(), {
                let id = gpui_kit::SharedString::from(notes_block.clone());
                move |_, w, _| w.try_find(id).is_some_and(|e| e.visible())
            })
            .unwrap();
        if seen {
            break;
        }
        act(cx, h, |w, cx| {
            w.scroll(
                "lib-page-scroll",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(-150.),
                )),
                cx,
            )
        });
    }
    // Mockup 75d: a text file is a window on it now, taller: all of it in sight.
    act(cx, h, |w, cx| {
        w.scroll(
            "lib-page-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-300.))),
            cx,
        )
    });
    act(cx, h, |w, cx| w.right_click(notes_block.clone(), cx));
    act(cx, h, |w, cx| w.click("cx-blk-delete", cx));
    assert!(trashed(cx, notes));
    // Restored from the trash: a block of its own at the end of the page.
    app.update(cx, |a, cx| a.restore_page(notes, cx));
    assert!(!trashed(cx, notes));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let key = Target::Page(notes).key();
        let last = s.library.nodes[&page].blocks.last().unwrap();
        assert_eq!(last.target.as_deref(), Some(key.as_str()));
    });
    let blocks = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page].blocks.clone()
    });
    let block_of = |name: &str| {
        let key = Target::Page(files[name]).key();
        blocks
            .iter()
            .find(|b| b.target.as_deref() == Some(key.as_str()))
            .unwrap()
            .id
            .clone()
    };
    // Down to it: the cover above pushes it below the test window.
    let notes_block = format!("blk-file-{}", block_of("notes.txt"));
    for _ in 0..8 {
        let seen = cx
            .update_window(h.into(), {
                let id = gpui_kit::SharedString::from(notes_block.clone());
                move |_, w, _| w.try_find(id).is_some_and(|e| e.visible())
            })
            .unwrap();
        if seen {
            break;
        }
        act(cx, h, |w, cx| {
            w.scroll(
                "lib-page-scroll",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(-150.),
                )),
                cx,
            )
        });
    }
    // Mockup 75d: a text file is a window on it now, taller: all of it in sight.
    act(cx, h, |w, cx| {
        w.scroll(
            "lib-page-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-300.))),
            cx,
        )
    });
    act(cx, h, |w, cx| w.right_click(notes_block.clone(), cx));
    act(cx, h, |w, cx| w.click("cx-blk-delete", cx));
    app.update(cx, |a, cx| a.empty_lib_trash(cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.library.nodes.contains_key(&notes));
        assert!(
            s.vault.sealed_blob(notes, 0).unwrap().is_none(),
            "pieces erased"
        );
    });

    // Protection: Readable by default; the folder set to Encrypted from its right-click, its file
    // following; the page set to Encrypted in Settings › Library files, then back.
    let prot = |cx: &mut TestAppContext, id| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            protection_of(s, id)
        })
    };
    assert_eq!(prot(cx, id_card).0, Protection::Readable);
    act(cx, h, |w, cx| w.click(format!("lib-node-{page}"), cx));
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.prefs.library.open.insert(page.to_string());
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.right_click(format!("lib-node-{folder}"), cx)
    });
    act(cx, h, |w, cx| w.hover("cx-lib-protection", cx));
    act(cx, h, |w, cx| w.click("cx-prot-encrypted", cx));
    assert_eq!(prot(cx, id_card), (Protection::Encrypted, Some(folder)));
    assert_eq!(prot(cx, files["budget.csv"]).0, Protection::Readable);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.toast = None;
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Library files", cx));
    assert!(window_has(cx, h, &format!("set-prot-{page}-e")));
    act(cx, h, |w, cx| w.click(format!("set-prot-{page}-e"), cx));
    assert_eq!(
        prot(cx, files["budget.csv"]),
        (Protection::Encrypted, Some(page))
    );
    act(cx, h, |w, cx| w.click(format!("set-prot-{page}-r"), cx));
    // Mockup 87b: Encrypted → Readable asks first.
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    assert_eq!(
        prot(cx, files["budget.csv"]),
        (Protection::Readable, Some(page))
    );
    assert_eq!(
        prot(cx, id_card).0,
        Protection::Encrypted,
        "the folder keeps its own"
    );

    // The page in the trash, the trash emptied: the pieces of its files erased from the vault.
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    app.update(cx, |a, cx| a.trash_page(page, cx));
    app.update(cx, |a, cx| a.empty_lib_trash(cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        for id in files.values() {
            assert!(
                s.vault.sealed_blob(*id, 0).unwrap().is_none(),
                "pieces erased"
            );
        }
        assert!(!s.library.nodes.contains_key(&files["data.bin"]));
    });
}

/// Mockup 88a (D-297): Settings › Example Studio › Stack: what is kept at the top of Stack has
/// its line; an admin sets one Encrypted, then what is made in the organization; Private keeps
/// its own choice. A member who is not an admin sees the choices greyed (no click).
#[gpui_kit::test]
fn organization_stack_protection(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::{protection_of, space_protection};
    use cleis_core::library::{NodeKind, Protection};
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::library(s);
        s.tab = cleis_app::app::Tab::Settings;
        s.settings_page = cleis_app::screens::settings::ORG_STACK;
        cx.notify();
    });
    act(cx, h, |_, _| {});
    // A table at the top of the organization's Stack, and a folder.
    let (space, table, folder) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let space = cleis_app::screens::library::sections(s)
            .into_iter()
            .map(|x| x.0)
            .find(|sp| cleis_app::screens::lib_files::org_of_library(s, *sp).is_some())
            .expect("the organization's Stack");
        let top = |k: NodeKind| {
            s.library
                .nodes
                .iter()
                .find(|(_, n)| {
                    n.space == space
                        && n.meta.parent.is_none()
                        && n.meta.kind == k
                        && n.meta.protection.is_none()
                        && n.meta.trashed.is_none()
                })
                .map(|(id, _)| *id)
        };
        (
            space,
            top(NodeKind::Table).expect("a table"),
            top(NodeKind::Folder),
        )
    });
    assert!(window_has(cx, h, "org-files-default-r"));
    assert!(
        window_has(cx, h, &format!("set-prot-{table}-e")),
        "its own line"
    );
    if let Some(f) = folder {
        assert!(window_has(cx, h, &format!("set-prot-{f}-e")));
    }
    let prot = |cx: &mut TestAppContext, id| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            protection_of(s, id)
        })
    };
    assert_eq!(
        prot(cx, table),
        (Protection::Readable, None),
        "Readable by default"
    );
    reveal(cx, h, &format!("set-prot-{table}-e"));
    act(cx, h, |w, cx| w.click(format!("set-prot-{table}-e"), cx));
    assert_eq!(prot(cx, table), (Protection::Encrypted, Some(table)));
    // What is made in the organization: Encrypted, kept in its shared record.
    reveal(cx, h, "org-files-default-e");
    act(cx, h, |w, cx| w.click("org-files-default-e", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(space_protection(s, space), Protection::Encrypted);
        assert_eq!(
            space_protection(s, s.vault.home_space()),
            Protection::Readable,
            "Private keeps its own"
        );
        let kept = s.vault.shared_labels().unwrap();
        assert!(kept.iter().any(|x| x.space == space && x.encrypt_new()));
        assert!(
            kept.iter().all(|x| x.labels().next().is_none()),
            "no label made"
        );
    });
    if let Some(f) = folder {
        assert_eq!(
            prot(cx, f),
            (Protection::Encrypted, None),
            "follows the organization"
        );
    }
    // A member who is not an admin: the same page, nothing changes on a click.
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let o = s.org.as_mut().unwrap();
        if let Some(st) = o.state.as_mut() {
            st.me.role = "nobody".into();
        }
        cx.notify();
    });
    act(cx, h, |_, _| {});
    reveal(cx, h, "org-files-default-r");
    act(cx, h, |w, cx| w.click("org-files-default-r", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.org.as_ref().unwrap().can(cleis_core::org::Perm::Manage));
        assert_eq!(space_protection(s, space), Protection::Encrypted);
    });
}

/// Contacts' folders (30/11/2026): a folder made in the sidebar, a contact dragged onto it, the
/// folder named again from its right-click, then deleted: its contacts back in My contacts.
#[gpui_kit::test]
fn contact_folders_drag_rename_delete(cx: &mut TestAppContext) {
    use cleis_app::screens::contacts::ContactFilter;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    act(cx, h, |w, cx| w.click("new-folder", cx));
    act(cx, h, |w, cx| w.input("Actors", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let (folder, mine, camille) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s
            .spaces
            .iter()
            .find(|x| x.for_contacts && x.name == "Actors")
            .unwrap()
            .id;
        let m = s
            .spaces
            .iter()
            .find(|x| x.for_contacts && x.kind == cleis_store::SpaceKind::Personal)
            .unwrap()
            .id;
        let c = s.contacts.iter().find(|c| c.given == "Camille").unwrap().id;
        (f, m, c)
    });
    let space_of = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.contacts
                .iter()
                .find(|c| c.given == "Camille")
                .unwrap()
                .space
        })
    };
    act(cx, h, |w, cx| w.click("cf-mine", cx));
    act(cx, h, |w, cx| {
        let from = w.find(format!("c-{camille}")).bounds().center();
        let to = w.find(format!("cf-folder-{folder}")).bounds().center();
        w.drag(from, to, cx)
    });
    assert_eq!(space_of(cx), folder, "dropped on the folder");
    // Named again in place.
    act(cx, h, |w, cx| {
        w.right_click(format!("cf-folder-{folder}"), cx)
    });
    act(cx, h, |w, cx| w.click("cx-rename", cx));
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("Voice actors", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            s.spaces
                .iter()
                .any(|x| x.id == folder && x.name == "Voice actors")
        );
    });
    // Deleted: Camille is back in My contacts.
    act(cx, h, |w, cx| w.click(format!("cf-folder-{folder}"), cx));
    act(cx, h, |w, cx| {
        w.right_click(format!("cf-folder-{folder}"), cx)
    });
    act(cx, h, |w, cx| w.click("cx-delete-folder", cx));
    assert!(window_has(cx, h, "folder-ok"));
    act(cx, h, |w, cx| w.click("folder-ok", cx));
    assert_eq!(space_of(cx), mine);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.spaces.iter().any(|x| x.id == folder));
        assert_eq!(s.contacts_ui.filter, ContactFilter::All);
    });
    // My contacts itself has no Delete.
    act(cx, h, |w, cx| w.right_click("cf-mine", cx));
    assert!(!window_has(cx, h, "cx-delete-folder"));
}

/// From Cleis (30/11/2026): a layer turned off in Settings › Calendar leaves the sidebar's list
/// and the calendar; a Library table with dates (the Social media planning) is a layer of its
/// own, ticked in the sidebar, its rows on their days, a click opening the row's page.
#[gpui_kit::test]
fn calendar_layers_from_settings_and_tables(cx: &mut TestAppContext) {
    use cleis_core::work::MarkKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    // The demo's Library (its Social media planning).
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let kinds = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let now = cleis_app::screens::agenda::today();
            let mut k: Vec<MarkKind> = cleis_app::screens::agenda::marks(s, now - 190, now + 190)
                .into_iter()
                .map(|m| m.kind)
                .collect();
            k.dedup();
            k
        })
    };
    // From Cleis starts folded (01/12/2026): unfolded by its heading.
    assert!(!window_has(cx, h, "layer-birthdays"));
    act(cx, h, |w, cx| w.click("cal-sec-cleis", cx));
    // Its unrolling clips its rows (real time) until the mark is gone (D-190): let it finish.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    // Birthdays ticked in the sidebar, then turned off in Settings: gone from both.
    assert!(window_has(cx, h, "layer-birthdays"));
    let on = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.prefs.calendar.birthdays
    });
    if !on {
        act(cx, h, |w, cx| w.click("layer-birthdays", cx));
    }
    assert!(kinds(cx).contains(&MarkKind::Birthday));
    act(cx, h, |w, cx| w.click("cal-layers-settings", cx));
    act(cx, h, |w, cx| w.click("set-birthdays", cx));
    assert!(!kinds(cx).contains(&MarkKind::Birthday));
    // The Social media planning is listed (its posts have dates).
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let t = cleis_app::screens::agenda::dated_tables(s);
        t.iter()
            .find(|x| x.1 == "Social media planning")
            .map(|x| x.0)
            .unwrap()
    });
    assert!(window_has(cx, h, &format!("set-table-{table}")));
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    assert!(!window_has(cx, h, "layer-birthdays"));
    // Ticked in the demo: its posts are shown; the layer hides them.
    assert!(kinds(cx).contains(&MarkKind::Row), "ticked in the demo");
    act(cx, h, |w, cx| w.click(format!("layer-table-{table}"), cx));
    assert!(!kinds(cx).contains(&MarkKind::Row));
    act(cx, h, |w, cx| w.click(format!("layer-table-{table}"), cx));
    assert!(kinds(cx).contains(&MarkKind::Row));
    // Turned off in Settings: out of the list and the calendar.
    act(cx, h, |w, cx| w.click("cal-layers-settings", cx));
    reveal(cx, h, &format!("set-table-{table}"));
    act(cx, h, |w, cx| w.click(format!("set-table-{table}"), cx));
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    assert!(!window_has(cx, h, &format!("layer-table-{table}")));
    assert!(!kinds(cx).contains(&MarkKind::Row));
    // Back on: listed and ticked; a row's line opens its page in the Library.
    act(cx, h, |w, cx| w.click("cal-layers-settings", cx));
    reveal(cx, h, &format!("set-table-{table}"));
    act(cx, h, |w, cx| w.click(format!("set-table-{table}"), cx));
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let row = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let now = cleis_app::screens::agenda::today();
        cleis_app::screens::agenda::marks(s, now - 190, now + 190)
            .into_iter()
            .find(|m| m.kind == MarkKind::Row)
            .unwrap()
    });
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.day = row.day;
        s.prefs.calendar.span = "week".into();
        s.prefs.calendar.weekends = true;
        cx.notify();
    });
    cx.run_until_parked();
    let id = format!("mark-{}-{}", row.day, row.page.unwrap());
    assert!(window_has(cx, h, &id), "{id}");
    act(cx, h, |w, cx| w.click(id, cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, cleis_app::app::Tab::Library);
        assert_eq!(s.library.open, row.page);
    });
}

/// A table's "+" (30/11/2026): its menu opens under it, in the window, even with the table
/// scrolled sideways; the column added is in sight; the Columns panel closes on a click
/// elsewhere (not reopened by that click on its gear).
#[gpui_kit::test]
fn table_plus_menu_in_sight_and_columns_panel(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Social media planning")
            .unwrap()
            .0
    });
    act(cx, h, |w, cx| w.click(format!("lib-node-{table}"), cx));
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.scrolls
            .handle("lib-table")
            .set_offset(gpui_kit::point(gpui_kit::px(-10_000.), gpui_kit::px(0.)));
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("lib-field-add", cx));
    act(cx, h, |w, _| {
        let plus = w.find("lib-field-add").bounds();
        let menu = w.find("lib-add-field-text").bounds();
        let size = w.viewport_size();
        assert!(
            menu.right() <= size.width && menu.left() >= gpui_kit::px(0.),
            "{menu:?} in {size:?}"
        );
        assert!(
            menu.top() > plus.bottom() - gpui_kit::px(1.),
            "{menu:?} under {plus:?}"
        );
        assert!(
            (menu.right() - plus.right()).abs() < gpui_kit::px(12.),
            "right edges aligned: {menu:?} {plus:?}"
        );
    });
    act(cx, h, |w, cx| w.click("lib-add-field-text", cx));
    cx.run_until_parked();
    // The Columns panel: a click in the table closes it; its gear does not reopen it at once.
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    assert!(window_has(cx, h, "lib-table-settings-panel"));
    act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    assert!(!window_has(cx, h, "lib-table-settings-panel"));
    act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    assert!(window_has(cx, h, "lib-table-settings-panel"));
    act(cx, h, |w, cx| w.click(format!("lib-node-{table}"), cx));
    assert!(!window_has(cx, h, "lib-table-settings-panel"));
    // The title is a value typed in place; Tab keeps it and goes on to the next column, a
    // picker's too, then to the next row; its page opens from its button only.
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.scrolls
            .handle("lib-table")
            .set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)));
        cx.notify();
    });
    cx.run_until_parked();
    let (rows, cols) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&table];
        let v = cleis_app::screens::lib_table::current_view(s, table, n);
        let rows = cleis_app::screens::lib_table::view_rows(s, table, n, v);
        let cols: Vec<String> = n.fields.iter().map(|f| f.id.clone()).collect();
        (rows, cols)
    });
    let r0 = rows[0];
    act(cx, h, |w, cx| w.click(format!("lib-cell-{r0}-title"), cx));
    let editing = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let t = &s.library.table;
            (
                t.cell.as_ref().map(|c| (c.0, c.1.clone())),
                t.pick.as_ref().map(|p| (p.row, p.field.clone())),
                s.library.open,
            )
        })
    };
    assert_eq!(editing(cx).0, Some((r0, "title".to_string())));
    assert_eq!(editing(cx).2, Some(table), "not opened as a page");
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("Teaser", cx);
    });
    act(cx, h, |w, cx| w.press("tab", cx));
    let title_ix = cols.iter().position(|c| c == "title").unwrap();
    let next = cols[title_ix + 1].clone();
    let (cell, pick, _) = editing(cx);
    assert!(
        cell == Some((r0, next.clone())) || pick == Some((r0, next.clone())),
        "{cell:?} {pick:?} want {next}"
    );
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.nodes[&r0].meta.title, "Teaser");
    });
    for _ in 0..cols.len() {
        act(cx, h, |w, cx| w.press("tab", cx));
    }
    let (cell, pick, _) = editing(cx);
    let on = cell.or(pick).unwrap();
    let now = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&table];
        let v = cleis_app::screens::lib_table::current_view(s, table, n);
        cleis_app::screens::lib_table::view_rows(s, table, n, v)
    });
    let at = now.iter().position(|x| *x == r0).unwrap();
    assert_eq!(on.0, now[at + 1], "on to the next row");
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.hover(format!("lib-row-{r0}"), cx));
    act(cx, h, |w, cx| w.click(format!("lib-open-row-{r0}"), cx));
    assert_eq!(editing(cx).2, Some(r0), "its page, from its button");
}

/// Pages and folders made from a page (30/11/2026): "/page" and "/folder" make them under it,
/// named in the box that opens, their link where "/" was; one made from the tree's right-click
/// on the page is under it in the tree, not linked in its text (03/12/2026).
#[gpui_kit::test]
fn subpages_and_folders_shown_in_their_page(cx: &mut TestAppContext) {
    use cleis_core::library::{BlockKind, NodeKind, Target};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Shoot", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let made = |cx: &mut TestAppContext, title: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == title)
                .map(|(id, n)| (*id, n.meta.kind, n.meta.parent))
        })
    };
    let linked = |cx: &mut TestAppContext, id| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let key = Target::Page(id).key();
            s.library.nodes[&page]
                .blocks
                .iter()
                .any(|b| b.kind == BlockKind::Link && b.target.as_deref() == Some(key.as_str()))
        })
    };
    for (cmd, name, kind) in [
        ("/page", "Shot list", NodeKind::Page),
        ("/folder", "Rushes", NodeKind::Folder),
    ] {
        act(cx, h, |w, cx| w.click("lib-page-end", cx));
        act(cx, h, |w, cx| w.input(cmd, cx));
        act(cx, h, |w, cx| w.press("enter", cx));
        assert!(window_has(cx, h, "lib-new-name"), "{cmd}: its name asked");
        act(cx, h, |w, cx| w.input(name, cx));
        act(cx, h, |w, cx| w.press("enter", cx));
        let (id, k, parent) = made(cx, name).expect(name);
        assert_eq!((k, parent), (kind, Some(page)));
        assert!(linked(cx, id), "{name} linked in the page");
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            assert_eq!(s.library.open, Some(page), "the page stays open");
        });
        act(cx, h, |w, cx| w.press("escape", cx));
    }
    // From the tree: right-click on the page › New page.
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Call sheet", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let (id, _, parent) = made(cx, "Call sheet").unwrap();
    assert_eq!(parent, Some(page));

    // 13/12/2026 (user's request, replacing 03/12): linked in its parent too, one line, before
    // an empty last line; one Ctrl+Z takes the page and its link back.
    assert!(linked(cx, id), "linked in its parent's text");
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let blocks = &s.library.nodes[&page].blocks;
        let key = Target::Page(id).key();
        let link = blocks
            .iter()
            .find(|b| b.target.as_deref() == Some(key.as_str()))
            .unwrap();
        assert!(link.view.is_none(), "one line, not a preview");
        let last = blocks.last().unwrap();
        assert!(
            last.target.as_deref() == Some(key.as_str())
                || (last.kind == BlockKind::Text && last.text.is_empty()),
            "after what the page holds"
        );
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.click(format!("lib-node-{page}"), cx));
    // Ctrl+Z: its name typed, then the page and its link together.
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert!(linked(cx, id), "the name first");
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert!(!linked(cx, id), "Ctrl+Z: its link goes");
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            s.library.nodes[&id].meta.trashed.is_some(),
            "and the page with it"
        );
    });
}

/// Unlocks the demo vault, its Library made (`--demo` does it at start).
fn demo_open(cx: &mut TestAppContext) -> (tempfile::TempDir, WindowHandle<Root>, Entity<CleisApp>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    (dir, h, app)
}

fn open_lib_page(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    app: &Entity<CleisApp>,
    page: cleis_core::PageId,
) {
    let app = app.clone();
    cx.update_window(h.into(), move |_, w, cx| {
        app.update(cx, |a, cx| a.open_page(page, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

fn page_named(cx: &mut TestAppContext, app: &Entity<CleisApp>, title: &str) -> cleis_core::PageId {
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == title)
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("{title}"))
    })
}

/// A media folder (D-159): shown in its page as tiles, its folder browsed there and back, a
/// file previewed without leaving the page, List and Grid; opened, a folder made in it is a
/// media folder too; a collection keeps its pages and folders.
#[gpui_kit::test]
fn media_folder_in_a_page_browsed_and_opened(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let (shoot, rushes, selects, rooftop) = (
        page_named(cx, &app, "Shoot day"),
        page_named(cx, &app, "Rushes"),
        page_named(cx, &app, "Selects"),
        page_named(cx, &app, "Rooftop.jpg"),
    );
    open_lib_page(cx, h, &app, shoot);
    let block = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&shoot]
            .blocks
            .iter()
            .find(|b| b.kind == cleis_core::library::BlockKind::Folder)
            .unwrap()
            .id
            .clone()
    });
    assert!(window_has(cx, h, &format!("blk-folder-{block}")));
    assert!(window_has(cx, h, &format!("lib-tile-{selects}")));
    assert!(!window_has(cx, h, &format!("lib-tile-{rooftop}")));
    // Its folder browsed in place, then back by the path.
    act(cx, h, |w, cx| w.click(format!("lib-tile-{selects}"), cx));
    assert!(window_has(cx, h, &format!("lib-tile-{rooftop}")));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.open, Some(shoot), "the page stays open");
    });
    // A picture previewed without leaving the page.
    act(cx, h, |w, cx| w.click(format!("lib-tile-{rooftop}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.library.files.viewer.as_ref().map(|v| v.file),
            Some(rooftop)
        );
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| {
        w.click(format!("blk-folder-crumb-{block}-0"), cx)
    });
    assert!(window_has(cx, h, &format!("lib-tile-{selects}")));
    // List, then Grid again: kept by the folder.
    act(cx, h, |w, cx| {
        w.click(format!("blk-folder-view-{block}-List"), cx)
    });
    assert!(window_has(cx, h, &format!("lib-mline-{selects}")));
    let as_list = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&rushes].meta.as_list
        })
    };
    assert!(as_list(cx));
    // Mockup 64j: Thumbnails and Cards, then Preview (the big tiles) again.
    let view = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&rushes].meta.folder_view
        })
    };
    use cleis_core::library::FolderView;
    act(cx, h, |w, cx| {
        w.click(format!("blk-folder-view-{block}-Thumbnails"), cx)
    });
    assert_eq!(view(cx), FolderView::Thumbs);
    assert!(window_has(cx, h, &format!("lib-tile-{selects}")));
    act(cx, h, |w, cx| {
        w.click(format!("blk-folder-view-{block}-Cards"), cx)
    });
    assert_eq!(view(cx), FolderView::Cards);
    act(cx, h, |w, cx| {
        w.click(format!("blk-folder-view-{block}-Preview"), cx)
    });
    assert!(!as_list(cx));
    assert_eq!(view(cx), FolderView::Grid);
    // Opened in its page: a folder made there is a media folder.
    act(cx, h, |w, cx| {
        w.click(format!("blk-folder-open-{block}"), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.open, Some(rushes));
    });
    assert!(window_has(cx, h, "lib-media-drop"));
    assert!(!window_has(cx, h, "lib-folder-new-page"), "files only");
    act(cx, h, |w, cx| w.click("lib-folder-new-media", cx));
    act(cx, h, |w, cx| {
        w.input("B-roll", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = s
            .library
            .nodes
            .values()
            .find(|n| n.meta.title == "B-roll")
            .unwrap();
        assert_eq!(n.meta.parent, Some(rushes));
        assert!(n.meta.media);
    });
    // A collection: pages and folders, as before.
    let brand = page_named(cx, &app, "Brand assets");
    open_lib_page(cx, h, &app, brand);
    assert!(window_has(cx, h, "lib-folder-new-page"));
    assert!(window_has(cx, h, "lib-folder-new-folder"));
}

/// Scenario (14/12/2026, types retired): fields chosen per person. "Add a field" makes a field
/// for Camille; another contact does not show it until it is added to them from the same menu;
/// the field travels with the contact (its name and kind in `field_defs`).
#[gpui_kit::test]
fn contact_fields_chosen_per_person(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let (camille, other) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let camille = s.contacts.iter().find(|c| c.given == "Camille").unwrap().id;
        let other = s
            .contacts
            .iter()
            .find(|c| c.id != camille && c.kind == cleis_core::contact::ContactKind::Person)
            .unwrap()
            .id;
        (camille, other)
    });
    let down = |cx: &mut TestAppContext| {
        act(cx, h, |w, cx| {
            w.scroll(
                "contact-body",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(-3000.),
                )),
                cx,
            )
        })
    };
    act(cx, h, |w, cx| contact_click(w, format!("c-{camille}"), cx));
    down(cx);
    act(cx, h, |w, cx| w.click("ct-add-field", cx));
    act(cx, h, |w, cx| w.click("ct-kind-Text", cx));
    act(cx, h, |w, cx| {
        w.input("Languages", cx);
        w.press("enter", cx);
    });
    let langs = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.columns
            .iter()
            .find(|c| c.name == "Languages")
            .expect("the field made")
            .id
            .clone()
    });
    down(cx);
    assert!(
        window_has(cx, h, &format!("ccustom-{}", langs.0)),
        "shown on Camille"
    );
    act(cx, h, |w, cx| {
        w.click(format!("ccustom-{}", langs.0), cx);
        w.input("French, English", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == camille).unwrap();
        assert_eq!(
            c.fields.get(&langs),
            Some(&cleis_core::column::Value::Text("French, English".into()))
        );
        assert!(
            c.field_defs
                .iter()
                .any(|d| d.id == langs && d.name == "Languages"),
            "the field travels with the contact"
        );
    });
    // Another person: not shown until added to them, from the same menu.
    act(cx, h, |w, cx| contact_click(w, format!("c-{other}"), cx));
    // The inspector of the contact left fades out first.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    down(cx);
    assert!(!window_has(cx, h, &format!("ccustom-{}", langs.0)));
    act(cx, h, |w, cx| w.click("ct-add-field", cx));
    act(cx, h, |w, cx| w.click(format!("ct-field-{}", langs.0), cx));
    down(cx);
    assert!(
        window_has(cx, h, &format!("ccustom-{}", langs.0)),
        "added to them"
    );
    // Left empty: gone once another contact is opened.
    act(cx, h, |w, cx| contact_click(w, format!("c-{camille}"), cx));
    act(cx, h, |w, cx| contact_click(w, format!("c-{other}"), cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    down(cx);
    assert!(!window_has(cx, h, &format!("ccustom-{}", langs.0)));
}

/// Mockup 80a (D-262): a day with more cards than its column holds shows "+N"; a click opens
/// the whole day over the week, the view staying; a click on × closes it.
#[gpui_kit::test]
fn calendar_full_day_plus_n(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let _ = cx.update_window(h.into(), |_, window, cx| {
        app.update(cx, |a, cx| {
            cleis_app::screens::org::demo_dialog(a, "cal-plus", window, cx);
            cx.notify();
        })
    });
    // Measured at a frame, applied at the next (the column, then its cards).
    for _ in 0..4 {
        let _ = cx.update_window(h.into(), |_, w, cx| w.render_frame(cx));
        cx.run_until_parked();
    }
    let day = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::agenda::week_of(s) + 2
    });
    let chip = format!("more-{day}");
    assert!(window_has(cx, h, &chip), "the full day shows +N");
    act(cx, h, |w, cx| w.click(chip.clone(), cx));
    assert!(window_has(cx, h, "day-list"), "the whole day over the view");
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.agenda.day_list, Some(day));
        assert_eq!(s.prefs.calendar.span, "week", "the view stays");
    });
    act(cx, h, |w, cx| w.click("day-list-close", cx));
    assert!(!window_has(cx, h, "day-list"));
}

/// Mockups 80b, 80c (D-264): Create without a title shows the orange triangle and leaves the
/// form open; a title typed removes it.
#[gpui_kit::test]
fn needed_title_triangle(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.click("new-event", cx));
    assert!(window_has(cx, h, "work-form"));
    assert!(
        !window_has(cx, h, "form-title-needed"),
        "not on a form just opened"
    );
    act(cx, h, |w, cx| w.click("form-save", cx));
    assert!(window_has(cx, h, "work-form"), "nothing saved");
    assert!(window_has(cx, h, "form-title-needed"));
    act(cx, h, |w, cx| w.input("Review — Example Hotels", cx));
    assert!(!window_has(cx, h, "form-title-needed"));
    act(cx, h, |w, cx| w.click("form-save", cx));
    assert!(!window_has(cx, h, "work-form"));
    // An item without a name: the triangle in its inspector.
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    let id = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries[0].id
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.entries[0].name.clear();
            s.selected = Some(id);
        }
        cx.notify();
    });
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "edit-name-needed"));
}

/// Mockup 79d (D-259): a problem ignored leaves the list for the folded "Ignored" section,
/// kept with its password's date; "Stop ignoring" brings it back.
#[gpui_kit::test]
fn health_problem_ignored_and_back(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    act(cx, h, |w, cx| w.click("st-weak", cx));
    let weak = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (findings, _) = cleis_core::health::scan(
            &s.entries,
            &cleis_core::health::Policy::default(),
            cleis_core::now(),
        );
        findings
            .iter()
            .filter(|f| {
                f.issues == vec![cleis_core::health::Issue::Weak]
                    || f.issues
                        == vec![
                            cleis_core::health::Issue::Weak,
                            cleis_core::health::Issue::NoTwoFactor,
                        ]
            })
            .map(|f| f.entry)
            .collect::<Vec<_>>()
    });
    let id = *weak
        .iter()
        .find(|x| window_has(cx, h, &format!("hline-{x}")))
        .expect("a weak line");
    act(cx, h, |w, cx| w.click(format!("hignore-{id}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let x = &s.prefs.health_ignored[&id.to_string()];
        assert_eq!(x.kinds, vec!["weak".to_owned()]);
    });
    assert!(
        !window_has(cx, h, &format!("hline-{id}")),
        "out of the list"
    );
    assert!(window_has(cx, h, "health-ignored"), "the Ignored section");
    assert!(!window_has(cx, h, &format!("hignored-{id}")), "folded");
    act(cx, h, |w, cx| w.click("health-ignored", cx));
    assert!(window_has(cx, h, &format!("hignored-{id}")), "unfolded");
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            s.prefs.folded_sections.contains("health-ignored-open"),
            "kept"
        );
    });
    act(cx, h, |w, cx| w.click(format!("hunignore-{id}"), cx));
    assert!(window_has(cx, h, &format!("hline-{id}")), "a problem again");
    // Ignore all, from the line's menu.
    act(cx, h, |w, cx| w.click(format!("hmore-{id}"), cx));
    act(cx, h, |w, cx| w.click("hm-ignore-all", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.prefs.health_ignored[&id.to_string()].kinds,
            vec!["all".to_owned()]
        );
    });
    // A new password: its problems count again.
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = s.entries.iter_mut().find(|e| e.id == id).unwrap();
        e.password_changed += 1;
        cx.notify();
    });
    act(cx, h, |_, _| {});
    assert!(
        window_has(cx, h, &format!("hline-{id}")),
        "changed since: shown"
    );
}

/// Mockups 79a, 79b (D-252): E-mail and Phone always show a box, an empty field goes away,
/// Tab goes to the next box, Address added from "Add a field"; trades like labels, apart.
#[gpui_kit::test]
fn contact_default_boxes_tab_and_trades(cx: &mut TestAppContext) {
    use cleis_core::contact_edit::Field;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let who = app.update(cx, |a, cx| {
        let id = {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.contacts
                .iter()
                .find(|c| c.kind == cleis_core::contact::ContactKind::Person)
                .unwrap()
                .id
        };
        // A person with nothing filled, and an empty row left by an older version.
        a.update_contact(
            id,
            |c| {
                c.emails.clear();
                c.phones.clear();
                c.addresses.clear();
                c.urls = vec![cleis_core::contact::Labeled::new("Work", String::new())];
                c.birthday = None;
                None
            },
            cx,
        );
        id
    });
    act(cx, h, |w, cx| contact_click(w, format!("c-{who}"), cx));
    assert!(window_has(cx, h, "edit-email-0"), "E-mail always");
    assert!(window_has(cx, h, "edit-phone-0"), "Phone always");
    assert!(!window_has(cx, h, "edit-address-0"), "no empty Address");
    assert!(!window_has(cx, h, "edit-website-0"), "no empty Website");
    assert!(!window_has(cx, h, "edit-birthday"), "no empty Birthday");
    let urls = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.contacts.iter().find(|c| c.id == who).unwrap().urls.len()
        })
    };
    assert_eq!(urls(cx), 0, "the empty row of an existing contact is gone");
    // Typed in the empty box: the first address made, no Enter needed (Tab leaves the box).
    act(cx, h, |w, _| w.activate_window());
    act(cx, h, |w, cx| {
        w.click("edit-email-0", cx);
        w.input("dana@example-mail.com", cx);
        w.press("tab", cx);
    });
    let focused = |cx: &mut TestAppContext, f: Field| {
        cx.update_window(h.into(), |_, w, cx| {
            app.update(cx, |a, cx| {
                let Phase::Main(s) = &a.phase else { panic!() };
                s.contacts_ui.editor.as_ref().is_some_and(|ed| {
                    ed.inputs.get(&f).is_some_and(|i| {
                        gpui_kit::Focusable::focus_handle(i.read(cx), cx).is_focused(w)
                    })
                })
            })
        })
        .unwrap()
    };
    assert!(focused(cx, Field::Phone(0)), "Tab goes to the phone");
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == who).unwrap();
        assert_eq!(c.emails.len(), 1);
        assert_eq!(c.emails[0].value, "dana@example-mail.com");
    });
    act(cx, h, |w, cx| w.press("shift-tab", cx));
    assert!(focused(cx, Field::Email(0)), "Shift+Tab goes back");
    // "Add a field" › Address: its box, then left empty, gone.
    let down = |cx: &mut TestAppContext| {
        act(cx, h, |w, cx| {
            w.scroll(
                "contact-body",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(-3000.),
                )),
                cx,
            )
        })
    };
    down(cx);
    act(cx, h, |w, cx| w.click("ct-add-field", cx));
    act(cx, h, |w, cx| w.click("ct-builtin-address", cx));
    assert!(window_has(cx, h, "edit-address-0"));
    act(cx, h, |w, cx| w.click("edit-email-0", cx));
    assert!(!window_has(cx, h, "edit-address-0"), "left empty: gone");
    // Trades: added in their box, listed in the sidebar apart from the labels.
    down(cx);
    act(cx, h, |w, cx| w.click("add-trade", cx));
    act(cx, h, |w, cx| {
        w.input("Colorist", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.contacts.iter().find(|c| c.id == who).unwrap();
        assert!(c.trades.contains("Colorist"));
        assert!(!c.labels.contains("Colorist"), "not a label");
    });
    // 16/12/2026: the trades fold under their heading until unfolded.
    assert!(!window_has(cx, h, "cf-label-trade:Colorist"));
    act(cx, h, |w, cx| w.click("cf-trades", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(
        window_has(cx, h, "cf-label-trade:Colorist"),
        "in the sidebar"
    );
    act(cx, h, |w, cx| w.click("cf-label-trade:Colorist", cx));
    let listed = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::contacts::listed(s)
            .iter()
            .map(|c| c.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(listed, vec![who], "the trade shows its contacts");
    // Its colour, chosen like a label's.
    app.update(cx, |a, cx| {
        a.set_contact_label_color("trade:Colorist", "purple", cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.prefs
                .contact_label_colors
                .get("trade:Colorist")
                .map(String::as_str),
            Some("purple")
        );
    });
    // Mockup 81b: the list shows every trade, the contact's ticked; a click takes one off;
    // typing filters, Enter makes a name that is not there; "…" opens the trade's menu.
    down(cx);
    act(cx, h, |w, cx| w.click("add-trade", cx));
    assert!(window_has(cx, h, "pick-trade-Colorist"));
    act(cx, h, |w, cx| w.click("pick-trade-Colorist", cx));
    let has = |cx: &mut TestAppContext, t: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.contacts
                .iter()
                .find(|c| c.id == who)
                .unwrap()
                .trades
                .contains(t)
        })
    };
    assert!(!has(cx, "Colorist"), "taken off");
    down(cx);
    act(cx, h, |w, cx| w.click("add-trade", cx));
    act(cx, h, |w, cx| w.input("Colo", cx));
    assert!(window_has(cx, h, "make-trade"));
    act(cx, h, |w, cx| w.press("enter", cx));
    assert!(has(cx, "Colo"), "made by Enter");
    down(cx);
    act(cx, h, |w, cx| w.click("add-trade", cx));
    assert!(window_has(cx, h, "pick-trade-Colo"), "listed, ticked");
    act(cx, h, |w, cx| w.hover("pick-trade-Colo", cx));
    act(cx, h, |w, cx| w.click("more-trade-Colo", cx));
    assert!(window_has(cx, h, "cx-label-rename"), "the trade's menu");
    act(cx, h, |w, cx| w.click("cx-label-rename", cx));
    assert!(window_has(cx, h, "cf-label-name"), "renamed in the list");
}

/// Rows ticked by their boxes (30/11/2026): one by one, with Shift, all; duplicated, deleted.
#[gpui_kit::test]
fn table_rows_ticked_duplicated_deleted(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let projects = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.title == "Projects" && n.meta.kind == cleis_core::library::NodeKind::Table
            })
            .map(|(id, _)| *id)
            .unwrap()
    });
    open_lib_page(cx, h, &app, projects);
    let rows = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&projects];
        cleis_app::screens::lib_table::view_rows(
            s,
            projects,
            n,
            cleis_app::screens::lib_table::current_view(s, projects, n),
        )
    });
    let ticked = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .table
                .ticked
                .as_ref()
                .map_or(0, |(_, set, _)| set.len())
        })
    };
    act(cx, h, |w, cx| w.click(format!("lib-tick-{}", rows[0]), cx));
    assert_eq!(ticked(cx), 1);
    act(cx, h, |w, cx| {
        w.click_with_modifiers(
            format!("lib-tick-{}", rows[2]),
            gpui_kit::Modifiers::shift(),
            cx,
        )
    });
    assert_eq!(ticked(cx), 3, "Shift: the rows between too");
    act(cx, h, |w, cx| w.click(format!("lib-tick-{}", rows[1]), cx));
    assert_eq!(ticked(cx), 2);
    let count = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .values()
                .filter(|n| n.meta.parent == Some(projects) && n.meta.trashed.is_none())
                .count()
        })
    };
    let before = count(cx);
    act(cx, h, |w, cx| w.click("lib-ticked-dup", cx));
    assert_eq!(count(cx), before + 2);
    assert_eq!(ticked(cx), 0);
    act(cx, h, |w, cx| {
        w.click(format!("lib-tick-all-{projects}"), cx)
    });
    assert_eq!(ticked(cx), before + 2);
    act(cx, h, |w, cx| w.click("lib-ticked-clear", cx));
    assert_eq!(ticked(cx), 0);
    act(cx, h, |w, cx| w.click(format!("lib-tick-{}", rows[0]), cx));
    act(cx, h, |w, cx| w.click("lib-ticked-delete", cx));
    assert_eq!(count(cx), before + 1);

    // 15/12/2026, 12:52: a box held and swept down ticks every row passed over; Esc unticks.
    let rows = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&projects];
        cleis_app::screens::lib_table::view_rows(
            s,
            projects,
            n,
            cleis_app::screens::lib_table::current_view(s, projects, n),
        )
    });
    act(cx, h, |w, cx| {
        w.drag_to(
            format!("lib-tick-{}", rows[0]),
            format!("lib-row-{}", rows[2]),
            cx,
        )
    });
    assert_eq!(ticked(cx), 3, "swept: the three rows");
    assert!(
        window_has(cx, h, "lib-ticked"),
        "the bar of the rows ticked"
    );
    act(cx, h, |w, cx| w.press("escape", cx));
    assert_eq!(ticked(cx), 0, "Esc: none ticked");
    // Ctrl+D duplicates the rows ticked.
    act(cx, h, |w, cx| w.click(format!("lib-tick-{}", rows[0]), cx));
    act(cx, h, |w, cx| w.press("ctrl-d", cx));
    assert_eq!(count(cx), before + 2, "Ctrl+D: one copy");
    // Ctrl+C copies the rows ticked (their titles on the clipboard); Ctrl+V in another table
    // makes copies of them there.
    act(cx, h, |w, cx| w.click(format!("lib-tick-{}", rows[1]), cx));
    act(cx, h, |w, cx| w.click(format!("lib-tick-{}", rows[2]), cx));
    act(cx, h, |w, cx| w.press("ctrl-c", cx));
    let (t1, t2) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (
            s.library.nodes[&rows[1]].meta.title.clone(),
            s.library.nodes[&rows[2]].meta.title.clone(),
        )
    });
    let clip = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert!(
        clip.contains(&t1) && clip.contains(&t2),
        "the titles copied: {clip}"
    );
    let other = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(id, n)| {
                **id != projects
                    && n.meta.kind == cleis_core::library::NodeKind::Table
                    && n.meta.trashed.is_none()
                    && n.meta.parent.is_none_or(|p| {
                        s.library
                            .nodes
                            .get(&p)
                            .is_some_and(|p| p.meta.kind != cleis_core::library::NodeKind::Table)
                    })
            })
            .map(|(id, _)| *id)
            .unwrap()
    });
    open_lib_page(cx, h, &app, other);
    let in_other = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .values()
                .filter(|n| n.meta.parent == Some(other) && n.meta.trashed.is_none())
                .map(|n| n.meta.title.clone())
                .collect::<Vec<_>>()
        })
    };
    let had = in_other(cx).len();
    // A row of the table clicked by its box gives the keyboard to the page; Esc unticks it.
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&other];
        cleis_app::screens::lib_table::view_rows(
            s,
            other,
            n,
            cleis_app::screens::lib_table::current_view(s, other, n),
        )[0]
    });
    act(cx, h, |w, cx| w.click(format!("lib-tick-{first}"), cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("ctrl-v", cx));
    let now = in_other(cx);
    assert_eq!(now.len(), had + 2, "two rows pasted");
    assert!(now.contains(&t1) && now.contains(&t2));
    // One Ctrl+Z takes them out.
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(in_other(cx).len(), had, "Ctrl+Z: the rows pasted removed");
}

/// Mockup 66b: the hours of Week and Day. A double click in the hours makes an event of an
/// hour there; hours swept open a menu (event or task over them); the filter, opened by the
/// pointer, hides the hours and brings them back, and the tasks (07/12/2026).
#[gpui_kit::test]
fn calendar_hours_double_click_sweep_and_filter(cx: &mut TestAppContext) {
    use cleis_app::screens::agenda::today;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    // 10/12/2026: a day of the demo with no card at 08:30 (a Thursday has the dentist's).
    let day = today() + 700;
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.day = day;
        s.prefs.calendar.span = "day".into();
        s.prefs.calendar.weekends = true;
        s.prefs.calendar.hours = true;
        // Mockup 95: 60 minutes always, 40 px an hour.
        cx.notify();
    });
    cx.run_until_parked();
    let col = format!("hours-{day}");
    assert!(window_has(cx, h, &col), "the hours of the day");
    // 10/12/2026: the morning in view whatever the day's untimed band (a day with many tasks
    // left 08:30 below the window).
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.hours_placed.set(1);
        s.scrolls
            .handle("cal-hours")
            .set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-7. * 40.)));
        cx.notify();
    });
    cx.run_until_parked();
    // A double click at 08:30 (48 px an hour; the hours open at 07:30, the untimed band above
    // them as tall as the day's tasks): an event for that hour, 08:00 to 09:00.
    act(cx, h, |w, cx| {
        w.click_with_options(
            col.clone(),
            gpui_kit::test::ClickOptions::new()
                .with_count(2)
                .with_offset(gpui_kit::point(
                    gpui_kit::px(40.),
                    gpui_kit::px(8.5 * 40. + 4.),
                )),
            cx,
        )
    });
    let form = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda
                .form
                .as_ref()
                .map(|f| (f.start, f.end, f.time, f.duration, f.all_day))
        })
    };
    let (start, end, _, _, all_day) = form(cx).expect("the form of a new event");
    assert!(!all_day);
    assert_eq!((start, end), (8 * 60, 9 * 60));
    act(cx, h, |w, cx| w.press("escape", cx));
    // Hours swept from 09:00 to 10:45: the menu, then a task over them.
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.form = None;
        s.agenda.hour_pick = Some((
            day,
            9 * 60,
            11 * 60,
            gpui_kit::point(gpui_kit::px(500.), gpui_kit::px(400.)),
        ));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "hour-new-event"));
    // The hour cells lit, not a box drawn over them.
    assert!(window_has(cx, h, &format!("hour-lit-{day}-9")));
    assert!(window_has(cx, h, &format!("hour-lit-{day}-10")));
    assert!(!window_has(cx, h, &format!("hour-lit-{day}-11")));
    act(cx, h, |w, cx| w.click("hour-new-task", cx));
    let (_, _, time, duration, _) = form(cx).expect("the form of a new task");
    assert_eq!((time, duration), (Some(9 * 60), 120));
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.form = None;
        cx.notify();
    });
    cx.run_until_parked();
    // The filter opens under the pointer; Display hours off: no hours left.
    act(cx, h, |w, cx| w.hover("cal-filter", cx));
    assert!(window_has(cx, h, "cal-filter-menu"));
    act(cx, h, |w, cx| w.click("cal-filter-hours", cx));
    assert!(!window_has(cx, h, &col));
    let hours = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.prefs.calendar.hours
    });
    assert!(!hours);
    act(cx, h, |w, cx| w.click("cal-filter-hours", cx));
    assert!(window_has(cx, h, &col));
    // Tasks unticked: no task card left in the day, the events stay (today: the demo's tasks;
    // the week-ends shown, so that a Saturday or a Sunday shows today too).
    // The first day from today with some of the demo's tasks (none on a week-end).
    let day = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (today()..today() + 7)
            .find(|d| s.agenda.tasks.iter().any(|k| k.on(*d)))
            .expect("a day with tasks")
    });
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.prefs.calendar.weekends = true;
        s.agenda.day = day;
        cx.notify();
    });
    cx.run_until_parked();
    let task_cards = |cx: &mut TestAppContext| {
        let ids: Vec<String> = app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda
                .tasks
                .iter()
                .filter(|k| k.on(day))
                .map(|k| format!("tk-{}-{day}", k.id))
                .collect()
        });
        ids.iter().filter(|id| window_has(cx, h, id)).count()
    };
    assert!(task_cards(cx) > 0, "the demo's tasks of today");
    act(cx, h, |w, cx| w.click("cal-filter-tasks", cx));
    // 11/12/2026: they fade out first.
    std::thread::sleep(std::time::Duration::from_millis(250));
    app.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(task_cards(cx), 0);
    act(cx, h, |w, cx| w.click("cal-filter-tasks", cx));
    assert!(task_cards(cx) > 0);
}

/// Mockups 66a and 66d: no calendar yet (New greyed, two buttons), a local one made, My
/// calendar deleted (its events and tasks with it), made again from the sidebar's menu.
#[gpui_kit::test]
fn calendar_local_made_deleted_and_made_again(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.prefs.calendar.no_local = true;
        for c in &mut s.prefs.calendar.outside {
            c.used = false;
        }
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    assert!(window_has(cx, h, "cal-none"));
    assert!(!window_has(cx, h, "cal-mine"));
    // Nowhere to write: no form.
    act(cx, h, |w, cx| w.click("new-work", cx));
    assert!(!window_has(cx, h, "work-form"));
    // Connect a calendar: Microsoft, Google, a link.
    act(cx, h, |w, cx| w.click("cal-none-connect", cx));
    assert!(window_has(cx, h, "cal-connect-google"));
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.click("cal-none-local", cx));
    assert!(!window_has(cx, h, "cal-none"));
    assert!(window_has(cx, h, "cal-mine"));
    let mine = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let personal = |sp| !cleis_app::screens::agenda_org::is_calendar(&s.agenda, sp);
            (
                s.prefs.calendar.no_local,
                s.agenda
                    .events
                    .iter()
                    .filter(|e| e.outside.is_none() && personal(e.space))
                    .count()
                    + s.agenda.tasks.iter().filter(|k| personal(k.space)).count(),
            )
        })
    };
    let (_, before) = mine(cx);
    assert!(before > 0, "the demo's own events and tasks");
    // 66d: My calendar's menu › Delete…, asked first.
    act(cx, h, |w, cx| w.right_click("cal-mine", cx));
    act(cx, h, |w, cx| w.click("cx-mine-delete", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    assert_eq!(mine(cx), (true, 0));
    assert!(!window_has(cx, h, "cal-mine"));
    // The sidebar's menu (its + here, a right-click on an empty spot) makes one again.
    act(cx, h, |w, cx| w.click("cal-add", cx));
    act(cx, h, |w, cx| w.click("cx-cal-local", cx));
    assert_eq!(mine(cx), (false, 0));
    assert!(window_has(cx, h, "cal-mine"));
}

/// Mockup 66c: a card's Calendar ▸ moves it to an account's calendar (made there, erased
/// here), Ctrl+Z puts it back; Team Planning takes it too.
#[gpui_kit::test]
fn calendar_card_moved_to_another_calendar(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let (id, day, to) = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let e = s
            .agenda
            .events
            .iter()
            .find(|e| {
                e.outside.is_none()
                    && !cleis_app::screens::agenda_org::is_calendar(&s.agenda, e.space)
                    && e.start.is_some()
                    && e.end_day == e.day
            })
            .cloned()
            .unwrap();
        let to = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.used && c.writable() && c.is_account())
            .map(|c| c.key.clone())
            .unwrap();
        s.agenda.day = e.day;
        s.prefs.calendar.weekends = true;
        cx.notify();
        (e.id, e.day, to)
    });
    cx.run_until_parked();
    let card = format!("ev-{id}-{day}");
    act(cx, h, |w, cx| w.right_click(card.clone(), cx));
    act(cx, h, |w, cx| w.click("cx-work-cal", cx));
    assert!(window_has(cx, h, "cx-cal-to-mine"));
    act(cx, h, |w, cx| w.click(format!("cx-cal-to-out-{to}"), cx));
    let state = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let old = s.agenda.events.iter().any(|e| e.id == id);
            let moved = s
                .agenda
                .events
                .iter()
                .filter(|e| e.outside.as_ref().is_some_and(|r| r.calendar == to))
                .count();
            (old, moved)
        })
    };
    let (old, moved) = state(cx);
    assert!(!old, "erased where it was");
    assert!(moved >= 1, "made in the account's calendar");
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    let (old, moved_after) = state(cx);
    assert!(old, "Ctrl+Z puts it back");
    assert_eq!(moved_after, moved - 1);
}

/// A card shown in the calendar closes on a click in the void of a day (30/11/2026).
#[gpui_kit::test]
fn calendar_click_in_the_void_closes_the_card(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let (event, day) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.agenda.events.first().unwrap();
        (e.id, e.day)
    });
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.day = day;
        s.prefs.calendar.span = "week".into();
        s.prefs.calendar.weekends = true;
        cx.notify();
        a.show_work(Some(event), None, cx);
    });
    cx.run_until_parked();
    let open = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda.detail.is_some()
        })
    };
    assert!(open(cx));
    // Near the bottom of the day, below its cards.
    act(cx, h, |w, cx| {
        let b = w.find(format!("drop-{day}")).bounds();
        w.click_at(
            format!("drop-{day}"),
            gpui_kit::point(gpui_kit::px(10.), b.size.height - gpui_kit::px(12.)),
            cx,
        )
    });
    assert!(!open(cx));
}

/// The contacts' trash and Customize (30/11/2026): deleted to the trash, restored, deleted for
/// good; customizing shows the eyes of the shortcuts and the crosses of the rows.
#[gpui_kit::test]
fn contacts_trash_and_customize(cx: &mut TestAppContext) {
    use cleis_app::screens::contacts::ContactFilter;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let ids: Vec<_> = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts.iter().take(2).map(|c| c.id).collect()
    });
    // Customize: the eyes, the crosses; a cross moves the contact to the trash.
    act(cx, h, |w, cx| w.click("ccustomize", cx));
    assert!(window_has(cx, h, "cf-eye-0"));
    act(cx, h, |w, cx| w.click("cf-eye-2", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.prefs.contact_shortcuts[2], "Birthdays soon hidden");
    });
    act(cx, h, |w, cx| w.click(format!("c-trash-{}", ids[0]), cx));
    act(cx, h, |w, cx| w.click(format!("c-trash-{}", ids[1]), cx));
    act(cx, h, |w, cx| w.click("ccustomize-done", cx));
    assert!(!window_has(cx, h, "cf-eye-0"));
    assert!(!window_has(cx, h, "cf-bday"), "stays hidden");
    // The trash: one restored, the other deleted for good.
    act(cx, h, |w, cx| w.click("cf-trash", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.contacts_ui.filter, ContactFilter::Trash);
        assert_eq!(s.contact_trash.len(), 2);
        assert_eq!(s.vault.trashed_contacts().unwrap().len(), 2);
    });
    act(cx, h, |w, cx| w.hover(format!("ctrash-{}", ids[0]), cx));
    act(cx, h, |w, cx| w.click(format!("crestore-{}", ids[0]), cx));
    act(cx, h, |w, cx| w.hover(format!("ctrash-{}", ids[1]), cx));
    act(cx, h, |w, cx| w.click(format!("cpurge-{}", ids[1]), cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.contacts.iter().any(|c| c.id == ids[0]));
        assert!(s.contact_trash.is_empty());
        assert!(s.vault.trashed_contacts().unwrap().is_empty());
        assert!(!s.vault.contacts().unwrap().iter().any(|c| c.id == ids[1]));
    });
}

/// Side panels (30/11/2026): the contacts' sidebar dragged wider, its width kept.
#[gpui_kit::test]
fn side_panels_follow_their_edge(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    act(cx, h, |w, cx| {
        let b = w.find("edge-contacts-side").bounds();
        let from = b.center();
        let to = gpui_kit::point(from.x + gpui_kit::px(80.), from.y);
        w.drag(from, to, cx)
    });
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let w = *s.prefs.panel_widths.get("contacts-side").unwrap();
        assert!((290..=310).contains(&w), "{w}");
        assert!(s.panel_drag.is_none());
    });
}

/// A day's "+" (30/11/2026) opens the form for that day; the form's Repeat, People, Reminder
/// and date open their menus (a click on them no longer reached the card, which closed them).
#[gpui_kit::test]
fn calendar_day_plus_and_form_menus(cx: &mut TestAppContext) {
    use cleis_app::screens::agenda::FormMenu;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let day = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda.day
    });
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.prefs.calendar.span = "week".into();
        s.prefs.calendar.weekends = true;
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.hover(format!("drop-{day}"), cx));
    act(cx, h, |w, cx| w.click(format!("add-on-{day}"), cx));
    let menu = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda.form.as_ref().and_then(|f| f.menu)
        })
    };
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().expect("the form is open");
        assert_eq!(f.day, Some(day));
    });
    act(cx, h, |w, cx| w.click("form-repeat", cx));
    assert_eq!(menu(cx), Some(FormMenu::Repeat));
    assert!(window_has(cx, h, "repeat-Weekly"));
    act(cx, h, |w, cx| w.click("repeat-Weekly", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().unwrap();
        assert_eq!(f.repeat, cleis_core::work::Repeat::Weekly);
        assert!(f.menu.is_none());
    });
    act(cx, h, |w, cx| w.click("form-date", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.calendar.is_some(), "the date's calendar is open");
    });
}

/// D-161 (parity): Ctrl+Z in the Vault and the Contacts, several items picked and moved to the
/// trash at once, a contact duplicated, the calendar's trash and search, the contacts' sections
/// folded, a tab's sidebar hidden, the tabs reordered.
#[gpui_kit::test]
fn parity_undo_pick_trash_search(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let read = |cx: &mut TestAppContext, f: &dyn Fn(&cleis_app::app::Session) -> usize| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => f(s),
            _ => panic!(),
        })
    };
    // The Vault: an item to the trash, Ctrl+Z brings it back, Ctrl+Shift+Z sends it again.
    let (n0, first) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (s.entries.len(), s.entries[s.visible[0]].id)
    });
    app.update(cx, |a, cx| a.trash_entry(first, cx));
    assert_eq!(read(cx, &|s| s.entries.len()), n0 - 1);
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    assert_eq!(read(cx, &|s| s.entries.len()), n0);
    assert_eq!(
        read(cx, &|s| s.trash.iter().filter(|e| e.id == first).count()),
        0
    );
    app.update(cx, |a, cx| assert!(a.records_undo(true, cx)));
    assert_eq!(read(cx, &|s| s.entries.len()), n0 - 1);
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    // Two items picked (click, then Ctrl+click), both to the trash, back with one Ctrl+Z.
    let (a_id, b_id) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (s.entries[s.visible[1]].id, s.entries[s.visible[2]].id)
    });
    let a_row: &'static str = format!("row-{a_id}").leak();
    let b_row: &'static str = format!("row-{b_id}").leak();
    act(cx, h, |w, cx| w.click(a_row, cx));
    act(cx, h, |w, cx| {
        w.click_with_modifiers(
            b_row,
            if cfg!(target_os = "macos") {
                gpui_kit::Modifiers::command()
            } else {
                gpui_kit::Modifiers::control()
            },
            cx,
        )
    });
    assert_eq!(read(cx, &|s| s.picked.len()), 2);
    assert!(window_has(cx, h, "vpick-trash"));
    act(cx, h, |w, cx| w.click("vpick-trash", cx));
    assert_eq!(read(cx, &|s| s.entries.len()), n0 - 2);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(read(cx, &|s| s.entries.len()), n0);

    // Contacts: a contact duplicated, then the copy undone; the sections fold.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let (c0, cid) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (s.contacts.len(), s.contacts[0].id)
    });
    app.update(cx, |a, cx| a.duplicate_contact(cid, cx));
    assert_eq!(read(cx, &|s| s.contacts.len()), c0 + 1);
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    assert_eq!(read(cx, &|s| s.contacts.len()), c0);
    // Mockup 84d: My contacts holds no folder here, so its icon stays and does not fold.
    act(cx, h, |w, cx| w.hover("cf-mine", cx));
    act(cx, h, |w, cx| w.click("cf-mine-fold", cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => !s.prefs.folded_sections.contains("cf-mine"),
        _ => false,
    }));
    // Linked (audit 01/12): the events a contact takes part in and the Library's pages that
    // name it, each opening where it lives.
    let (who, ev_of, page_of) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (e, who) = s
            .agenda
            .events
            .iter()
            .find_map(|e| {
                e.people.iter().find_map(|p| match p {
                    cleis_core::work::Person::Contact(c) => Some((e.id, *c)),
                    _ => None,
                })
            })
            .unwrap();
        let page = s.library.nodes.iter().find_map(|(id, n)| {
            n.cells
                .values()
                .any(|v| matches!(v, cleis_core::library::Cell::Contact(x) if *x == who))
                .then_some(*id)
        });
        (who, e, page)
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.selected_contact = Some(who);
        }
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("ctab-Linked", cx));
    let ev_line: &'static str = format!("cuse-ev-{ev_of}").leak();
    assert!(window_has(cx, h, ev_line));
    if let Some(page) = page_of {
        assert!(window_has(cx, h, &format!("cuse-page-{page}")));
    }
    act(cx, h, |w, cx| w.click(ev_line, cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) =>
            s.tab == cleis_app::app::Tab::Calendar
                && s.agenda.detail == Some(cleis_app::screens::agenda::Detail::Event(ev_of)),
        _ => false,
    }));
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    // The sidebar hidden and shown again (Ctrl+\\ does the same).
    act(cx, h, |w, cx| w.click("contacts-sidebar", cx));
    // It slides out first (01/12/2026).
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(!window_has(cx, h, "cf-import"));
    act(cx, h, |w, cx| w.click("contacts-sidebar", cx));
    assert!(window_has(cx, h, "cf-import"));

    // Calendar (no trash, 01/12/2026): an event deleted is erased; Ctrl+Z brings it back; found
    // by the search.
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    assert!(!window_has(cx, h, "cal-trash"));
    let (ev, _title, e0) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s
            .agenda
            .events
            .iter()
            .find(|e| e.outside.is_none())
            .unwrap();
        (e.id, e.title.clone(), s.agenda.events.len())
    });
    app.update(cx, |a, cx| a.delete_work(Some(ev), None, cx));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0 - 1);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.trash_events.is_empty());
        assert!(!s.vault.trashed_events().unwrap().iter().any(|e| e.id == ev));
        assert!(!s.vault.events().unwrap().iter().any(|e| e.id == ev));
    });
    assert!(app.update(cx, |a, cx| a.agenda_undo(false, cx)));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.vault.events().unwrap().iter().any(|e| e.id == ev));
    });
    // 16/12/2026 (user's request): no search bar in the calendar.
    assert!(!window_has(cx, h, "cal-search"));

    // The item keys on the Calendar (audit 01/12): Ctrl+D on a card aimed, Del on the event
    // shown, Ctrl+Z puts it back, Ctrl+Y (Ctrl+Shift+Z) deletes it again.
    let card = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.agenda.events.iter().find(|e| e.id == ev).unwrap();
        format!("ev-{}-{}", e.id, e.day)
    });
    act(cx, h, |w, cx| {
        w.right_click(gpui_kit::SharedString::from(card.clone()), cx)
    });
    act(cx, h, |w, cx| w.press("ctrl-d", cx));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0 + 1);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0);
    act(cx, h, |w, cx| {
        w.right_click(gpui_kit::SharedString::from(card.clone()), cx)
    });
    act(cx, h, |w, cx| w.press("delete", cx));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0 - 1);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0);
    act(cx, h, |w, cx| w.press("ctrl-shift-z", cx));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0 - 1);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.vault.events().unwrap().iter().any(|e| e.id == ev));
    });
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(read(cx, &|s| s.agenda.events.len()), e0);

    // The Library: Ctrl+D on a page aimed makes its copy.
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let (page, p0) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let id = *s
            .library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.kind == cleis_core::library::NodeKind::Page && n.meta.parent.is_none()
            })
            .unwrap()
            .0;
        (id, s.library.nodes.len())
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.press("ctrl-d", cx));
    assert!(read(cx, &|s| s.library.nodes.len()) > p0);
    // Del on the page aimed by its menu: to the trash; Ctrl+Z brings it back.
    let trashed = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.library.nodes[&page].meta.trashed.is_some(),
            _ => false,
        })
    };
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.press("delete", cx));
    assert!(trashed(cx));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert!(!trashed(cx));
    // Move to › (audit B3): into another folder or page of the same space, then back on top.
    let into = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let sp = s.library.nodes[&page].space;
        *s.library
            .nodes
            .iter()
            .find(|(id, n)| {
                **id != page
                    && n.space == sp
                    && n.meta.parent.is_none()
                    && n.meta.trashed.is_none()
                    && !n.meta.template
                    && n.meta.file.is_none()
                    && n.meta.kind != cleis_core::library::NodeKind::Table
            })
            .unwrap()
            .0
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{page}"), cx));
    act(cx, h, |w, cx| w.hover("cx-lib-move", cx));
    act(cx, h, |w, cx| w.click(format!("cx-lib-move-{into}"), cx));
    let parent = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.library.nodes[&page].meta.parent,
            _ => None,
        })
    };
    assert_eq!(parent(cx), Some(into));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(parent(cx), None);
    // The search finds a page by its text, not only its title (audit 01/12).
    let kit = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Camera kit")
            .unwrap()
            .0
    });
    act(cx, h, |w, cx| {
        w.click("lib-search", cx);
        w.input("batteries", cx);
    });
    assert!(window_has(cx, h, &format!("lib-node-{kit}")));
    assert!(!window_has(cx, h, &format!("lib-node-{page}")));

    // The tabs: Contacts dragged before Calendar.
    act(cx, h, |w, cx| w.drag_to("tab-Contacts", "tab-Calendar", cx));
    let order = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.prefs.tab_order.clone(),
        _ => vec![],
    });
    let pos = |id: &str| order.iter().position(|x| x == id);
    assert!(pos("tab-Contacts") < pos("tab-Calendar"), "{order:?}");
}

/// D-163: a calendar subscribed by its link (read from a stand-in), drawn in its colour, shown
/// and hidden from the sidebar, read only (no form, no drag); an Outlook event's panel (Join,
/// my answer kept for Outlook); a new event put in an Outlook calendar waits to be sent; my
/// calendar written as an .ics without private events nor those read from outside;
/// unsubscribed, its events leave the vault.
#[gpui_kit::test]
fn outside_calendars(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let today = cleis_app::screens::agenda::today();
    let (y, m, d) = cleis_core::work::ymd(today + 1);
    let ics = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Term dates\r\nBEGIN:VEVENT\r\nUID:open-day@example-school.com\r\nSUMMARY:Open day\r\nDTSTART;VALUE=DATE:{y:04}{m:02}{d:02}\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:parents@example-school.com\r\nSUMMARY:Parents' evening\r\nDTSTART:{y:04}{m:02}{d:02}T180000\r\nDTEND:{y:04}{m:02}{d:02}T193000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    app.update(cx, |a, _| a.ics_stand_in = Some(ics));
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    // Lot 74 (D-249): an account is added from Settings › Accounts; Outlook or Google.
    act(cx, h, |w, cx| w.click("set-Accounts", cx));
    act(cx, h, |w, cx| w.click("set-outlook-add", cx));
    assert!(window_has(cx, h, "set-connect-microsoft") && window_has(cx, h, "set-connect-google"));
    act(cx, h, |w, cx| w.click("set-outlook-add", cx));
    assert!(!window_has(cx, h, "set-connect-google"));
    act(cx, h, |w, cx| w.click("set-Calendar", cx));
    act(cx, h, |w, cx| w.click("cal-accounts-open", cx));
    assert!(
        window_has(cx, h, "set-outlook-add"),
        "Calendar leads to Accounts"
    );
    act(cx, h, |w, cx| w.click("set-Calendar", cx));
    settings_bottom(cx, h, "cal-accounts-open");
    act(cx, h, |w, cx| w.click("set-subscribe", cx));
    assert!(window_has(cx, h, "subscribe-dialog"));
    // Default (no colour), then one's own from the wheel, then Default again.
    act(cx, h, |w, cx| w.click("sub-colour-own", cx));
    assert!(app.read_with(cx, |a, _| {
        match &a.phase {
            Phase::Main(s) => s
                .wheel
                .as_ref()
                .is_some_and(|w| w.target == cleis_app::screens::wheel::WheelFor::Subscribe),
            _ => false,
        }
    }));
    app.update(cx, |a, cx| a.wheel_use(cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.agenda.subscribe.as_ref().is_some_and(|f| f.own.is_some()),
        _ => false,
    }));
    act(cx, h, |w, cx| w.click("sub-colour-none", cx));
    // A plain http:// address is refused, a webcal:// one read as https://.
    act(cx, h, |w, cx| {
        w.click("sub-url", cx);
        w.input("http://calendar.example-school.com/term.ics", cx);
    });
    act(cx, h, |w, cx| w.click("sub-ok", cx));
    assert!(window_has(cx, h, "sub-error"));
    act(cx, h, |w, cx| {
        w.click("sub-url", cx);
        w.press("ctrl-a", cx);
        w.input("webcal://calendar.example-school.com/term.ics", cx);
    });
    act(cx, h, |w, cx| w.click("sub-ok", cx));
    cx.run_until_parked();
    let key = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.subscribe.is_none());
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| matches!(&c.source, cleis_core::outside::Source::Link { url } if url == "https://calendar.example-school.com/term.ics"))
            .unwrap();
        assert!(c.read.is_some() && c.error.is_none());
        // No name typed: the file's own name; Default: no colour.
        assert_eq!(c.name, "Term");
        assert!(c.colour == cleis_core::work::Colour::None && c.own.is_none());
        c.key.clone()
    });
    let mine = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let ids: Vec<_> = s
                .agenda
                .events
                .iter()
                .filter(|e| e.outside.as_ref().is_some_and(|r| r.calendar == key))
                .map(|e| (e.title.clone(), e.start))
                .collect();
            let shown = cleis_app::screens::agenda::shown_titles(s);
            (ids, shown)
        })
    };
    let (ids, shown) = mine(cx);
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&("Parents' evening".into(), Some(18 * 60))));
    assert!(shown.contains(&"Open day".to_owned()));
    // Read again: the same two events (their ids do not change).
    app.update(cx, |a, cx| cleis_app::outlook::read_link(a, &key, cx));
    cx.run_until_parked();
    assert_eq!(mine(cx).0.len(), 2);
    // Unticked in the sidebar: hidden.
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    act(cx, h, |w, cx| w.click(format!("out-tick-{key}"), cx));
    assert!(!mine(cx).1.contains(&"Open day".to_owned()));
    act(cx, h, |w, cx| w.click(format!("out-tick-{key}"), cx));
    assert!(mine(cx).1.contains(&"Open day".to_owned()));
    // Read only: no form opens.
    let open_day = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.title == "Open day")
            .unwrap()
            .id
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.edit_event(open_day, window, cx));
    })
    .unwrap();
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.agenda.form.is_none(),
        _ => false,
    }));

    // An Outlook meeting of the demo: Join and the answer, kept to send to Outlook.
    let teams = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.outside.as_ref().is_some_and(|r| r.join.is_some()))
            .unwrap()
            .id
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.agenda.detail = Some(cleis_app::screens::agenda::Detail::Event(teams));
        }
        cx.notify();
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "detail-join"));
    act(cx, h, |w, cx| w.click("detail-answer-yes", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.agenda.events.iter().find(|e| e.id == teams).unwrap();
        assert_eq!(
            e.outside.as_ref().unwrap().answer.as_deref(),
            Some("accepted")
        );
        assert_eq!(s.agenda.outside_answers.len(), 1);
    });

    // A new event in an Outlook calendar, with a Teams meeting: waits to be sent.
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.click("new-event", cx));
    act(cx, h, |w, cx| w.input("Edit review", cx));
    act(cx, h, |w, cx| w.click("form-calendar", cx));
    act(cx, h, |w, cx| w.click("form-cal-1", cx));
    assert!(window_has(cx, h, "form-teams"));
    act(cx, h, |w, cx| w.click("form-teams", cx));
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let f = s.agenda.form.as_mut().unwrap();
        f.start = 9 * 60;
        f.end = 10 * 60;
    });
    act(cx, h, |w, cx| w.click("form-save", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s
            .agenda
            .events
            .iter()
            .find(|e| e.title == "Edit review")
            .unwrap();
        let r = e.outside.as_ref().unwrap();
        assert!(r.calendar.starts_with("ms:") && r.id.is_empty() && r.teams);
        assert_eq!(e.space, s.vault.home_space());
        // Mockup 84f: the calendar marked Default stays (an event written elsewhere once does
        // not move it).
        assert_ne!(
            s.prefs.calendar.new_in.as_deref(),
            Some(r.calendar.as_str())
        );
        // My calendar as a file: mine, not private ones, not those read from outside.
        let text = cleis_app::outlook::my_calendar_ics(s, cleis_core::outside::Details::Titles);
        assert!(text.contains("SUMMARY:Call Camille Dubois"));
        assert!(!text.contains("Dentist"));
        assert!(!text.contains("Open day"));
        assert!(!text.contains("Client review"));
        let busy = cleis_app::outlook::my_calendar_ics(s, cleis_core::outside::Details::Busy);
        assert!(busy.contains("SUMMARY:Busy") && !busy.contains("Call Camille"));
    });

    // Unsubscribed: its events leave the vault with it.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    let row = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.prefs
            .calendar
            .outside
            .iter()
            .filter(|c| !c.is_account())
            .position(|c| c.key == key)
            .unwrap()
    });
    // Its colour changed afterwards: Purple from its dot in Settings.
    settings_bottom(cx, h, format!("set-colour-{key}").leak());
    act(cx, h, |w, cx| w.click(format!("set-colour-{key}"), cx));
    act(cx, h, |w, cx| w.click("set-col-purple", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key)
            .unwrap();
        assert_eq!(c.colour, cleis_core::work::Colour::Purple);
        assert!(s.agenda.out_menu.is_some());
    });
    act(cx, h, |w, cx| w.click(format!("set-colour-{key}"), cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.agenda.out_menu.is_none(),
        _ => false,
    }));
    // Mockup 59i: renamed in Cleis by a double click; the account keeps its name; empty gives
    // it back.
    let acc = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.prefs.calendar.outside.iter().find(|c| c.is_account());
        c.unwrap().key.clone()
    });
    let label = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let c = s
                .prefs
                .calendar
                .outside
                .iter()
                .find(|c| c.key == acc)
                .unwrap();
            (c.label().to_owned(), c.rename.clone(), c.name.clone())
        })
    };
    let first = label(cx).2;
    // Lot 74 (D-249): an account's calendars are on Settings › Accounts.
    act(cx, h, |w, cx| w.click("set-Accounts", cx));
    // Brought into sight (the page goes on below it: mockup 69e's rows).
    let name = format!("set-name-{acc}");
    for _ in 0..40 {
        let mut at = None;
        act(cx, h, |w, _| {
            at = w
                .try_find(name.clone())
                .map(|e| (e.visible(), f32::from(e.bounds().origin.y)));
        });
        let Some((false, y)) = at else { break };
        let d = if y < 100. { 100. } else { -100. };
        act(cx, h, |w, cx| {
            w.scroll(
                "settings-body",
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(d))),
                cx,
            )
        });
    }
    act(cx, h, |w, cx| w.double_click(format!("set-name-{acc}"), cx));
    assert!(window_has(cx, h, "set-rename-input"));
    act(cx, h, |w, cx| {
        w.click("set-rename-input", cx);
        w.press("ctrl-a", cx);
        w.input("Holidays", cx);
        w.press("enter", cx);
    });
    let (shown, own, account) = label(cx);
    assert_eq!(
        (shown.as_str(), own.as_deref()),
        ("Holidays", Some("Holidays"))
    );
    assert_eq!(account, first);
    act(cx, h, |w, cx| w.double_click(format!("set-name-{acc}"), cx));
    act(cx, h, |w, cx| {
        w.click("set-rename-input", cx);
        w.input("Not kept", cx);
        w.press("escape", cx);
    });
    assert_eq!(label(cx).0, "Holidays", "Esc leaves it as it was");
    act(cx, h, |w, cx| w.double_click(format!("set-name-{acc}"), cx));
    act(cx, h, |w, cx| {
        w.click("set-rename-input", cx);
        w.press("ctrl-a", cx);
        w.press("backspace", cx);
        w.press("enter", cx);
    });
    assert_eq!(label(cx), (first.clone(), None, first));
    act(cx, h, |w, cx| w.click("set-Calendar", cx));
    reveal(cx, h, &format!("set-unsubscribe-{row}"));
    act(cx, h, |w, cx| w.click(format!("set-unsubscribe-{row}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.prefs.calendar.outside.iter().any(|c| c.key == key));
        assert!(!s.vault.events().unwrap().iter().any(|e| e.id == open_day));
    });
}

/// D-164: the Projects' new fields (tags, a relation to Shoots and its rollup, an e-mail, the
/// last change) on a row's page; a shoot linked from the picker sums into the rollup; a tag
/// ticked; the gallery, list and timeline views; a gallery added from "+".
#[gpui_kit::test]
fn library_new_fields_and_views(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let find = |cx: &mut TestAppContext, title: &str| {
        let title = title.to_owned();
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            *s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == title && n.meta.trashed.is_none())
                .unwrap()
                .0
        })
    };
    let (projects, film, interviews) = (
        find(cx, "Projects"),
        find(cx, "Brand film"),
        find(cx, "Interviews"),
    );
    let rollup = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let n = &s.library.nodes[&projects];
            let rn = &s.library.nodes[&film];
            cleis_app::screens::lib_table::rollup_text(
                s,
                n,
                rn,
                "shoots",
                "days",
                cleis_core::library::Rollup::Sum,
            )
        })
    };
    assert_eq!(rollup(cx).as_deref(), Some("4"));
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.open_page(film, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    // The relation's picker: Interviews linked, the rollup follows.
    act(cx, h, |w, cx| {
        w.click(format!("lib-cell-{film}-shoots"), cx)
    });
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.table.pick.is_some(),
        _ => false,
    }));
    act(cx, h, |w, cx| {
        w.click(format!("lib-pick-rel-{interviews}"), cx)
    });
    assert_eq!(rollup(cx).as_deref(), Some("6"));
    act(cx, h, |w, cx| w.press("escape", cx));
    // A tag ticked beside the one it had.
    act(cx, h, |w, cx| w.click(format!("lib-cell-{film}-tags"), cx));
    act(cx, h, |w, cx| w.click("lib-pick-tag-Urgent", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        match s.library.nodes[&film].cells.get("tags") {
            Some(cleis_core::library::Cell::Choices(v)) => assert_eq!(v.len(), 2),
            other => panic!("{other:?}"),
        }
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    // The views.
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.open_page(projects, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    for (name, id) in [
        ("Gallery", format!("lib-gcard-{film}")),
        ("List", format!("lib-line-{film}")),
        ("Timeline", format!("lib-tl-{film}")),
    ] {
        let vid = app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&projects]
                .views
                .iter()
                .find(|v| v.name == name)
                .unwrap()
                .id
                .clone()
        });
        app.update(cx, |a, cx| a.pick_view(projects, &vid, cx));
        cx.run_until_parked();
        assert!(window_has(cx, h, &id), "{name}");
    }
    let n0 = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.nodes[&projects].views.len(),
        _ => 0,
    });
    act(cx, h, |w, cx| w.click("lib-view-add", cx));
    act(cx, h, |w, cx| w.click("lib-view-new-Gallery", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let views = &s.library.nodes[&projects].views;
        assert_eq!(views.len(), n0 + 1);
        assert_eq!(
            views.last().unwrap().kind,
            cleis_core::library::ViewKind::Gallery
        );
    });
}

/// D-167: cards picked together in the calendar (Ctrl+click), deleted with one click and back
/// with one Ctrl+Z; duplicated by Ctrl+D; Esc lets them go. The Library's search shows the line
/// where the words are, highlighted.
#[gpui_kit::test]
fn calendar_picks_and_search_lines(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let mine: Vec<_> = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .filter(|e| e.outside.is_none() && e.space == s.vault.home_space())
            .take(2)
            .map(|e| e.id)
            .collect()
    });
    assert_eq!(mine.len(), 2);
    let count = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.agenda.events.len(),
            _ => 0,
        })
    };
    let n0 = count(cx);
    let h2 = h;
    for id in &mine {
        let id = *id;
        let a2 = app.clone();
        cx.update_window(h2.into(), move |_, window, cx| {
            a2.update(cx, |a, cx| a.pick_work(Some(id), None, window, cx));
        })
        .unwrap();
    }
    cx.run_until_parked();
    assert!(window_has(cx, h, "cal-picked"));
    act(cx, h, |w, cx| w.click("cal-picked-delete", cx));
    assert_eq!(count(cx), n0 - 2);
    assert!(!window_has(cx, h, "cal-picked"));
    // One Ctrl+Z: both back.
    assert!(app.update(cx, |a, cx| a.agenda_undo(false, cx)));
    assert_eq!(count(cx), n0);
    // Picked again: Ctrl+D duplicates both, Esc lets go.
    for id in &mine {
        let id = *id;
        let a2 = app.clone();
        cx.update_window(h.into(), move |_, window, cx| {
            a2.update(cx, |a, cx| a.pick_work(Some(id), None, window, cx));
        })
        .unwrap();
    }
    cx.run_until_parked();
    act(cx, h, |w, cx| w.press("ctrl-d", cx));
    assert_eq!(count(cx), n0 + 2);
    for id in &mine {
        let id = *id;
        let a2 = app.clone();
        cx.update_window(h.into(), move |_, window, cx| {
            a2.update(cx, |a, cx| a.pick_work(Some(id), None, window, cx));
        })
        .unwrap();
    }
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.agenda.several.is_empty(),
        _ => false,
    }));

    // The Library's search: a page found by its text shows the line.
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    act(cx, h, |w, cx| {
        w.click("lib-search", cx);
        w.input("goals, pages", cx);
    });
    let found = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.blocks
                    .iter()
                    .any(|b| b.text.to_lowercase().contains("goals, pages"))
            })
            .map(|(id, _)| *id)
            .expect("the kick-off notes")
    });
    assert!(window_has(cx, h, &format!("lib-found-{found}")));
    // 22/12/2026 (audit): the line found opens its page, as the row above it.
    act(cx, h, |w, cx| w.click(format!("lib-found-{found}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.open, Some(found));
    });
}

/// 01/12/2026: "Full width" in a page's right-click menu is a box to tick, and the menu stays
/// open when it is ticked; a page shows no comments until "/" › Comments places them.
#[gpui_kit::test]
fn full_width_box_and_comments_block(cx: &mut TestAppContext) {
    use cleis_app::screens::page_blocks::{Pick, slash_kinds};
    use cleis_core::library::BlockKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    // A page of the tree (not a row of a table), without comments.
    let site = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.kind == cleis_core::library::NodeKind::Page
                    && n.meta.parent.is_none()
                    && !n.meta.template
                    && n.meta.trashed.is_none()
                    && n.doc.comments().is_empty()
                    && !n.blocks.is_empty()
            })
            .unwrap()
            .0
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.open_page(site, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    let wide = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.library.nodes[&site].meta.wide,
            _ => panic!(),
        })
    };
    // Full width: ticked, the menu still open; unticked.
    assert!(!wide(cx));
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{site}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-wide", cx));
    assert!(wide(cx));
    assert!(window_has(cx, h, "cx-lib-wide"), "the menu stays open");
    act(cx, h, |w, cx| w.click("cx-lib-wide", cx));
    assert!(!wide(cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    // Mockup 76a: the menu in groups (A) by default; the button at the top right turns it into
    // a row of icons (B), kept for the next time.
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{site}"), cx));
    assert!(window_has(cx, h, "cx-lib-rename"));
    assert!(!app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.prefs.library.menu_compact,
        _ => panic!(),
    }));
    act(cx, h, |w, cx| w.click("cx-lib-compact", cx));
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.prefs.library.menu_compact,
        _ => panic!(),
    }));
    assert!(window_has(cx, h, "cx-lib-compact"), "the menu stays open");
    assert!(window_has(cx, h, "cx-lib-trash"), "the icons of the page");
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.right_click(format!("lib-node-{site}"), cx));
    assert!(window_has(cx, h, "cx-lib-fav"), "reduced again");
    // Text size of the page (mockup 75c), from the menu.
    act(cx, h, |w, cx| w.click("cx-lib-size-l", cx));
    let size = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.library.nodes[&site].meta.text_size.clone(),
            _ => panic!(),
        })
    };
    assert_eq!(size(cx).as_deref(), Some("l"));
    act(cx, h, |w, cx| w.click("cx-lib-size-m", cx));
    assert_eq!(size(cx), None);
    // Back to the groups.
    act(cx, h, |w, cx| w.click("cx-lib-compact", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    // No comments under the page by default.
    assert!(!window_has(cx, h, "lib-comment-box"));
    // "/" offers Comments; chosen, the page shows its comments there.
    assert!(
        slash_kinds("comm")
            .iter()
            .any(|(p, _, _)| *p == Pick::Kind(BlockKind::Comments))
    );
    let last = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.nodes[&site].blocks.last().unwrap().id.clone(),
        _ => panic!(),
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            a.add_block_after(site, &last, BlockKind::Text, true, window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    let line = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.nodes[&site].blocks.last().unwrap().id.clone(),
        _ => panic!(),
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            a.choose_pick(site, &line, Pick::Kind(BlockKind::Comments), window, cx)
        });
    })
    .unwrap();
    cx.run_until_parked();
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) =>
            cleis_app::screens::library::has_comments_block(&s.library.nodes[&site].blocks),
        _ => false,
    }));
    assert!(window_has(cx, h, "lib-comment-box"));
    app.update(cx, |a, cx| a.add_comment(site, "Check the footer", cx));
    cx.run_until_parked();
    let c = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.nodes[&site].doc.comments()[0].id.clone(),
        _ => panic!(),
    });
    assert!(window_has(cx, h, &format!("lib-comment-{c}")));
}

/// D-168: a page's "Linked from", its comments (written, resolved), its version history
/// (a rename taken back), full width, and an ID field that numbers the rows, new ones after.
#[gpui_kit::test]
fn page_links_comments_versions_and_ids(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let find = |cx: &mut TestAppContext, title: &str| {
        let title = title.to_owned();
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            *s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == title)
                .unwrap()
                .0
        })
    };
    let site = find(cx, "Site redesign");
    let notes = find(cx, "Kick-off — notes");
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.open_page(site, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    // Linked from the notes that mention it.
    act(cx, h, |w, cx| w.click("lib-backlinks", cx));
    assert!(window_has(cx, h, &format!("lib-backlink-{notes}")));
    // 03/12/2026: a page made in a page is not "Linked from" its parent.
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let ui = &s.library;
        let mut kids = 0;
        for (id, n) in &ui.nodes {
            if let Some(parent) = n.meta.parent {
                kids += 1;
                assert!(!cleis_app::screens::library::backlinks(ui, *id).contains(&parent));
            }
        }
        assert!(kids > 0);
    });
    // A comment written, then resolved.
    app.update(cx, |a, cx| a.add_comment(site, "Check the footer", cx));
    let c = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let cs = s.library.nodes[&site].doc.comments();
        cs.iter()
            .find(|c| c.text == "Check the footer")
            .unwrap()
            .id
            .clone()
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, &format!("lib-comment-{c}")));
    app.update(cx, |a, cx| a.resolve_comment(site, &c, true, cx));
    assert!(app.read_with(cx, |a, _| {
        match &a.phase {
            Phase::Main(s) => s.library.nodes[&site]
                .doc
                .comments()
                .iter()
                .any(|x| x.id == c && x.resolved),
            _ => false,
        }
    }));
    // Full width.
    app.update(cx, |a, cx| {
        a.lib_change(site, |d| d.set_wide(true), cx);
    });
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.nodes[&site].meta.wide,
        _ => false,
    }));
    // The version history: the page as it was, brought back.
    app.update(cx, |a, cx| a.open_history(site, cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, "lib-history"));
    let n = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.history.as_ref().unwrap().versions.len(),
        _ => 0,
    });
    assert!(n >= 1);
    app.update(cx, |a, cx| a.close_history(cx));
    // An ID field: the rows numbered oldest first, a new row next.
    let projects = find(cx, "Projects");
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            a.add_table_field(projects, "auto_id", window, cx)
        });
    })
    .unwrap();
    cx.run_until_parked();
    let (fid, max) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.library.nodes[&projects]
            .fields
            .iter()
            .find(|f| matches!(f.kind, cleis_core::library::FieldKind::AutoId { .. }))
            .unwrap()
            .id
            .clone();
        let ids: Vec<f64> = s
            .library
            .nodes
            .values()
            .filter(|n| n.meta.parent == Some(projects))
            .filter_map(|n| match n.cells.get(&f) {
                Some(cleis_core::library::Cell::Number(v)) => Some(*v),
                _ => None,
            })
            .collect();
        assert!(!ids.is_empty());
        (f, ids.iter().cloned().fold(0., f64::max))
    });
    let row = app
        .update(cx, |a, cx| a.new_row(projects, vec![], cx))
        .unwrap();
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => matches!(
            s.library.nodes[&row].cells.get(&fid),
            Some(cleis_core::library::Cell::Number(v)) if *v == max + 1.
        ),
        _ => false,
    }));
}

/// Scenario (D-171): in a new page, "/" › Columns, Equation, Bookmark, Table of contents,
/// Synced block; the columns grow and shrink; the handbook's synced contact block, copied into
/// the brief, edited from there, then unsynced; the handbook shown as a preview.
#[gpui_kit::test]
fn columns_formulas_bookmarks_and_synced_blocks(cx: &mut TestAppContext) {
    use cleis_core::library::{BlockKind, Target};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
        a.web_stand_in = Some(
            "<html><head><title>Ignored</title><meta property=\"og:title\" content=\"Example Studio\">\
             <meta name=\"description\" content=\"Posters &amp; sites\"></head></html>"
                .into(),
        )
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Blocks", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let blocks = |cx: &mut TestAppContext, p| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&p].blocks.clone()
        })
    };
    // A heading, then the table of contents above it lists it.
    act(cx, h, |w, cx| w.input("# Plan", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("/contents", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let b = blocks(cx, page);
    let head = b
        .iter()
        .find(|x| x.kind == BlockKind::H1)
        .unwrap()
        .id
        .clone();
    let toc = b
        .iter()
        .find(|x| x.kind == BlockKind::Toc)
        .expect("a table of contents");
    assert!(window_has(cx, h, &format!("toc-line-{head}")));
    let line: &'static str = Box::leak(format!("toc-line-{head}").into_boxed_str());
    act(cx, h, |w, cx| w.click(line, cx));
    let _ = toc;
    // Columns: two, typed in the first; a third added, then taken away.
    act(cx, h, |w, cx| w.input("/columns", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("Left side", cx));
    let cols = blocks(cx, page)
        .into_iter()
        .find(|x| x.kind == BlockKind::Columns)
        .expect("columns");
    assert_eq!(cols.tabs.len(), 2);
    assert_eq!(cols.tabs[0].children[0].text, "Left side");
    let add: &'static str = Box::leak(format!("col-add-{}", cols.id).into_boxed_str());
    act(cx, h, |w, cx| w.hover(format!("cols-{}", cols.id), cx));
    act(cx, h, |w, cx| w.hover(add, cx));
    act(cx, h, |w, cx| w.click(add, cx));
    let cols = blocks(cx, page)
        .into_iter()
        .find(|x| x.kind == BlockKind::Columns)
        .unwrap();
    assert_eq!(cols.tabs.len(), 3);
    let third = cols.tabs[2].id.clone();
    app.update(cx, |a, cx| {
        a.lib_change(page, |d| d.remove_column(&third), cx);
    });
    assert_eq!(
        blocks(cx, page)
            .into_iter()
            .find(|x| x.kind == BlockKind::Columns)
            .unwrap()
            .tabs
            .len(),
        2
    );
    // A formula, typed in LaTeX, typeset once left.
    let last = blocks(cx, page).last().unwrap().id.clone();
    app.update(cx, |a, cx| {
        let p = page;
        a.lib_change(
            p,
            |d| {
                d.insert(
                    cleis_core::library::Place::After(last.clone()),
                    &cleis_core::library::Block::new(BlockKind::Text, ""),
                )
            },
            cx,
        );
    });
    let line = blocks(cx, page).last().unwrap().id.clone();
    let a2 = app.clone();
    let l2 = line.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.edit_block(page, &l2, Some(0), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.input("/equation", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("a^2+b^2=c^2", cx));
    let eq = blocks(cx, page)
        .into_iter()
        .find(|x| x.kind == BlockKind::Equation)
        .expect("a formula");
    assert_eq!(eq.text, "a^2+b^2=c^2");
    assert!(
        window_has(cx, h, &format!("eq-live-{}", eq.id)),
        "typeset as it is typed"
    );
    act(cx, h, |w, cx| w.press("escape", cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, &format!("eq-{}", eq.id)));
    // A bookmark: the address typed, its page's card read.
    app.update(cx, |a, cx| {
        let eq_id = eq.id.clone();
        a.lib_change(
            page,
            |d| {
                d.insert(
                    cleis_core::library::Place::After(eq_id),
                    &cleis_core::library::Block::new(BlockKind::Text, ""),
                )
            },
            cx,
        );
    });
    let line = blocks(cx, page).last().unwrap().id.clone();
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.edit_block(page, &line, Some(0), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.input("/bookmark", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("example-studio.com", cx));
    assert!(window_has(cx, h, "slash-bookmark"));
    act(cx, h, |w, cx| w.press("enter", cx));
    cx.run_until_parked();
    let bm = blocks(cx, page)
        .into_iter()
        .find(|x| x.kind == BlockKind::Bookmark)
        .expect("a bookmark");
    assert_eq!(bm.target.as_deref(), Some("https://example-studio.com"));
    assert_eq!(bm.text, "Example Studio");
    assert_eq!(bm.view.as_deref(), Some("Posters & sites"));
    assert_eq!(bm.icon.as_deref(), Some("example-studio.com"));
    assert!(window_has(cx, h, &format!("bookmark-{}", bm.id)));

    // The handbook's contact block, synced here: "/" › Synced block › the one of the Library.
    let (handbook, brief) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let find = |t: &str| {
            *s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == t)
                .unwrap()
                .0
        };
        (find("Studio handbook"), find("Wireframe brief"))
    });
    act(cx, h, |w, cx| w.input("/synced", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    assert!(window_has(cx, h, "slash-synced-new") && window_has(cx, h, "slash-synced-0"));
    act(cx, h, |w, cx| w.press("down", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let original = blocks(cx, handbook)
        .into_iter()
        .find(|x| x.kind == BlockKind::Synced)
        .unwrap();
    let copy = blocks(cx, page)
        .into_iter()
        .find(|x| x.kind == BlockKind::Synced)
        .expect("a synced copy");
    assert_eq!(
        copy.target,
        Some(cleis_app::screens::lib_blocks::synced_key(
            handbook,
            &original.id
        ))
    );
    // Shown here with the original's lines; written here, changed there.
    let first = original.children[0].id.clone();
    settings_down(cx, h, "lib-page-scroll", 2000.);
    assert!(window_has(cx, h, &format!("synced-{}", copy.id)));
    let cid = copy.id.clone();
    act(cx, h, move |w, _| {
        let f = w.find(format!("synced-{cid}"));
        assert!(
            f.bounds().size.height > px(48.),
            "the original's two lines here"
        );
    });
    app.update(cx, |a, cx| {
        a.lib_change(
            handbook,
            |d| d.set_text(&first, "**Studio**: +33 1 99 00 00 00"),
            cx,
        );
    });
    let in_brief = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let b = s.library.nodes[&brief]
            .blocks
            .iter()
            .find(|x| x.kind == BlockKind::Synced)
            .cloned()
            .unwrap();
        cleis_app::screens::lib_blocks::synced_original(s, &b)
            .map(|(_, _, o)| o.children[0].text.clone())
    });
    assert_eq!(in_brief.as_deref(), Some("**Studio**: +33 1 99 00 00 00"));
    // Unsynced: its own copy of the lines, no longer following.
    let copy_id = copy.id.clone();
    app.update(cx, |a, cx| a.unsync_block(page, &copy_id, cx));
    let b = blocks(cx, page);
    assert!(!b.iter().any(|x| x.kind == BlockKind::Synced));
    assert!(
        b.iter()
            .any(|x| x.text == "**Studio**: +33 1 99 00 00 00" && x.id != first)
    );
    // The brief shows the handbook as a preview; one line again from its menu.
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.open_page(brief, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    let link = blocks(cx, brief)
        .into_iter()
        .find(|x| {
            x.kind == BlockKind::Link
                && x.target.as_deref().and_then(Target::parse) == Some(Target::Page(handbook))
        })
        .unwrap();
    assert!(window_has(cx, h, &format!("preview-{}", link.id)));
    app.update(cx, |a, cx| a.link_view(brief, &link.id, false, cx));
    cx.run_until_parked();
    assert!(!window_has(cx, h, &format!("preview-{}", link.id)));
    // Markdown and PDF carry the formula and the synced lines.
    let md = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_core::library::blocks_markdown(&cleis_app::screens::lib_blocks::with_synced(
            s,
            &s.library.nodes[&brief].blocks,
        ))
    });
    assert!(md.contains("+33 1 99 00 00 00"), "{md}");

    // Mockup 64i: its page's card read once for the hover; right-click › Show as › Text, and the
    // next bookmark shows as text too.
    act(cx, h, |w, cx| w.click(format!("lib-node-{page}"), cx));
    cx.run_until_parked();
    assert!(app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.web["https://example-studio.com"]
            .card
            .as_ref()
            .is_some_and(|c| c.title == "Example Studio")
    }));
    act(cx, h, |w, cx| {
        w.right_click(format!("bookmark-{}", bm.id), cx)
    });
    assert!(window_has(cx, h, "cx-blk-bm-card"));
    act(cx, h, |w, cx| w.click("cx-blk-bm-text", cx));
    let bm = blocks(cx, page)
        .into_iter()
        .find(|x| x.id == bm.id)
        .unwrap();
    assert_eq!(bm.color.as_deref(), Some("text"));
    assert!(app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.prefs.library.link_show == "text"
    }));
    assert!(window_has(cx, h, &format!("bookmark-{}", bm.id)));
}

/// D-176 (01/12/2026, "I am signed in on 3 PCs, none is listed"): Settings › Devices lists the
/// computers that open the vault (each writes its own line, carried by the sync), this one
/// first; another one can be forgotten. The organization's server sessions follow.
#[gpui_kit::test]
fn devices_of_the_vault(cx: &mut TestAppContext) {
    let (dir, h, app) = demo_open(cx);
    let path = dir.path().join("demo.cleis");
    let me = cleis_app::screens::devices::this_device(&path);
    assert!(cleis_app::screens::devices::id_path(&path).exists());
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("sub-Devices", cx));
    assert!(window_has(cx, h, "device-0") && window_has(cx, h, "device-2"));
    assert!(!window_has(cx, h, "forget-device-0"), "not this one");
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let list = s.vault.devices().unwrap();
        assert_eq!(list.len(), 3);
        let mine = list
            .iter()
            .find(|d| d.id == me)
            .expect("this computer wrote itself");
        assert_eq!(mine.version, env!("CARGO_PKG_VERSION"));
    });
    reveal(cx, h, "forget-device-2");
    act(cx, h, |w, cx| w.click("forget-device-2", cx));
    // 16/12/2026: asked first; kept as forgotten (that device erases itself at its next sync).
    assert!(window_has(cx, h, "confirm-ok"));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let list = s.vault.devices().unwrap();
        assert_eq!(list.iter().filter(|d| !d.forgotten).count(), 2);
        assert_eq!(list.iter().filter(|d| d.forgotten).count(), 1);
    });
    assert!(!window_has(cx, h, "device-2"));
    // Opened again soon after: its line is not written again (each write is a change to sync).
    let before = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.vault.devices().unwrap(),
        _ => panic!(),
    });
    app.update(cx, |a, _| a.note_device());
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.vault.devices().unwrap(), before);
    });
    // This computer forgotten from another one: back at the first launch, its files gone.
    app.update(cx, |a, cx| {
        a.demo = false;
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let mut d = s
            .vault
            .devices()
            .unwrap()
            .into_iter()
            .find(|d| d.id == me)
            .unwrap();
        d.forgotten = true;
        s.vault.put_device(&d).unwrap();
        s.forgotten_checked = 0;
        cx.notify();
    });
    act(cx, h, |_, _| {});
    act(cx, h, |_, _| {});
    app.read_with(cx, |a, _| {
        assert!(
            matches!(a.phase, Phase::Welcome(_)),
            "back at the first launch"
        );
    });
    assert!(!path.exists());
}

/// D-177 (01/12/2026): "clear the clipboard after each paste": Settings › Account › Clipboard
/// for one's own copies (the organization's Security policy for its items: `tests/org.rs`). (The paste itself is
/// the system's: Windows delayed rendering, macOS promised item; not on Linux, where a copy
/// stays the usual one.)
#[gpui_kit::test]
fn clipboard_after_paste(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("sub-Clipboard", cx));
    // (17/12/2026: the scroll to the card had not ended on the Windows runner.)
    reveal(cx, h, "clip-paste");
    // On by default (07/12/2026); the switch turns it off and on again.
    act(cx, h, |w, cx| w.click("clip-paste", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.prefs.clipboard_after_paste);
    });
    act(cx, h, |w, cx| w.click("clip-paste", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.clipboard_after_paste);
    });
    // Here (Linux, shortcuts off in the tests) the usual copy is made.
    app.update(cx, |a, cx| a.copy("Bk-2026!".into(), "Password", cx));
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("Bk-2026!")
    );
}

/// D-177 (01/12/2026, "linked apps: several accounts"): a second Figma account chosen in Quick
/// Access for the Figma app is linked too (it matches the app by its name); an unrelated item
/// found by a search is filled, not linked. With two linked, "Fill best match" does not pick one:
/// Quick Access lists both first. Settings › Autofill shows them under the app. Accounts whose
/// name is not in the window's title are linked by their likeness to the first (01/12/2026).
#[gpui_kit::test]
fn several_accounts_for_one_app(cx: &mut TestAppContext) {
    use cleis_autofill::{Foreground, WindowRef};
    use cleis_core::autofill::{Context, Reason};
    let (_dir, h, app) = demo_open(cx);
    let second = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let figma = s
            .entries
            .iter()
            .find(|e| e.name == "Figma")
            .unwrap()
            .clone();
        let mut e = cleis_core::Entry::new(figma.space, "Figma");
        e.username = "lea.personal@example-mail.com".into();
        s.vault.put_entry(&e).unwrap();
        s.entries.push(e.clone());
        s.refilter();
        e.id
    });
    let fg = Foreground {
        window: WindowRef(42),
        monitor: None,
        context: Context {
            program: "figma.exe".into(),
            app_name: "Figma".into(),
            title: "Figma".into(),
            url: None,
        },
    };
    let pick = |cx: &mut TestAppContext, id: cleis_core::EntryId| {
        let fg2 = fg.clone();
        app.update(cx, |a, cx| a.open_quick_access(fg2, cx));
        cx.run_until_parked();
        let at = app.read_with(cx, |a, _| {
            cleis_app::screens::quick_access::items(a, &fg, "")
                .iter()
                .position(|i| i.id == id)
                .unwrap()
        });
        let qa = app.read_with(cx, |a, _| a.autofill.quick_access).unwrap();
        let qa = qa.downcast::<Root>().unwrap();
        for _ in 0..at {
            act(cx, qa, |w, cx| w.press("down", cx));
        }
        act(cx, qa, |w, cx| w.press("enter", cx));
    };
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries
            .iter()
            .find(|e| e.name == "Figma" && e.id != second)
            .unwrap()
            .id
    });
    pick(cx, first);
    pick(cx, second);
    let slack = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries.iter().find(|e| e.name == "Slack").unwrap().id
    });
    pick(cx, slack);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let linked: Vec<_> = s
            .entries
            .iter()
            .filter(|e| e.linked_apps.iter().any(|l| l.program == "figma.exe"))
            .map(|e| e.id)
            .collect();
        assert_eq!(linked.len(), 2, "both Figma accounts, not Slack");
        assert!(linked.contains(&first) && linked.contains(&second));
        let ranked = cleis_core::autofill::rank(&s.entries, &fg.context);
        assert_eq!(
            cleis_core::autofill::best(&ranked, true),
            None,
            "asks which"
        );
        let items = cleis_app::screens::quick_access::items(a, &fg, "");
        assert!(items[..2].iter().all(|i| i.matched == Some(Reason::Linked)));
    });
    // 01/12/2026: accounts whose name is not in the window's title ("Riot - EU" in "Riot
    // Client"): the first one picked is linked, the others too since they bear its name; an
    // unrelated item stays unlinked.
    let riots: Vec<cleis_core::EntryId> = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let space = s.entries[0].space;
        let ids = ["Shaddh", "Zhyrafa", "Road2Dirt1"]
            .iter()
            .map(|user| {
                let mut e = cleis_core::Entry::new(space, "Riot - EU");
                e.username = (*user).into();
                s.vault.put_entry(&e).unwrap();
                s.entries.push(e.clone());
                e.id
            })
            .collect();
        s.refilter();
        ids
    });
    let riot = Foreground {
        window: WindowRef(43),
        monitor: None,
        context: Context {
            program: "Riot Client.exe".into(),
            app_name: "Riot Client".into(),
            title: "Riot Client".into(),
            url: None,
        },
    };
    let pick_in = |cx: &mut TestAppContext, fg: &Foreground, id: cleis_core::EntryId| {
        let fg2 = fg.clone();
        app.update(cx, |a, cx| a.open_quick_access(fg2, cx));
        cx.run_until_parked();
        let at = app.read_with(cx, |a, _| {
            cleis_app::screens::quick_access::items(a, fg, "")
                .iter()
                .position(|i| i.id == id)
                .unwrap()
        });
        let qa = app.read_with(cx, |a, _| a.autofill.quick_access).unwrap();
        let qa = qa.downcast::<Root>().unwrap();
        for _ in 0..at {
            act(cx, qa, |w, cx| w.press("down", cx));
        }
        act(cx, qa, |w, cx| w.press("enter", cx));
    };
    for id in &riots {
        pick_in(cx, &riot, *id);
    }
    pick_in(cx, &riot, slack);
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let linked: Vec<_> = s
            .entries
            .iter()
            .filter(|e| e.linked_apps.iter().any(|l| l.program == "Riot Client.exe"))
            .map(|e| e.id)
            .collect();
        assert_eq!(linked.len(), 3, "the three Riot accounts, not Slack");
        assert!(riots.iter().all(|r| linked.contains(r)));
        let items = cleis_app::screens::quick_access::items(a, &riot, "");
        assert!(items[..3].iter().all(|i| i.matched == Some(Reason::Linked)));
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Autofill", cx));
    assert!(window_has(cx, h, "unlink-0") && window_has(cx, h, "unlink-1"));
}

/// 01/12/2026: in the form of a new event or task, Tab switches Event / Task; a project typed
/// that does not exist is made, a row of the project table; My Tasks names its days first,
/// their dates smaller beside them.
#[gpui_kit::test]
fn work_form_tab_and_own_project(cx: &mut TestAppContext) {
    use cleis_app::screens::agenda::FormKind;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.click("new-task", cx));
    let kind = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.agenda.form.as_ref().unwrap().kind,
            _ => panic!(),
        })
    };
    assert_eq!(kind(cx), FormKind::Task);
    act(cx, h, |w, cx| w.press("tab", cx));
    assert_eq!(kind(cx), FormKind::Event);
    std::thread::sleep(std::time::Duration::from_millis(100));
    act(cx, h, |w, cx| w.press("tab", cx));
    assert_eq!(kind(cx), FormKind::Task);
    // Project: one of one's own.
    act(cx, h, |w, cx| w.click("form-project", cx));
    act(cx, h, |w, cx| w.input("Winter catalogue", cx));
    act(cx, h, |w, cx| w.click("project-new", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let page = s
            .agenda
            .form
            .as_ref()
            .unwrap()
            .page
            .expect("the new project");
        assert_eq!(
            cleis_app::screens::library::title_of(&s.library, page),
            "Winter catalogue"
        );
        let table = s.library.nodes.get(&page).unwrap().meta.parent.unwrap();
        assert_eq!(cleis_app::screens::agenda::project_table(s), Some(table));
        // D-266: its file number left empty.
        let n = s.library.nodes.get(&page).unwrap();
        assert!(!n.cells.contains_key("no"), "no number given");
    });
}

/// D-179 (01/12/2026): two weeks before a yearly subscription renews, the bell says so (also
/// with the Calendar tab hidden); Open shows the item; Settings › General › Notifications
/// turns it off. Off, Pending and monthly subscriptions are not said.
#[gpui_kit::test]
fn yearly_renewal_notice(cx: &mut TestAppContext) {
    use cleis_core::entry::Subscription;
    use cleis_core::money::{Money, Period};
    let (_dir, h, app) = demo_open(cx);
    let today = cleis_core::entry::today_days();
    let iso = |d: i64| {
        let (y, m, dd) = cleis_core::work::ymd(d);
        format!("{y:04}-{m:02}-{dd:02}")
    };
    let id = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        for e in s.entries.iter_mut() {
            e.renewal = None;
            e.more_plans.clear();
        }
        let e = &mut s.entries[0];
        e.subscription = Subscription::Active;
        e.price = Some(Money::new(12_000, "EUR", Some(Period::Year)));
        e.renewal = Some(iso(today + 10));
        let id = e.id;
        let mut monthly = s.entries[1].clone();
        monthly.subscription = Subscription::Active;
        monthly.price = Some(Money::new(1_000, "EUR", Some(Period::Month)));
        monthly.renewal = Some(iso(today + 5));
        s.entries[1] = monthly;
        let mut off = s.entries[2].clone();
        off.subscription = Subscription::Off;
        off.price = Some(Money::new(9_000, "EUR", Some(Period::Year)));
        off.renewal = Some(iso(today + 3));
        s.entries[2] = off;
        s.prefs.tabs.calendar = false;
        cx.notify();
        id
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "bell"), "shown for the renewal");
    act(cx, h, |w, cx| w.click("bell", cx));
    let renewals = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::agenda_org::notes(s)
                .into_iter()
                .filter(|n| n.key.starts_with("renew:"))
                .count()
        })
    };
    assert_eq!(renewals(cx), 1, "the yearly one only");
    // D-263: a click on the notification itself opens the item.
    let key = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::agenda_org::notes(s)
            .into_iter()
            .find(|n| n.key.starts_with("renew:"))
            .unwrap()
            .key
    });
    act(cx, h, |w, cx| w.click(format!("note-{key}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.selected, Some(id));
        assert!(!s.agenda.bell, "the bell closed");
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Notifications", cx));
    reveal(cx, h, "renewal-notice");
    act(cx, h, |w, cx| w.click("renewal-notice", cx));
    assert_eq!(renewals(cx), 0);
    assert!(!window_has(cx, h, "bell"));
}

/// 02/12/2026: the calendar's reminders of the day are in the bell too (here a monthly renewal,
/// which the yearly notice of D-179 does not tell); Open shows the item; Settings › Preferences
/// › Notifications › Calendar reminders turns them off.
#[gpui_kit::test]
fn reminders_of_the_day_in_the_bell(cx: &mut TestAppContext) {
    use cleis_core::entry::Subscription;
    use cleis_core::money::{Money, Period};
    let (_dir, h, app) = demo_open(cx);
    let today = cleis_app::screens::agenda::today();
    let (y, m, d) = cleis_core::work::ymd(today);
    let id = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        for e in s.entries.iter_mut() {
            e.renewal = None;
            e.more_plans.clear();
        }
        let e = &mut s.entries[0];
        e.subscription = Subscription::Active;
        e.price = Some(Money::new(1_000, "EUR", Some(Period::Month)));
        e.renewal = Some(format!("{y:04}-{m:02}-{d:02}"));
        s.prefs.calendar.renewals = true;
        s.prefs.calendar.off.remove("renewals");
        let id = e.id;
        cx.notify();
        id
    });
    cx.run_until_parked();
    let marks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::agenda_org::notes(s)
                .into_iter()
                .filter(|n| n.key.starts_with("mark:"))
                .map(|n| n.key)
                .collect::<Vec<_>>()
        })
    };
    let keys = marks(cx);
    assert_eq!(keys.len(), 1, "{keys:?}");
    act(cx, h, |w, cx| w.click("bell", cx));
    act(cx, h, |w, cx| w.click(format!("mark-open-{}", keys[0]), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.selected, Some(id));
        assert!(!s.agenda.bell, "the bell closes");
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    act(cx, h, |w, cx| w.click("sub-Notifications", cx));
    reveal(cx, h, "reminder-notice");
    act(cx, h, |w, cx| w.click("reminder-notice", cx));
    assert!(marks(cx).is_empty());
}

/// Audit of 02/12/2026: every tool of "/" put in a page, drawn, copied, moved, printed
/// (Markdown, PDF), removed and taken back: no panic, and the page's other blocks stay.
#[gpui_kit::test]
fn every_slash_tool_is_undone(cx: &mut TestAppContext) {
    use cleis_app::screens::page_blocks::{Pick, slash_kinds};
    use cleis_core::library::BlockKind;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.kind == cleis_core::library::NodeKind::Page
                    && n.meta.parent.is_none()
                    && !n.meta.template
                    && n.meta.trashed.is_none()
                    && !n.blocks.is_empty()
            })
            .unwrap()
            .0
    });
    open_lib_page(cx, h, &app, page);
    let blocks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.library.nodes[&page].blocks.clone(),
            _ => panic!(),
        })
    };
    let live = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .library
                .nodes
                .values()
                .filter(|n| n.meta.trashed.is_none())
                .count(),
            _ => 0,
        })
    };
    let before = blocks(cx);
    let nodes_before = live(cx);
    for (pick, name, _) in slash_kinds("") {
        if pick == Pick::Kind(BlockKind::File) {
            continue; // the computer's file picker
        }
        let start = blocks(cx);
        let last = start.last().unwrap().id.clone();
        let a2 = app.clone();
        cx.update_window(h.into(), move |_, window, cx| {
            a2.update(cx, |a, cx| {
                a.add_block_after(page, &last, BlockKind::Text, true, window, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        let line = blocks(cx).last().unwrap().id.clone();
        let a2 = app.clone();
        let l2 = line.clone();
        cx.update_window(h.into(), move |_, window, cx| {
            a2.update(cx, |a, cx| a.choose_pick(page, &l2, pick, window, cx));
        })
        .unwrap();
        cx.run_until_parked();
        // Escape: whatever the tool was waiting for is given up.
        act(cx, h, |w, cx| w.press("escape", cx));
        act(cx, h, |w, cx| w.press("escape", cx));
        let now = blocks(cx);
        let new: Vec<_> = now
            .iter()
            .filter(|b| !start.iter().any(|s| s.id == b.id))
            .cloned()
            .collect();
        // D-183: nothing left pointing nowhere.
        assert!(
            !new.iter()
                .any(|b| matches!(b.kind, BlockKind::Link | BlockKind::TableView)
                    && b.target.is_none()),
            "{name}: a block without its target"
        );
        // Markdown and PDF of the page as it stands, what each block holds said.
        let md = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => cleis_core::library::blocks_markdown_with(&now, &|b| {
                cleis_app::screens::lib_blocks::export_lines(s, page, b)
            }),
            _ => String::new(),
        });
        if new.iter().any(|b| b.kind == BlockKind::Toc) {
            assert!(md.contains("- "), "{name}: the contents in the Markdown");
        }
        if new.iter().any(|b| b.kind == BlockKind::TableView) {
            assert!(md.contains("**"), "{name}: the table in the Markdown");
        }
        let pdf = cleis_app::page_pdf::page_pdf("Audit", &now, &|_| vec![]);
        assert!(pdf.starts_with(b"%PDF"), "{name}");
        // Its menu: a copy, moved up and down, removed.
        if let Some(b) = new.first() {
            let id = b.id.clone();
            for step in 0..4 {
                let id = id.clone();
                app.update(cx, |a, cx| {
                    if let Phase::Main(s) = &mut a.phase {
                        s.library.block_menu = Some(id.clone());
                    }
                    match step {
                        0 => a.block_duplicate(page, cx),
                        1 => a.block_nudge(page, false, cx),
                        2 => a.block_nudge(page, true, cx),
                        _ => a.block_remove(page, cx),
                    }
                });
                cx.run_until_parked();
                act(cx, h, |_, _| {});
            }
        }
        // Everything this tool did is taken back.
        for _ in 0..12 {
            let done = app.update(cx, |a, cx| a.lib_undo(false, cx));
            cx.run_until_parked();
            if !done || blocks(cx).len() == start.len() {
                break;
            }
        }
        let after = blocks(cx);
        assert_eq!(after.len(), start.len(), "{name}: taken back");
        assert_eq!(live(cx), nodes_before, "{name}: what it made goes too");
    }
    assert_eq!(blocks(cx).len(), before.len());
}

/// Audit of 02/12/2026: every fixed line of every right-click menu is clicked once (its
/// confirmation, if any, cancelled): nothing panics; what each one changes is written down.
#[gpui_kit::test]
fn every_menu_line_does_something(cx: &mut TestAppContext) {
    use cleis_app::screens::ctx::CtxTarget;
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::agenda_shared(s);
    });
    cx.run_until_parked();
    // The ids written as plain text in the menus' file.
    let src = include_str!("../src/screens/ctx.rs");
    let mut ids: Vec<String> = src
        .split("\"cx-")
        .skip(1)
        .filter_map(|p| p.split('"').next())
        .filter(|p| !p.contains('{') && !p.is_empty())
        .map(|p| format!("cx-{p}"))
        .collect();
    ids.sort();
    ids.dedup();
    let print = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else {
                return "locked".to_owned();
            };
            format!(
                "{:?}|{:?}|menu{}|ask{}|e{}/{}|c{}/{}|n{}|ev{}|k{}|{:?}|{:?}|{:?}|{}|form{}",
                s.tab,
                s.toast,
                s.ctx.is_some(),
                s.confirm.is_some(),
                s.entries.len(),
                s.trash.len(),
                s.contacts.len(),
                s.contact_trash.len(),
                s.library
                    .nodes
                    .values()
                    .filter(|n| n.meta.trashed.is_none())
                    .count(),
                s.agenda.events.len(),
                s.agenda.tasks.len(),
                s.selected,
                s.selected_contact,
                s.library.open,
                s.settings_page,
                s.agenda.form.is_some(),
            )
        })
    };
    let kinds: [(&str, &str); 14] = [
        ("Entry", "tab-Vault"),
        ("Space", "tab-Vault"),
        ("ListVoid", "tab-Vault"),
        ("SidebarVoid", "tab-Vault"),
        ("Trash", "tab-Vault"),
        ("Contact", "tab-Contacts"),
        ("ContactsVoid", "tab-Contacts"),
        ("ContactsSidebar", "tab-Contacts"),
        ("ContactTrash", "tab-Contacts"),
        ("Event", "tab-Calendar"),
        ("Task", "tab-Calendar"),
        ("Day", "tab-Calendar"),
        ("Lib", "tab-Library"),
        ("LibTrash", "tab-Library"),
    ];
    for (kind, tab) in kinds {
        let target = |cx: &mut TestAppContext| -> Option<CtxTarget> {
            app.read_with(cx, |a, _| {
                let Phase::Main(s) = &a.phase else {
                    return None;
                };
                Some(match kind {
                    "Entry" => CtxTarget::Entry(s.entries.first()?.id),
                    "Space" => CtxTarget::Space(s.entries.iter().map(|e| e.space).next_back()?),
                    "ListVoid" => CtxTarget::ListVoid,
                    "SidebarVoid" => CtxTarget::SidebarVoid,
                    "Trash" => CtxTarget::Trash,
                    "Contact" => CtxTarget::Contact(s.contacts.first()?.id),
                    "ContactsVoid" => CtxTarget::ContactsVoid,
                    "ContactsSidebar" => CtxTarget::ContactsSidebar,
                    "ContactTrash" => CtxTarget::ContactTrash,
                    "Event" => CtxTarget::Work(Some(s.agenda.events.first()?.id), None),
                    "Task" => CtxTarget::Work(None, Some(s.agenda.tasks.first()?.id)),
                    "Day" => CtxTarget::Day(s.agenda.day),
                    "Lib" => {
                        let (id, n) = s.library.nodes.iter().find(|(_, n)| {
                            n.meta.kind == cleis_core::library::NodeKind::Page
                                && n.meta.parent.is_none()
                                && !n.meta.template
                                && n.meta.trashed.is_none()
                        })?;
                        CtxTarget::Lib(Some(*id), Some(n.space))
                    }
                    _ => CtxTarget::LibTrash,
                })
            })
        };
        let open_menu = |cx: &mut TestAppContext| -> bool {
            act(cx, h, |w, cx| w.press("escape", cx));
            act(cx, h, |w, cx| w.press("escape", cx));
            let tab = gpui_kit::SharedString::from(tab);
            if window_has(cx, h, &tab) {
                act(cx, h, move |w, cx| w.click(tab, cx));
            }
            let Some(t) = target(cx) else { return false };
            let a2 = app.clone();
            cx.update_window(h.into(), move |_, window, cx| {
                a2.update(cx, |a, cx| {
                    a.open_ctx(t, gpui_kit::point(px(400.), px(300.)), window, cx)
                });
            })
            .unwrap();
            cx.run_until_parked();
            true
        };
        assert!(open_menu(cx), "{kind}: no target in the demo");
        let here: Vec<String> = ids
            .iter()
            .filter(|id| window_has(cx, h, id))
            .cloned()
            .collect();
        assert!(!here.is_empty(), "{kind}: no line");
        for id in here {
            if !open_menu(cx) || !window_has(cx, h, &id) {
                continue; // an earlier line took the target away (Delete…)
            }
            let before = print(cx);
            let sid = gpui_kit::SharedString::from(id.clone());
            act(cx, h, move |w, cx| w.click(sid, cx));
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
            let after = print(cx);
            // A submenu opens in place (Move to, Sort, Copy); "Full width" ticks itself
            // and the menu stays.
            let in_place = [
                "cx-move",
                "cx-sort",
                "cx-csort",
                "cx-copy",
                "cx-lib-wide",
                "cx-lib-compact",
                "cx-lib-size",
                "cx-lib-export-sub",
                "cx-lib-upload-sub",
                "cx-lib-move",
                "cx-lib-protection",
                "cx-lib-fav",
                "cx-work-cal",
                "cx-cal-connect",
            ];
            assert!(
                before != after || in_place.iter().any(|p| id.starts_with(p)),
                "{kind} {id}: nothing happened"
            );
        }
    }
}

/// 02/12/2026: Reminders folds and unfolds as From Cleis, the choice kept.
#[gpui_kit::test]
fn reminders_fold_like_from_cleis(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let folded = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.prefs.folded_sections.contains("cal-sec-reminders"),
            _ => panic!(),
        })
    };
    assert!(window_has(cx, h, "cal-sec-reminders"));
    assert!(!folded(cx));
    act(cx, h, |w, cx| w.click("cal-sec-reminders", cx));
    assert!(folded(cx));
    act(cx, h, |w, cx| w.click("cal-sec-reminders", cx));
    assert!(!folded(cx));
}

/// D-184: a new row of a table goes away with Ctrl+Z and comes back with Ctrl+Shift+Z.
#[gpui_kit::test]
fn new_table_row_is_undone(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.kind == cleis_core::library::NodeKind::Table && n.meta.trashed.is_none()
            })
            .unwrap()
            .0
    });
    let rows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => cleis_app::screens::library::rows_of(&s.library, table).len(),
            _ => panic!(),
        })
    };
    let before = rows(cx);
    app.update(cx, |a, cx| {
        a.new_row(table, vec![], cx);
    });
    assert_eq!(rows(cx), before + 1);
    app.update(cx, |a, cx| {
        assert!(a.lib_undo(false, cx));
    });
    assert_eq!(rows(cx), before, "undone");
    app.update(cx, |a, cx| {
        assert!(a.lib_undo(true, cx));
    });
    assert_eq!(rows(cx), before + 1, "done again");
}

/// Scenario (02/12/2026): a folder of folders with pictures, SVGs, PDFs and web pages imported
/// into the Library; opening it and moving around stays quick (it froze the window).
#[gpui_kit::test]
fn many_imported_files_stay_quick(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::UploadTo;
    use cleis_core::library::NodeKind;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let src = tempfile::tempdir().unwrap();
    let top = src.path().join("Agency");
    let mut seed = 7u32;
    for f in 0..6 {
        let d = top.join(format!("Client {f}"));
        std::fs::create_dir_all(&d).unwrap();
        let photos: usize = std::env::var("CLEIS_PERF_PHOTOS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8);
        for i in 0..photos {
            // A photo-sized picture of noise (does not compress).
            let img = image::RgbImage::from_fn(1600, 1200, |_, _| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let b = seed.to_le_bytes();
                image::Rgb([b[1], b[2], b[3]])
            });
            img.save(d.join(format!("photo {i}.png"))).unwrap();
        }
        for i in 0..20 {
            let mut svg =
                String::from(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400">"#);
            for k in 0..400 {
                svg.push_str(&format!(
                    r#"<circle cx="{}" cy="{}" r="{}" fill="hsl({} 60% 50%)"/>"#,
                    (k * 37) % 400,
                    (k * 91) % 400,
                    3 + k % 20,
                    k % 360
                ));
            }
            svg.push_str("</svg>");
            std::fs::write(d.join(format!("logo {i}.svg")), svg).unwrap();
        }
        let pages: usize = std::env::var("CLEIS_PERF_PAGES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(100);
        for i in 0..pages {
            std::fs::write(
                d.join(format!("page {i}.html")),
                format!("<html><body><h1>Page {i}</h1></body></html>"),
            )
            .unwrap();
        }
    }
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    app.update(cx, |a, cx| {
        a.upload_paths(
            UploadTo {
                space,
                parent: None,
                blocks: None,
            },
            vec![top.clone()],
            cx,
        )
    });
    let t = std::time::Instant::now();
    cx.run_until_parked();
    eprintln!("import: {:?}", t.elapsed());
    let folders: Vec<_> = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let mut v: Vec<_> = s
            .library
            .nodes
            .iter()
            .filter(|(_, n)| n.meta.kind == NodeKind::Folder)
            .map(|(id, n)| (n.meta.title.clone(), *id))
            .collect();
        v.sort();
        v
    });
    assert!(folders.len() >= 7, "{folders:?}");
    let mut worst = std::time::Duration::ZERO;
    for (name, id) in &folders {
        let t = std::time::Instant::now();
        let (a, id) = (app.clone(), *id);
        cx.update_window(h.into(), |_, w, cx| {
            a.update(cx, |a, cx| a.open_page(id, w, cx))
        })
        .unwrap();
        cx.run_until_parked();
        let _ = cx.update_window(h.into(), |_, w, cx| w.draw(cx).clear(cx));
        let took = t.elapsed();
        eprintln!("{name}: {took:?}");
        worst = worst.max(took);
    }
    // Moving the pointer over the window redraws it: quick once the previews are made.
    let t = std::time::Instant::now();
    for _ in 0..10 {
        let _ = cx.update_window(h.into(), |_, w, cx| w.draw(cx).clear(cx));
    }
    eprintln!("10 frames: {:?}", t.elapsed());
    eprintln!("worst open: {worst:?}");
    // The previews are made small, whatever the pictures' size.
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let thumbs = s.library.files.thumbs.borrow();
        let made: Vec<usize> = thumbs
            .values()
            .filter_map(|t| match t {
                cleis_app::screens::lib_files::Thumb::Image(i, _) => Some(i.bytes().len()),
                _ => None,
            })
            .collect();
        eprintln!("previews: {} made of {}", made.len(), thumbs.len());
        assert!(made.iter().all(|n| *n < 1 << 20), "{made:?}");
    });
}

/// "/" › Social media planning (03/12/2026): the planning made under the page and shown in it,
/// like a Project table; both are in the "/" menu.
#[gpui_kit::test]
fn slash_makes_a_social_media_planning(cx: &mut TestAppContext) {
    use cleis_app::screens::page_blocks::{Pick, slash_kinds};
    use cleis_core::library::{BlockKind, NodeKind};
    assert!(
        slash_kinds("social")
            .iter()
            .any(|(p, _, _)| *p == Pick::SocialPlanning)
    );
    assert!(
        slash_kinds("project")
            .iter()
            .any(|(p, _, _)| *p == Pick::ProjectTable)
    );
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.kind == NodeKind::Page
                    && n.meta.parent.is_none()
                    && !n.meta.template
                    && n.meta.trashed.is_none()
                    && !n.blocks.is_empty()
            })
            .unwrap()
            .0
    });
    open_lib_page(cx, h, &app, page);
    let last = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.nodes[&page].blocks.last().unwrap().id.clone(),
        _ => panic!(),
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            a.add_block_after(page, &last, BlockKind::Text, true, window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.input("/social", cx));
    assert!(window_has(cx, h, "slash-social_planning"));
    act(cx, h, |w, cx| w.press("enter", cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (id, n) = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.parent == Some(page)
                    && n.meta.kind == NodeKind::Table
                    && n.meta.trashed.is_none()
                    && n.meta.title == cleis_app::i18n::tr("Social media planning")
            })
            .expect("a planning under the page");
        assert!(!n.fields.is_empty(), "its columns");
        let shown = s.library.nodes[&page].blocks.iter().any(|b| {
            b.kind == BlockKind::TableView
                && b.target.as_deref() == Some(format!("page:{id}").as_str())
        });
        assert!(shown, "shown in the page");
    });
}

/// Lists sorted by a click on a column's heading, reversed by a second click (03/12/2026):
/// the Vault (Name, Price, 2FA code) and the Contacts (Name, Company); an empty cell stays last.
#[gpui_kit::test]
fn headings_sort_the_vault_and_the_contacts(cx: &mut TestAppContext) {
    use cleis_core::column::{SortKey, Table};
    let (_dir, h, app) = demo_open(cx);
    // Settled when the list is folder lines off: one order for the whole list.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.prefs.folder_lines = false;
            s.refilter();
        }
        cx.notify();
    });
    cx.run_until_parked();
    let names = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.visible
                .iter()
                .map(|i| cleis_core::text::fold(&s.entries[*i].name))
                .collect::<Vec<_>>()
        })
    };
    // Name, up by default: a click turns it down, a second up again.
    let up = names(cx);
    assert!(up.windows(2).all(|w| w[0] <= w[1]));
    act(cx, h, |w, cx| w.click("head-name", cx));
    let down = names(cx);
    assert!(down.windows(2).all(|w| w[0] >= w[1]), "{down:?}");
    act(cx, h, |w, cx| w.click("head-name", cx));
    assert_eq!(names(cx), up);
    // Price: smallest yearly amount first, items without a price last; then reversed.
    let prices = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let c = s
                .columns
                .iter()
                .find(|c| c.table == Table::Vault && c.id.0 == "price")
                .unwrap()
                .clone();
            s.visible
                .iter()
                .map(|i| {
                    s.entries[*i]
                        .cell(&c)
                        .and_then(|v| SortKey::of(&v, &c.kind))
                })
                .collect::<Vec<_>>()
        })
    };
    act(cx, h, |w, cx| w.click("head-price", cx));
    let p = prices(cx);
    assert!(p.iter().any(Option::is_some) && p.iter().any(Option::is_none));
    assert!(
        p.windows(2)
            .all(|w| SortKey::order(&w[0], &w[1], false).is_le()),
        "{p:?}"
    );
    act(cx, h, |w, cx| w.click("head-price", cx));
    let p = prices(cx);
    assert!(
        p.windows(2)
            .all(|w| SortKey::order(&w[0], &w[1], true).is_le()),
        "{p:?}"
    );
    assert!(p.last().unwrap().is_none(), "empty last when reversed too");
    // 2FA code: the items with a code first.
    act(cx, h, |w, cx| w.click("head-totp", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let has: Vec<bool> = s
            .visible
            .iter()
            .map(|i| s.entries[*i].totp.is_some())
            .collect();
        assert!(has.windows(2).all(|w| w[0] >= w[1]), "{has:?}");
        assert!(
            s.prefs
                .vault_sort
                .as_ref()
                .is_some_and(|c| c.column == "totp" && !c.desc)
        );
    });

    // Contacts: Name up by default; Company up, then down.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let companies = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::contacts::listed(s)
                .iter()
                .map(|c| cleis_core::text::fold(&c.company))
                .collect::<Vec<_>>()
        })
    };
    act(cx, h, |w, cx| w.click("chead-company", cx));
    let up = companies(cx);
    let filled: Vec<&String> = up.iter().filter(|c| !c.is_empty()).collect();
    assert!(filled.windows(2).all(|w| w[0] <= w[1]), "{up:?}");
    assert!(
        up.iter()
            .skip_while(|c| !c.is_empty())
            .all(|c| c.is_empty()),
        "empty last"
    );
    act(cx, h, |w, cx| w.click("chead-company", cx));
    let down = companies(cx);
    let filled: Vec<&String> = down.iter().filter(|c| !c.is_empty()).collect();
    assert!(filled.windows(2).all(|w| w[0] >= w[1]), "{down:?}");
}

/// A side window widened, then a click on its edge (let go without moving): its first width
/// again (03/12/2026).
#[gpui_kit::test]
fn a_click_on_a_panel_edge_puts_its_width_back(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.prefs.panel_widths.insert("contacts-side".into(), 320);
        }
        cx.notify();
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("edge-contacts-side", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.prefs.panel_widths.contains_key("contacts-side"));
        assert!(s.panel_drag.is_none());
    });
}

/// Calendar › Team: the right panel has its button, as in the other views (03/12/2026).
#[gpui_kit::test]
fn team_view_hides_and_shows_its_panel(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase
            && s.org.is_none()
        {
            cleis_app::demo::org(s);
        }
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    act(cx, h, |w, cx| w.click("view-team", cx));
    let panel = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (s.prefs.calendar.view.clone(), s.prefs.calendar.panel),
            _ => panic!(),
        })
    };
    assert_eq!(panel(cx), ("team".into(), true));
    // The Team view lists people and groups: no Team Planning line in the side panel.
    let orgs: Vec<String> = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.all_orgs().map(|o| o.m.key()).collect(),
        _ => panic!(),
    });
    assert!(!orgs.is_empty());
    for k in &orgs {
        assert!(!window_has(cx, h, &format!("cal-team-{k}")));
    }
    act(cx, h, |w, cx| w.click("cal-panel", cx));
    assert_eq!(panel(cx), ("team".into(), false));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("cal-panel", cx));
    assert_eq!(panel(cx), ("team".into(), true));
}

/// 03/12/2026: an event already made turns into a task from its form (its hours become the
/// task's time and length), Ctrl+Z puts the event back; what was made last is what a double
/// click on a day makes.
#[gpui_kit::test]
fn an_event_becomes_a_task_and_the_last_choice_is_kept(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let id = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.outside.is_none() && e.start.is_some() && e.end.is_some())
            .unwrap()
            .id
    });
    let (start, end, title) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = s.agenda.events.iter().find(|e| e.id == id).unwrap();
        (e.start.unwrap(), e.end.unwrap(), e.title.clone())
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.edit_event(id, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("form-task", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let f = s.agenda.form.as_ref().unwrap();
        assert_eq!(f.time, Some(start));
        assert_eq!(f.duration, u32::from(end - start));
    });
    act(cx, h, |w, cx| w.click("form-save", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            s.agenda.events.iter().all(|e| e.id != id),
            "the event erased"
        );
        let k = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.title == title)
            .expect("a task");
        assert_eq!(k.time, Some(start));
        assert!(s.vault.events().unwrap().iter().all(|e| e.id != id));
        assert_eq!(s.prefs.calendar.last_new, "task");
    });
    // Undone: the event again, the task gone.
    app.update(cx, |a, cx| {
        a.agenda_undo(false, cx);
    });
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.events.iter().any(|e| e.id == id));
        assert!(s.agenda.tasks.iter().all(|k| k.title != title));
    });
    // A double click on a day: a task, as last made.
    let day = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.agenda.day,
        _ => panic!(),
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            let k = a.last_kind();
            a.open_new_on(k, Some(day), window, cx)
        });
    })
    .unwrap();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.agenda.form.as_ref().unwrap().kind,
            cleis_app::screens::agenda::FormKind::Task
        );
    });
}

/// Several items or contacts picked move together (03/12/2026): "Move to" of the bar of
/// those picked, one Ctrl+Z brings them all back.
#[gpui_kit::test]
fn picked_items_and_contacts_move_together(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let (ids, to, from) = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        // Two items of a personal folder, moved to My vault.
        let from = s
            .spaces
            .iter()
            .map(|sp| sp.id)
            .find(|sp| {
                !s.is_org_space(*sp)
                    && *sp != s.vault.home_space()
                    && s.entries.iter().filter(|e| e.space == *sp).count() >= 2
            })
            .expect("a personal folder with two items");
        let ids: Vec<_> = s
            .entries
            .iter()
            .filter(|e| e.space == from)
            .take(2)
            .map(|e| e.id)
            .collect();
        let to = s.vault.home_space();
        s.picked = ids.iter().copied().collect();
        cx.notify();
        (ids, to, from)
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "vpick-move"));
    act(cx, h, |w, cx| w.click("vpick-move", cx));
    act(cx, h, |w, cx| w.click(format!("vpick-move-{to}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        for id in &ids {
            assert_eq!(s.entries.iter().find(|e| e.id == *id).unwrap().space, to);
        }
        assert!(!s.picked_move);
    });
    app.update(cx, |a, cx| {
        a.records_undo(false, cx);
    });
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        for id in &ids {
            assert_eq!(
                s.entries.iter().find(|e| e.id == *id).unwrap().space,
                from,
                "one Ctrl+Z for both"
            );
        }
    });

    // Contacts: the same bar.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let (cids, cto) = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let from = s.contacts.first().unwrap().space;
        let cids: Vec<_> = s
            .contacts
            .iter()
            .filter(|c| c.space == from)
            .take(2)
            .map(|c| c.id)
            .collect();
        assert_eq!(cids.len(), 2);
        let org = s.org_of(from).map(|o| o.m.key());
        let cto = s
            .spaces
            .iter()
            .find(|sp| {
                sp.for_contacts && sp.id != from && s.org_of(sp.id).map(|o| o.m.key()) == org
            })
            .expect("another contacts folder")
            .id;
        s.picked_contacts = cids.iter().copied().collect();
        cx.notify();
        (cids, cto)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("cpick-move", cx));
    act(cx, h, |w, cx| w.click(format!("cpick-move-{cto}"), cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        // An organization's contact is a new one there: counted by space.
        let n = s
            .contacts
            .iter()
            .filter(|c| {
                c.space == cto && (cids.contains(&c.id) || s.picked_contacts.contains(&c.id))
            })
            .count();
        assert_eq!(n, 2);
    });
}

/// Mockups 58e, 58f (D-193): groups made and changed in Settings › Members; Calendar › People
/// sends admins there.
#[gpui_kit::test]
fn groups_kept_in_settings(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Members", cx));
    assert!(window_has(cx, h, "new-group"));
    act(cx, h, |w, cx| w.click("new-group", cx));
    act(cx, h, |w, cx| w.input("Freelancers", cx));
    let tom = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let st = s.org.as_ref().unwrap().state.as_ref().unwrap();
        st.members
            .iter()
            .find(|m| m.name.starts_with("Tom"))
            .unwrap()
            .id
    });
    act(cx, h, |w, cx| w.click(format!("group-m-{tom}"), cx));
    act(cx, h, |w, cx| w.click("group-save", cx));
    let g = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let g = s
            .agenda
            .groups
            .iter()
            .find(|g| g.name == "Freelancers")
            .expect("saved");
        assert_eq!(g.members, vec![tom]);
        assert!(s.vault.groups().unwrap().iter().any(|x| x.id == g.id));
        g.id
    });
    // 07/12/2026: listed under Calendar › People, the group leaves the list by its cross.
    app.update(cx, |a, cx| {
        a.calendar_prefs_with(
            move |p| {
                p.groups.push(g);
                p.groups_on.insert(g);
            },
            cx,
        )
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    assert!(window_has(cx, h, &format!("group-{g}")));
    // Mockup 94: its members listed under it.
    assert!(window_has(cx, h, &format!("gperson-{g}-{tom}")));
    act(cx, h, |w, cx| {
        w.hover(format!("group-{g}"), cx);
        w.click(format!("group-x-{g}"), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.prefs.calendar.groups.contains(&g));
        assert!(!s.prefs.calendar.groups_on.contains(&g));
        assert!(
            s.agenda.groups.iter().any(|x| x.id == g),
            "the group itself stays"
        );
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Members", cx));
    // Opened again, renamed, then deleted.
    act(cx, h, |w, cx| w.click(format!("group-row-{g}"), cx));
    act(cx, h, |w, cx| w.click("group-delete", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.groups.iter().all(|x| x.id != g));
    });
}

/// 03/12/2026 (user's request): in an organization's calendar, an event of someone else is
/// deleted only by its author, a member it concerns, or an admin.
#[gpui_kit::test]
fn others_events_kept_from_members(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let found = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        let o = s.org.as_ref().unwrap();
        let me = o.me().unwrap().id;
        let other = o
            .state
            .as_ref()
            .unwrap()
            .members
            .iter()
            .find(|m| m.id != me)
            .unwrap()
            .id;
        let space = *o.names.keys().next().unwrap();
        let e = s.agenda.events.first_mut()?;
        // In the organization, written by someone else, without me among its people.
        e.space = space;
        e.author = Some(other);
        e.people.clear();
        Some(e.id)
    });
    let Some(ev) = found else {
        panic!("the demo has an event of someone else in the organization's calendar");
    };
    let may = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::agenda_org::may_delete_work(s, Some(ev), None)
        })
    };
    assert!(may(cx), "an admin may");
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let st = s.org.as_mut().unwrap().state.as_mut().unwrap();
        st.me.role = "member".into();
    });
    assert!(!may(cx), "a member it does not concern may not");
    app.update(cx, |a, cx| a.delete_work(Some(ev), None, cx));
    act(cx, h, |_, _| {});
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.events.iter().any(|e| e.id == ev), "still there");
    });
}

/// Scenario (mockups 59c, 59d, 59e): + New makes what was made last; a click beside the form
/// saves it (16/12/2026); the header chooses the
/// organization's calendar, remembered; Private makes others see a hatched "Busy".
#[gpui_kit::test]
fn new_form_kept_calendar_switch_private(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    act(cx, h, |w, cx| w.click("new-work", cx));
    assert!(window_has(cx, h, "work-form"), "the form at once (59e)");
    assert!(!window_has(cx, h, "new-event"), "no menu");
    act(cx, h, |w, cx| {
        w.click("form-title", cx);
        w.input("Kept draft", cx);
    });
    // A click beside it: saved (16/12/2026, user's request; only Escape, × and Cancel give it
    // up), the next + New empty.
    act(cx, h, |w, cx| w.click("cal-filter", cx));
    assert!(!window_has(cx, h, "work-form"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.events.iter().any(|e| e.title == "Kept draft"));
    });
    act(cx, h, |w, cx| w.click("new-work", cx));
    let title = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, cx| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda
                .form
                .as_ref()
                .map(|f| f.title.read(cx).value().to_string())
        })
    };
    assert_eq!(title(cx).as_deref(), Some(""));
    act(cx, h, |w, cx| {
        w.click("form-title", cx);
        w.input("Private draft", cx);
    });
    // D-203: no choice of calendar in the form, nor a larger form; written in the
    // organization shown (as Google does). Private.
    assert!(!window_has(cx, h, "form-cal-mine"));
    assert!(!window_has(cx, h, "form-wide"));
    act(cx, h, |w, cx| w.click("form-private", cx));
    act(cx, h, |w, cx| w.click("form-save", cx));
    let saved = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.title == "Private draft")
            .cloned()
            .unwrap()
    });
    assert!(saved.private);
    let key = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.org_of(saved.space).map(|o| o.m.key())
    });
    assert!(key.is_some(), "written in the organization's calendar");
    // Mockup 65b: My calendar shown alone, a new one goes there; a second click shows all.
    let cal_of_new = |cx: &mut TestAppContext| {
        act(cx, h, |w, cx| w.click("new-work", cx));
        let cal = app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda.form.as_ref().and_then(|f| f.cal.clone())
        });
        act(cx, h, |w, cx| w.click("form-cancel", cx));
        cal
    };
    act(cx, h, |w, cx| w.click("cal-mine", cx));
    let shown = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => cleis_app::screens::agenda::shown_titles(s),
        _ => vec![],
    });
    assert!(
        shown.contains(&"Private draft".to_owned()),
        "the organization's that I am in shows with My calendar too (07/12/2026)"
    );
    assert_eq!(cal_of_new(cx), None);
    act(cx, h, |w, cx| w.click("cal-mine", cx));
    assert_eq!(cal_of_new(cx), key);
    // Team alone: the organization's calendar, the events I am in included.
    app.update(cx, |a, cx| {
        a.calendar_solo(cleis_app::screens::agenda::Solo::Team, cx)
    });
    let shown = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => cleis_app::screens::agenda::shown_titles(s),
        _ => vec![],
    });
    assert!(shown.contains(&"Private draft".to_owned()));
    app.update(cx, |a, cx| {
        a.calendar_solo(cleis_app::screens::agenda::Solo::Team, cx)
    });
    // Cancel forgets what was typed; the next form starts on the same calendar.
    act(cx, h, |w, cx| w.click("new-work", cx));
    assert_eq!(title(cx).as_deref(), Some(""));
    let cal = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda.form.as_ref().and_then(|f| f.cal.clone())
    });
    assert_eq!(cal, key);
    act(cx, h, |w, cx| w.click("form-cancel", cx));
    // Someone else's private event: veiled; mine is not.
    let (mine, theirs) = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let o = s.org_of(saved.space).unwrap();
        let me = o.me().unwrap().id;
        let other = o
            .state
            .as_ref()
            .unwrap()
            .members
            .iter()
            .find(|m| m.id != me)
            .unwrap()
            .id;
        let mut e = saved.clone();
        e.author = Some(other);
        e.people.clear();
        (
            cleis_app::screens::agenda_org::veiled(s, &saved),
            cleis_app::screens::agenda_org::veiled(s, &e),
        )
    });
    assert!(!mine && theirs);
}

/// Mockup 59j: a message in the middle of the bottom bar; its Undo undoes.
#[gpui_kit::test]
fn message_in_the_bar_undoes(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let ev = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.outside.is_none())
            .unwrap()
            .id
    });
    app.update(cx, |a, cx| a.delete_work(Some(ev), None, cx));
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "toast-undo"));
    act(cx, h, |w, cx| w.click("toast-undo", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.events.iter().any(|e| e.id == ev), "back");
    });
}

/// Mockup 59f: Merge & fix checks the contacts' addresses by their domain; Remove address
/// (Ctrl+Z puts it back), Ignore, ⋯ › Delete the contact.
#[gpui_kit::test]
fn merge_and_fix_checks_mail_domains(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    // The demo's answers: example-hosting.com takes no mail, example-legal.com is gone.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    act(cx, h, |w, cx| w.click("cf-merge", cx));
    let found = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::contacts::mail_issues(s)
                .into_iter()
                .map(|i| i.address)
                .collect::<Vec<_>>()
        })
    };
    let first = found(cx);
    assert!(
        first.contains(&"support@example-hosting.com".to_owned()),
        "{first:?}"
    );
    assert!(
        first.contains(&"j.moreau@example-legal.com".to_owned()),
        "{first:?}"
    );
    assert!(window_has(cx, h, "mail-row-0"));
    // Remove address: the contact stays without it; Ctrl+Z puts it back.
    let who = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::contacts::mail_issues(s)[0].contact
    });
    act(cx, h, |w, cx| w.click("mail-remove-0", cx));
    assert_eq!(found(cx).len(), first.len() - 1);
    let alive = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts.iter().any(|c| c.id == who)
    });
    assert!(alive);
    act(cx, h, |w, cx| w.click("toast-undo", cx));
    assert_eq!(found(cx), first, "back");
    // Ignore: left out from now on.
    act(cx, h, |w, cx| w.click("mail-ignore-0", cx));
    assert_eq!(found(cx).len(), first.len() - 1);
    // ⋯ › Delete the contact: to the trash.
    let gone = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::contacts::mail_issues(s)[0].contact
    });
    act(cx, h, |w, cx| w.click("mail-more-0", cx));
    act(cx, h, |w, cx| w.click("mail-delete-0", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.contacts.iter().any(|c| c.id == gone));
        assert!(s.contact_trash.iter().any(|c| c.id == gone));
    });
}

/// Mockups 59k, 59k2, 59k3: the viewer resized by its corner (kept), a picture turned, a CSV
/// and a text edited and saved in place.
#[gpui_kit::test]
fn viewer_resizes_turns_and_edits(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let node = |cx: &mut TestAppContext, name: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == name)
                .map(|(id, _)| *id)
                .unwrap()
        })
    };
    let open = |cx: &mut TestAppContext, id| {
        app.update(cx, |a, cx| a.open_file(id, cx));
        for _ in 0..50 {
            cx.run_until_parked();
            let ready = app.read_with(cx, |a, _| match &a.phase {
                Phase::Main(s) => s.library.files.viewer.as_ref().is_some_and(|v| {
                    !matches!(v.content, cleis_app::screens::lib_files::Content::Loading)
                }),
                _ => false,
            });
            if ready {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
    };
    let plain = |cx: &mut TestAppContext, id| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            String::from_utf8(cleis_app::screens::lib_files::read_plain(s, id).unwrap()).unwrap()
        })
    };

    // A CSV: Edit, a cell changed, a row added, saved in the file.
    let csv = node(cx, "Launch budget.csv");
    open(cx, csv);
    act(cx, h, |w, cx| w.click("viewer-edit", cx));
    act(cx, h, |w, cx| {
        w.click("csv-1-1", cx);
        w.press("ctrl-a", cx);
        w.input("777", cx);
    });
    act(cx, h, |w, cx| w.click("csv-add-row", cx));
    act(cx, h, |w, cx| w.click("viewer-edit-save", cx));
    let text = plain(cx, csv);
    assert!(text.contains("777"), "{text}");
    assert!(
        text.ends_with(",\n")
            || text
                .lines()
                .last()
                .is_some_and(|l| l.chars().all(|c| c == ',')),
        "{text:?}"
    );
    assert!(!window_has(cx, h, "viewer-edit-save"));

    // A text: edited, Cancel leaves the file as it was; Save keeps the change.
    let notes = node(cx, "Notes from the shoot.txt");
    open(cx, notes);
    let before = plain(cx, notes);
    act(cx, h, |w, cx| w.click("viewer-edit", cx));
    act(cx, h, |w, cx| {
        w.click("viewer-edit-text", cx);
        w.press("ctrl-end", cx);
        w.input(" — checked", cx);
    });
    act(cx, h, |w, cx| w.click("viewer-edit-cancel", cx));
    assert_eq!(plain(cx, notes), before);
    act(cx, h, |w, cx| w.click("viewer-edit", cx));
    act(cx, h, |w, cx| {
        w.click("viewer-edit-text", cx);
        w.press("ctrl-end", cx);
        w.input(" — checked", cx);
    });
    act(cx, h, |w, cx| w.click("viewer-edit-save", cx));
    assert!(plain(cx, notes).contains("— checked"));

    // A picture: turned a quarter (its width and height swap).
    let board = node(cx, "Moodboard.png");
    open(cx, board);
    let dims = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => match s.library.files.viewer.as_ref().map(|v| &v.content) {
                Some(cleis_app::screens::lib_files::Content::Image(i)) => {
                    cleis_app::screens::lib_files::size_of(i)
                }
                _ => None,
            },
            _ => None,
        })
    };
    let (w0, h0) = dims(cx).unwrap();
    act(cx, h, |w, cx| w.click("viewer-rotate", cx));
    assert_eq!(dims(cx), Some((h0, w0)));
    // The window made larger by its corner, for this file.
    let before = cx
        .update_window(h.into(), |_, w, _| w.find("viewer-window").bounds().size)
        .unwrap();
    act(cx, h, |w, cx| {
        let b = w.find("viewer-size-corner").bounds();
        let from = b.center();
        let to = gpui_kit::point(from.x + gpui_kit::px(40.), from.y + gpui_kit::px(30.));
        w.drag(from, to, cx)
    });
    let kept = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.files.sized.map(|x| x.1),
        _ => None,
    });
    assert!(
        window_has(cx, h, "viewer-window"),
        "the resize does not close it"
    );
    let (w, hh) = kept.expect("a size kept");
    assert!(w as f32 > f32::from(before.width), "{w} {:?}", before);
    assert!(hh as f32 > f32::from(before.height), "{hh} {:?}", before);
    // 07/12/2026: the button let go over the window itself ends the resize; the pointer moving
    // afterwards no longer changes the size.
    let sizing = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.files.sizing.is_some(),
        _ => true,
    });
    assert!(!sizing, "the resize ended with the button");
    act(cx, h, |w, cx| w.hover("viewer-window", cx));
    let after = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.files.sized.map(|x| x.1),
        _ => None,
    });
    assert_eq!(after, kept, "the size stays once let go");
}

/// Mockup 64f: a PDF's text is found (every match counted), a word double-clicked is selected
/// and copied.
#[gpui_kit::test]
fn pdf_text_found_selected_and_copied(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::Content;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let id = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Spring brief v3.pdf")
            .map(|(id, _)| *id)
            .unwrap()
    });
    app.update(cx, |a, cx| a.open_file(id, cx));
    let has_text = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .library
                .files
                .viewer
                .as_ref()
                .is_some_and(|v| matches!(v.content, Content::Pdf(..)) && v.pdf.text.is_some()),
            _ => false,
        })
    };
    for _ in 0..100 {
        cx.run_until_parked();
        if has_text(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(has_text(cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    // Find: the matches counted.
    act(cx, h, |w, cx| {
        w.click("pdf-find", cx);
        w.input("audience", cx);
    });
    let found = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s
            .library
            .files
            .viewer
            .as_ref()
            .map_or(0, |v| v.pdf.found.len()),
        _ => 0,
    });
    assert_eq!(found, 1);
    // A double click on "returning": the word selected; Copy puts it in the clipboard.
    let (x, y) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let v = s.library.files.viewer.as_ref().unwrap();
        let t = &v.pdf.text.as_ref().unwrap()[0];
        let (a, _) = t.find("returning")[0];
        let c = &t.chars[a + 2];
        ((c.x0 + c.x1) / 2. / t.size.0, (c.y0 + c.y1) / 2. / t.size.0)
    });
    act(cx, h, |w, cx| {
        let b = w.find("pdf-page-0").bounds();
        let at = gpui_kit::point(b.size.width * x, b.size.width * y);
        w.click_with_options(
            "pdf-page-0",
            gpui_kit::test::ClickOptions::new()
                .with_offset(at)
                .with_count(2),
            cx,
        );
    });
    let sel = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s
            .library
            .files
            .viewer
            .as_ref()
            .and_then(|v| v.pdf.selected()),
        _ => None,
    });
    assert_eq!(sel.as_deref(), Some("returning"));
    app.update(cx, |a, cx| {
        a.pdf_copy(cx);
    });
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("returning")
    );
}

/// 07/12/2026: a task's date menu has End date (a start, then an end, as Notion does) and no
/// +1 month / +1 year; the task keeps both days.
#[gpui_kit::test]
fn task_end_date_in_the_date_menu(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.click("new-task", cx));
    act(cx, h, |w, cx| {
        w.click("form-title", cx);
        w.input("Grade the teaser", cx);
    });
    act(cx, h, |w, cx| w.click("form-date", cx));
    // 16/12/2026: the start between the arrows; End date (below) adds the end beside it.
    assert!(window_has(cx, h, "cal-start-box") && !window_has(cx, h, "cal-end-box"));
    assert!(!window_has(cx, h, "cal-month"), "no +1 month in the form");
    act(cx, h, |w, cx| w.click("cal-end-date", cx));
    assert!(window_has(cx, h, "cal-end-box"));
    let (y, m) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s.calendar.as_ref().unwrap();
        (c.year, c.month)
    });
    act(cx, h, |w, cx| w.click(format!("cal-{y:04}-{m:02}-10"), cx));
    assert!(window_has(cx, h, "cal-end-box"), "still open for the end");
    act(cx, h, |w, cx| w.click(format!("cal-{y:04}-{m:02}-13"), cx));
    act(cx, h, |w, cx| w.click("form-save", cx));
    let k = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .tasks
            .iter()
            .find(|k| k.title == "Grade the teaser")
            .cloned()
            .unwrap()
    });
    let d = |day: u32| cleis_core::work::days(y as i64, m, day);
    assert_eq!((k.day, k.end_day), (Some(d(10)), Some(d(13))));
}

/// Mockups 64a, 64b, 64c (D-202): a Markdown file opens rendered, Code shows its text in the
/// code view (numbers, language, layout), Edit puts the code beside a live preview and Save
/// keeps it; a Python file opens straight in the code view.
#[gpui_kit::test]
fn text_files_rendered_coded_and_edited(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::Content;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let node = |cx: &mut TestAppContext, name: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == name)
                .map(|(id, _)| *id)
                .unwrap()
        })
    };
    let open = |cx: &mut TestAppContext, id| {
        app.update(cx, |a, cx| a.open_file(id, cx));
        for _ in 0..50 {
            cx.run_until_parked();
            let ready = app.read_with(cx, |a, _| match &a.phase {
                Phase::Main(s) => s
                    .library
                    .files
                    .viewer
                    .as_ref()
                    .is_some_and(|v| !matches!(v.content, Content::Loading)),
                _ => false,
            });
            if ready {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
    };
    let lang = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .library
                .files
                .viewer
                .as_ref()
                .and_then(|v| v.facts.as_ref())
                .map(|f| (f.lang.clone(), f.layout.width)),
            _ => None,
        })
    };

    // Markdown: rendered first, then its code.
    let md = node(cx, "crew-notes.md");
    open(cx, md);
    assert!(window_has(cx, h, "viewer-preview"));
    assert!(!window_has(cx, h, "viewer-code"));
    act(cx, h, |w, cx| w.click("viewer-mode-1", cx));
    assert!(window_has(cx, h, "viewer-code"));
    assert_eq!(lang(cx).map(|l| l.0), Some("md".to_owned()));

    // Edit: the code beside its preview; Save writes the file.
    act(cx, h, |w, cx| w.click("viewer-edit", cx));
    assert!(window_has(cx, h, "viewer-edit-text"));
    assert!(window_has(cx, h, "viewer-live"));
    act(cx, h, |w, cx| w.click("viewer-split-0", cx));
    assert!(!window_has(cx, h, "viewer-live"));
    act(cx, h, |w, cx| {
        w.click("viewer-edit-text", cx);
        w.press("ctrl-end", cx);
        w.input("\n## Wrap\n", cx);
    });
    act(cx, h, |w, cx| w.click("viewer-edit-save", cx));
    let text = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        String::from_utf8(cleis_app::screens::lib_files::read_plain(s, md).unwrap()).unwrap()
    });
    assert!(text.ends_with("## Wrap\n"), "{text}");

    // Python: the code view at once, its language and indentation read.
    let py = node(cx, "render_farm.py");
    open(cx, py);
    assert!(window_has(cx, h, "viewer-code"));
    assert!(!window_has(cx, h, "viewer-mode-0"), "no Preview for code");
    assert_eq!(lang(cx), Some(("py".to_owned(), 4)));
    // Wrap lines is kept for the next files.
    act(cx, h, |w, cx| w.click("viewer-wrap", cx));
    let wrap = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.prefs.library.code_wrap,
        _ => false,
    });
    assert!(wrap);
}

/// Mockup 59h: an admin subscribes everyone (or a group) to a link from the organization's
/// Calendar page; it shows among each member's calendars, read only, not removable by them.
#[gpui_kit::test]
fn organization_subscribes_everyone(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            cleis_app::demo::org(s);
            cleis_app::demo::agenda_shared(s);
            cleis_app::screens::agenda_org::reload(s);
        }
        a.ics_stand_in = Some(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:h@example-holidays.com\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20261225\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
                .into(),
        )
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = cleis_app::screens::outside::ORG_CALENDAR;
        }
        cx.notify();
    });
    cx.run_until_parked();
    let subscribe = |cx: &mut TestAppContext, url: &str, group: bool| {
        act(cx, h, |w, cx| w.click("org-sub-add", cx));
        act(cx, h, |w, cx| {
            w.click("sub-url", cx);
            w.input(url, cx);
        });
        if group {
            act(cx, h, |w, cx| w.click("sub-for-groups", cx));
            act(cx, h, |w, cx| w.click("sub-group-0", cx));
        }
        act(cx, h, |w, cx| w.click("sub-ok", cx));
    };
    subscribe(cx, "https://calendar.example-holidays.com/fr.ics", false);
    subscribe(cx, "https://example-studio.com/closures.ics", true);
    let (subs, mine) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (
            s.agenda.org_subs.clone(),
            s.prefs
                .calendar
                .outside
                .iter()
                .filter(|c| c.org.is_some())
                .map(|c| c.key.clone())
                .collect::<Vec<_>>(),
        )
    });
    assert_eq!(subs.len(), 2);
    assert!(window_has(cx, h, "org-sub-1"));
    let everyone = subs.iter().find(|o| o.groups.is_empty()).unwrap();
    let grouped = subs.iter().find(|o| !o.groups.is_empty()).unwrap();
    assert!(mine.contains(&format!("osub:{}", everyone.id)), "{mine:?}");
    // Lea is in no group of the demo: the group's link is not among her calendars.
    assert!(!mine.contains(&format!("osub:{}", grouped.id)), "{mine:?}");
    // In her Settings › Calendar: no Unsubscribe for it.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = "Calendar";
        }
        cx.notify();
    });
    cx.run_until_parked();
    let at = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.prefs
            .calendar
            .outside
            .iter()
            .filter(|c| !c.is_account())
            .position(|c| c.org.is_some())
            .unwrap()
    });
    assert!(window_has(cx, h, &format!("set-org-sub-{at}")));
    assert!(!window_has(cx, h, &format!("set-unsubscribe-{at}")));
    // Removed for everyone: gone from her calendars.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = cleis_app::screens::outside::ORG_CALENDAR;
        }
        cx.notify();
    });
    cx.run_until_parked();
    let id = everyone.id.clone();
    let row = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda.org_subs.iter().position(|o| o.id == id).unwrap()
    });
    act(cx, h, |w, cx| w.click(format!("org-sub-remove-{row}"), cx));
    let left = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.prefs
            .calendar
            .outside
            .iter()
            .any(|c| c.key == format!("osub:{id}"))
    });
    assert!(!left);
}

/// 04/12/2026: Members shows Export and Last sign-in only when asked for, from Columns.
#[gpui_kit::test]
fn member_columns_chosen(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            cleis_app::demo::org(s);
        }
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.settings_page = "Members";
        }
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!window_has(cx, h, "h-export"));
    act(cx, h, |w, cx| w.click("member-cols", cx));
    act(cx, h, |w, cx| w.click("member-col-export", cx));
    assert!(window_has(cx, h, "h-export"));
    let kept = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.prefs.member_columns.contains("export"),
        _ => false,
    });
    assert!(kept);
}

/// Mockups 61a, 61b: the data folder of a new server, chosen on the machine: a folder made,
/// used, then renamed (the data folder follows) and Escape closes.
#[gpui_kit::test]
fn server_data_folder_chosen(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Organization", cx));
    act(cx, h, |w, cx| w.click("create-server", cx));
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            cleis_app::screens::org::demo_dialog(a, "create-server", window, cx)
        });
    })
    .unwrap();
    cx.run_until_parked();
    let data = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.join.nas.as_ref().and_then(|n| n.data.clone()),
            _ => None,
        })
    };
    assert!(window_has(cx, h, "data-folder"));
    assert_eq!(data(cx), None);
    settings_bottom(cx, h, "data-folder");
    act(cx, h, |w, cx| w.click("data-change", cx));
    assert!(window_has(cx, h, "data-cancel"));
    // A disk's top is never taken whole.
    act(cx, h, |w, cx| w.click("data-crumb-0", cx));
    act(cx, h, |w, cx| w.click("data-use", cx));
    assert!(window_has(cx, h, "data-cancel"));
    act(cx, h, |w, cx| {
        w.click("data-new-folder", cx);
        w.input("Archives 2026", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("data-use", cx));
    assert!(!window_has(cx, h, "data-cancel"));
    assert_eq!(
        data(cx).as_deref(),
        Some("/share/CACHEDEV1_DATA/Archives 2026")
    );
    act(cx, h, |w, cx| w.click("data-change", cx));
    act(cx, h, |w, cx| w.right_click("data-folder-0", cx));
    act(cx, h, |w, cx| {
        w.click("data-rename", cx);
        w.input("Org data", cx);
        w.press("enter", cx);
    });
    assert_eq!(data(cx).as_deref(), Some("/share/CACHEDEV1_DATA/Org data"));
    // A folder that was there already has no menu.
    act(cx, h, |w, cx| w.right_click("data-folder-1", cx));
    assert!(!window_has(cx, h, "data-rename"));
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(!window_has(cx, h, "data-cancel"));
}

/// 04/12/2026: the name at the top left follows the picture at the top right: the
/// organization's in its vault, Library or contacts, yours elsewhere.
#[gpui_kit::test]
fn top_name_follows_the_view(cx: &mut TestAppContext) {
    use cleis_app::app::Scope;
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            cleis_app::demo::org(s);
        }
    });
    let name = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => cleis_app::screens::main::top_name(s),
            _ => String::new(),
        })
    };
    let mine = name(cx);
    assert_ne!(mine, "Example Studio");
    for tab in [Tab::Vault, Tab::Library, Tab::Contacts] {
        app.update(cx, |a, cx| {
            if let Phase::Main(s) = &mut a.phase {
                let k = s.org.as_ref().unwrap().m.key();
                s.tab = tab;
                s.scope = Scope::Org(k);
                s.library.open = None;
            }
            cx.notify();
        });
        assert_eq!(name(cx), "Example Studio", "{tab:?}");
    }
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.tab = Tab::Settings;
        }
        cx.notify();
    });
    assert_eq!(name(cx), mine);
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "top-name"));
}

/// 04/12/2026: Start in offers every tab of the navigation; Cleis opens in the one chosen.
#[gpui_kit::test]
fn start_in_any_tab(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.prefs.tabs.library = true;
            s.prefs.tabs.calendar = true;
            s.prefs.start_in = "calendar".into();
            let _ = s.vault.set_preferences(&mut s.prefs);
        }
        cx.notify();
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.lock(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let tab = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => Some(s.tab),
        _ => None,
    });
    assert_eq!(tab, Some(Tab::Calendar));
}

/// Request of 15/12/2026, 11:40: My Tasks shows the overdue tasks of the last two working days
/// only; See all shows the others.
#[gpui_kit::test]
fn overdue_tasks_of_two_working_days_then_see_all(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let now = cleis_app::screens::agenda::today();
    let (recent, old) = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.tab = Tab::Calendar;
        let base = s
            .agenda
            .tasks
            .iter()
            .find(|k| cleis_app::screens::agenda_org::my_task(s, k))
            .cloned()
            .expect("a task of mine");
        let mut mk = |day: i64, title: &str| {
            let mut k = base.clone();
            k.id = cleis_core::TaskId::new();
            k.title = title.into();
            k.day = Some(day);
            k.end_day = None;
            k.done = None;
            k.repeat = cleis_core::work::Repeat::Never;
            s.agenda.tasks.push(k.clone());
            k.id
        };
        let r = mk(cleis_core::work::working_days_back(now, 1), "Recent late");
        let o = mk(now - 30, "Old late");
        cx.notify();
        (r, o)
    });
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, &format!("task-{recent}")));
    assert!(!window_has(cx, h, &format!("task-{old}")), "older: folded");
    act(cx, h, |w, cx| w.click("late-see-all", cx));
    assert!(window_has(cx, h, &format!("task-{old}")), "See all");
    act(cx, h, |w, cx| w.click("late-see-all", cx));
    assert!(!window_has(cx, h, &format!("task-{old}")), "folded again");
}

/// Mockup 82a: a label dragged onto Trades becomes a trade on every contact; × over a chip
/// takes it off this contact.
#[gpui_kit::test]
fn label_dragged_to_trades_on_every_contact(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let (camille, label) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .contacts
            .iter()
            .find(|c| c.given == "Camille" && !c.labels.is_empty())
            .unwrap();
        (c.id, c.labels.iter().next().unwrap().clone())
    });
    let with_label = |cx: &mut TestAppContext, trade: bool| {
        let label = label.clone();
        app.read_with(cx, move |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.contacts
                .iter()
                .filter(|c| {
                    if trade {
                        c.trades.contains(&label)
                    } else {
                        c.labels.contains(&label)
                    }
                })
                .count()
        })
    };
    let before = with_label(cx, false);
    assert!(before > 0);
    act(cx, h, |w, cx| contact_click(w, format!("c-{camille}"), cx));
    act(cx, h, |w, cx| {
        w.scroll(
            "contact-body",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-3000.))),
            cx,
        )
    });
    act(cx, h, |w, cx| {
        w.drag_to(format!("label-{label}"), "trade-title", cx)
    });
    assert_eq!(with_label(cx, false), 0, "no contact keeps the label");
    assert_eq!(with_label(cx, true), before, "every one has the trade");
    // × over the chip: this contact only.
    act(cx, h, |w, cx| w.hover(format!("trade-{label}"), cx));
    act(cx, h, |w, cx| w.click(format!("untrade-{label}"), cx));
    assert_eq!(with_label(cx, true), before - 1);
}

/// Request of 15/12/2026, 11:21: the settings that open the vault or its places lock with the
/// tabs, and open with them.
#[gpui_kit::test]
fn sensitive_settings_lock_with_the_tabs(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.prefs.lock_parts = true;
            s.prefs.locked_parts = vec!["vault".into()];
        }
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("lock", cx));
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    for page in ["set-Account", "set-Accounts", "set-Sync & backups"] {
        act(cx, h, |w, cx| w.click(page, cx));
        assert!(window_has(cx, h, "settings-locked"), "{page}");
        assert!(window_has(cx, h, "part-card"), "{page}");
    }
    act(cx, h, |w, cx| w.click("set-Preferences", cx));
    assert!(!window_has(cx, h, "settings-locked"));
    // Opening from any card opens the tabs and these pages.
    app.update(cx, |a, cx| a.parts_opened(cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    assert!(!window_has(cx, h, "settings-locked"));
    assert!(app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        !s.parts_locked
    }));
}

/// Mockups 63a-63c (D-201): Some parts locks My vault only; Quick Access lists its items with a
/// lock; a fill asks the master password, fills, and My vault stays locked (no question for a
/// minute); the card opens it.
#[gpui_kit::test]
fn some_parts_lock(cx: &mut TestAppContext) {
    use cleis_app::app::Filter;
    use cleis_autofill::{Foreground, WindowRef};
    use cleis_core::autofill::Context;
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            cleis_app::demo::org(s);
            s.prefs.lock_parts = true;
            s.prefs.locked_parts = vec!["vault".into()];
            s.refilter();
        }
        a.autofill.dry_run = Some(vec![]);
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("lock", cx));
    let mine = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else {
            panic!("all of Cleis locked")
        };
        assert!(s.parts_locked);
        assert!(
            s.visible
                .iter()
                .all(|i| s.org_of(s.entries[*i].space).is_some())
        );
        s.entries
            .iter()
            .find(|e| s.org_of(e.space).is_none())
            .map(|e| (e.id, e.name.clone()))
            .unwrap()
    });
    // My vault shows its card; the organization its items.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.filter = Filter::Personal;
            s.refilter();
        }
        cx.notify();
    });
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "part-card"));
    let fg = Foreground {
        window: WindowRef(42),
        monitor: None,
        context: Context {
            program: "notepad.exe".into(),
            app_name: "Notepad".into(),
            title: "Notepad".into(),
            url: None,
        },
    };
    let locked = app.read_with(cx, |a, _| {
        cleis_app::screens::quick_access::items(a, &fg, &mine.1)
            .into_iter()
            .find(|i| i.id == mine.0)
            .map(|i| i.locked)
    });
    assert_eq!(locked, Some(true));
    // 14/12/2026: a 2FA code copied from Quick Access asks in the small window too, Cleis's
    // window stays behind.
    let fgc = fg.clone();
    app.update(cx, |a, cx| {
        a.copy_of_from(mine.0, "123456".into(), "2FA code", Some(fgc), cx)
    });
    act(cx, h, |_, _| {});
    assert!(!window_has(cx, h, "part-dialog"));
    assert!(app.read_with(cx, |a, _| {
        a.fill_popup.as_ref().is_some_and(|p| p.handle.is_some())
    }));
    app.update(cx, |a, cx| a.cancel_part_wait(cx));
    act(cx, h, |_, _| {});
    assert!(app.read_with(cx, |a, _| a.fill_popup.is_none()));
    let fg2 = fg.clone();
    app.update(cx, |a, cx| {
        a.start_fill_with(
            mine.0,
            fg2,
            true,
            None,
            |_| cleis_core::autofill::Plan {
                now: vec![],
                later: vec![],
            },
            cx,
        )
    });
    act(cx, h, |_, _| {});
    // Mockup 68b (09/12/2026): a small window over the app filled, not Cleis's window.
    assert!(!window_has(cx, h, "part-dialog"));
    let pop = app
        .read_with(cx, |a, _| a.fill_popup.as_ref().and_then(|p| p.handle))
        .expect("the small window")
        .downcast::<Root>()
        .unwrap();
    assert!(window_has(cx, pop, "part-open"));
    assert_eq!(
        app.read_with(cx, |a, _| a.autofill.dry_run.clone()),
        Some(vec![])
    );
    let unlocked = |cx: &mut TestAppContext| app.read_with(cx, |a, _| a.part_wait.is_none());
    act(cx, pop, |w, cx| {
        w.click("part-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("part-open", cx);
    });
    for _ in 0..200 {
        act(cx, h, |_, _| {});
        if unlocked(cx) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    app.read_with(cx, |a, _| {
        assert!(a.fill_popup.is_none(), "the small window closes");
        assert_eq!(a.autofill.dry_run.as_deref(), Some(&[(mine.0, None)][..]));
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.parts_locked, "My vault stays locked");
        assert!(s.fill_free());
    });
    // A minute free: the next fill goes at once.
    let fg3 = fg.clone();
    app.update(cx, |a, cx| {
        a.start_fill_with(
            mine.0,
            fg3,
            true,
            None,
            |_| cleis_core::autofill::Plan {
                now: vec![],
                later: vec![],
            },
            cx,
        )
    });
    assert_eq!(
        app.read_with(cx, |a, _| a.autofill.dry_run.as_ref().map(|d| d.len())),
        Some(2)
    );
    // The card opens My vault.
    act(cx, h, |w, cx| {
        w.click("part-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("part-open", cx);
    });
    for _ in 0..200 {
        act(cx, h, |_, _| {});
        if app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if !s.parts_locked),
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(app.read_with(
        cx,
        |a, _| matches!(&a.phase, Phase::Main(s) if !s.parts_locked)
    ));
    assert!(!window_has(cx, h, "part-card"));
}

/// Mockup 64g: a Word document in Edit — a paragraph typed in and made bold, Enter cuts it, the
/// new one made a heading, a table added after it, a row added then undone; saved as .docx a
/// second after the last change, read back as written.
#[gpui_kit::test]
fn word_document_edited_and_saved(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::Content;
    use cleis_core::office::docx::{Block, Docx, Kind};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let doc = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Studio lease.docx")
            .map(|(id, _)| *id)
            .unwrap()
    });
    app.update(cx, |a, cx| a.open_file(doc, cx));
    for _ in 0..50 {
        cx.run_until_parked();
        let ready = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .library
                .files
                .viewer
                .as_ref()
                .is_some_and(|v| matches!(v.content, Content::Word(_))),
            _ => false,
        });
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    assert!(window_has(cx, h, "word-page"));
    assert!(!window_has(cx, h, "word-bar"), "Read first");
    act(cx, h, |w, cx| w.click("word-mode-1", cx));
    assert!(window_has(cx, h, "word-bar"));

    // Typed at the end of the second paragraph, then Enter and a new line made Heading 1.
    act(cx, h, |w, cx| w.click("word-p-1", cx));
    act(cx, h, |w, cx| {
        w.press("ctrl-end", cx);
        w.input(" Updated", cx);
    });
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("New line", cx));
    act(cx, h, |w, cx| w.click("word-style", cx));
    act(cx, h, |w, cx| w.click("word-kind-h1", cx));
    // The second paragraph all bold.
    act(cx, h, |w, cx| w.click("word-p-1", cx));
    act(cx, h, |w, cx| w.press("ctrl-a", cx));
    act(cx, h, |w, cx| w.press("ctrl-b", cx));
    // A table after it; a row added from a cell's menu, then undone.
    act(cx, h, |w, cx| w.click("word-table", cx));
    act(cx, h, |w, cx| w.right_click("word-p-2-0-0-0", cx));
    act(cx, h, |w, cx| w.click("word-row-below", cx));
    let rows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            match s.library.files.viewer.as_ref().map(|v| &v.content) {
                Some(Content::Word(w)) => match &w.doc.blocks[2] {
                    Block::Table(t) => t.rows.len(),
                    _ => 0,
                },
                _ => 0,
            }
        })
    };
    assert_eq!(rows(cx), 4);
    act(cx, h, |w, cx| w.click("word-undo", cx));
    assert_eq!(rows(cx), 3);

    // Saved a second after the last change.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1500));
    cx.run_until_parked();
    let bytes = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.library.files.viewer.as_ref().map(|v| v.word.saved),
            Some(cleis_app::screens::word_view::Saved::Saved)
        );
        cleis_app::screens::lib_files::read_plain(s, doc).unwrap()
    });
    let d = Docx::read(&bytes).unwrap();
    let para = |i: usize| match &d.blocks[i] {
        Block::Para(x) => d.para(x),
        _ => panic!("block {i} is not a paragraph"),
    };
    let p1 = para(1);
    assert!(
        p1.text().ends_with("Example Street. Updated"),
        "{}",
        p1.text()
    );
    assert!(p1.runs.iter().all(|r| r.look.bold == Some(true)));
    assert!(matches!(d.blocks[2], Block::Table(_)));
    let p3 = para(3);
    assert_eq!(p3.text(), "New line");
    assert_eq!(p3.kind, Kind::Heading(1));
    assert_eq!(para(4).text(), "Terms");
}

/// Mockup 64h: a deck in Edit — a slide's text typed in, a slide added from its layout, another
/// copied and hidden, a shape moved by its frame; presented (hidden slides skipped); saved as
/// .pptx a second after the last change, read back as written.
#[gpui_kit::test]
fn deck_edited_presented_and_saved(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::Content;
    use cleis_core::office::pptx::Deck;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let file = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Shoot plan.pptx")
            .map(|(id, _)| *id)
            .unwrap()
    });
    app.update(cx, |a, cx| a.open_file(file, cx));
    for _ in 0..50 {
        cx.run_until_parked();
        let ready = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .library
                .files
                .viewer
                .as_ref()
                .is_some_and(|v| matches!(v.content, Content::Slides(_))),
            _ => false,
        });
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    assert!(window_has(cx, h, "deck-slide"));
    assert!(!window_has(cx, h, "deck-bar"), "Read first");
    act(cx, h, |w, cx| w.click("deck-mode-1", cx));
    assert!(window_has(cx, h, "deck-bar"));
    let shapes = |cx: &mut TestAppContext, i: usize| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            match s.library.files.viewer.as_ref().map(|v| &v.content) {
                Some(Content::Slides(d)) => d.shapes[i].clone(),
                _ => vec![],
            }
        })
    };

    // The second slide's list: a line added at its end.
    act(cx, h, |w, cx| w.click("deck-thumb-1", cx));
    let body = shapes(cx, 1)[1].at;
    let body_id: &'static str = Box::leak(format!("deck-shape-{body}").into_boxed_str());
    act(cx, h, |w, cx| w.click(body_id, cx));
    act(cx, h, |w, cx| {
        w.press("ctrl-end", cx);
        w.input("\n18:00 wrap", cx);
    });
    // Its title moved by its frame (the drag let go in the main drawing).
    let title = shapes(cx, 1)[0].clone();
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(v) = s.library.files.viewer.as_mut()
        {
            v.deck.moving = Some(cleis_app::screens::slide_view::Moving {
                at: title.at,
                from: (0., 0.),
                start: [title.x, title.y, title.w, title.h],
                now: [title.x + 20., title.y + 10., title.w, title.h],
                resize: false,
                moved: true,
            });
        }
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(shapes(cx, 1)[0].x, title.x + 20.);
    // A new slide after it, from its layout; the last one copied, then hidden.
    act(cx, h, |w, cx| w.click("deck-new-slide", cx));
    act(cx, h, |w, cx| w.right_click("deck-thumb-4", cx));
    act(cx, h, |w, cx| w.click("deck-slide-copy", cx));
    act(cx, h, |w, cx| w.right_click("deck-thumb-5", cx));
    act(cx, h, |w, cx| w.click("deck-slide-hide", cx));

    // Presented from the first slide: the hidden one skipped, Esc ends the show.
    act(cx, h, |w, cx| w.click("deck-thumb-0", cx));
    act(cx, h, |w, cx| w.click("deck-present", cx));
    assert!(window_has(cx, h, "deck-show"));
    for _ in 0..4 {
        act(cx, h, |w, cx| w.press("right", cx));
    }
    let shown = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .files
            .viewer
            .as_ref()
            .map(|v| (v.deck.slide, v.deck.present))
    });
    assert_eq!(shown, Some((4, true)));
    // Past the last slide shown (the copy is hidden), the show ends; Esc ends it too.
    act(cx, h, |w, cx| w.press("right", cx));
    assert!(!window_has(cx, h, "deck-show"));
    act(cx, h, |w, cx| w.click("deck-present", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(!window_has(cx, h, "deck-show"));

    // Saved a second after the last change.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1500));
    cx.run_until_parked();
    let bytes = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::lib_files::read_plain(s, file).unwrap()
    });
    let d = Deck::read(&bytes).unwrap();
    assert_eq!(d.slides.len(), 6);
    let s1 = d.shapes(1);
    assert_eq!(
        s1[1].text(),
        "07:30 gear check\n08:00 rooftop\n13:00 lobby, interviews\n18:00 wrap"
    );
    assert_eq!(s1[0].x, title.x + 20.);
    assert!(
        d.shapes(2).iter().all(|s| s.text().is_empty()),
        "the new slide is empty"
    );
    assert!(d.hidden(5));
    assert_eq!(d.shapes(5)[0].text(), "Wrap");
}

/// Mockups 64d, 64e: a film played with its subtitles, the keys, the settings menu, right-click
/// (the time copied); a sound with its waveform and its folder, kept playing in the status bar
/// when the viewer closes, opened again from there and stopped. The engine's clock is moved by
/// hand (`Clock::Manual`, set by `no_shortcuts`).
#[gpui_kit::test]
fn media_played_from_the_library(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_files::Content;
    use cleis_app::screens::media_view::MediaMenu;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let named = |cx: &mut TestAppContext, name: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == name)
                .map(|(id, _)| *id)
                .unwrap()
        })
    };
    // Waits for what `ready` looks for in the media shown (the work is away from the interface).
    let wait = |cx: &mut TestAppContext,
                ready: &dyn Fn(&cleis_app::screens::media_view::MediaDoc) -> bool| {
        for _ in 0..200 {
            cx.run_until_parked();
            let ok = app.read_with(cx, |a, _| match &a.phase {
                Phase::Main(s) => match s.library.files.viewer.as_ref().map(|v| &v.content) {
                    Some(Content::Media(d)) => ready(d),
                    _ => false,
                },
                _ => false,
            });
            if ok {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("the media never got ready");
    };
    let player = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            match s.library.files.viewer.as_ref().map(|v| &v.content) {
                Some(Content::Media(d)) => d.player.clone(),
                _ => s.library.files.playing.as_ref().unwrap().player.clone(),
            }
        })
    };

    // The film: its subtitles found beside it, its first picture drawn.
    let film = named(cx, "Walkthrough.mp4");
    app.update(cx, |a, cx| a.open_file(film, cx));
    wait(cx, &|d| d.info.video.is_some() && d.cues.len() == 2);
    let p = player(cx);
    assert!(!p.playing(), "a film waits for the click");
    // The window takes the film's shape, once its size is read.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("media-play", cx));
    assert!(p.playing());
    p.advance(1.0);
    for _ in 0..100 {
        if p.caught_up() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    act(cx, h, |w, _| w.refresh());
    wait(cx, &|d| d.image.is_some());
    assert!(
        window_has(cx, h, "media-subtitle"),
        "0.3 to 2 s: the first line"
    );
    // Keys: Space pauses, ← goes back 5 s (to the start), M mutes, period steps one picture.
    act(cx, h, |w, cx| w.press("space", cx));
    assert!(!p.playing());
    act(cx, h, |w, cx| w.press("left", cx));
    assert!(p.position() < 0.01);
    act(cx, h, |w, cx| w.press("m", cx));
    assert!(p.muted());
    act(cx, h, |w, cx| w.press(".", cx));
    assert!((p.position() - 1. / 24.).abs() < 0.01, "{}", p.position());
    // The settings menu: speed 1.5×, loop.
    act(cx, h, |w, cx| w.click("media-settings", cx));
    act(cx, h, |w, cx| w.click("media-set-speed", cx));
    act(cx, h, |w, cx| w.click("media-speed-150", cx));
    assert_eq!(p.speed(), 1.5);
    act(cx, h, |w, cx| w.click("media-settings", cx));
    act(cx, h, |w, cx| w.click("media-set-loop", cx));
    assert!(p.looping());
    // Right-click: the time copied.
    p.seek(2.5);
    act(cx, h, |w, cx| w.right_click("media-video", cx));
    let menu = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        match s.library.files.viewer.as_ref().map(|v| &v.content) {
            Some(Content::Media(d)) => d.menu.clone(),
            _ => None,
        }
    });
    assert!(matches!(menu, Some(MediaMenu::Context(_))));
    act(cx, h, |w, cx| w.click("media-cx-time", cx));
    let clip = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(clip.as_deref(), Some("0:02"));

    // A sound: its waveform, the other sounds of its folder with their lengths.
    let sound = named(cx, "Interview \u{2014} Lea.m4a");
    app.update(cx, |a, cx| a.open_file(sound, cx));
    wait(cx, &|d| d.info.video.is_none() && d.peaks.is_some());
    let lengths = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .files
                .lengths
                .values()
                .filter(|l| **l > 0.)
                .count()
        })
    };
    for _ in 0..200 {
        if lengths(cx) == 3 {
            break;
        }
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(lengths(cx), 3, "mp3, flac and wav read");
    assert!(window_has(cx, h, "media-wave"));
    assert!(window_has(cx, h, "media-row-3"));
    let p = player(cx);
    act(cx, h, |w, cx| w.click("media-play", cx));
    p.advance(2.0);
    // Closed while it plays: it stops (07/12/2026, no player left in the status bar).
    act(cx, h, |w, cx| w.click("viewer-close", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    assert!(!window_has(cx, h, "media-mini"));
    assert!(!p.playing());
    // A film does not go on once closed.
    app.update(cx, |a, cx| a.open_file(film, cx));
    wait(cx, &|d| d.info.video.is_some());
    act(cx, h, |w, cx| w.click("media-play", cx));
    let f = player(cx);
    assert!(f.playing());
    // Another file shown: the film stops.
    let sound = page_named(cx, &app, "Interview \u{2014} Lea.m4a");
    app.update(cx, |a, cx| a.open_file(sound, cx));
    cx.run_until_parked();
    assert!(!f.playing());
    // 07/12/2026: from a film playing, code files one after the other (Cleis stopped on the
    // first one, on Windows).
    let film = named(cx, "Walkthrough.mp4");
    app.update(cx, |a, cx| a.open_file(film, cx));
    wait(cx, &|d| d.info.video.is_some());
    act(cx, h, |w, cx| w.click("media-play", cx));
    for name in [
        "render_farm.py",
        "crew-notes.md",
        "Launch kit.html",
        "render_farm.py",
    ] {
        let id = named(cx, name);
        app.update(cx, |a, cx| a.open_file(id, cx));
        for _ in 0..30 {
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(window_has(cx, h, "viewer-window"), "{name}");
    }
    act(cx, h, |w, cx| w.click("viewer-close", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    assert!(!window_has(cx, h, "media-mini"));
}

/// 07/12/2026: the viewer's strip hidden by its tab (kept for the next files), called back by
/// the arrow that shows near the bottom, peeked at after a second there and kept by its tab;
/// the wheel over a folder in a page scrolls the folder, not the page, until its end.
#[gpui_kit::test]
fn strip_hidden_peeked_and_folder_scrolled_first(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let film = page_named(cx, &app, "Walkthrough.mp4");
    app.update(cx, |a, cx| a.open_file(film, cx));
    for _ in 0..100 {
        cx.run_until_parked();
        if window_has(cx, h, "viewer-strip") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let off = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs.library.no_strip
        })
    };
    assert!(window_has(cx, h, "viewer-strip"));
    act(cx, h, |w, cx| w.click("viewer-strip-hide", cx));
    assert!(off(cx));
    assert!(!window_has(cx, h, "viewer-strip"));
    assert!(window_has(cx, h, "viewer-strip-zone"));
    // The arrow brings it back for good.
    act(cx, h, |w, cx| w.hover("viewer-strip-zone", cx));
    act(cx, h, |w, cx| w.click("viewer-strip-show", cx));
    assert!(!off(cx));
    assert!(window_has(cx, h, "viewer-strip"));
    // Hidden again; a second over the bottom: it comes over the file, its tab keeps it.
    act(cx, h, |w, cx| w.click("viewer-strip-hide", cx));
    act(cx, h, |w, cx| w.hover("viewer-strip-zone", cx));
    assert!(!window_has(cx, h, "viewer-strip-peek"));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1100));
    cx.run_until_parked();
    assert!(window_has(cx, h, "viewer-strip-peek"));
    assert!(off(cx), "a peek changes nothing kept");
    act(cx, h, |w, cx| w.click("viewer-strip-keep", cx));
    assert!(!off(cx));
    assert!(window_has(cx, h, "viewer-strip"));
    act(cx, h, |w, cx| w.click("viewer-close", cx));

    // The folder in the "Shoot day" page: the wheel scrolls it, the page stays.
    let page = page_named(cx, &app, "Shoot day");
    open_lib_page(cx, h, &app, page);
    let bid = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.kind == cleis_core::library::BlockKind::Folder)
            .unwrap()
            .id
            .clone()
    });
    let body: &'static str = Box::leak(format!("blk-folder-body-{bid}").into_boxed_str());
    let offsets = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let folder = s.library.files.folder_scrolls.borrow()[&bid].offset().y;
            (
                f32::from(folder),
                f32::from(s.library.page_scroll.offset().y),
            )
        })
    };
    let wheel = |cx: &mut TestAppContext, by: f32| {
        act(cx, h, |w, cx| {
            w.scroll(
                body,
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-by))),
                cx,
            )
        });
    };
    wheel(cx, 60.);
    let (folder, page_y) = offsets(cx);
    assert!(folder < -1., "the folder scrolled: {folder}");
    assert!(page_y.abs() < 0.5, "the page did not: {page_y}");
    // At its end, the wheel goes on to the page.
    for _ in 0..30 {
        wheel(cx, 200.);
    }
    let (_, page_y) = offsets(cx);
    assert!(
        page_y < -1.,
        "the page scrolled once the folder was at its end: {page_y}"
    );
}

/// 07/12/2026: a folder made inside a folder shown in a page (the page stays), a folder of the
/// computer brought in with its subfolder (media folders too); the block deleted takes its
/// folder to the trash, Ctrl+Z brings it back, the trash emptied erases its files' content.
#[gpui_kit::test]
fn media_folder_block_makes_imports_and_follows(cx: &mut TestAppContext) {
    use cleis_core::library::{BlockKind, NodeKind};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = page_named(cx, &app, "Shoot day");
    let rushes = page_named(cx, &app, "Rushes");
    open_lib_page(cx, h, &app, page);
    let bid = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Folder)
            .unwrap()
            .id
            .clone()
    });
    let id = |p: &str| -> &'static str { Box::leak(format!("{p}-{bid}").into_boxed_str()) };
    // A new folder, named, made in Rushes; the page stays open.
    act(cx, h, |w, cx| w.click(id("blk-folder-new"), cx));
    act(cx, h, |w, cx| {
        w.input("Day two", cx);
        w.press("enter", cx);
    });
    let (made, open) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let made = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Day two")
            .map(|(k, n)| (*k, n.meta.parent, n.meta.media, n.meta.kind));
        (made, s.library.open)
    });
    let (day_two, parent, media, kind) = made.expect("made");
    assert_eq!(
        (parent, media, kind),
        (Some(rushes), true, NodeKind::Folder)
    );
    assert_eq!(open, Some(page), "the page stays");
    // A folder of the computer, with a subfolder: both media folders, the files in them.
    let src = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(src.path().join("Lobby interviews/Good takes")).unwrap();
    std::fs::write(src.path().join("Lobby interviews/notes.txt"), b"two takes").unwrap();
    std::fs::write(
        src.path().join("Lobby interviews/Good takes/take-1.txt"),
        b"first",
    )
    .unwrap();
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&rushes].space
    });
    app.update(cx, |a, cx| {
        a.upload_paths(
            cleis_app::screens::lib_files::UploadTo {
                space,
                parent: Some(day_two),
                blocks: None,
            },
            vec![src.path().join("Lobby interviews")],
            cx,
        )
    });
    for _ in 0..100 {
        cx.run_until_parked();
        let done = app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .values()
                .any(|n| n.meta.title == "take-1.txt")
        });
        if done {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let by = |t: &str| {
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == t)
                .map(|(k, n)| (*k, n))
                .unwrap()
        };
        let (_, interviews) = by("Lobby interviews");
        assert!(interviews.meta.media && interviews.meta.parent == Some(day_two));
        let (takes, t) = by("Good takes");
        assert!(t.meta.media);
        assert_eq!(by("take-1.txt").1.meta.parent, Some(takes));
    });

    // The block deleted: Rushes goes to the trash; Ctrl+Z brings it back.
    let trashed = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&rushes].meta.trashed.is_some()
        })
    };
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.library.block_menu = Some(bid.clone());
        }
        a.block_remove(page, cx)
    });
    cx.run_until_parked();
    assert!(trashed(cx));
    app.update(cx, |a, cx| {
        a.lib_undo(false, cx);
    });
    cx.run_until_parked();
    assert!(!trashed(cx), "back with its block");
    // Not in the tree (the page's own), nor its files.
    let rushes_row: &'static str = Box::leak(format!("lib-node-{rushes}").into_boxed_str());
    assert!(!window_has(cx, h, rushes_row));
    // Deleted from elsewhere (its page's menu): the block goes with it, and comes back with it.
    let blocks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page]
                .blocks
                .iter()
                .filter(|b| b.kind == BlockKind::Folder)
                .count()
        })
    };
    app.update(cx, |a, cx| a.trash_page(rushes, cx));
    cx.run_until_parked();
    assert!(trashed(cx));
    assert_eq!(blocks(cx), 0, "no \"Folder removed\" left");
    app.update(cx, |a, cx| a.restore_page(rushes, cx));
    cx.run_until_parked();
    assert!(!trashed(cx));
    assert_eq!(blocks(cx), 1);
    let bid = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Folder)
            .unwrap()
            .id
            .clone()
    });
    // Deleted again and the trash emptied: its files and their content are erased.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.library.block_menu = Some(bid.clone());
        }
        a.block_remove(page, cx)
    });
    let film = page_named(cx, &app, "Walkthrough.mp4");
    app.update(cx, |a, cx| a.empty_lib_trash(cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.library.nodes.contains_key(&rushes));
        assert!(!s.library.nodes.contains_key(&film));
        assert!(!s.library.nodes.contains_key(&day_two));
        assert!(cleis_app::screens::lib_files::sealed_of(s, film).is_err());
    });
}

/// All of Cleis locks (Settings › Account › What locks): Tabs is the default since 07/12/2026.
fn whole_lock(cx: &mut TestAppContext, app: &Entity<CleisApp>) {
    app.update(cx, |a, _| {
        if let Phase::Main(s) = &mut a.phase {
            s.prefs.lock_parts = false;
        }
    });
}

/// 08/12/2026: with several blocks selected, the block menu's Turn into and Color change them all.
#[gpui_kit::test]
fn turn_into_changes_every_selected_block(cx: &mut TestAppContext) {
    use cleis_core::library::BlockKind;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = page_named(cx, &app, "Shoot day");
    let ids: Vec<String> = app.update(cx, |a, cx| {
        let mut ids = vec![];
        for t in ["One", "Two", "Three"] {
            let b = cleis_core::library::Block::new(BlockKind::Text, t);
            ids.push(b.id.clone());
            a.lib_change(
                page,
                |d| d.insert(cleis_core::library::Place::End, &b).map(|_| ()),
                cx,
            );
        }
        ids
    });
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.library.blocks_selected = vec![ids[0].clone(), ids[1].clone()];
            s.library.block_menu = Some(ids[1].clone());
        }
        a.block_turn_into(page, BlockKind::Bullet, cx);
        if let Phase::Main(s) = &mut a.phase {
            s.library.block_menu = Some(ids[0].clone());
        }
        a.block_tone(page, Some("blue"), cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&page];
        let kind = |i: usize| n.doc.block(&ids[i]).unwrap().kind;
        assert_eq!(kind(0), BlockKind::Bullet);
        assert_eq!(kind(1), BlockKind::Bullet);
        assert_eq!(kind(2), BlockKind::Text, "not selected");
        let tone = |i: usize| n.doc.block(&ids[i]).unwrap().color.clone();
        assert_eq!(tone(1).as_deref(), Some("blue"));
        assert_eq!(tone(2), None);
    });
}

/// 08/12/2026: "/" › Table with columns makes a table of one's own (a name, a box to tick, notes)
/// shown in the page; moved to the trash from the tree, it leaves the page; restored, it comes
/// back. "Linked table" is no longer in the "/" menu.
#[gpui_kit::test]
fn slash_table_with_boxes_leaves_the_page_with_its_item(cx: &mut TestAppContext) {
    use cleis_app::screens::page_blocks::{Pick, slash_kinds};
    use cleis_core::library::{BlockKind, FieldKind, NodeKind};
    assert!(
        slash_kinds("advanced")
            .iter()
            .any(|(p, _, _)| *p == Pick::Table)
    );
    assert!(
        slash_kinds("checkbox")
            .iter()
            .any(|(p, _, _)| *p == Pick::Table)
    );
    assert!(
        !slash_kinds("linked")
            .iter()
            .any(|(p, _, _)| *p == Pick::Kind(BlockKind::TableView))
    );
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = page_named(cx, &app, "Shoot day");
    open_lib_page(cx, h, &app, page);
    let last = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.library.nodes[&page].blocks.last().unwrap().id.clone(),
        _ => panic!(),
    });
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            a.add_block_after(page, &last, BlockKind::Text, true, window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.input("/advanced", cx));
    assert!(window_has(cx, h, "slash-table_columns"));
    act(cx, h, |w, cx| w.press("enter", cx));
    cx.run_until_parked();
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (id, n) = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.kind == NodeKind::Table && n.meta.parent == Some(page))
            .expect("table made under the page");
        assert!(n.fields.iter().any(|f| f.kind == FieldKind::Checkbox));
        *id
    });
    let shows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let key = cleis_core::library::Target::Page(table).key();
            s.library.nodes[&page].blocks.iter().any(|b| {
                b.kind == BlockKind::TableView && b.target.as_deref() == Some(key.as_str())
            })
        })
    };
    assert!(shows(cx));
    app.update(cx, |a, cx| a.trash_page(table, cx));
    assert!(!shows(cx), "gone from the page with the item");
    app.update(cx, |a, cx| a.restore_page(table, cx));
    assert!(shows(cx), "back in its page");
    // The other way (08/12/2026): the block deleted from its own right-click menu (on the
    // table's bar, not its text), the table leaves the tree; Ctrl+Z brings both back.
    let trashed = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&table].meta.trashed.is_some()
        })
    };
    act(cx, h, |w, cx| w.right_click("lib-filter", cx));
    assert!(
        window_has(cx, h, "cx-blk-delete"),
        "the block's menu, not the page's"
    );
    assert!(!window_has(cx, h, "cx-lib-new-page"));
    act(cx, h, |w, cx| w.click("cx-blk-delete", cx));
    assert!(!shows(cx));
    assert!(trashed(cx), "the table follows its block to the trash");
    assert!(!window_has(cx, h, &format!("lib-node-{table}")));
    app.update(cx, |a, cx| a.lib_undo(false, cx));
    assert!(shows(cx));
    assert!(!trashed(cx), "back with Ctrl+Z");
}

/// 08/12/2026: a view deleted from its tab's right-click menu; the last one stays. A table in a
/// page shows its whole bar there (views, filter, columns, New).
#[gpui_kit::test]
fn views_deleted_by_right_click_and_bar_in_a_page(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = page_named(cx, &app, "Projects");
    open_lib_page(cx, h, &app, table);
    let views = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&table]
                .views
                .iter()
                .map(|v| v.id.clone())
                .collect::<Vec<_>>()
        })
    };
    let before = views(cx);
    assert!(before.len() > 1);
    let second = before[1].clone();
    act(cx, h, |w, cx| {
        w.right_click(format!("lib-view-{second}"), cx)
    });
    act(cx, h, |w, cx| w.click("lib-view-delete", cx));
    let after = views(cx);
    assert_eq!(after.len(), before.len() - 1);
    assert!(!after.contains(&second));
    // A page showing the table: its bar is there.
    let page = page_named(cx, &app, "Shoot day");
    open_lib_page(cx, h, &app, page);
    app.update(cx, |a, cx| {
        let mut b = cleis_core::library::Block::new(cleis_core::library::BlockKind::TableView, "");
        b.target = Some(cleis_core::library::Target::Page(table).key());
        a.lib_change(
            page,
            |d| d.insert(cleis_core::library::Place::End, &b).map(|_| ()),
            cx,
        );
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "lib-filter"));
    assert!(window_has(cx, h, &format!("lib-view-{}", after[0])));
    // In the page too, a view's right-click opens the view's menu, not the block's.
    act(cx, h, |w, cx| {
        w.right_click(format!("lib-view-{}", after[0]), cx)
    });
    assert!(window_has(cx, h, "lib-view-delete"));
    assert!(!window_has(cx, h, "cx-blk-delete"));
}

/// Mockup 68b (09/12/2026): all of Cleis locked with the master password, a fill shortcut asks it
/// in a small window over the app filled (Cleis's own window stays where it is); a wrong one says
/// so there, the right one opens Cleis and the shortcut's work goes on (Quick Access).
#[gpui_kit::test]
fn locked_fill_asks_in_a_small_window(cx: &mut TestAppContext) {
    use cleis_autofill::{Foreground, WindowRef};
    use cleis_core::autofill::Context;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    assert!(app.read_with(cx, |a, _| matches!(a.phase, Phase::Unlock(_))));
    app.update(cx, |a, _| a.autofill.dry_run = Some(vec![]));
    let fg = Foreground {
        window: WindowRef(42),
        monitor: None,
        context: Context {
            program: "notepad.exe".into(),
            app_name: "Notepad".into(),
            title: "Notepad".into(),
            url: None,
        },
    };
    app.update(cx, |a, cx| {
        a.open_fill_popup(
            fg.clone(),
            Some(cleis_autofill::hotkeys::Shortcut::QuickAccess),
            cx,
        )
    });
    cx.run_until_parked();
    let pop = app
        .read_with(cx, |a, _| a.fill_popup.as_ref().and_then(|p| p.handle))
        .expect("the small window")
        .downcast::<Root>()
        .unwrap();
    assert!(window_has(cx, pop, "fill-password"));
    assert!(!window_has(cx, h, "fill-password"));
    let wait = |cx: &mut TestAppContext, done: &dyn Fn(&CleisApp) -> bool| {
        for _ in 0..200 {
            cx.run_until_parked();
            if app.read_with(cx, |a, _| done(a)) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    act(cx, pop, |w, cx| {
        w.click("fill-password", cx);
        w.input("not the password", cx);
        w.click("fill-open", cx);
    });
    wait(cx, &|a| {
        a.fill_popup
            .as_ref()
            .and_then(|p| p.whole.as_ref())
            .is_some_and(|w| w.error.is_some())
    });
    assert!(app.read_with(cx, |a, _| matches!(a.phase, Phase::Unlock(_))));
    act(cx, pop, |w, cx| {
        w.click("fill-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.click("fill-open", cx);
    });
    wait(cx, &|a| a.autofill.quick_access.is_some());
    app.read_with(cx, |a, _| {
        assert!(matches!(a.phase, Phase::Main(_)));
        assert!(a.fill_popup.is_none(), "the small window closes");
        assert!(a.autofill.relock, "locked again after the fill");
        assert!(a.autofill.quick_access.is_some(), "Quick Access goes on");
    });
}

/// Mockups 68c to 68g (09/12/2026): in the Social media planning, a label's right-click colours
/// it; a value's right-click copies, wraps its column; the space under the rows makes a row; the
/// filter's "Next 30 days"; a view per month of the posts, one more when a post goes to a month
/// that has none.
#[gpui_kit::test]
fn table_menus_labels_wrap_and_months(cx: &mut TestAppContext) {
    use cleis_core::library::{Cell, FieldKind, FilterOp};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = page_named(cx, &app, cleis_app::i18n::tr("Social media planning"));
    open_lib_page(cx, h, &app, table);
    let node = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let n = &s.library.nodes[&table];
            (n.fields.clone(), n.views.clone())
        })
    };
    let (fields, views) = node(cx);
    let months = views
        .iter()
        .filter(|v| cleis_core::library::month_of_view(v).is_some())
        .count();
    assert!(months >= 1, "a view per month of the posts");
    let (state, options) = fields
        .iter()
        .find(|f| f.id == "state")
        .and_then(|f| match &f.kind {
            FieldKind::Choice { options } => Some((f.id.clone(), options.clone())),
            _ => None,
        })
        .unwrap();
    // A row and its state's label.
    let (row, label) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::library::rows_of(&s.library, table)
            .into_iter()
            .find_map(|r| match s.library.nodes[&r].cells.get(&state) {
                Some(Cell::Choice(c)) => Some((r, c.clone())),
                _ => None,
            })
            .unwrap()
    });
    assert!(options.iter().any(|o| o.id == label));
    act(cx, h, |w, cx| {
        w.right_click(format!("lib-label-{row}-{state}-{label}"), cx)
    });
    assert!(window_has(cx, h, "cx-tbl-label-rename"));
    act(cx, h, |w, cx| w.click("cx-tbl-color-pink", cx));
    let (fields, _) = node(cx);
    let tone = fields
        .iter()
        .find(|f| f.id == state)
        .and_then(|f| f.kind.options())
        .and_then(|o| o.iter().find(|o| o.id == label))
        .and_then(|o| o.tone.clone());
    assert_eq!(tone.as_deref(), Some("pink"));
    act(cx, h, |w, cx| w.press("escape", cx));
    // A value: its menu, then Wrap text in this column.
    act(cx, h, |w, cx| {
        w.right_click(format!("lib-cellbox-{row}-date"), cx)
    });
    assert!(window_has(cx, h, "cx-tbl-copy"));
    assert!(window_has(cx, h, "cx-tbl-open"));
    act(cx, h, |w, cx| w.click("cx-tbl-wrap", cx));
    let current = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let n = &s.library.nodes[&table];
        cleis_app::screens::lib_table::current_view(s, table, n).cloned()
    });
    let current = current.unwrap();
    assert!(current.wrap.contains(&"date".to_owned()));
    // The empty space under the rows: New row.
    let before = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::library::rows_of(&s.library, table).len()
    });
    act(cx, h, |w, cx| {
        w.right_click(format!("lib-row-add-{table}"), cx)
    });
    act(cx, h, |w, cx| w.click("cx-tbl-new-row", cx));
    let after = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::library::rows_of(&s.library, table).len()
    });
    assert_eq!(after, before + 1);
    // The filter: Next 30 days first.
    act(cx, h, |w, cx| w.click("lib-filter", cx));
    act(cx, h, |w, cx| w.click("lib-filter-next-days", cx));
    let (_, views) = node(cx);
    let v = views.iter().find(|v| v.id == current.id).unwrap();
    assert!(v.filters.iter().any(|f| f.op == FilterOp::Next));
    // A view hidden by its tab's right-click, kept; shown again from the filter's Views.
    let today = cleis_app::screens::agenda::today();
    let month_view = views
        .iter()
        .find(|v| cleis_core::library::month_of_view(v).is_some() && !v.past(today))
        .map(|v| v.id.clone())
        .unwrap();
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| {
        w.right_click(format!("lib-view-{month_view}"), cx)
    });
    act(cx, h, |w, cx| w.click("lib-view-hide", cx));
    let (_, views) = node(cx);
    assert!(views.iter().any(|v| v.id == month_view && v.off));
    assert!(!window_has(cx, h, &format!("lib-view-{month_view}")));
    act(cx, h, |w, cx| w.click("lib-filter", cx));
    act(cx, h, |w, cx| w.click("lib-filter-views", cx));
    act(cx, h, |w, cx| {
        w.click(format!("lib-views-tick-{month_view}"), cx)
    });
    let (_, views) = node(cx);
    assert!(views.iter().any(|v| v.id == month_view && !v.off));
    // The filters closed, their Views submenu closes too: shut when they open again.
    act(cx, h, |w, cx| w.click("lib-filter", cx));
    act(cx, h, |w, cx| w.click("lib-filter", cx));
    assert!(window_has(cx, h, "lib-filter-views"));
    assert!(!window_has(cx, h, &format!("lib-views-tick-{month_view}")));
    act(cx, h, |w, cx| w.click("lib-filter", cx));
    // Mockup 69a: a past month's view has no tab; it waits under Views › Past, kept when
    // ticked there.
    let (y, m, _) = cleis_core::work::ymd(today);
    let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    let gone = cleis_core::work::days(py, pm, 3);
    app.update(cx, |a, cx| {
        a.set_cell(row, "date", Some(Cell::Date(gone)), cx)
    });
    cx.run_until_parked();
    let (_, views) = node(cx);
    let past = views
        .iter()
        .find(|v| cleis_core::library::month_of_view(v) == Some((py, pm)))
        .map(|v| v.id.clone())
        .unwrap();
    assert!(!window_has(cx, h, &format!("lib-view-{past}")));
    act(cx, h, |w, cx| w.click("lib-filter", cx));
    act(cx, h, |w, cx| w.click("lib-filter-views", cx));
    assert!(!window_has(cx, h, &format!("lib-views-tick-{past}")));
    act(cx, h, |w, cx| w.click("lib-views-past", cx));
    act(cx, h, |w, cx| w.click(format!("lib-views-tick-{past}"), cx));
    let (_, views) = node(cx);
    assert!(views.iter().any(|v| v.id == past && v.kept));
    assert!(window_has(cx, h, &format!("lib-view-{past}")));
    act(cx, h, |w, cx| w.press("escape", cx));
    // A post moved to a month without a view: its view comes.
    let far = cleis_core::work::days(2031, 5, 4);
    app.update(cx, |a, cx| {
        a.set_cell(row, "date", Some(Cell::Date(far)), cx)
    });
    cx.run_until_parked();
    let (_, views) = node(cx);
    assert!(
        views
            .iter()
            .any(|v| cleis_core::library::month_of_view(v) == Some((2031, 5)))
    );
}

/// Mockup 67a (08/12/2026): an organization locked by "Tabs" closes the tabs its policy ticks
/// only: its Library shows a locked head whose click shows its card in the page's place, its
/// Vault items stay when the Vault is not ticked; the Security policy page sets it.
#[gpui_kit::test]
fn organization_locks_its_tabs(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::library(s);
        let o = s.org.as_mut().unwrap();
        o.local.lock_parts = Some(cleis_core::org::LockParts {
            vault: false,
            library: true,
            contacts: false,
            calendar: true,
            ..Default::default()
        });
        o.local.access_with = Some(cleis_core::org::AccessWith::Password);
        o.pin = Some(cleis_app::org::prompt_for(&o.local, false));
        cleis_app::org::hide_org_entries(s);
        cx.notify();
    });
    let (cal, items) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let o = s.org.as_ref().unwrap();
        let cal = cleis_app::screens::library::sections(s)
            .into_iter()
            .map(|x| x.0)
            .find(|sp| s.org_of(*sp).is_some())
            .unwrap();
        let items = s
            .entries
            .iter()
            .filter(|e| s.org_of(e.space).is_some())
            .count();
        assert!(o.closes("library") && !o.closes("vault"));
        (cal, items)
    });
    assert!(items > 0, "the Vault not ticked: its items stay");
    // Its section of the Vault shows its items, not its card (09/12/2026: all was locked).
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let key = s.org.as_ref().unwrap().m.key();
        s.scope = cleis_app::app::Scope::Org(key);
        cx.notify();
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(cleis_app::screens::org::pin_shown(s).is_none());
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    assert!(window_has(cx, h, &format!("lib-locked-{cal}")));
    act(cx, h, |w, cx| w.click(format!("lib-locked-{cal}"), cx));
    assert!(
        window_has(cx, h, "org-password"),
        "its card in the page's place"
    );
    // The policy page: Tabs and its ticks.
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let st = s.org.as_mut().unwrap().state.as_mut().unwrap();
        st.policy.access.on = true;
        s.tab = Tab::Settings;
        s.settings_page = "Security policy";
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("pol-lock-2", cx));
    let tabs = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.org
            .as_ref()
            .unwrap()
            .state
            .as_ref()
            .unwrap()
            .policy
            .access
            .tabs
    });
    assert!(tabs);
    assert!(window_has(cx, h, "pol-part-contacts"));
}

/// 08/12/2026: Shift+Enter in a toggle makes a toggle below it, at its level; in a list, Enter
/// after Tab makes the next item at the same depth (never a dead end).
#[gpui_kit::test]
fn toggles_and_lists_go_on_with_the_keyboard(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Keys", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open.unwrap()
    });
    let (toggle, bullet) = app.update(cx, |a, cx| {
        let t = Block::new(BlockKind::Toggle, "Open me");
        let b = Block::new(BlockKind::Bullet, "First");
        let ids = (t.id.clone(), b.id.clone());
        a.lib_change(
            page,
            |d| {
                d.insert(Place::End, &t)?;
                d.insert(Place::End, &b).map(|_| ())
            },
            cx,
        );
        ids
    });
    let blocks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page].blocks.clone()
        })
    };
    let editing = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.editing.as_ref().map(|e| e.block.clone())
        })
    };
    // Toggle: Shift+Enter, a toggle below, at its level, the cursor in it.
    act(cx, h, |w, cx| w.click(format!("blk-text-{toggle}"), cx));
    act(cx, h, |w, cx| w.press("end", cx));
    act(cx, h, |w, cx| w.press("shift-enter", cx));
    let b = blocks(cx);
    let at = b.iter().position(|x| x.id == toggle).unwrap();
    assert_eq!(b[at].kind, BlockKind::Toggle);
    assert_eq!(b[at + 1].kind, BlockKind::Toggle, "{:?}", b);
    assert_eq!(editing(cx).as_deref(), Some(b[at + 1].id.as_str()));
    act(cx, h, |w, cx| w.input("Second toggle", cx));
    // From a line written inside a toggle: Shift+Enter leaves it, a toggle after the toggle.
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("Inside", cx));
    act(cx, h, |w, cx| w.press("shift-enter", cx));
    act(cx, h, |w, cx| w.input("Third toggle", cx));
    let b = blocks(cx);
    let at = b.iter().position(|x| x.id == toggle).unwrap();
    let second = &b[at + 1];
    assert_eq!(second.text, "Second toggle");
    assert_eq!(second.children.len(), 1, "{b:?}");
    assert_eq!(second.children[0].text, "Inside");
    assert_eq!(b[at + 2].kind, BlockKind::Toggle, "{b:?}");
    assert_eq!(b[at + 2].text, "Third toggle");
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    // List: Enter, Tab, text, Enter: the next item at the same depth.
    act(cx, h, |w, cx| w.click(format!("blk-text-{bullet}"), cx));
    act(cx, h, |w, cx| w.press("end", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.press("tab", cx));
    act(cx, h, |w, cx| w.input("Sub one", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("Sub two", cx));
    let b = blocks(cx);
    let first = b.iter().find(|x| x.id == bullet).unwrap();
    let subs: Vec<_> = first
        .children
        .iter()
        .map(|c| (c.kind, c.text.clone()))
        .collect();
    assert_eq!(
        subs,
        vec![
            (BlockKind::Bullet, "Sub one".to_string()),
            (BlockKind::Bullet, "Sub two".to_string())
        ],
        "{b:?}"
    );
    // An empty sub-item and Enter: back to the first level, still a bullet.
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("Back out", cx));
    let b = blocks(cx);
    let at = b.iter().position(|x| x.id == bullet).unwrap();
    assert_eq!(b[at + 1].kind, BlockKind::Bullet, "{b:?}");
    assert_eq!(b[at + 1].text, "Back out");
}

/// 08/12/2026: Ctrl+Z takes back a column just made (its name box open) and a page just made
/// from the tree.
#[gpui_kit::test]
fn new_column_and_new_page_undone(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = page_named(cx, &app, "Projects");
    open_lib_page(cx, h, &app, table);
    let fields = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&table].fields.len()
        })
    };
    let before = fields(cx);
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| a.add_table_field(table, "text", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(fields(cx), before + 1);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(fields(cx), before, "the new column taken back");
    // A page made from the tree's right-click.
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    act(cx, h, |w, cx| w.right_click(format!("lib-sec-{space}"), cx));
    act(cx, h, |w, cx| w.click("cx-lib-new-page", cx));
    act(cx, h, |w, cx| w.input("Made then undone", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let page = page_named(cx, &app, "Made then undone");
    let trashed = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page].meta.trashed.is_some()
        })
    };
    assert!(!trashed(cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    // Its title typed and its first line first, then the page itself.
    for _ in 0..3 {
        if !trashed(cx) {
            app.update(cx, |a, cx| a.lib_undo(false, cx));
        }
    }
    assert!(trashed(cx), "the new page taken back");
    app.update(cx, |a, cx| a.lib_undo(true, cx));
    assert!(!trashed(cx), "and brought again");
    assert!(window_has(cx, h, &format!("lib-node-{page}")));
}

/// Contacts › right-click › Import… opens the contacts import, not the Vault's (09/12/2026).
#[gpui_kit::test]
fn contacts_menu_opens_the_contacts_import(cx: &mut TestAppContext) {
    use cleis_app::screens::ctx::CtxTarget;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let a2 = app.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        a2.update(cx, |a, cx| {
            a.open_ctx(
                CtxTarget::ContactsVoid,
                gpui_kit::point(px(400.), px(300.)),
                window,
                cx,
            )
        });
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("cx-contact-import", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, Tab::Contacts);
        assert_eq!(
            s.contacts_ui.filter,
            cleis_app::screens::contacts::ContactFilter::Import
        );
    });
}

/// The view tabs scroll sideways under the wheel when they run past the strip (09/12/2026).
#[gpui_kit::test]
fn view_tabs_scroll_with_the_wheel(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = page_named(cx, &app, cleis_app::i18n::tr("Social media planning"));
    open_lib_page(cx, h, &app, table);
    // Ten more views: more tabs than the strip holds.
    app.update(cx, |a, cx| {
        for k in 0..10 {
            let v = cleis_core::library::View::new(
                &format!("View {k}"),
                cleis_core::library::ViewKind::Table,
            );
            a.lib_change(table, |d| d.put_view(&v), cx);
        }
    });
    cx.run_until_parked();
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&table].views[0].id.clone()
    });
    let offset = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let m = s.library.table.views_scroll.borrow();
            let h = &m[&table];
            (h.offset().x, h.max_offset().x)
        })
    };
    let (o0, max) = offset(cx);
    assert!(max > px(0.), "the tabs run past the strip");
    act(cx, h, |w, cx| {
        w.scroll(
            format!("lib-view-{first}"),
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-120.))),
            cx,
        )
    });
    let (o1, _) = offset(cx);
    assert!(o1 < o0, "the wheel scrolled the tabs: {o0:?} -> {o1:?}");
}

/// The project picker of an event or a task lists projects, not a planning's posts (09/12/2026).
#[gpui_kit::test]
fn project_picker_leaves_plannings_out(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let found = cleis_app::screens::page_blocks::projects(s, "");
        assert!(!found.is_empty());
        let social = cleis_app::i18n::tr("Social media planning");
        assert!(found.iter().all(|(_, _, table, _)| table != social));
        // 10/12/2026: only project tables; the number shown and searched.
        assert!(
            found.iter().all(|(_, _, table, _)| table == "Projects"),
            "{found:?}"
        );
        let by_no = cleis_app::screens::page_blocks::projects(s, "5725");
        assert_eq!(by_no.len(), 1);
        assert_eq!(by_no[0].1, "Site redesign");
        assert_eq!(by_no[0].3, "5725");
    });
}

/// The mouse's side buttons in the Calendar (09/12/2026): back to the span before, the menu
/// closed again, the form closed and opened again as it was.
#[gpui_kit::test]
fn calendar_back_and_forward(cx: &mut TestAppContext) {
    use gpui_kit::test::ClickOptions;
    use gpui_kit::{MouseButton, NavigationDirection};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let state = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (
                s.prefs.calendar.span.clone(),
                s.agenda.new_menu,
                s.agenda.form.is_some(),
            ),
            _ => panic!(),
        })
    };
    let first = state(cx).0;
    let other = if first == "month" {
        "span-week"
    } else {
        "span-month"
    };
    act(cx, h, |w, cx| {
        w.click("cal-span", cx);
        w.click(other, cx)
    });
    let second = state(cx).0;
    assert_ne!(second, first);
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    assert!(state(cx).1, "the New menu open");
    let back = ClickOptions::new().with_button(MouseButton::Navigate(NavigationDirection::Back));
    let fwd = ClickOptions::new().with_button(MouseButton::Navigate(NavigationDirection::Forward));
    act(cx, h, |w, cx| {
        w.click_with_options("tab-Calendar", back, cx)
    });
    assert_eq!(
        state(cx),
        (second.clone(), false, false),
        "the menu closed again"
    );
    act(cx, h, |w, cx| {
        w.click_with_options("tab-Calendar", back, cx)
    });
    assert_eq!(state(cx).0, first, "the span before");
    act(cx, h, |w, cx| w.click_with_options("tab-Calendar", fwd, cx));
    act(cx, h, |w, cx| w.click_with_options("tab-Calendar", fwd, cx));
    assert_eq!(
        state(cx),
        (second.clone(), true, false),
        "the menu open again"
    );
    // A form: Back closes it, Forward brings it back as it was.
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.click("new-work", cx));
    assert!(state(cx).2, "the form open");
    act(cx, h, |w, cx| {
        w.click_with_options("tab-Calendar", back, cx)
    });
    assert!(!state(cx).2, "the form closed");
    act(cx, h, |w, cx| w.click_with_options("tab-Calendar", fwd, cx));
    assert!(state(cx).2, "the form open again");
}

/// A calendar clicked while unticked still shows alone; clicked again, everything is back
/// (09/12/2026).
#[gpui_kit::test]
fn unticked_calendar_shows_alone(cx: &mut TestAppContext) {
    use cleis_app::screens::agenda::Solo;
    use cleis_core::outside::{OutsideCal, OutsideRef, Source};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let key = "ics:test".to_owned();
    let k = key.clone();
    let event = app.update(cx, |a, cx| {
        a.calendar_prefs_with(
            move |p| {
                p.outside.push(OutsideCal {
                    key: k,
                    source: Source::Link {
                        url: "https://example-club.com/cal.ics".into(),
                    },
                    name: "Club".into(),
                    colour: Default::default(),
                    own: None,
                    shown: false,
                    used: true,
                    every: 60,
                    read: None,
                    error: None,
                    rename: None,
                    org: None,
                    tasks: false,
                    mine: false,
                    share: None,
                    keep: false,
                });
            },
            cx,
        );
        cleis_core::work::Event {
            title: "Club night".into(),
            outside: Some(OutsideRef {
                calendar: "ics:test".into(),
                id: "u1".into(),
                ..Default::default()
            }),
            ..Default::default()
        }
    });
    let shows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::outside::shows(s, &event)
        })
    };
    assert!(!shows(cx), "unticked: not shown");
    app.update(cx, |a, cx| a.calendar_solo(Solo::Outside(key.clone()), cx));
    assert!(shows(cx), "alone: shown though unticked");
    app.update(cx, |a, cx| a.calendar_solo(Solo::Outside(key.clone()), cx));
    assert!(!shows(cx), "clicked again: as before");
}

// ---------------------------------------------------------------------------------------------
// Audit tool (09/12/2026). Not a test: it asserts nothing and writes a report.
//   AUDIT_STATES=file  one state per line, as `design/tools/appshots.sh` lists them
//   AUDIT_OUT=file     the report (appended)
//   AUDIT_CLICKS=1     click every element once (first state where it is seen), Ctrl+Z after
//                      a change of data; without it, only the places of the elements
//   AUDIT_SIZE=1100x700, AUDIT_LANG=fr, AUDIT_FROM=n (state to start from)
// cargo test -p cleis-app --test e2e audit_crawl -- --ignored --nocapture
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Default)]
struct AuditState {
    name: String,
    tab: Option<String>,
    page: Option<String>,
    menu: Option<String>,
    lib: Option<String>,
    cal: Option<String>,
    no_org: bool,
}

type AuditEl = (gpui_kit::ElementId, String, [f32; 4]);

fn audit_norm(id: &str) -> String {
    // Ids that carry a number or an identifier are one kind of element.
    let hex = |p: &str, n: usize| p.len() == n && p.chars().all(|c| c.is_ascii_hexdigit());
    let parts: Vec<&str> = id.split('-').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        if i + 4 < parts.len()
            && hex(parts[i], 8)
            && hex(parts[i + 1], 4)
            && hex(parts[i + 2], 4)
            && hex(parts[i + 3], 4)
            && hex(parts[i + 4], 12)
        {
            out.push("#".into());
            i += 5;
            continue;
        }
        let p = parts[i];
        let digits = p.chars().filter(|c| c.is_ascii_digit()).count();
        out.push(
            if !p.is_empty()
                && (digits == p.len() || (digits > 0 && p.len() >= 8 && hex(p, p.len())))
            {
                "#".into()
            } else {
                p.to_owned()
            },
        );
        i += 1;
    }
    out.join("-")
}

fn audit_elements(cx: &mut TestAppContext, h: WindowHandle<Root>) -> Vec<AuditEl> {
    use gpui_kit::test::TestQueryExt;
    cx.update_window(h.into(), |_, w, _| {
        w.elements()
            .iter()
            .filter(|e| e.visible())
            .filter_map(|e| {
                let id = e.path().last()?.clone();
                let name = match &id {
                    gpui_kit::ElementId::Name(n) => n.to_string(),
                    other => format!("{other:?}"),
                };
                let b = e.bounds();
                Some((
                    id,
                    name,
                    [
                        f32::from(b.origin.x),
                        f32::from(b.origin.y),
                        f32::from(b.size.width),
                        f32::from(b.size.height),
                    ],
                ))
            })
            .collect()
    })
    .unwrap_or_default()
}

/// The data a Ctrl+Z should give back, part by part.
fn audit_data(cx: &mut TestAppContext, app: &Entity<CleisApp>) -> Vec<(&'static str, u64)> {
    use std::hash::{Hash, Hasher};
    let h = |s: String| {
        let mut d = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut d);
        d.finish()
    };
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else {
            return vec![];
        };
        let mut pages: Vec<String> = s
            .library
            .nodes
            .iter()
            .map(|(id, n)| {
                format!(
                    "{id}|{:?}|{:?}|{}|{:?}|{}|{}|{}",
                    n.meta.parent,
                    n.meta.trashed.is_some(),
                    n.meta.title,
                    n.meta.icon,
                    n.blocks.len(),
                    n.fields.len(),
                    n.views.len(),
                )
            })
            .collect();
        pages.sort();
        // Order left out (10/12/2026): an undo puts a record back at the end of its list.
        fn set<T: std::fmt::Debug>(v: &[T]) -> String {
            let mut l: Vec<String> = v.iter().map(|x| format!("{x:?}")).collect();
            l.sort();
            l.join("\n")
        }
        vec![
            ("entries", h(set(&s.entries))),
            ("trash", h(format!("{}", s.trash.len()))),
            ("contacts", h(set(&s.contacts))),
            ("contact-trash", h(format!("{}", s.contact_trash.len()))),
            ("events", h(set(&s.agenda.events))),
            ("tasks", h(set(&s.agenda.tasks))),
            ("folders", h(set(&s.spaces))),
            ("columns", h(format!("{:?}", s.columns))),
            ("groups", h(set(&s.agenda.groups))),
            ("pages", h(pages.join("\n"))),
        ]
    })
}

fn audit_sig(cx: &mut TestAppContext, h: WindowHandle<Root>, app: &Entity<CleisApp>) -> String {
    let els = audit_elements(cx, h);
    let state = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => format!(
            "{:?}|{:?}|{}|{}|{:?}|{:?}|{:?}|{}|{}|{:?}",
            s.tab,
            s.toast,
            s.ctx.is_some(),
            s.confirm.is_some(),
            s.selected,
            s.selected_contact,
            s.library.open,
            s.settings_page,
            s.agenda.form.is_some(),
            s.prefs,
        ),
        _ => "locked".to_owned(),
    });
    let mut list: Vec<String> = els
        .iter()
        .map(|(_, n, b)| format!("{n}@{:.0},{:.0},{:.0},{:.0}", b[0], b[1], b[2], b[3]))
        .collect();
    list.sort();
    format!("{state}\n{}", list.join(";"))
}

type AuditReset = std::rc::Rc<dyn Fn(&mut cleis_app::app::Session)>;

fn audit_fresh(
    cx: &mut TestAppContext,
    st: &AuditState,
    size: (f32, f32),
) -> (
    tempfile::TempDir,
    WindowHandle<Root>,
    Entity<CleisApp>,
    AuditReset,
) {
    let t0 = std::time::Instant::now();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let t1 = t0.elapsed();
    let (h, app) = open_sized(cx, &path, size.0, size.1);
    cx.run_until_parked();
    let t2 = t0.elapsed();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    let t3 = t0.elapsed();
    let no_org = st.no_org;
    let reset = app.update(cx, |a, _| {
        // As the demo: its organization has no server to reach.
        a.demo = true;
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        if !no_org {
            cleis_app::demo::org(s);
            cleis_app::demo::agenda_shared(s);
        }
        cleis_app::demo::library(s);
        // What a click may leave behind (a column hidden, the sidebar closed) is put back.
        let (prefs, columns) = (s.prefs.clone(), s.columns.clone());
        let reset: AuditReset = std::rc::Rc::new(move |s: &mut cleis_app::app::Session| {
            s.prefs = prefs.clone();
            s.columns = columns.clone();
            s.selected = None;
            s.selected_contact = None;
            s.picked.clear();
            s.picked_contacts.clear();
            s.filter = cleis_app::app::Filter::All;
            s.agenda.detail = None;
            s.agenda.form = None;
            s.agenda.new_menu = false;
            s.agenda.share_menu = false;
            s.agenda.bell = false;
            s.agenda.solo = None;
            s.account_menu = false;
            s.filter_menu = false;
            s.columns_menu = None;
            s.sync_menu = false;
            s.place_menu = None;
            s.pref_menu = None;
            s.profile_edit = None;
            s.folder = None;
            s.editor = None;
            s.customize = false;
            s.toast = None;
        });
        reset
    });
    cx.run_until_parked();
    if std::env::var("AUDIT_DEBUG").is_ok() {
        eprintln!(
            "fresh: create {t1:?} open {t2:?} unlock {t3:?} all {:?}",
            t0.elapsed()
        );
    }
    (dir, h, app, reset)
}

fn audit_apply(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    app: &Entity<CleisApp>,
    st: &AuditState,
    reset: &AuditReset,
) {
    for _ in 0..3 {
        let _ = cx.update_window(h.into(), |_, w, cx| w.press("escape", cx));
        cx.run_until_parked();
    }
    let (st, app, reset) = (st.clone(), app.clone(), reset.clone());
    let _ = cx.update_window(h.into(), move |_, window, cx| {
        app.update(cx, |a, cx| {
            if let Some(s) = a.session() {
                reset(s);
            }
            let tab = match st.tab.as_deref() {
                Some("contacts") => Tab::Contacts,
                Some("calendar") => Tab::Calendar,
                Some("library") => Tab::Library,
                Some("health") => Tab::Health,
                Some("activity") => Tab::Activity,
                Some("settings") => Tab::Settings,
                _ => Tab::Vault,
            };
            a.open_tab(tab, None, cx);
            if let Some(s) = a.session() {
                s.ctx = None;
                s.confirm = None;
                s.contacts_ui.filter = cleis_app::screens::contacts::ContactFilter::All;
                if let Some(c) = st.cal.as_deref() {
                    let p = &mut s.prefs.calendar;
                    p.view = "grid".into();
                    p.span = "week".into();
                    p.hours = false;
                    match c {
                        "day" => p.span = "day".into(),
                        "month" | "month-weekends" => p.span = "month".into(),
                        "team" | "team-tasks" => p.view = "team".into(),
                        "week-hours" => p.hours = true,
                        "day-hours" => {
                            p.hours = true;
                            p.span = "day".into();
                        }
                        "split" => p.split = "person".into(),
                        "split-hours" => {
                            p.split = "person".into();
                            p.hours = true;
                        }
                        "split-month" => {
                            p.split = "person".into();
                            p.span = "month".into();
                        }
                        "tasks" => p.panel = true,
                        _ => {}
                    }
                }
                if matches!(st.page.as_deref(), Some("merge") | Some("merge-many")) {
                    // 21/12/2026: six copies of one person (the cards wrap).
                    if st.page.as_deref() == Some("merge-many")
                        && let Some(c) = s.contacts.first().cloned()
                    {
                        for _ in 0..5 {
                            let mut copy = c.clone();
                            copy.id = cleis_core::ContactId::new();
                            let _ = s.vault.put_contact(&copy);
                            s.contacts.push(copy);
                        }
                    }
                    s.contacts_ui.filter = cleis_app::screens::contacts::ContactFilter::Merge;
                } else if let Some(p) = st.page.as_deref() {
                    s.settings_page = match p {
                        "autofill" => "Autofill",
                        "account" | "security" => "Account",
                        "sync" => "Sync & backups",
                        "org-backups" => cleis_app::screens::org::SYNC_PAGE,
                        "profile" => cleis_app::screens::settings::ORG_PROFILE,
                        "navigation" => "Navigation",
                        "import" => "Import & export",
                        "org-import" => cleis_app::screens::import::ORG_PAGE,
                        "members" => "Members",
                        "policy" => "Security policy",
                        "encryption" => "Encryption",
                        "server" | "server-here" => "Server",
                        "join" => "Organization",
                        "devices" => "Devices",
                        "spaces" => "Spaces",
                        "org-calendar" => cleis_app::screens::outside::ORG_CALENDAR,
                        "org-contacts" => cleis_app::screens::org_contacts::ORG_CONTACTS,
                        "shortcuts" => "Shortcuts",
                        "calendar" => "Calendar",
                        "files" => "Library files",
                        _ => "Preferences",
                    };
                }
            }
            if let Some(m) = st.menu.as_deref() {
                cleis_app::screens::org::demo_dialog(a, m, window, cx);
            }
            if st.lib.is_some() || tab == Tab::Library {
                let what = st.lib.clone().unwrap_or_else(|| "projects".into());
                cleis_app::demo::library_shot(a, &what, window, cx);
            }
            cx.notify();
        });
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(700));
    cx.run_until_parked();
    let _ = cx.update_window(h.into(), |_, w, cx| w.render_frame(cx));
    cx.run_until_parked();
}

/// 18/12/2026 (user's request: elements stick out of their containers again): every
/// element registered for the tests that goes beyond its nearest registered parent, sideways
/// (more than 4 px: a tick's or an edge's small negative margin is meant), or out of the
/// window. Horizontal scrollers are left out (what they hold goes beyond on purpose).
fn overflow_report(cx: &mut TestAppContext, h: WindowHandle<Root>) -> Vec<String> {
    use gpui_kit::test::TestQueryExt;
    // What scrolls sideways: its rows and cells go beyond on purpose.
    const SCROLLERS: [&str; 10] = [
        "cal-split",
        "lib-views-x",
        "vault-x",
        "lib-grid",
        "lib-table",
        "lib-row",
        "lib-cellbox",
        "lib-head",
        "table-x",
        "contacts-x",
    ];
    // Floating over the view from a smaller place (wider than it on purpose).
    const POPUPS: [&str; 2] = ["day-list", "calendar"];
    // Animations (a dialog that grows in, a menu that drops) settled first.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1500));
    cx.run_until_parked();
    let _ = cx.update_window(h.into(), |_, w, cx| w.render_frame(cx));
    cx.run_until_parked();
    cx.update_window(h.into(), |_, w, _| {
        let all: Vec<_> = w.elements().into_iter().filter(|e| e.visible()).collect();
        let name = |id: &gpui_kit::ElementId| match id {
            gpui_kit::ElementId::Name(n) => n.to_string(),
            other => format!("{other:?}"),
        };
        let win = w.viewport_size();
        let mut out = vec![];
        for e in &all {
            let b = e.bounds();
            if f32::from(b.size.width) < 1. || f32::from(b.size.height) < 1. {
                continue;
            }
            let p = e.path();
            let Some(last) = p.last() else { continue };
            let me = name(last);
            let (l, r) = (f32::from(b.origin.x), f32::from(b.origin.x + b.size.width));
            let scrolled = p
                .iter()
                .any(|x| SCROLLERS.iter().any(|s| name(x).starts_with(s)));
            if (l < -4. || r > f32::from(win.width) + 4.) && !scrolled {
                out.push(format!("{me}: out of the window ({l:.0}..{r:.0})"));
                continue;
            }
            // The nearest registered parent.
            let parent = all
                .iter()
                .filter(|a| a.path().len() < p.len() && p.starts_with(a.path()))
                .max_by_key(|a| a.path().len());
            let Some(a) = parent else { continue };
            if p.iter().any(|x| {
                let n = name(x);
                POPUPS
                    .iter()
                    .any(|s| n == *s || n.starts_with(&format!("{s}-")))
            }) {
                continue;
            }
            // A block's box in typing keeps gpui-component's inner margins (D-155, EDIT_INSET):
            // drawn transparent past the block on purpose.
            if me.contains("\"input\"") && name(a.path().last().unwrap()) == "blk-editing" {
                continue;
            }
            if a.path()
                .iter()
                .chain(p.iter())
                .any(|x| SCROLLERS.iter().any(|s| name(x).starts_with(s)))
            {
                continue;
            }
            let ab = a.bounds();
            let (al, ar) = (
                f32::from(ab.origin.x),
                f32::from(ab.origin.x + ab.size.width),
            );
            if f32::from(ab.size.width) < 1. {
                continue;
            }
            // Wholly beside it: a menu or a card drawn over the window from it, not a part
            // that sticks out.
            if r <= al || l >= ar {
                continue;
            }
            if l < al - 4. || r > ar + 4. {
                out.push(format!(
                    "{me} goes beyond {} ({l:.0}..{r:.0} in {al:.0}..{ar:.0})",
                    name(a.path().last().unwrap())
                ));
            }
        }
        out.sort();
        out.dedup();
        out
    })
    .unwrap_or_default()
}

/// The overflow audit over the states of `design/tools/appshots.sh`, like `audit_crawl`:
/// `AUDIT_STATES=file AUDIT_OUT=file cargo test -p cleis-app --test e2e audit_overflow --
/// --ignored`.
#[gpui_kit::test]
#[ignore = "audit tool: writes a report"]
fn audit_overflow(cx: &mut TestAppContext) {
    use std::io::Write;
    let Ok(file) = std::env::var("AUDIT_STATES") else {
        return;
    };
    let out_path = std::env::var("AUDIT_OUT").unwrap_or_else(|_| "/tmp/overflow.txt".into());
    let mut out = std::fs::File::create(&out_path).unwrap();
    for l in std::fs::read_to_string(file).unwrap().lines() {
        for f in overflow_of_state(cx, l) {
            let _ = writeln!(out, "{f}");
        }
        let _ = out.flush();
    }
}

/// The overflow report of one state line of `appshots.sh` (each finding with the state's name).
fn overflow_of_state(cx: &mut TestAppContext, l: &str) -> Vec<String> {
    if !l.contains("--unlocked")
        || [
            "--import",
            "--restore",
            "--two-orgs",
            "--update",
            "--quick-access",
            "--org-welcome",
        ]
        .iter()
        .any(|f| l.contains(f))
    {
        return vec![];
    }
    let w: Vec<&str> = l.split_whitespace().collect();
    let val = |f: &str| {
        w.iter()
            .position(|x| *x == f)
            .and_then(|i| w.get(i + 1))
            .map(|v| (*v).to_owned())
    };
    let st = AuditState {
        name: w[0].trim_end_matches("-dark").to_owned(),
        tab: val("--tab"),
        page: val("--page"),
        menu: val("--menu"),
        lib: val("--lib"),
        cal: val("--cal"),
        no_org: w.contains(&"--no-org"),
    };
    let (_dir, h, app, reset) = audit_fresh(cx, &st, (1440., 900.));
    audit_apply(cx, h, &app, &st, &reset);
    let out = overflow_report(cx, h)
        .into_iter()
        .map(|f| format!("{}: {f}", st.name))
        .collect();
    let _ = cx.update_window(h.into(), |_, w, _| w.remove_window());
    cx.run_until_parked();
    out
}

/// 18/12/2026 (user's report: parts out of their containers again): the states where it was
/// seen stay free of it; the whole list runs with `audit_overflow` before a version.
#[gpui_kit::test]
fn no_overflow_where_it_was_seen(cx: &mut TestAppContext) {
    let states = [
        "github-create --demo --unlocked --tab settings --page account --menu github-create",
        "cal-week --demo --unlocked --tab calendar --cal week",
        "cal-filter --demo --unlocked --tab calendar --menu cal-filter",
        "cal-split --demo --unlocked --tab calendar --cal split",
        "cal-week-hours --demo --unlocked --tab calendar --cal week-hours",
        "calsplit-hours --demo --unlocked --tab calendar --cal split-hours",
        "cal-plus-open --demo --unlocked --tab calendar --menu cal-plus-open",
        "org-stack --demo --unlocked --tab settings --page org-stack",
        // 21/12/2026: six copies of one person in Merge & fix.
        "merge-many --demo --unlocked --tab contacts --page merge-many",
    ];
    let found: Vec<String> = states
        .iter()
        .flat_map(|l| overflow_of_state(cx, l))
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[gpui_kit::test]
#[ignore = "audit tool: writes a report, asserts nothing"]
fn audit_crawl(cx: &mut TestAppContext) {
    use std::collections::{BTreeSet, VecDeque};
    use std::io::Write;
    let Ok(file) = std::env::var("AUDIT_STATES") else {
        return;
    };
    let out_path = std::env::var("AUDIT_OUT").unwrap_or_else(|_| "/tmp/audit.txt".into());
    let clicks = std::env::var("AUDIT_CLICKS").is_ok();
    let from: usize = std::env::var("AUDIT_FROM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let size = std::env::var("AUDIT_SIZE")
        .ok()
        .and_then(|v| {
            let (a, b) = v.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((1440., 900.));
    if let Ok(l) = std::env::var("AUDIT_LANG") {
        cleis_app::i18n::set_language(&l);
    }
    let mut states: Vec<AuditState> = std::fs::read_to_string(file)
        .unwrap()
        .lines()
        .filter(|l| l.contains("--unlocked"))
        .filter(|l| {
            ![
                "--import",
                "--restore",
                "--two-orgs",
                "--update",
                "--quick-access",
                "--org-welcome",
            ]
            .iter()
            .any(|f| l.contains(f))
        })
        .map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let val = |f: &str| {
                w.iter()
                    .position(|x| *x == f)
                    .and_then(|i| w.get(i + 1))
                    .map(|v| (*v).to_owned())
            };
            AuditState {
                name: w[0].trim_end_matches("-dark").to_owned(),
                tab: val("--tab"),
                page: val("--page"),
                menu: val("--menu"),
                lib: val("--lib"),
                cal: val("--cal"),
                no_org: w.contains(&"--no-org"),
            }
        })
        .collect();
    // The plain views first: their elements are clicked with nothing open over them.
    states.sort_by_key(|s| (s.menu.is_some(), s.lib.is_some(), s.cal.is_some()));
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out_path)
        .unwrap();
    let progress = format!("{out_path}.progress");
    let deny = [
        "github",
        "gh-",
        "onedrive",
        "gdrive",
        "cloud",
        "google",
        "microsoft",
        "outlook",
        "oidc",
        "webdav",
        "nas",
        "sftp",
        "host",
        "install",
        "update",
        "browse",
        "kit",
        "sign-in-with",
        "connect",
        "erase",
        "title-",
        "win-",
    ];
    // The kinds clicked by an earlier run that stopped (AUDIT_FROM carries on).
    let seen_path = format!("{out_path}.seen");
    let mut seen: BTreeSet<String> = std::fs::read_to_string(&seen_path)
        .map(|t| t.lines().map(str::to_owned).collect())
        .unwrap_or_default();
    let mut told: BTreeSet<String> = BTreeSet::new();
    let say = |out: &mut std::fs::File, told: &mut BTreeSet<String>, key: String, line: String| {
        if told.insert(key) {
            let _ = writeln!(out, "{line}");
        }
    };
    // The first element shown of a kind (ids change from one demo vault to the next).
    let find = |cx: &mut TestAppContext, h: WindowHandle<Root>, kind: &str| {
        audit_elements(cx, h)
            .into_iter()
            .find(|e| audit_norm(&e.1) == kind)
            .map(|e| gpui_kit::point(px(e.2[0] + e.2[2] / 2.), px(e.2[1] + e.2[3] / 2.)))
    };
    let click =
        |cx: &mut TestAppContext, h: WindowHandle<Root>, at: gpui_kit::Point<gpui_kit::Pixels>| {
            use gpui_kit::test::TestEventExt;
            let ok = cx
                .update_window(h.into(), |_, w, cx| {
                    w.pointer_move(at, None, cx);
                    w.pointer_down(at, gpui_kit::MouseButton::Left, cx);
                    w.pointer_up(at, gpui_kit::MouseButton::Left, cx);
                })
                .is_ok();
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(500));
            cx.run_until_parked();
            // A frame drawn: the elements read next are those of the new state.
            let _ = cx.update_window(h.into(), |_, w, cx| w.render_frame(cx));
            cx.run_until_parked();
            ok
        };
    let to: usize = std::env::var("AUDIT_TO")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(usize::MAX);
    for (n, st) in states.iter().enumerate().skip(from) {
        if n >= to {
            break;
        }
        let _ = std::fs::write(&progress, format!("STATE {n} {}\n", st.name));
        let (mut dir, mut h, mut app, mut reset) = audit_fresh(cx, st, size);
        audit_apply(cx, h, &app, st, &reset);
        let els = audit_elements(cx, h);
        let _ = writeln!(out, "STATE {n} {} elements={}", st.name, els.len());
        // Places: outside the window, no size, two leaves over each other.
        let leaf: Vec<&AuditEl> = els
            .iter()
            .filter(|(_, _, a)| {
                !els.iter().any(|(_, _, b)| {
                    b != a
                        && b[0] >= a[0] - 0.5
                        && b[1] >= a[1] - 0.5
                        && b[0] + b[2] <= a[0] + a[2] + 0.5
                        && b[1] + b[3] <= a[1] + a[3] + 0.5
                })
            })
            .collect();
        for (_, name, b) in &els {
            let k = audit_norm(name);
            if b[2] < 1. || b[3] < 1. {
                say(
                    &mut out,
                    &mut told,
                    format!("ZERO {k}"),
                    format!("ZERO {} {name} {b:?}", st.name),
                );
            } else if b[0] < -1.
                || b[1] < -1.
                || b[0] + b[2] > size.0 + 1.
                || b[1] + b[3] > size.1 + 1.
            {
                say(
                    &mut out,
                    &mut told,
                    format!("OUT {k}"),
                    format!("OUT {} {name} {b:?}", st.name),
                );
            }
        }
        for (i, (_, na, a)) in leaf.iter().enumerate() {
            for (_, nb, b) in leaf.iter().skip(i + 1) {
                let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
                let hh = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
                if w > 3. && hh > 3. {
                    let (ka, kb) = (audit_norm(na), audit_norm(nb));
                    say(
                        &mut out,
                        &mut told,
                        format!("OVER {ka} {kb}"),
                        format!("OVER {} {na} {a:?} / {nb} {b:?}", st.name),
                    );
                }
            }
        }
        if !clicks {
            drop(dir);
            continue;
        }
        // Clicks: each kind of element once, then what a click brought, two levels deep.
        let mut queue: VecDeque<(Vec<String>, String)> = VecDeque::new();
        for (_, name, _) in &els {
            let k = audit_norm(name);
            if seen.insert(k.clone()) {
                queue.push_back((vec![], k));
            }
        }
        let mut since_fresh = 0;
        let mut dirty = false;
        while let Some((path, kind)) = queue.pop_front() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&seen_path)
            {
                let _ = writeln!(f, "{kind}");
            }
            if deny.iter().any(|d| kind.contains(d)) {
                let _ = writeln!(out, "SKIP {} {kind}", st.name);
                continue;
            }
            if dirty || since_fresh > 12 {
                drop(dir);
                (dir, h, app, reset) = audit_fresh(cx, st, size);
                dirty = false;
                since_fresh = 0;
            }
            audit_apply(cx, h, &app, st, &reset);
            let mut ok = true;
            for p in &path {
                let Some(pid) = find(cx, h, p) else {
                    ok = false;
                    break;
                };
                click(cx, h, pid);
            }
            let Some(id) = find(cx, h, &kind).filter(|_| ok) else {
                let _ = writeln!(out, "LOST {} {kind} after {path:?}", st.name);
                continue;
            };
            since_fresh += 1;
            let before = audit_sig(cx, h, &app);
            let data = audit_data(cx, &app);
            let before_ids: BTreeSet<String> =
                audit_elements(cx, h).into_iter().map(|e| e.1).collect();
            let _ = std::fs::write(
                &progress,
                format!("STATE {n} {} CLICK {kind} after {path:?}\n", st.name),
            );
            let alive = click(cx, h, id);
            let main = alive && app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_)));
            if !main {
                let _ = writeln!(out, "LEFT {} {kind} after {path:?}", st.name);
                dirty = true;
                continue;
            }
            let after = audit_sig(cx, h, &app);
            if kind == "new-item" && std::env::var("AUDIT_DEBUG").is_ok() {
                let _ = std::fs::write("/tmp/sig_before.txt", &before);
                let _ = std::fs::write("/tmp/sig_after.txt", &after);
            }
            let data2 = audit_data(cx, &app);
            if after == before && data2 == data {
                let _ = writeln!(
                    out,
                    "DEAD {} {kind} after {path:?} [{}]",
                    st.name,
                    before.chars().take(70).collect::<String>()
                );
            } else if std::env::var("AUDIT_DEBUG").is_ok() {
                let at = before
                    .bytes()
                    .zip(after.bytes())
                    .position(|(a, b)| a != b)
                    .unwrap_or(0);
                let cut = |s: &str| {
                    s.chars()
                        .skip(at.saturating_sub(30))
                        .take(90)
                        .collect::<String>()
                };
                let _ = writeln!(out, "DIFF {kind}: {} / {}", cut(&before), cut(&after));
            }
            if path.len() < 2 {
                for (_, nname, _) in audit_elements(cx, h) {
                    let k = audit_norm(&nname);
                    if !before_ids.contains(&nname) && seen.insert(k.clone()) {
                        let mut p = path.clone();
                        p.push(kind.clone());
                        queue.push_back((p, k));
                    }
                }
            }
            if data2 != data {
                let changed: Vec<&str> = data
                    .iter()
                    .zip(&data2)
                    .filter(|(a, b)| a.1 != b.1)
                    .map(|(a, _)| a.0)
                    .collect();
                let _ = cx.update_window(h.into(), |_, _, cx| {
                    app.update(cx, |a, cx| a.undo_here(cx));
                });
                cx.run_until_parked();
                let data3 = audit_data(cx, &app);
                let left: Vec<&str> = data
                    .iter()
                    .zip(&data3)
                    .filter(|(a, b)| a.1 != b.1)
                    .map(|(a, _)| a.0)
                    .collect();
                if left.is_empty() {
                    let _ = writeln!(out, "UNDONE {} {kind} {changed:?}", st.name);
                } else {
                    let _ = writeln!(
                        out,
                        "NOUNDO {} {kind} after {path:?} changed={changed:?} left={left:?}",
                        st.name
                    );
                    dirty = true;
                }
            }
        }
        drop(dir);
    }
    let _ = writeln!(out, "END");
}

/// Audit probes (09/12/2026): what Back, and Ctrl+Z, do after actions the audit suspected.
/// Writes one line per probe to AUDIT_OUT; asserts nothing.
#[gpui_kit::test]
#[ignore = "audit tool: writes a report, asserts nothing"]
fn audit_probes(cx: &mut TestAppContext) {
    let out = probe_run(cx);
    let out_path = std::env::var("AUDIT_OUT").unwrap_or_else(|_| "/tmp/probes.txt".into());
    std::fs::write(out_path, out).unwrap();
}

/// The audit of 09/12's probes hold once fixed (10/12/2026): Back brings filters and the viewer
/// back, Ctrl+Z stays in its tab and undoes columns and new pages, the member menu offers one
/// Admin, Health masks its passwords once left.
#[gpui_kit::test]
fn audit_probes_hold(cx: &mut TestAppContext) {
    let out = probe_run(cx);
    let has = |needle: &str| assert!(out.contains(needle), "{needle}\n{out}");
    has("Favorites chosen (true), Back -> tab Contacts, filter back to All: true");
    has("NAV health-filter: Back -> tab Health, issue shown Any");
    has("Back -> viewer still open false, tab Library, same page true");
    // D-260: one column more (Trades).
    has("-> 27 (deleted) -> 28 after Ctrl+Z");
    has("UNDO across-tabs: contacts 9 -> 10 (new contact) ; Ctrl+Z in the Vault -> contacts 10");
    assert!(!out.contains("\"cx-role-admin\""), "{out}");
    has("still shown false");
    has(
        "UNDO library lib-row-new: live pages / nodes (66, 66) -> (67, 67) -> after Ctrl+Z (66, 67)",
    );
    has("UNDO library lib-new: live pages / nodes (66, 67) -> (67, 68) -> after Ctrl+Z (66, 68)");
}

fn probe_run(cx: &mut TestAppContext) -> String {
    use cleis_app::screens::contacts::ContactFilter;
    use gpui_kit::NavigationDirection;
    use std::fmt::Write;
    let mut out = String::new();
    let st = AuditState::default();
    let (_dir, h, app, _reset) = audit_fresh(cx, &st, (1440., 900.));
    let frame = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        let _ = cx.update_window(h.into(), |_, w, cx| w.render_frame(cx));
        cx.run_until_parked();
    };
    let back = |cx: &mut TestAppContext| {
        let _ = cx.update_window(h.into(), |_, _, cx| {
            app.update(cx, |a, cx| {
                a.navigate(NavigationDirection::Back, cx);
            });
        });
        cx.run_until_parked();
        let _ = cx.update_window(h.into(), |_, w, cx| w.render_frame(cx));
        cx.run_until_parked();
    };
    let tab = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.tab,
            _ => panic!(),
        })
    };
    frame(cx);

    // 1. Contacts: a sidebar filter, then Back.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    frame(cx);
    act(cx, h, |w, cx| w.click("cf-fav", cx));
    frame(cx);
    let before = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.contacts_ui.filter.clone(),
        _ => panic!(),
    });
    back(cx);
    let after = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.contacts_ui.filter.clone(),
        _ => panic!(),
    });
    let _ = writeln!(
        out,
        "NAV contacts-filter: Favorites chosen ({}), Back -> tab {:?}, filter back to All: {}",
        before == ContactFilter::Favorites,
        tab(cx),
        after == ContactFilter::All,
    );

    // 2. Health: a kind of issue, then Back.
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    frame(cx);
    act(cx, h, |w, cx| w.click("st-weak", cx));
    frame(cx);
    back(cx);
    let only_any = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => format!("{:?}", s.health.only),
        _ => panic!(),
    });
    let _ = writeln!(
        out,
        "NAV health-filter: Back -> tab {:?}, issue shown {only_any}",
        tab(cx)
    );

    // 3. Library: a file's viewer, then Back.
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    frame(cx);
    let (page, file) = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => (
            s.library.open,
            s.library
                .nodes
                .iter()
                .find(|(_, n)| {
                    n.meta.kind == cleis_core::library::NodeKind::File && n.meta.trashed.is_none()
                })
                .map(|(id, _)| *id),
        ),
        _ => panic!(),
    });
    if let Some(f) = file {
        let _ = cx.update_window(h.into(), |_, _, cx| {
            app.update(cx, |a, cx| a.open_file(f, cx))
        });
        frame(cx);
        let open = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.library.files.viewer.is_some(),
            _ => panic!(),
        });
        back(cx);
        let (still, now_tab, now_page) = app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (s.library.files.viewer.is_some(), s.tab, s.library.open),
            _ => panic!(),
        });
        let _ = writeln!(
            out,
            "NAV library-viewer: opened {open}, Back -> viewer still open {still}, tab {now_tab:?}, same page {}",
            now_page == page
        );
    }

    // 4. Vault: a custom column deleted, then Ctrl+Z.
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    frame(cx);
    let cols = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.columns.len(),
            _ => panic!(),
        })
    };
    let n0 = cols(cx);
    let _ = cx.update_window(h.into(), |_, _, cx| {
        app.update(cx, |a, cx| {
            if let Some(s) = a.session() {
                let _ = cleis_core::column::add_custom(
                    &mut s.columns,
                    cleis_core::column::Table::Vault,
                    "Audit",
                    cleis_core::column::ColumnKind::Text,
                    cleis_core::column::ColumnScope::AllSpaces,
                );
            }
            a.save_columns(cx);
        })
    });
    frame(cx);
    let n1 = cols(cx);
    let id = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s
            .columns
            .iter()
            .find(|c| c.name == "Audit")
            .map(|c| c.id.clone()),
        _ => panic!(),
    });
    if let Some(id) = id {
        let _ = cx.update_window(h.into(), |_, _, cx| {
            app.update(cx, |a, cx| {
                a.delete_column(cleis_core::column::Table::Vault, &id, cx)
            })
        });
        frame(cx);
        let n2 = cols(cx);
        let _ = cx.update_window(h.into(), |_, _, cx| app.update(cx, |a, cx| a.undo_here(cx)));
        frame(cx);
        let _ = writeln!(
            out,
            "UNDO column-delete: columns {n0} -> {n1} (added) -> {n2} (deleted) -> {} after Ctrl+Z",
            cols(cx)
        );
    }

    // 5. Contacts: a change made there, then Ctrl+Z pressed in the Vault.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    frame(cx);
    let contacts = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.contacts.len(),
            _ => panic!(),
        })
    };
    let c0 = contacts(cx);
    act(cx, h, |w, cx| w.click("new-contact", cx));
    frame(cx);
    let c1 = contacts(cx);
    for _ in 0..2 {
        act(cx, h, |w, cx| w.press("escape", cx));
    }
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    frame(cx);
    let _ = cx.update_window(h.into(), |_, _, cx| app.update(cx, |a, cx| a.undo_here(cx)));
    frame(cx);
    let toast = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.toast.clone(),
        _ => panic!(),
    });
    let _ = writeln!(
        out,
        "UNDO across-tabs: contacts {c0} -> {c1} (new contact) ; Ctrl+Z in the Vault -> contacts {}, toast {toast:?}, tab {:?}",
        contacts(cx),
        tab(cx)
    );

    // 6. The member menu's roles.
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    frame(cx);
    act(cx, h, |w, cx| w.click("set-Members", cx));
    frame(cx);
    let member = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s
            .org
            .as_ref()
            .and_then(|o| o.state.as_ref())
            .and_then(|st| {
                st.members
                    .iter()
                    .find(|m| m.name.starts_with("Hugo"))
                    .map(|m| m.id)
            }),
        _ => panic!(),
    });
    if let Some(m) = member {
        let a2 = app.clone();
        let _ = cx.update_window(h.into(), move |_, window, cx| {
            a2.update(cx, |a, cx| {
                a.open_ctx(
                    cleis_app::screens::ctx::CtxTarget::Member(m),
                    gpui_kit::point(px(400.), px(300.)),
                    window,
                    cx,
                )
            });
        });
        frame(cx);
        if window_has(cx, h, "cx-role") {
            act(cx, h, |w, cx| w.click("cx-role", cx));
            frame(cx);
        }
        let roles: Vec<String> = audit_elements(cx, h)
            .into_iter()
            .map(|e| e.1)
            .filter(|n| n.starts_with("cx-role-"))
            .collect();
        let _ = writeln!(out, "ROLES member menu offers: {roles:?}");
    }
    // 7. Health: every password shown, the tab left by Back, then Health again.
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    frame(cx);
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    frame(cx);
    act(cx, h, |w, cx| w.click("health-eye-all", cx));
    frame(cx);
    let shown = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.health.reveal_all,
        _ => panic!(),
    });
    back(cx);
    let (t2, still) = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => (s.tab, s.health.reveal_all),
        _ => panic!(),
    });
    let _ = writeln!(
        out,
        "HEALTH reveal: shown {shown}; after Back (tab {t2:?}) still shown {still}"
    );
    // 8. Library: pages made, then Ctrl+Z (a page undone may stay as a trashed node).
    let _ = cx.update_window(h.into(), |_, window, cx| {
        app.update(cx, |a, cx| {
            a.open_tab(Tab::Library, None, cx);
            cleis_app::demo::library_shot(a, "projects", window, cx);
        })
    });
    frame(cx);
    let live = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (
                s.library
                    .nodes
                    .values()
                    .filter(|n| n.meta.trashed.is_none())
                    .count(),
                s.library.nodes.len(),
            ),
            _ => panic!(),
        })
    };
    for id in ["lib-row-new", "lib-new"] {
        let l0 = live(cx);
        if !window_has(cx, h, id) {
            let _ = writeln!(out, "UNDO library {id}: not shown");
            continue;
        }
        act(cx, h, move |w, cx| w.click(id, cx));
        frame(cx);
        if id == "lib-new" && window_has(cx, h, "lib-new-go") {
            act(cx, h, |w, cx| w.click("lib-new-go", cx));
            frame(cx);
        }
        let l1 = live(cx);
        for _ in 0..2 {
            act(cx, h, |w, cx| w.press("escape", cx));
        }
        let _ = cx.update_window(h.into(), |_, _, cx| app.update(cx, |a, cx| a.undo_here(cx)));
        frame(cx);
        let l2 = live(cx);
        let _ = writeln!(
            out,
            "UNDO library {id}: live pages / nodes {l0:?} -> {l1:?} -> after Ctrl+Z {l2:?}"
        );
    }
    let _ = writeln!(out, "END");
    out
}

/// Audit of 09/12 (bug 5): a folder deleted with its items, a folder made, a contact type
/// deleted with the contacts that had it: each comes back with one Ctrl+Z, in its own tab.
#[gpui_kit::test]
fn folders_and_types_undone(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let read = |cx: &mut TestAppContext, f: &dyn Fn(&cleis_app::app::Session) -> usize| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => f(s),
            _ => panic!(),
        })
    };
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    // A personal folder with two items, deleted: its items go to the personal vault.
    let (folder, items) = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let id = s
            .vault
            .create_space(
                "Audit folder",
                cleis_store::SpaceKind::Personal,
                cleis_store::EncryptionMode::EndToEnd,
                false,
            )
            .unwrap();
        let mut ids = vec![];
        for n in ["One", "Two"] {
            let e = cleis_core::Entry::new(id, n);
            s.vault.put_entry(&e).unwrap();
            ids.push(e.id);
        }
        let _ = cleis_app::sync::reload(s);
        (id, ids)
    });
    let in_folder = move |s: &cleis_app::app::Session| {
        let sp = s
            .spaces
            .iter()
            .find(|x| x.name == "Audit folder")
            .map(|x| x.id);
        s.entries
            .iter()
            .filter(|e| Some(e.space) == sp && items.contains(&e.id))
            .count()
    };
    assert_eq!(read(cx, &in_folder), 2);
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.folder = Some(cleis_app::app::FolderDialog::Delete(folder));
        }
        a.folder_confirm(cx);
    });
    assert_eq!(
        read(cx, &|s| usize::from(
            s.spaces.iter().any(|x| x.name == "Audit folder")
        )),
        0
    );
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    assert_eq!(read(cx, &in_folder), 2, "the folder is back with its items");
    // Redo deletes it again; undo once more brings it back.
    app.update(cx, |a, cx| assert!(a.records_undo(true, cx)));
    assert_eq!(
        read(cx, &|s| usize::from(
            s.spaces.iter().any(|x| x.name == "Audit folder")
        )),
        0
    );
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    assert_eq!(read(cx, &in_folder), 2);

    // Contacts: a field given to one contact (14/12/2026: chosen per person); Ctrl+Z in the
    // Vault does not touch it, one Ctrl+Z in Contacts takes it back.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let (cid, col) = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let col = cleis_core::column::contact_field_named(
            &mut s.columns,
            "Audit field",
            cleis_core::column::ColumnKind::Text,
        )
        .unwrap();
        let cid = s.contacts[0].id;
        a.save_columns(cx);
        let c2 = col.clone();
        a.update_contact(
            cid,
            move |c| {
                c.fields
                    .insert(c2, cleis_core::column::Value::Text("audit".into()));
                None
            },
            cx,
        );
        (cid, col)
    });
    let filled = move |s: &cleis_app::app::Session| {
        usize::from(
            s.contacts
                .iter()
                .any(|c| c.id == cid && c.fields.contains_key(&col)),
        )
    };
    assert_eq!(read(cx, &filled), 1);
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    app.update(cx, |a, cx| {
        a.records_undo(false, cx);
    });
    assert_eq!(read(cx, &filled), 1);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    assert_eq!(
        read(cx, &filled),
        0,
        "the field's value taken back by one Ctrl+Z"
    );
}

/// Mockup 71e (D-239): a .ics file imported into a calendar: one unticked, the rest made;
/// a second reading leaves them out; one Ctrl+Z takes the whole import back.
#[gpui_kit::test]
fn ics_file_imported_into_a_calendar(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let count = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.agenda.events.len(),
            _ => panic!(),
        })
    };
    let before = count(cx);
    app.update(cx, |a, cx| {
        a.ics_text("Holidays.ics", cleis_app::demo::ICS_SAMPLE, cx)
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "ics-import"));
    // Bastille Day (the fifth, sorted by day) left out by hand.
    act(cx, h, |w, cx| w.click("ics-ev-4", cx));
    act(cx, h, |w, cx| w.click("ics-go", cx));
    assert!(!window_has(cx, h, "ics-import"));
    assert_eq!(count(cx), before + 5);
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert!(!s.agenda.events.iter().any(|e| e.title == "Bastille Day"));
            let retreat = s
                .agenda
                .events
                .iter()
                .find(|e| e.title.starts_with("Studio retreat"))
                .unwrap();
            assert!(retreat.start.is_some());
            assert!(
                retreat.notes.contains("room 2"),
                "the place kept in the notes"
            );
        }
        _ => panic!(),
    });
    // Read again: the five made are already here, only Bastille Day is offered.
    app.update(cx, |a, cx| {
        a.ics_text("Holidays.ics", cleis_app::demo::ICS_SAMPLE, cx)
    });
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => assert_eq!(s.agenda.import.as_ref().unwrap().count(), 1),
        _ => panic!(),
    });
    act(cx, h, |w, cx| w.click("ics-cancel", cx));
    // One Ctrl+Z: the five gone.
    app.update(cx, |a, cx| assert!(a.agenda_undo(false, cx)));
    assert_eq!(count(cx), before);
}

/// Mockup 71f (D-239): Ctrl+K searches every tab; Enter opens the result in its tab; Tab
/// moves the filter; the search and its icon turned off in Settings.
#[gpui_kit::test]
fn search_everywhere_opens_in_place(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    assert!(window_has(cx, h, "search-all"), "the icon in the top bar");
    act(cx, h, |w, cx| w.press("ctrl-k", cx));
    assert!(window_has(cx, h, "search-all-box"));
    act(cx, h, |w, cx| w.input("client", cx));
    let hits = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => {
                let sa = s.search_all.as_ref().unwrap();
                cleis_app::screens::search_all::hits(s, &sa.query, sa.filter)
                    .into_iter()
                    .map(|h| (format!("{:?}", h.kind), h.title))
                    .collect::<Vec<_>>()
            }
            _ => panic!(),
        })
    };
    let all = hits(cx);
    assert!(all.iter().any(|(k, _)| k == "Calendar"), "{all:?}");
    assert!(all.iter().any(|(k, _)| k == "Library"), "{all:?}");
    // Tab: the next tab's filter alone.
    act(cx, h, |w, cx| w.press("tab", cx));
    let first = hits(cx);
    assert!(first.iter().all(|(k, _)| *k == first[0].0), "{first:?}");
    // The Calendar's: Enter opens the first event on its day.
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(sa) = s.search_all.as_mut()
        {
            sa.filter = Some(cleis_app::screens::search_all::Kind::Calendar);
            sa.at = 0;
        }
        cx.notify();
    });
    let title = hits(cx)[0].1.clone();
    act(cx, h, |w, cx| w.press("enter", cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert!(s.search_all.is_none());
            assert_eq!(s.tab, cleis_app::app::Tab::Calendar);
            assert!(s.agenda.detail.is_some(), "its card open");
            assert!(s.agenda.events.iter().any(|e| e.title == title));
        }
        _ => panic!(),
    });
    // Escape closes; the icon opens again.
    act(cx, h, |w, cx| w.click("search-all", cx));
    assert!(window_has(cx, h, "search-all-box"));
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(!window_has(cx, h, "search-all-box"));
    // Settings › General: the icon off and on, then the search off (Ctrl+K does nothing).
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("pref-search-icon", cx));
    assert!(!window_has(cx, h, "search-all"));
    act(cx, h, |w, cx| w.click("pref-search-icon", cx));
    assert!(window_has(cx, h, "search-all"));
    act(cx, h, |w, cx| w.click("pref-search-all", cx));
    assert!(!window_has(cx, h, "search-all"));
    act(cx, h, |w, cx| w.press("ctrl-k", cx));
    assert!(!window_has(cx, h, "search-all-box"));
}

/// 22/12/2026 (audit): a contact linked to an item from the Vault changes the contact; Ctrl+Z
/// in the Vault takes that back, not an older change of an item.
#[gpui_kit::test]
fn contact_linked_from_the_vault_undone(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    let (item, contact, name) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let e = &s.entries[0];
        let c = s
            .contacts
            .iter()
            .find(|c| !c.linked_entries.contains(&e.id))
            .unwrap();
        (e.id, c.id, e.name.clone())
    });
    let linked = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            assert_eq!(s.entries.iter().find(|e| e.id == item).unwrap().name, name);
            let c = s.contacts.iter().find(|c| c.id == contact).unwrap();
            c.linked_entries.contains(&item)
        })
    };
    app.update(cx, |a, cx| {
        a.update_contact(
            contact,
            |c| {
                c.linked_entries.push(item);
                None
            },
            cx,
        )
    });
    assert!(linked(cx));
    app.update(cx, |a, cx| a.undo_here(cx));
    assert!(!linked(cx));
}

/// Audit of 09/12: the Ctrl+Z cases the crawl could not settle, each taken back by one undo:
/// rows ticked (Duplicate, Move to trash), a page duplicated, an item and a contact trashed by
/// the right-click, a calendar card deleted and moved, a calendar unsubscribed, a suggested
/// field added to a contact type.
#[gpui_kit::test]
fn undo_cases_confirmed(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let live = |cx: &mut TestAppContext, ids: &[cleis_core::PageId]| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            ids.iter()
                .filter(|id| {
                    s.library
                        .nodes
                        .get(id)
                        .is_some_and(|n| n.meta.trashed.is_none())
                })
                .count()
        })
    };
    // Library: two rows of Projects ticked.
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let (table, rows) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (id, _) = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Projects")
            .unwrap();
        let rows = cleis_app::screens::library::rows_of(&s.library, *id);
        (*id, rows[..2].to_vec())
    });
    let tick = |cx: &mut TestAppContext| {
        app.update(cx, |a, _| {
            let Phase::Main(s) = &mut a.phase else {
                panic!()
            };
            s.library.table.ticked = Some((table, rows.iter().copied().collect(), None));
        })
    };
    let count_rows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            cleis_app::screens::library::rows_of(&s.library, table)
                .into_iter()
                .filter(|r| {
                    s.library
                        .nodes
                        .get(r)
                        .is_some_and(|n| n.meta.trashed.is_none())
                })
                .count()
        })
    };
    let n_rows = count_rows(cx);
    tick(cx);
    app.update(cx, |a, cx| a.duplicate_ticked(table, cx));
    assert_eq!(count_rows(cx), n_rows + 2);
    app.update(cx, |a, cx| assert!(a.lib_undo(false, cx)));
    assert_eq!(count_rows(cx), n_rows, "one Ctrl+Z removes both copies");
    tick(cx);
    app.update(cx, |a, cx| a.trash_ticked(table, cx));
    assert_eq!(live(cx, &rows), 0);
    app.update(cx, |a, cx| assert!(a.lib_undo(false, cx)));
    assert_eq!(live(cx, &rows), 2, "one Ctrl+Z puts both back");
    // A page duplicated: Ctrl+Z takes the copy away.
    let pages = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .values()
                .filter(|n| n.meta.trashed.is_none() && n.meta.title == "Projects (copy)")
                .count()
        })
    };
    act(cx, h, |w, cx| {
        let _ = (w, cx);
    });
    cx.update_window(h.into(), |_, w, cx| {
        app.update(cx, |a, cx| a.duplicate_page(table, w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(pages(cx), 1);
    app.update(cx, |a, cx| assert!(a.lib_undo(false, cx)));
    assert_eq!(pages(cx), 0);
    // An item trashed by the right-click: back.
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    let item = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.entries[0].id
    });
    app.update(cx, |a, cx| a.trash_entry(item, cx));
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.entries.iter().any(|e| e.id == item));
    });
    // A contact trashed by the right-click: back.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let who = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts[0].id
    });
    app.update(cx, |a, cx| a.ask_delete_contact(who, cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(!s.contacts.iter().any(|c| c.id == who));
    });
    app.update(cx, |a, cx| assert!(a.records_undo(false, cx)));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.contacts.iter().any(|c| c.id == who));
    });
    // Calendar: a card deleted, then one moved to the organization's Team Planning.
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let mine = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.outside.is_none() && s.org_of(e.space).is_none())
            .unwrap()
            .clone()
    });
    app.update(cx, |a, cx| a.delete_work(Some(mine.id), None, cx));
    let has = |cx: &mut TestAppContext, title: String| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda.events.iter().filter(|e| e.title == title).count()
        })
    };
    assert_eq!(has(cx, mine.title.clone()), 0);
    app.update(cx, |a, cx| assert!(a.agenda_undo(false, cx)));
    assert_eq!(has(cx, mine.title.clone()), 1);
    let org = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        if s.org.is_none() {
            cleis_app::demo::org(s);
        }
        s.org.as_ref().unwrap().m.key()
    });
    app.update(cx, |a, cx| {
        a.move_work_to(
            Some(mine.id),
            None,
            cleis_app::screens::agenda::MoveTarget::Org(org),
            cx,
        )
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            !s.agenda.events.iter().any(|e| e.id == mine.id),
            "moved: a new id"
        );
    });
    app.update(cx, |a, cx| assert!(a.agenda_undo(false, cx)));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.events.iter().any(|e| e.id == mine.id));
        assert_eq!(
            s.agenda
                .events
                .iter()
                .filter(|e| e.title == mine.title)
                .count(),
            1
        );
    });
    // A subscription removed: back with its events.
    let (key, n_events) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| !c.is_account())
            .unwrap();
        let n = s
            .agenda
            .events
            .iter()
            .filter(|e| e.outside.as_ref().is_some_and(|r| r.calendar == c.key))
            .count();
        (c.key.clone(), n)
    });
    assert!(n_events > 0);
    app.update(cx, |a, cx| a.remove_outside(&key, cx));
    app.update(cx, |a, cx| assert!(a.agenda_undo(false, cx)));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.calendar.outside.iter().any(|c| c.key == key));
        let n = s
            .agenda
            .events
            .iter()
            .filter(|e| e.outside.as_ref().is_some_and(|r| r.calendar == key))
            .count();
        assert_eq!(n, n_events);
    });
}

/// 16/12/2026 (user's request): a click beside a new event saves it; Tab goes from Planning
/// to Team and back; Today sits between the arrows.
#[gpui_kit::test]
fn click_beside_the_form_saves_and_tab_switches_views(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    act(cx, h, |w, cx| w.click("new-work-arrow", cx));
    act(cx, h, |w, cx| w.click("new-event", cx));
    assert!(window_has(cx, h, "work-form"));
    act(cx, h, |w, cx| {
        w.click("form-title", cx);
        w.input("Saved by a click beside", cx);
    });
    act(cx, h, |w, cx| {
        w.click_with_options(
            "work-form-scrim",
            gpui_kit::test::ClickOptions::new().with_offset(gpui_kit::point(px(8.), px(300.))),
            cx,
        )
    });
    assert!(!window_has(cx, h, "work-form"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            s.agenda
                .events
                .iter()
                .any(|e| e.title == "Saved by a click beside")
        );
    });
    let view = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.prefs.calendar.view.clone()
        })
    };
    let before = view(cx);
    act(cx, h, |w, cx| w.click("cal-today", cx));
    let _ = cx.update_window(h.into(), |_, window, cx| {
        let f = match &app.read(cx).phase {
            Phase::Main(s) => Some(s.main_focus.clone()),
            _ => None,
        };
        if let Some(f) = f {
            window.focus(&f, cx);
        }
    });
    act(cx, h, |w, cx| w.press("tab", cx));
    assert_ne!(view(cx), before);
    act(cx, h, |w, cx| w.press("tab", cx));
    assert_eq!(view(cx), before);
    // The wheel over the tabs: the next one, then back.
    let tab = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.tab,
            _ => panic!(),
        })
    };
    act(cx, h, |w, cx| {
        w.scroll(
            "tab-Calendar",
            gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., 1.)),
            cx,
        )
    });
    assert_ne!(tab(cx), Tab::Calendar, "the one before");
    act(cx, h, |w, cx| {
        w.scroll(
            "tab-Calendar",
            gpui_kit::ScrollDelta::Lines(gpui_kit::point(0., -1.)),
            cx,
        )
    });
    assert_eq!(tab(cx), Tab::Calendar);
    // Mockup 84e: a right-click on the tabs shows or hides them; the one shown stays.
    let health = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.prefs.tabs.health,
            _ => panic!(),
        })
    };
    let before = health(cx);
    act(cx, h, |w, cx| w.right_click("tab-Calendar", cx));
    assert!(window_has(cx, h, "cx-tab-health"));
    act(cx, h, |w, cx| w.click("cx-tab-health", cx));
    assert_ne!(health(cx), before);
    assert!(window_has(cx, h, "cx-tab-health"), "the menu stays open");
    // The tab shown is greyed, not a button.
    assert!(!window_has(cx, h, "cx-tab-calendar"));
}

/// Audit crawl of 10/12: a task ticked done in its card is taken back by Ctrl+Z.
#[gpui_kit::test]
fn task_done_in_its_card_undone(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let id = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let k = s.agenda.tasks.iter().find(|k| k.done.is_none()).unwrap().id;
        // The task open in the panel of My Tasks (as the crawl reached it).
        s.agenda.task = Some(k);
        cx.notify();
        k
    });
    cx.run_until_parked();
    let done = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda
                .tasks
                .iter()
                .find(|k| k.id == id)
                .unwrap()
                .done
                .is_some()
        })
    };
    act(cx, h, |w, cx| w.click("detail-done", cx));
    assert!(done(cx));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert!(!done(cx), "Ctrl+Z after the click in the card");
}

/// Audit crawl of 10/12: a task of the organization's calendar deleted from its form comes
/// back with Ctrl+Z (and with the toast's Undo).
#[gpui_kit::test]
fn team_task_deleted_undone(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let ids = app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        let org: Vec<_> = s
            .agenda
            .tasks
            .iter()
            .filter(|k| s.org_of(k.space).is_some())
            .map(|k| k.id)
            .collect();
        let all: Vec<_> = s.agenda.tasks.iter().map(|k| k.id).collect();
        if org.is_empty() { all } else { org }
    });
    let id = ids[0];
    let here = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.agenda.tasks.iter().any(|k| k.id == id)
        })
    };
    app.update(cx, |a, cx| a.delete_work(None, Some(id), cx));
    assert!(!here(cx));
    act(cx, h, |w, cx| w.click("toast-undo", cx));
    assert!(here(cx), "the toast's Undo");
    app.update(cx, |a, cx| a.delete_work(None, Some(id), cx));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert!(here(cx), "Ctrl+Z");
}

/// 10/12/2026 (user's request): with End date on and a day already chosen, a later day picked is
/// the task's end, not its new start; an earlier one becomes the start.
#[gpui_kit::test]
fn task_end_date_picked_after_its_start(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let day = cleis_app::screens::agenda::today();
    cx.update_window(h.into(), |_, w, cx| {
        app.update(cx, |a, cx| {
            a.open_new_on(cleis_app::screens::agenda::FormKind::Task, Some(day), w, cx)
        })
    })
    .unwrap();
    let span = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let f = s.agenda.form.as_ref().unwrap();
            (f.day, f.until)
        })
    };
    app.update(cx, |a, cx| a.form_end_toggle(cx));
    assert_eq!(span(cx), (Some(day), Some(day)));
    app.update(cx, |a, cx| {
        a.form_date(Some(day + 3), cx);
    });
    assert_eq!(
        span(cx),
        (Some(day), Some(day + 3)),
        "the later day is the end"
    );
    // End date again: an earlier day is the new start, the next later one its end.
    app.update(cx, |a, cx| {
        a.form_end_toggle(cx);
        a.form_end_toggle(cx);
        a.form_date(Some(day - 2), cx);
        a.form_date(Some(day + 1), cx);
    });
    assert_eq!(span(cx), (Some(day - 2), Some(day + 1)));
}

/// The open Library page scrolled by `dy` (negative: down; the test window is small).
fn page_scroll(cx: &mut TestAppContext, h: WindowHandle<Root>, dy: f32) {
    act(cx, h, |w, cx| {
        w.scroll(
            "lib-page-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(dy))),
            cx,
        )
    });
}

/// Mockup 72a (10/12/2026): subtasks typed in the task form, Enter adding the next one; the one
/// left in the box is kept too; ticked and removed before saving.
#[gpui_kit::test]
fn task_form_subtasks(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let day = cleis_app::screens::agenda::today();
    cx.update_window(h.into(), |_, w, cx| {
        app.update(cx, |a, cx| {
            a.open_new_on(cleis_app::screens::agenda::FormKind::Task, Some(day), w, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.input("Homepage review", cx));
    act(cx, h, |w, cx| w.click("form-sub-input", cx));
    for t in ["Sitemap", "Hero", "Footer"] {
        act(cx, h, |w, cx| {
            w.input(t, cx);
            w.press("enter", cx);
        });
    }
    act(cx, h, |w, cx| w.click("form-sub-tick-1", cx));
    // 16/12/2026: its text clicked, retyped in place (a typo), Enter keeps it.
    act(cx, h, |w, cx| w.click("form-sub-0", cx));
    assert!(window_has(cx, h, "form-sub-edit"));
    act(cx, h, |w, cx| {
        w.press("end", cx);
        w.input("s", cx);
        w.press("enter", cx);
    });
    assert!(!window_has(cx, h, "form-sub-edit"));
    act(cx, h, |w, cx| w.click("form-sub-del-2", cx));
    act(cx, h, |w, cx| w.click("form-sub-input", cx));
    act(cx, h, |w, cx| w.input("Grid", cx));
    act(cx, h, |w, cx| w.click("form-save", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.agenda.form.is_none(), "saved");
        let k = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.title == "Homepage review")
            .expect("made");
        let subs: Vec<(&str, bool)> = k
            .subtasks
            .iter()
            .map(|x| (x.title.as_str(), x.done))
            .collect();
        assert_eq!(subs, [("Sitemaps", false), ("Hero", true), ("Grid", false)]);
    });
}

/// Mockup 72b (10/12/2026): a project's tasks laid out like My Tasks, subtasks unfolded and
/// added in place, the filters; a page that shows the project table lists the tasks of all its
/// projects.
#[gpui_kit::test]
fn project_tasks_like_my_tasks(cx: &mut TestAppContext) {
    use cleis_app::screens::lib_tasks;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let (site, table, notes, task, undated) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let find = |t: &str| {
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == t && n.meta.trashed.is_none())
                .map(|(id, _)| *id)
                .unwrap()
        };
        let site = find("Site redesign");
        let task = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.title.starts_with("Homepage wire"))
            .unwrap();
        assert_eq!(task.page, Some(site));
        let undated = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.page == Some(site) && k.id != task.id && k.done.is_none())
            .unwrap()
            .id;
        (site, find("Projects"), find("Notes"), task.id, undated)
    });
    open_lib_page(cx, h, &app, site);
    assert!(window_has(cx, h, &format!("lib-task-{task}")));
    // Its subtasks unfolded by a click on the task (16/12/2026), one ticked, one added.
    act(cx, h, |w, cx| w.click(format!("lib-task-{task}"), cx));
    assert!(!window_has(cx, h, "work-form"), "no form");
    // 11/12/2026: by the day of the week, the subtasks may unfold at the window's foot.
    page_scroll(cx, h, -600.);
    act(cx, h, |w, cx| w.click(format!("lib-sub-{task}-2"), cx));
    act(cx, h, |w, cx| w.click(format!("lib-sub-add-{task}"), cx));
    act(cx, h, |w, cx| {
        w.input("Testimonials", cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let k = s.agenda.tasks.iter().find(|k| k.id == task).unwrap();
        assert!(k.subtasks[2].done, "ticked in place");
        assert_eq!(k.subtasks.last().unwrap().title, "Testimonials");
    });
    // 17/12/2026: a second click on the task folds it.
    page_scroll(cx, h, 600.);
    act(cx, h, |w, cx| w.click(format!("lib-task-{task}"), cx));
    assert!(!window_has(cx, h, &format!("lib-sub-add-{task}")), "folded");
    // 22/12/2026 (audit): ticked from the page, taken back by Ctrl+Z there, and made again.
    let done = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let k = s.agenda.tasks.iter().find(|k| k.id == task).unwrap();
            k.done.is_some()
        })
    };
    let was = done(cx);
    act(cx, h, |w, cx| w.click(format!("lib-task-check-{task}"), cx));
    assert_ne!(done(cx), was);
    assert!(app.update(cx, |a, cx| a.lib_undo(false, cx)));
    assert_eq!(done(cx), was);
    assert!(app.update(cx, |a, cx| a.lib_undo(true, cx)));
    assert_ne!(done(cx), was);
    assert!(app.update(cx, |a, cx| a.lib_undo(false, cx)));
    // The right-click's Edit opens the form.
    act(cx, h, |w, cx| w.right_click(format!("lib-task-{task}"), cx));
    act(cx, h, |w, cx| w.click("cx-work-open", cx));
    assert!(window_has(cx, h, "work-form"));
    act(cx, h, |w, cx| w.click("form-cancel", cx));
    // Filters: Done hides it, No date leaves out a task with a day.
    page_scroll(cx, h, 2000.);
    act(cx, h, |w, cx| w.click("lib-tasks-done", cx));
    assert!(!window_has(cx, h, &format!("lib-task-{task}")));
    act(cx, h, |w, cx| w.click("lib-tasks-todo", cx));
    act(cx, h, |w, cx| w.click("lib-tasks-when", cx));
    act(cx, h, |w, cx| w.click("lib-tasks-when-none", cx));
    assert!(!window_has(cx, h, &format!("lib-task-{task}")));
    act(cx, h, |w, cx| w.click("lib-tasks-when", cx));
    act(cx, h, |w, cx| w.click("lib-tasks-when-any", cx));
    assert!(window_has(cx, h, &format!("lib-task-{task}")));
    assert!(window_has(cx, h, &format!("lib-task-{undated}")));
    // A page showing the project table: the tasks of its projects.
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            let mut b =
                cleis_core::library::Block::new(cleis_core::library::BlockKind::TableView, "");
            b.target = Some(cleis_core::library::Target::Page(table).key());
            let k = cleis_core::library::Block::new(cleis_core::library::BlockKind::Tasks, "");
            a.lib_change(
                notes,
                |d| {
                    d.insert(cleis_core::library::Place::End, &b)?;
                    d.insert(cleis_core::library::Place::End, &k).map(|_| ())
                },
                cx,
            );
        })
    })
    .unwrap();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let pages = lib_tasks::task_pages(s, notes);
        assert!(pages.contains(&site), "its projects");
        assert!(!lib_tasks::task_pages(s, site).contains(&notes));
    });
    open_lib_page(cx, h, &app, notes);
    assert!(
        window_has(cx, h, &format!("lib-task-{task}")),
        "on the page of the table"
    );
}

/// 10/12/2026: a code block's copy button puts its text on the clipboard.
#[gpui_kit::test]
fn code_block_copied(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let notes = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let code = cleis_core::library::Block::new(
        cleis_core::library::BlockKind::Code,
        "cargo run -p cleis-app -- --demo",
    );
    let bid = code.id.clone();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                notes,
                |d| d.insert(cleis_core::library::Place::End, &code).map(|_| ()),
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, notes);
    page_scroll(cx, h, -4000.);
    act(cx, h, |w, cx| w.click(format!("code-copy-{bid}"), cx));
    let clip = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(clip.as_deref(), Some("cargo run -p cleis-app -- --demo"));
    // 13/12/2026 (user's report): Enter in code writes a new line of the code (it left the
    // block); Backspace at its start keeps the block while it holds text.
    let app2 = app.clone();
    let b2 = bid.clone();
    cx.update_window(h.into(), move |_, window, cx| {
        app2.update(cx, |a, cx| a.edit_block(notes, &b2, Some(0), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    act(cx, h, |w, cx| w.press("end", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    act(cx, h, |w, cx| w.input("cargo test", cx));
    let block = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let n = &s.library.nodes[&notes];
            (
                n.doc.block(&bid).map(|b| (b.kind, b.text.clone())),
                n.blocks.len(),
            )
        })
    };
    let (now, count) = block(cx);
    assert_eq!(
        now,
        Some((
            cleis_core::library::BlockKind::Code,
            "cargo run -p cleis-app -- --demo\ncargo test".to_owned()
        ))
    );
    act(cx, h, |w, cx| w.press("ctrl-home", cx));
    act(cx, h, |w, cx| w.press("backspace", cx));
    let (after, count2) = block(cx);
    assert_eq!(
        after.map(|x| x.0),
        Some(cleis_core::library::BlockKind::Code)
    );
    assert_eq!(count, count2, "no block added nor taken away");
}

/// 10/12/2026 (user's request): an element taken out of the page that shows it (a media folder
/// dragged elsewhere in the tree) leaves that page, as deleting it does; one Ctrl+Z brings both
/// back.
#[gpui_kit::test]
fn moved_out_of_its_page_unlinked(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let find = |cx: &mut TestAppContext, t: &str| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == t && n.meta.trashed.is_none())
                .map(|(id, _)| *id)
                .unwrap()
        })
    };
    let (day, rushes) = (find(cx, "Shoot day"), find(cx, "Rushes"));
    let shows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let key = cleis_core::library::Target::Page(rushes).key();
            s.library.nodes[&day]
                .blocks
                .iter()
                .any(|b| b.target.as_deref() == Some(key.as_str()))
        })
    };
    assert!(shows(cx));
    app.update(cx, |a, cx| a.move_page_into(rushes, None, cx));
    assert!(!shows(cx), "no longer shown by the page it left");
    app.update(cx, |a, cx| {
        a.lib_undo(false, cx);
    });
    assert!(shows(cx), "Ctrl+Z: back in its page");
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.library.nodes[&rushes].meta.parent, Some(day));
    });
}

/// 10/12/2026 (user's request): a block flicked fast lands where the line showed, even let go
/// over itself or beside the blocks before a new frame (it snapped back).
#[gpui_kit::test]
fn block_flicked_lands_at_the_line(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    use gpui_kit::{
        InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    };
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let made: Vec<Block> = ["One", "Two", "Three"]
        .iter()
        .map(|t| Block::new(BlockKind::Text, t))
        .collect();
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    // Alone on the page.
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    let order = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page]
                .blocks
                .iter()
                .map(|b| b.text.clone())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(order(cx), ["One", "Two", "Three"]);
    act(cx, h, |w, cx| w.hover(format!("blk-text-{}", ids[2]), cx));
    act(cx, h, |w, cx| {
        let from = w.find(format!("blk-grip-{}", ids[2])).bounds().center();
        let one = w.find(format!("blk-text-{}", ids[0])).bounds();
        let to = gpui_kit::point(one.center().x, one.top() + gpui_kit::px(3.));
        let m = Modifiers::default();
        let mv = |w: &mut gpui_kit::Window, at, cx: &mut gpui_kit::App| {
            w.dispatch_event(
                MouseMoveEvent {
                    position: at,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: m,
                }
                .to_platform_input(),
                cx,
            );
        };
        w.dispatch_event(
            MouseMoveEvent {
                position: from,
                pressed_button: None,
                modifiers: m,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: from,
                modifiers: m,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
        // Up to "One" (its line shows above it), then straight back and let go over itself.
        for k in 1..=4 {
            let f = k as f32 / 4.;
            mv(w, from + (to - from) * f, cx);
            w.render_frame(cx);
        }
        // Where it stands now (the line above "One" pushed it down).
        let own = w.find(format!("blk-text-{}", ids[2])).bounds().center();
        mv(w, own, cx);
        w.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: own,
                modifiers: m,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
    });
    assert_eq!(order(cx), ["Three", "One", "Two"], "where the line showed");
}

/// 10/12/2026 (user's request): a table's column sized by hand changes alone, the others keep
/// the width they showed (stretched to the page or not) and stop stretching; a column dragged by
/// its heading onto another takes its place.
#[gpui_kit::test]
fn table_columns_sized_and_moved_one_by_one(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Shoots")
            .map(|(id, _)| *id)
            .unwrap()
    });
    open_lib_page(cx, h, &app, table);
    let fields = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&table]
                .fields
                .iter()
                .map(|f| (f.id.clone(), f.width))
                .collect::<Vec<_>>()
        })
    };
    let before = fields(cx);
    assert!(before.len() >= 3, "{before:?}");
    let (a, b) = (before[1].0.clone(), before[2].0.clone());
    // The second column's edge dragged 60 px to the right (the heading under the pointer first:
    // its row shows its controls then).
    act(cx, h, |w, cx| w.hover(format!("lib-head-{a}"), cx));
    act(cx, h, |w, cx| {
        let edge = w.find(format!("lib-edge-{a}")).bounds().center();
        let to = gpui_kit::point(edge.x + gpui_kit::px(60.), edge.y);
        w.drag(edge, to, cx)
    });
    let after = fields(cx);
    assert!(
        after.iter().all(|(_, w)| w.is_some()),
        "every column keeps its width: {after:?}"
    );
    let shown = |id: &str, v: &[(String, Option<u16>)]| v.iter().find(|x| x.0 == id).unwrap().1;
    let wa = shown(&a, &after).unwrap();
    let wb = shown(&b, &after).unwrap();
    // Dragged again: only that one changes.
    act(cx, h, |w, cx| {
        let edge = w.find(format!("lib-edge-{a}")).bounds().center();
        let to = gpui_kit::point(edge.x - gpui_kit::px(30.), edge.y);
        w.drag(edge, to, cx)
    });
    let again = fields(cx);
    assert!(shown(&a, &again).unwrap() < wa, "{again:?}");
    assert_eq!(
        shown(&b, &again),
        Some(wb),
        "the next column kept its width"
    );
    // The third column dragged by its heading onto the second: before it.
    act(cx, h, |w, cx| {
        w.drag_to(format!("lib-head-{b}"), format!("lib-head-{a}"), cx)
    });
    let order: Vec<String> = fields(cx).into_iter().map(|x| x.0).collect();
    let (ia, ib) = (
        order.iter().position(|x| *x == a).unwrap(),
        order.iter().position(|x| *x == b).unwrap(),
    );
    assert!(ib < ia, "{order:?}");
}

/// Mockup 73a (10/12/2026): an account calendar shared on its own from its word in the
/// sidebar; its events reach the members as Busy, without their titles.
#[gpui_kit::test]
fn account_calendar_shared_on_its_own(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        s.prefs.calendar.share = cleis_core::work::Share::Members;
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let (key, titles) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.name == "Calendar" && c.org.is_none())
            .expect("an account calendar");
        let titles: Vec<String> = s
            .agenda
            .events
            .iter()
            .filter(|e| e.outside.as_ref().is_some_and(|r| r.calendar == c.key))
            .map(|e| e.title.clone())
            .collect();
        (c.key.clone(), titles)
    });
    assert!(!titles.is_empty(), "the demo has events in it");
    act(cx, h, |w, cx| w.click(format!("out-share-{key}"), cx));
    assert!(window_has(cx, h, "share-busy"));
    act(cx, h, |w, cx| w.click("share-busy", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .prefs
            .calendar
            .outside
            .iter()
            .find(|c| c.key == key)
            .unwrap();
        assert_eq!(c.share, Some(cleis_core::work::Share::Busy));
        assert_eq!(
            s.prefs.calendar.share,
            cleis_core::work::Share::Members,
            "My calendar's choice unchanged"
        );
        let mine: Vec<&cleis_core::work::MirrorItem> = s
            .agenda
            .mirrors
            .iter()
            .flat_map(|m| m.items.iter())
            .collect();
        assert!(!mine.is_empty(), "published");
        assert!(
            mine.iter().all(|i| !titles.contains(&i.title)),
            "its events go without their titles"
        );
    });
}

/// Mockup 73b: the background's hue, a picture under the window, its opacity, then back to grey.
#[gpui_kit::test]
fn background_hue_and_picture(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    let grey_bg = cx.update(|cx| cleis_app::theme::tokens(cx).bg);
    act(cx, h, |w, cx| w.click("background-Green", cx));
    let prefs = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (
                s.prefs.background.clone(),
                s.prefs.background_image,
                s.prefs.background_opacity,
                s.background.as_ref().map(|(_, i)| i.is_some()),
            ),
            _ => panic!(),
        })
    };
    assert_eq!(prefs(cx).0.as_deref(), Some("#4f8a6b"));
    let green_bg = cx.update(|cx| cleis_app::theme::tokens(cx).bg);
    assert_ne!(grey_bg, green_bg, "the page took the hue");
    assert!(
        (green_bg.l - grey_bg.l).abs() < 0.001,
        "at the same lightness"
    );
    // 18/12/2026: the wheel's bar to the right, a lighter dark background; a preset again,
    // the lightness as before.
    act(cx, h, |w, cx| w.click("background-own", cx));
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase
            && let Some(w) = s.wheel.as_mut()
        {
            assert!(
                (w.v - 0.6).abs() < 0.001,
                "the bar starts where nothing changes"
            );
            w.v = 1.0;
        }
        a.wheel_use(cx)
    });
    let light_bg = cx.update(|cx| cleis_app::theme::tokens(cx).bg);
    assert!(light_bg.l > grey_bg.l + 0.1, "lighter: {light_bg:?}");
    act(cx, h, |w, cx| w.click("background-Green", cx));
    let again = cx.update(|cx| cleis_app::theme::tokens(cx).bg);
    assert!((again.l - grey_bg.l).abs() < 0.001);
    // A picture: kept in the vault, drawn under the window; the page lets it through.
    act(cx, h, |_, _| {});
    app.update(cx, |a, cx| {
        a.set_background_image(Ok(cleis_app::screens::settings::demo_background()), cx)
    });
    act(cx, h, |_, _| {});
    let (_, at, o, shown) = prefs(cx);
    assert!(at.is_some());
    assert_eq!(o, 100);
    assert_eq!(shown, Some(true), "the picture read from the vault");
    assert!(window_has(cx, h, "background-clear"));
    // Mockup 73g: by default the frame and the side panels let it through, the center not.
    let tk = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let t = cleis_app::theme::tokens(cx);
            (t.chrome.a, t.surface.a, t.bg.a)
        })
    };
    let (frame, side, center) = tk(cx);
    assert!(
        frame < 1. && side < 1.,
        "frame and side panels over the picture"
    );
    assert_eq!(center, 1., "the center keeps its colour");
    // The center by its name, the side panels by the drawing, then the backing.
    act(cx, h, |w, cx| w.click("background-part-center", cx));
    assert!(tk(cx).2 < 1., "the center lets it through");
    act(cx, h, |w, cx| w.click("background-zone-side-left", cx));
    let (frame, side, _) = tk(cx);
    assert_eq!(side, 1., "side panels off");
    assert!(
        frame < 1.,
        "a click on a side panel leaves the frame as it was"
    );
    app.update(cx, |a, cx| {
        a.update_prefs(|p| p.background_backing = 60, cx)
    });
    assert!(
        (tk(cx).2 - 0.6).abs() < 0.01,
        "the center's colour at the backing's opacity"
    );
    app.update(cx, |a, cx| {
        a.update_prefs(|p| p.background_opacity = 50, cx)
    });
    assert_eq!(prefs(cx).2, 50);
    // Removed, then grey again.
    act(cx, h, |w, cx| w.click("background-clear", cx));
    let (_, at, _, shown) = prefs(cx);
    assert!(at.is_none() && shown.is_none());
    act(cx, h, |w, cx| w.click("background-Grey", cx));
    assert!(prefs(cx).0.is_none());
    assert_eq!(cx.update(|cx| cleis_app::theme::tokens(cx).bg), grey_bg);
}

/// 10/12/2026: a contacts field deleted from a contact's card (its bin on hover), with its
/// values; a label's colour kept for the organization; a type picked in Filter.
#[gpui_kit::test]
fn contact_field_deleted_and_label_colour_shared(cx: &mut TestAppContext) {
    use cleis_core::column::{ColumnKind, ColumnScope, Table, Value};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    // A field of every contact, filled on one (as an old import made them).
    let (field, camille) = app.update(cx, |a, cx| {
        let s = a.session().unwrap();
        let id = cleis_core::column::add_custom(
            &mut s.columns,
            Table::Contacts,
            "Passe-temps",
            ColumnKind::Text,
            ColumnScope::AllSpaces,
        )
        .unwrap();
        let camille = s.contacts.iter().find(|c| c.given == "Camille").unwrap().id;
        a.save_columns(cx);
        let id2 = id.clone();
        a.update_contact(
            camille,
            move |c| {
                c.fields.insert(id2, Value::Text("Escalade".into()));
                None
            },
            cx,
        );
        (id, camille)
    });
    act(cx, h, |w, cx| contact_click(w, format!("c-{camille}"), cx));
    act(cx, h, |w, cx| {
        w.scroll(
            "contact-body",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-2000.))),
            cx,
        )
    });
    let row = format!("cfield-{}", field.0);
    act(cx, h, |w, cx| w.hover(row.clone(), cx));
    // Mockup 79b (D-252): "–" takes the field off this person only.
    act(cx, h, |w, cx| {
        w.click(format!("cfield-remove-{}", field.0), cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.columns.iter().any(|c| c.id == field), "the field stays");
        let c = s.contacts.iter().find(|c| c.id == camille).unwrap();
        assert!(!c.fields.contains_key(&field), "off this person");
    });
    assert!(!window_has(cx, h, &row), "no longer shown on the person");
    // Deleting it for everyone is in Columns (asked first when a contact has a value; none
    // has now).
    let f2 = field.clone();
    app.update(cx, |a, cx| a.ask_delete_contact_field(f2, cx));
    act(cx, h, |_, _| {});
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            !s.columns.iter().any(|c| c.id == field),
            "the field is gone"
        );
        let c = s.contacts.iter().find(|c| c.id == camille).unwrap();
        assert!(!c.fields.contains_key(&field), "its value too");
    });
    // A label on an organization's contact: its colour kept for the organization.
    let shared = app.update(cx, |a, cx| {
        cleis_app::demo::org(a.session().unwrap());
        let s = a.session().unwrap();
        let org_contact = s
            .contacts
            .iter()
            .find(|c| s.org_of(c.space).is_some())
            .map(|c| (c.id, c.labels.iter().next().cloned()));
        let (id, label) = org_contact?;
        let label = label.unwrap_or_else(|| "Supplier".into());
        let l2 = label.clone();
        a.update_contact(
            id,
            move |c| {
                c.labels.insert(l2);
                None
            },
            cx,
        );
        a.set_contact_label_color(&label, "green", cx);
        let s = a.session().unwrap();
        Some((label, s.vault.shared_labels().unwrap()))
    });
    let (label, stored) = shared.expect("an organization's contact");
    assert!(
        stored.iter().any(|x| x.color(&label) == Some("green")),
        "kept in the organization's record: {stored:?}"
    );
}

/// 10/12/2026: a project table's calendar view shows the tasks of its projects, on their days,
/// and never a task of another table's rows.
#[gpui_kit::test]
fn project_calendar_shows_its_projects_tasks(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let projects = page_named(cx, &app, "Projects");
    let social = page_named(cx, &app, "Social media planning");
    let today = cleis_app::screens::agenda::today();
    // A task of a Projects row on today, one of a Social media row on today.
    let (mine, other, view) = app.update(cx, |a, _| {
        let s = a.session().unwrap();
        let rows = cleis_app::screens::library::rows_of(&s.library, projects);
        let theirs = cleis_app::screens::library::rows_of(&s.library, social);
        let view = s.library.nodes[&projects]
            .views
            .iter()
            .find(|v| v.kind == cleis_core::library::ViewKind::Calendar)
            .unwrap()
            .id
            .clone();
        let mut k = s.agenda.tasks[0].clone();
        k.page = Some(rows[0]);
        k.day = Some(today);
        k.end_day = None;
        k.title = "Mine".into();
        let mut o = s.agenda.tasks[1].clone();
        o.page = Some(theirs[0]);
        o.day = Some(today);
        o.end_day = None;
        o.title = "Other".into();
        let ids = (k.id, o.id);
        s.agenda.tasks[0] = k;
        s.agenda.tasks[1] = o;
        (ids.0, ids.1, view)
    });
    open_lib_page(cx, h, &app, projects);
    act(cx, h, |w, cx| w.click(format!("lib-view-{view}"), cx));
    assert!(window_has(cx, h, &format!("lib-mtask-{mine}-{today}")));
    assert!(
        !window_has(cx, h, &format!("lib-mtask-{other}-{today}")),
        "another table's task stays out"
    );
}

/// 10/12/2026: a Notion page's pictures and attached files come with it, as files of the page
/// shown where they were.
#[gpui_kit::test]
fn notion_pictures_and_files_imported(cx: &mut TestAppContext) {
    let (dir, h, app) = demo_open(cx);
    let id = "356b56157a7380b392e7da34bc19c746";
    let mut png = vec![];
    image::RgbImage::from_pixel(4, 3, image::Rgb([200, 120, 40]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let zip_of = |files: &[(String, Vec<u8>)]| {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (n, b) in files {
            z.start_file(n.as_str(), o).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap().into_inner()
    };
    let zip = zip_of(&[
        (
            format!("Colmap tracking {id}.md"),
            "# Colmap tracking\n\n<aside>\n0️⃣\n\nCréez l’arborescence:\n\n![**01 COLMAP\n02 VIDEOS**](image%201.png)\n\n**01 COLMAP\n02 VIDEOS**\n\n</aside>\n\n- Script Windows.bat\n    \n    [batch_reconstruct.bat](batch_reconstruct.bat)\n"
                .as_bytes()
                .to_vec(),
        ),
        ("image 1.png".to_owned(), png.clone()),
        ("batch_reconstruct.bat".to_owned(), b"@echo off\r\n".to_vec()),
    ]);
    let file = dir.path().join("Workflows.zip");
    std::fs::write(&file, zip).unwrap();
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    let files = cleis_app::screens::library::notion_files(&[file]).unwrap();
    let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files.len(), 3, "{paths:?}");
    app.update(cx, |a, cx| a.import_notion(space, None, &files, cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (page, n) = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.title == "Colmap tracking"
                    && n.meta.kind == cleis_core::library::NodeKind::Page
                    && n.blocks
                        .iter()
                        .any(|b| b.kind == cleis_core::library::BlockKind::Toggle)
            })
            .map(|(id, n)| (*id, n))
            .unwrap();
        let kids: Vec<(cleis_core::PageId, String)> = s
            .library
            .nodes
            .iter()
            .filter(|(_, x)| {
                x.meta.parent == Some(page) && x.meta.kind == cleis_core::library::NodeKind::File
            })
            .map(|(id, x)| (*id, x.meta.title.clone()))
            .collect();
        assert_eq!(kids.len(), 2, "{kids:?}");
        let picture = kids.iter().find(|k| k.1 == "image 1.png").unwrap().0;
        let blocks = n.doc.blocks();
        let shown = |b: &cleis_core::library::Block| {
            b.kind == cleis_core::library::BlockKind::File
                && b.target.as_deref()
                    == Some(cleis_core::library::Target::Page(picture).key().as_str())
        };
        // 22/12/2026: a callout's picture stays in it.
        assert!(
            blocks
                .iter()
                .any(|b| shown(b) || b.children.iter().any(shown)),
            "the picture where it was"
        );
        assert_eq!(
            cleis_app::screens::lib_files::read_plain(s, picture).unwrap(),
            png,
            "kept whole"
        );
        let toggle = blocks
            .iter()
            .find(|b| b.kind == cleis_core::library::BlockKind::Toggle)
            .unwrap();
        assert_eq!(
            toggle.children[0].kind,
            cleis_core::library::BlockKind::File
        );
    });
}

/// 10/12/2026: a Notion table whose column holds contacts already in Cleis is linked to them;
/// a name that is no contact stays as typed.
#[gpui_kit::test]
fn notion_table_linked_to_contacts(cx: &mut TestAppContext) {
    let (dir, h, app) = demo_open(cx);
    let (cid, name) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = s
            .contacts
            .iter()
            .find(|c| !c.given.is_empty() && !c.family.is_empty())
            .unwrap();
        (c.id, format!("{} {}", c.given, c.family))
    });
    let id = "be7f54d8991044ff96796c4b3d1f4e98";
    let csv = format!(
        "Nom,Contact,Métiers\nStudio Nord,{name} (imp NORD),Imprimeur\nStudio Sud,Paul Inconnu - paul@example-sud.com,Graphiste\n"
    );
    let file = dir.path().join("Outils.zip");
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file(format!("Fournisseurs {id}_all.csv"), o)
            .unwrap();
        z.write_all(csv.as_bytes()).unwrap();
        z.finish().unwrap();
    }
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let space = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.home_space()
    });
    let files = cleis_app::screens::library::notion_files(&[file]).unwrap();
    app.update(cx, |a, cx| a.import_notion(space, None, &files, cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (table, t) = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Fournisseurs")
            .map(|(id, n)| (*id, n))
            .unwrap();
        let field = t
            .doc
            .fields()
            .into_iter()
            .find(|f| f.name == "Contact")
            .unwrap();
        assert_eq!(field.kind, cleis_core::library::FieldKind::Contact);
        let cell = |row: &str| {
            s.library
                .nodes
                .values()
                .find(|n| n.meta.parent == Some(table) && n.meta.title == row)
                .and_then(|n| n.doc.cell(&field.id))
        };
        assert_eq!(
            cell("Studio Nord"),
            Some(cleis_core::library::Cell::Contact(cid))
        );
        assert_eq!(
            cell("Studio Sud"),
            Some(cleis_core::library::Cell::Text(
                "Paul Inconnu - paul@example-sud.com".into()
            ))
        );
    });
}

/// A table's switches (10/12/2026, user's request), off unless turned on: its rows become
/// projects (the task form's Project list), its dates go to the Calendar by the column chosen.
#[gpui_kit::test]
fn table_switches_projects_and_calendar(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let table = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Shoots")
            .unwrap()
            .0
    });
    let state = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let projects = cleis_app::screens::page_blocks::projects(s, "")
                .iter()
                .any(|(row, _, _, _)| s.library.nodes[row].meta.parent == Some(table));
            let dated = cleis_app::screens::agenda::dated_tables(s)
                .into_iter()
                .find(|x| x.0 == table)
                .map(|x| x.2);
            (projects, dated)
        })
    };
    // Off by default: neither projects nor in the Calendar.
    assert_eq!(state(cx), (false, None));
    act(cx, h, |w, cx| w.click(format!("lib-node-{table}"), cx));
    act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    assert!(window_has(cx, h, "lib-set-projects"));
    act(cx, h, |w, cx| w.click("lib-set-projects", cx));
    assert_eq!(state(cx), (true, None));
    act(cx, h, |w, cx| w.click("lib-set-calendar", cx));
    assert_eq!(state(cx), (true, Some("date".into())));
    // Its layer is ticked here.
    let ticked = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.prefs.calendar.tables.contains(&format!("table:{table}"))
    });
    assert!(ticked);
    // Its switch takes it out of From Cleis, and back.
    act(cx, h, |w, cx| w.click("lib-set-calendar", cx));
    assert_eq!(state(cx), (true, None));
    act(cx, h, |w, cx| w.click("lib-set-calendar", cx));
    assert_eq!(state(cx), (true, Some("date".into())));
    // Ctrl+Z takes the Calendar back off; the projects stay.
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(state(cx), (true, None));
    // Off again by its switch (the panel stayed open).
    if !window_has(cx, h, "lib-table-settings-panel") {
        act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    }
    act(cx, h, |w, cx| w.click("lib-set-projects", cx));
    assert_eq!(state(cx), (false, None));
    // A table without a date column has no Calendar switch (11/12/2026): Shoots' dates removed.
    app.update(cx, |a, cx| {
        let dates: Vec<String> = match &a.phase {
            Phase::Main(s) => s.library.nodes[&table]
                .fields
                .iter()
                .filter(|f| f.kind == cleis_core::library::FieldKind::Date)
                .map(|f| f.id.clone())
                .collect(),
            _ => vec![],
        };
        a.lib_change(
            table,
            |d| {
                for f in &dates {
                    d.remove_field(f)?;
                }
                Ok(())
            },
            cx,
        );
    });
    cx.run_until_parked();
    if !window_has(cx, h, "lib-table-settings-panel") {
        act(cx, h, |w, cx| w.click("lib-table-settings", cx));
    }
    assert!(window_has(cx, h, "lib-set-projects"));
    assert!(!window_has(cx, h, "lib-set-calendar"));
}

/// 11/12/2026: a calendar unticked fades its own cards out (drawn a moment more), the rest of
/// the grid stays still; what the grid shows no longer counts them at once.
#[gpui_kit::test]
fn unticked_calendar_fades_its_cards_only(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let titles = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => (
                cleis_app::screens::agenda::shown_titles(s),
                cleis_app::screens::agenda::drawn_titles(s),
            ),
            _ => (vec![], vec![]),
        })
    };
    let (before, _) = titles(cx);
    assert!(!before.is_empty());
    app.update(cx, |a, cx| {
        a.calendar_solo(cleis_app::screens::agenda::Solo::Outside("none".into()), cx)
    });
    let (shown, drawn) = titles(cx);
    assert!(shown.len() < before.len(), "taken away at once");
    assert_eq!(drawn.len(), before.len(), "still drawn while they fade out");
    std::thread::sleep(std::time::Duration::from_millis(250));
    let (_, drawn) = titles(cx);
    assert_eq!(drawn.len(), shown.len(), "gone once faded");
}

/// 11/12/2026 (17:12, "Cleis opens on the first tab"): the tab chosen in General › Startup is
/// the one shown once the vault opens.
#[gpui_kit::test]
fn opens_in_the_tab_chosen(cx: &mut TestAppContext) {
    // The password, then "Nothing" on this computer (opens alone at launch) with the tabs'
    // order dragged (11/12/2026, user's case: Windows, Calendar or Library chosen).
    for nothing in [false, true] {
        for (start, want) in [
            ("library", Tab::Library),
            ("calendar", Tab::Calendar),
            ("contacts", Tab::Contacts),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("demo.cleis");
            cleis_app::demo::create(&path).unwrap();
            {
                let v = cleis_store::LockedVault::open(&path)
                    .unwrap()
                    .unlock(cleis_app::demo::PASSWORD)
                    .unwrap();
                let mut p = v.preferences().unwrap();
                p.start_in = start.into();
                p.tabs.library = true;
                p.tabs.calendar = true;
                p.tabs.contacts = true;
                if nothing {
                    p.tab_order = ["tab-Contacts", "tab-Vault", "tab-Calendar", "tab-Library"]
                        .map(String::from)
                        .to_vec();
                }
                v.set_preferences(&mut p).unwrap();
                if nothing {
                    cleis_app::opening::set_nothing(&path, &v).unwrap();
                }
            }
            let (h, app) = open(cx, &path);
            if !nothing {
                act(cx, h, |w, cx| {
                    w.click("master-password", cx);
                    w.input(cleis_app::demo::PASSWORD, cx);
                    w.press("enter", cx);
                });
            }
            for _ in 0..50 {
                cx.run_until_parked();
                if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            cx.run_until_parked();
            app.read_with(cx, |a, _| {
                let Phase::Main(s) = &a.phase else {
                    panic!("not open")
                };
                assert_eq!(s.tab, want, "{start}, nothing: {nothing}");
            });
            assert!(window_has(cx, h, &format!("tab-{want:?}")));
        }
    }
}

/// 13/12/2026 (video of the user): the vault's folders and an organization's spaces share
/// one `Flip`; each section forgot the other's places and its rows faded in again at every
/// frame. Redrawn, nothing fades any more; the same for a page and its table.
#[gpui_kit::test]
fn shared_glides_do_not_flicker(cx: &mut TestAppContext) {
    let (_d, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::second_org(s);
    });
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    let fading = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            (s.side_flip.came(), s.library.flip.came())
        })
    };
    let redraw = |cx: &mut TestAppContext| {
        cx.update_window(h.into(), |_, w, _| w.refresh()).unwrap();
        cx.run_until_parked();
    };
    // Let the first fade end (real time: the fades read the clock).
    std::thread::sleep(std::time::Duration::from_millis(400));
    redraw(cx);
    let before = fading(cx).0;
    for _ in 0..4 {
        redraw(cx);
        assert_eq!(fading(cx).0, before, "the sidebar's rows fade in again");
    }
    // A page with blocks and a table (several areas of the Library's Flip).
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Workflows")
            .map(|(id, _)| *id)
            .unwrap()
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    open_lib_page(cx, h, &app, page);
    std::thread::sleep(std::time::Duration::from_millis(400));
    redraw(cx);
    let before = fading(cx).1;
    for _ in 0..4 {
        redraw(cx);
        assert_eq!(fading(cx).1, before, "the page's items fade in again");
    }
}

/// 13/12/2026: the labels listed are those of the section shown — My contacts, an
/// organization, a folder — and a label chosen keeps its section.
#[gpui_kit::test]
fn contact_labels_follow_the_section(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
    });
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    // One personal contact labelled "Mine-only", one of the organization "Org-only".
    let (mine, org, okey, ospace) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let mine = s
            .contacts
            .iter()
            .find(|c| s.org_of(c.space).is_none())
            .unwrap()
            .id;
        let o = s
            .contacts
            .iter()
            .find(|c| s.org_of(c.space).is_some())
            .expect("a contact of the organization");
        (mine, o.id, s.org_of(o.space).unwrap().m.key(), o.space)
    });
    app.update(cx, |a, cx| {
        a.update_contact(
            mine,
            |c| {
                c.labels.insert("Mine-only".into());
                None
            },
            cx,
        );
        a.update_contact(
            org,
            |c| {
                c.labels.insert("Org-only".into());
                None
            },
            cx,
        );
    });
    act(cx, h, |w, cx| w.click("cf-all", cx));
    assert!(window_has(cx, h, "cf-label-Mine-only"));
    assert!(window_has(cx, h, "cf-label-Org-only"));
    act(cx, h, |w, cx| w.click("cf-mine", cx));
    assert!(window_has(cx, h, "cf-label-Mine-only"));
    assert!(!window_has(cx, h, "cf-label-Org-only"));
    // A label chosen: still My contacts' labels, its contacts only from there.
    act(cx, h, |w, cx| w.click("cf-label-Mine-only", cx));
    assert!(!window_has(cx, h, "cf-label-Org-only"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let ids: Vec<_> = cleis_app::screens::contacts::listed(s)
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, vec![mine]);
    });
    act(cx, h, |w, cx| w.click(format!("cf-org-{okey}"), cx));
    assert!(window_has(cx, h, "cf-label-Org-only"));
    assert!(!window_has(cx, h, "cf-label-Mine-only"));
    act(cx, h, |w, cx| w.click(format!("cf-folder-{ospace}"), cx));
    assert!(window_has(cx, h, "cf-label-Org-only"));
    assert!(!window_has(cx, h, "cf-label-Mine-only"));
}

/// 13/12/2026 (user's request): folding a folder's line closes the item or the contact
/// open from it; another folder folded leaves it open.
#[gpui_kit::test]
fn folding_a_folder_closes_its_open_item(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Vault", cx));
    let (id, space, other) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.folder_lines());
        let e = &s.entries[s.visible[0]];
        let other = s
            .visible
            .iter()
            .map(|i| s.entries[*i].space)
            .find(|sp| *sp != e.space)
            .expect("a second folder");
        (e.id, e.space, other)
    });
    act(cx, h, |w, cx| w.click(format!("row-{id}"), cx));
    let selected = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            (s.selected, s.selected_contact)
        })
    };
    assert_eq!(selected(cx).0, Some(id));
    act(cx, h, |w, cx| w.click(format!("fline-{other}"), cx));
    assert_eq!(selected(cx).0, Some(id), "another folder: still open");
    act(cx, h, |w, cx| w.click(format!("fline-{space}"), cx));
    assert_eq!(selected(cx).0, None, "its folder folded: closed");
    // The contacts: the same.
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    let (cid, cspace) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let c = cleis_app::screens::contacts::listed(s)[0];
        (c.id, c.space)
    });
    act(cx, h, |w, cx| contact_click(w, format!("c-{cid}"), cx));
    assert_eq!(selected(cx).1, Some(cid));
    act(cx, h, |w, cx| w.click(format!("fline-{cspace}"), cx));
    assert_eq!(selected(cx).1, None);
}

/// 13/12/2026 (user's request): a rectangle starts over a block too — pressed in its text,
/// moving inside it selects its text; leaving it, the blocks touched are picked.
#[gpui_kit::test]
fn rectangle_starts_over_a_block(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    use gpui_kit::{
        InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    };
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let made: Vec<Block> = ["One", "Two", "Three"]
        .iter()
        .map(|t| Block::new(BlockKind::Text, t))
        .collect();
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    let picked = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.blocks_selected.clone()
        })
    };
    let ids2 = ids.clone();
    act(cx, h, move |w, cx| {
        let one = w.find(format!("blk-text-{}", ids2[0])).bounds();
        let three = w.find(format!("blk-text-{}", ids2[2])).bounds();
        let from = gpui_kit::point(one.left() + gpui_kit::px(6.), one.center().y);
        let m = Modifiers::default();
        let mv = |w: &mut gpui_kit::Window, at, cx: &mut gpui_kit::App| {
            w.dispatch_event(
                MouseMoveEvent {
                    position: at,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: m,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
        };
        w.dispatch_event(
            MouseMoveEvent {
                position: from,
                pressed_button: None,
                modifiers: m,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: from,
                modifiers: m,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
        // Along its own line: its text, no rectangle.
        mv(
            w,
            from + gpui_kit::point(gpui_kit::px(30.), gpui_kit::px(0.)),
            cx,
        );
        // Down to "Three".
        let to = gpui_kit::point(from.x + gpui_kit::px(30.), three.center().y);
        for k in 1..=4 {
            let f = k as f32 / 4.;
            mv(w, from + (to - from) * f, cx);
        }
        w.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: to,
                modifiers: m,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    });
    assert_eq!(picked(cx), ids, "the three blocks, from the first pressed");
}

/// 13/12/2026 (user's request): a long text clicked keeps its lines — the box wraps where
/// the shown text did (it wrapped 10 px sooner, a line more).
#[gpui_kit::test]
fn long_text_keeps_its_lines_when_typed_in(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    // Texts of many lengths: one of them ends near the right edge in one of the two.
    let made: Vec<Block> = (0..24)
        .map(|k| {
            let mut t = "Lorem ipsum dolor sit amet consectetur adipiscing elit sed do ".repeat(2);
            t.push_str(&"word ".repeat(k));
            Block::new(BlockKind::Text, &t)
        })
        .collect();
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    for id in ids.iter().take(12) {
        let shown = cx
            .update_window(h.into(), |_, w, _| {
                w.find(format!("blk-text-{id}")).bounds().size.height
            })
            .unwrap();
        act(cx, h, |w, cx| w.click(format!("blk-text-{id}"), cx));
        let typed = cx
            .update_window(h.into(), |_, w, _| {
                w.find("blk-editing").bounds().size.height
            })
            .unwrap();
        assert!(
            (f32::from(typed) - f32::from(shown)).abs() < 4.,
            "{id}: {shown:?} shown, {typed:?} typed in"
        );
        act(cx, h, |w, cx| w.press("escape", cx));
    }
}

/// 13/12/2026 (user's request): Ctrl+Z in a block being typed in goes back through the whole
/// page — the typing in this block, then what was done in another block, then a block added.
#[gpui_kit::test]
fn undo_in_a_block_goes_through_the_page(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let made: Vec<Block> = ["One", "Two"]
        .iter()
        .map(|t| Block::new(BlockKind::Text, t))
        .collect();
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    let texts = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page]
                .blocks
                .iter()
                .map(|b| b.text.clone())
                .collect::<Vec<_>>()
        })
    };
    act(cx, h, |w, cx| w.click(format!("blk-text-{}", ids[0]), cx));
    act(cx, h, |w, cx| {
        w.press("end", cx);
        w.input(" first", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1500));
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click(format!("blk-text-{}", ids[1]), cx));
    act(cx, h, |w, cx| {
        w.press("end", cx);
        w.input(" second", cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1500));
    cx.run_until_parked();
    assert_eq!(texts(cx), ["One first", "Two second"]);
    // Still typing in "Two": its typing goes, then the other block's.
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(texts(cx), ["One first", "Two"]);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(texts(cx), ["One", "Two"], "the other block's typing too");
    // And back.
    act(cx, h, |w, cx| w.press("ctrl-y", cx));
    assert_eq!(texts(cx), ["One first", "Two"]);
    // Out of the blocks: the same.
    act(cx, h, |w, cx| w.press("escape", cx));
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(texts(cx), ["One", "Two"], "Ctrl+Z out of the blocks");
}

/// 13/12/2026 (user's request): the page scrolled while a rectangle is drawn, its first
/// corner stays where it was pressed in the page: the first block stays picked.
#[gpui_kit::test]
fn rectangle_keeps_its_corner_while_the_page_scrolls(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    use gpui_kit::{InputEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let made: Vec<Block> = (0..60)
        .map(|k| Block::new(BlockKind::Text, &format!("Line {k}")))
        .collect();
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    let ids2 = ids.clone();
    let to = std::rc::Rc::new(std::cell::Cell::new(gpui_kit::Point::default()));
    let to2 = to.clone();
    act(cx, h, move |w, cx| {
        let one = w.find(format!("blk-text-{}", ids2[1])).bounds();
        let four = w.find(format!("blk-text-{}", ids2[4])).bounds();
        let from = gpui_kit::point(one.left() + gpui_kit::px(6.), one.center().y);
        let m = Modifiers::default();
        w.dispatch_event(
            MouseMoveEvent {
                position: from,
                pressed_button: None,
                modifiers: m,
            }
            .to_platform_input(),
            cx,
        );
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: from,
                modifiers: m,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
        let at = gpui_kit::point(from.x + gpui_kit::px(20.), four.center().y);
        for k in 1..=4 {
            let f = k as f32 / 4.;
            w.dispatch_event(
                MouseMoveEvent {
                    position: from + (at - from) * f,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: m,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
        }
        to2.set(at);
    });
    let picked = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.blocks_selected.clone()
        })
    };
    assert_eq!(picked(cx), ids[1..=4].to_vec());
    // The wheel turned, the button still held: the page scrolls down by some lines.
    let at = to.get();
    act(cx, h, move |w, cx| {
        w.dispatch_event(
            gpui_kit::ScrollEvent {
                position: at,
                delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(
                    gpui_kit::px(0.),
                    gpui_kit::px(-200.),
                )),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
    });
    act(cx, h, move |w, cx| {
        w.dispatch_event(
            MouseMoveEvent {
                position: at + gpui_kit::point(gpui_kit::px(2.), gpui_kit::px(0.)),
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::default(),
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
    });
    let now = picked(cx);
    assert_eq!(
        now.first(),
        Some(&ids[1]),
        "the first corner stayed on line 1"
    );
    assert!(now.len() > 4, "more lines below: {}", now.len());
    // Request of 15/12/2026, 11:40: let go, the blocks picked are copied by Ctrl+C to the
    // system's clipboard (the keyboard came back to the window).
    let up = at + gpui_kit::point(gpui_kit::px(2.), gpui_kit::px(0.));
    act(cx, h, move |w, cx| {
        w.dispatch_event(
            gpui_kit::MouseUpEvent {
                position: up,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
    });
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(String::new()));
    act(cx, h, |w, cx| w.press("ctrl-c", cx));
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert!(!copied.trim().is_empty(), "the blocks' text copied");
}

/// 13/12/2026 (user's request): a picture cut then pasted comes back as a picture, not as a
/// link — in another page too, its file out of the trash.
#[gpui_kit::test]
fn cut_picture_pasted_as_itself(cx: &mut TestAppContext) {
    use cleis_core::library::BlockKind;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let find = |cx: &mut TestAppContext, title: &str| {
        let title = title.to_owned();
        app.read_with(cx, move |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == title)
                .map(|(id, _)| *id)
                .unwrap()
        })
    };
    let kit = find(cx, "Camera kit");
    let notes = find(cx, "Notes");
    open_lib_page(cx, h, &app, kit);
    let (file_block, target) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let b = s.library.nodes[&kit]
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::File)
            .unwrap();
        (b.id.clone(), b.target.clone().unwrap())
    });
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.library.blocks_selected = vec![file_block.clone()];
        cx.notify();
    });
    act(cx, h, |w, cx| w.press("ctrl-x", cx));
    let file_trashed = |cx: &mut TestAppContext| {
        let t = target.clone();
        app.read_with(cx, move |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let id = match cleis_core::library::Target::parse(&t) {
                Some(cleis_core::library::Target::Page(p)) => p,
                _ => panic!(),
            };
            s.library.nodes[&id].meta.trashed.is_some()
        })
    };
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(
            !s.library.nodes[&kit]
                .blocks
                .iter()
                .any(|b| b.id == file_block)
        );
    });
    // Pasted in another page, typing in one of its blocks.
    open_lib_page(cx, h, &app, notes);
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&notes]
            .blocks
            .iter()
            .find(|b| b.kind == BlockKind::Text)
            .unwrap()
            .id
            .clone()
    });
    act(cx, h, |w, cx| w.click(format!("blk-text-{first}"), cx));
    act(cx, h, |w, cx| w.press("ctrl-v", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let blocks = &s.library.nodes[&notes].blocks;
        let ix = blocks.iter().position(|b| b.id == first).unwrap();
        let next = &blocks[ix + 1];
        assert_eq!(next.kind, BlockKind::File, "the picture itself");
        assert_eq!(next.target.as_deref(), Some(target.as_str()));
        assert!(
            !blocks.iter().any(|b| b.text.contains("cleis:")),
            "no link made of it"
        );
    });
    assert!(!file_trashed(cx), "its file out of the trash");
}

/// 13/12/2026 (user's request): a web address typed alone in a line, Enter: the line becomes
/// its bookmark and a new line follows; an address within a sentence stays text.
#[gpui_kit::test]
fn typed_address_becomes_a_bookmark(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        a.web_stand_in = Some("<html><head><title>Example Studio</title></head></html>".into())
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let made = vec![
        Block::new(BlockKind::Text, ""),
        Block::new(BlockKind::Text, ""),
    ];
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    act(cx, h, |w, cx| w.click(format!("blk-text-{}", ids[0]), cx));
    act(cx, h, |w, cx| {
        w.input("https://example-studio.com/work", cx);
        w.press("enter", cx);
    });
    let blocks = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page]
                .blocks
                .iter()
                .map(|b| (b.kind, b.target.clone(), b.text.clone()))
                .collect::<Vec<_>>()
        })
    };
    let v = blocks(cx);
    assert_eq!(v[0].0, BlockKind::Bookmark);
    assert_eq!(v[0].1.as_deref(), Some("https://example-studio.com/work"));
    assert_eq!(v[1].0, BlockKind::Text, "a new line after it");
    // Within a sentence: text.
    act(cx, h, |w, cx| w.click(format!("blk-text-{}", ids[1]), cx));
    act(cx, h, |w, cx| {
        w.input("See https://example-studio.com", cx);
        w.press("enter", cx);
    });
    assert!(
        blocks(cx)
            .iter()
            .any(|(k, _, t)| *k == BlockKind::Text && t.contains("See ")),
        "the sentence stays text"
    );
}

/// 13/12/2026 (user's request): right-click › Colour only on a callout or code (their
/// background), not on text; Turn into lists the toggle headings right after Toggle.
#[gpui_kit::test]
fn block_menu_colour_and_turn_into(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let made = vec![
        Block::new(BlockKind::Text, "Words"),
        Block::new(BlockKind::Code, "let x = 1;"),
    ];
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    let open_menu = |cx: &mut TestAppContext, id: String| {
        let app = app.clone();
        cx.update_window(h.into(), move |_, w, cx| {
            app.update(cx, |a, cx| {
                a.open_block_menu(
                    page,
                    &id,
                    gpui_kit::point(gpui_kit::px(400.), gpui_kit::px(200.)),
                    w,
                    cx,
                )
            })
        })
        .unwrap();
        cx.run_until_parked();
    };
    open_menu(cx, ids[0].clone());
    assert!(window_has(cx, h, "cx-blk-turn"));
    assert!(!window_has(cx, h, "cx-blk-tone"), "no Colour on text");
    act(cx, h, |w, cx| w.click("cx-blk-turn", cx));
    let y = |cx: &mut TestAppContext, id: &str| {
        let id = id.to_owned();
        cx.update_window(h.into(), move |_, w, _| w.find(id).bounds().origin.y)
            .unwrap()
    };
    let toggle = y(cx, "cx-blk-kind-toggle");
    let th1 = y(cx, "cx-blk-kind-toggle_h1");
    let th3 = y(cx, "cx-blk-kind-toggle_h3");
    let quote = y(cx, "cx-blk-kind-quote");
    assert!(
        toggle < th1 && th1 < th3 && th3 < quote,
        "toggle headings after Toggle"
    );
    act(cx, h, |w, cx| w.press("escape", cx));
    open_menu(cx, ids[1].clone());
    assert!(window_has(cx, h, "cx-blk-tone"), "Colour on code");
    act(cx, h, |w, cx| w.click("cx-blk-tone", cx));
    act(cx, h, |w, cx| w.click("cx-blk-tone-Green", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let b = s.library.nodes[&page]
            .blocks
            .iter()
            .find(|b| b.id == ids[1])
            .unwrap();
        assert_eq!(b.color.as_deref(), Some("ok"));
    });
}

/// 13/12/2026 (user's report: "after a cut and paste, Ctrl+Z does nothing"): blocks cut then
/// pasted, Ctrl+Z takes the paste back, then the cut.
#[gpui_kit::test]
fn undo_after_cut_and_paste(cx: &mut TestAppContext) {
    use cleis_core::library::{Block, BlockKind, Place};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes")
            .map(|(id, _)| *id)
            .unwrap()
    });
    let made: Vec<Block> = ["One", "Two", "Three"]
        .iter()
        .map(|t| Block::new(BlockKind::Text, t))
        .collect();
    let ids: Vec<String> = made.iter().map(|b| b.id.clone()).collect();
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            a.lib_change(
                page,
                |d| {
                    for b in d.blocks() {
                        d.remove(&b.id)?;
                    }
                    for b in &made {
                        d.insert(Place::End, b)?;
                    }
                    Ok(())
                },
                cx,
            );
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, page);
    let texts = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&page]
                .blocks
                .iter()
                .map(|b| b.text.clone())
                .collect::<Vec<_>>()
        })
    };
    let select = |cx: &mut TestAppContext, id: &str| {
        let id = id.to_owned();
        app.update(cx, move |a, cx| {
            let Phase::Main(s) = &mut a.phase else {
                panic!()
            };
            s.library.blocks_selected = vec![id];
            cx.notify();
        });
        cx.run_until_parked();
    };
    // "One" cut, pasted after "Three" (blocks selected).
    select(cx, &ids[0]);
    act(cx, h, |w, cx| w.press("ctrl-x", cx));
    assert_eq!(texts(cx), ["Two", "Three"]);
    select(cx, &ids[2]);
    act(cx, h, |w, cx| w.press("ctrl-v", cx));
    assert_eq!(texts(cx), ["Two", "Three", "One"]);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(texts(cx), ["Two", "Three"], "Ctrl+Z: the paste");
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(texts(cx), ["One", "Two", "Three"], "Ctrl+Z: the cut");
    // Pasted while typing in a block: the same.
    select(cx, &ids[1]);
    act(cx, h, |w, cx| w.press("ctrl-x", cx));
    act(cx, h, |w, cx| w.click(format!("blk-text-{}", ids[2]), cx));
    act(cx, h, |w, cx| w.press("ctrl-v", cx));
    assert_eq!(texts(cx), ["One", "Three", "Two"]);
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(
        texts(cx),
        ["One", "Three"],
        "Ctrl+Z after a paste in a block"
    );
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(texts(cx), ["One", "Two", "Three"]);
}

/// Mockups 77a-c (13/12/2026): a shared password is one line, unfolded on a click; the leak
/// check asks first, then asks Have I Been Pwned (here its stand-in) and lists the leaked first;
/// No 2FA is a figure only.
#[gpui_kit::test]
fn health_leaks_and_shared_passwords(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    let (p, s) = cleis_core::pwned::split("Studio2024");
    app.update(cx, |a, _| {
        a.pwned_stand_in = Some([(format!("{p}{s}"), 3842u64)].into_iter().collect());
    });
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.click("tab-Health", cx));
    let ids = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let mut v: Vec<_> = s
                .entries
                .iter()
                .filter(|e| e.password == "Studio2024")
                .map(|e| e.id)
                .collect();
            v.sort();
            v
        })
    };
    let shared = ids(cx);
    assert_eq!(shared.len(), 3);
    // One line for the three; unfolded, each has its own line and Change.
    let line = shared
        .iter()
        .find(|id| window_has(cx, h, &format!("hline-{id}")))
        .copied()
        .expect("one line for the shared password");
    assert_eq!(
        shared
            .iter()
            .filter(|id| window_has(cx, h, &format!("hline-{id}")))
            .count(),
        1
    );
    act(cx, h, |w, cx| w.click(format!("hline-{line}"), cx));
    for id in &shared {
        assert!(window_has(cx, h, &format!("hkid-{id}")), "{id}");
    }
    // No 2FA: a figure, it chooses nothing.
    act(cx, h, |w, cx| w.click("st-2fa", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.health.only, cleis_app::screens::health::IssueKind::Any);
    });
    // Leaked while the check is off: the question; Check asks the stand-in.
    act(cx, h, |w, cx| w.click("st-leaked", cx));
    assert!(window_has(cx, h, "health-leak-dialog"));
    act(cx, h, |w, cx| w.click("leak-yes", cx));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.prefs.leak_check, Some(true));
        let e = s.entries.iter().find(|e| e.id == line).unwrap();
        assert_eq!(cleis_app::leaks::count(s, e), Some(3842));
        let other = s
            .entries
            .iter()
            .find(|e| e.password == "admin1234")
            .unwrap();
        assert_eq!(cleis_app::leaks::count(s, other), Some(0));
    });
    act(cx, h, |w, cx| w.click("st-leaked", cx));
    assert!(window_has(cx, h, &format!("hline-{line}")));
    assert!(window_has(cx, h, "hchip-only"));
    act(cx, h, |w, cx| w.click("hchip-only-x", cx));
    assert!(!window_has(cx, h, "hchip-only"));
}

/// Mockup 75d (13/12/2026): a file drawn by Cleis (here Markdown) shows as a window on it in a
/// page, its height dragged at its bottom edge and its width at its left edge, both kept.
#[gpui_kit::test]
fn file_preview_resized_at_its_edges(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::library(s);
    });
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let (notes, md) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let id = |t: &str| {
            s.library
                .nodes
                .iter()
                .find(|(_, n)| n.meta.title == t)
                .map(|(id, _)| *id)
                .unwrap()
        };
        (id("Notes"), id("crew-notes.md"))
    });
    let mut b = cleis_core::library::Block::new(cleis_core::library::BlockKind::File, "");
    b.target = Some(cleis_core::library::Target::Page(md).key());
    let bid = b.id.clone();
    let first = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&notes].blocks.first().map(|b| b.id.clone())
    });
    let app2 = app.clone();
    cx.update_window(h.into(), move |_, _, cx| {
        app2.update(cx, |a, cx| {
            let at = first.map_or(
                cleis_core::library::Place::End,
                cleis_core::library::Place::Before,
            );
            a.lib_change(notes, |d| d.insert(at, &b).map(|_| ()), cx);
        })
    })
    .unwrap();
    open_lib_page(cx, h, &app, notes);
    cx.run_until_parked();
    act(cx, h, |w, cx| w.render_frame(cx));
    cx.run_until_parked();
    assert!(
        window_has(cx, h, &format!("blk-prev-edge-b-{bid}")),
        "a window on the file"
    );
    let view = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&notes]
                .blocks
                .iter()
                .find(|b| b.id == bid)
                .and_then(|b| b.view.clone())
        })
    };
    let b2 = bid.clone();
    act(cx, h, |w, cx| w.hover(format!("blk-file-{b2}"), cx));
    let b3 = bid.clone();
    act(cx, h, |w, cx| {
        let edge = w.find(format!("blk-prev-edge-b-{b3}")).bounds();
        let from = edge.center();
        let to = gpui_kit::point(from.x, from.y + gpui_kit::px(80.));
        w.drag(from, to, cx)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.render_frame(cx));
    let v = view(cx).unwrap_or_default();
    let h1 = cleis_app::screens::lib_files::view_height(Some(&v)).expect("a height kept");
    assert!((380. ..420.).contains(&h1), "{v}");
    let b4 = bid.clone();
    act(cx, h, |w, cx| w.hover(format!("blk-file-{b4}"), cx));
    let b5 = bid.clone();
    act(cx, h, |w, cx| {
        let edge = w.find(format!("blk-prev-edge-l-{b5}")).bounds();
        let from = edge.center();
        let to = gpui_kit::point(from.x + gpui_kit::px(100.), from.y);
        w.drag(from, to, cx)
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.render_frame(cx));
    let v = view(cx).unwrap_or_default();
    let (w, _) = cleis_app::screens::lib_files::img_view(Some(&v));
    assert!(w.is_some_and(|w| (500. ..540.).contains(&w)), "{v}");
    assert!(
        cleis_app::screens::lib_files::view_height(Some(&v)).is_some(),
        "height kept: {v}"
    );
}

/// D-251: writes the fixtures of `cleis-core/tests/formats.rs` from the demo (run by hand when
/// a format changes on purpose: `cargo test -p cleis-app --test e2e write_format_fixtures --
/// --ignored`).
#[gpui_kit::test]
#[ignore]
fn write_format_fixtures(cx: &mut TestAppContext) {
    let (_dir, _h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::billing(s);
    });
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cleis-core/tests/formats");
    std::fs::create_dir_all(&out).unwrap();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let write = |name: &str, v: serde_json::Value| {
            std::fs::write(
                out.join(format!("{name}.json")),
                serde_json::to_string_pretty(&v).unwrap() + "\n",
            )
            .unwrap();
        };
        let j = |v: &dyn erased::Ser| v.json();
        write(
            "contact",
            j(&s.contacts
                .iter()
                .find(|c| c.billing.is_some())
                .or(s.contacts.first())
                .unwrap()
                .clone()),
        );
        let space = s
            .billing
            .spaces
            .first()
            .map(|x| x.id)
            .unwrap_or_else(cleis_core::SpaceId::new);
        write(
            "clabel",
            j(&cleis_core::contact::SharedLabels {
                space,
                colors: [("Client".to_owned(), "#977327".to_owned())]
                    .into_iter()
                    .collect(),
                stamps: [("Client".to_owned(), 1_797_000_000)].into_iter().collect(),
                updated: 1_797_000_000,
            }),
        );
        let b = &s.billing;
        write("bset", j(&b.settings[0].clone()));
        write("brates", j(&b.rates[0].clone()));
        write("bcosts", j(&b.costs[0].clone()));
        write("bquote", j(&b.quotes[0].clone()));
        write("binvoice", j(&b.invoices[0].clone()));
        write("bpurchase", j(&b.purchases[0].clone()));
        write("bproj", j(&b.projects[0].clone()));
        if let Some(x) = b.shared.first() {
            write("bshared", j(&x.clone()));
        }
        if let Some(x) = b.markers.first() {
            write("bspace", j(&x.clone()));
        }
    });
}

/// Values written as JSON whatever their type (the fixtures above).
mod erased {
    pub trait Ser {
        fn json(&self) -> serde_json::Value;
    }
    impl<T: serde::Serialize> Ser for T {
        fn json(&self) -> serde_json::Value {
            serde_json::to_value(self).unwrap()
        }
    }
}

/// Mockup 81c-A (15/12/2026, 11:08): a task and an event edited from their opened card, in
/// place: the title typed, Repeat picked (saved at once, one Ctrl+Z), When with a time, the
/// notes typed, an event's place typed.
#[gpui_kit::test]
fn calendar_card_edited_in_place(cx: &mut TestAppContext) {
    use cleis_core::work::Repeat;
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let (task, day) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let k = s
            .agenda
            .tasks
            .iter()
            .find(|k| k.day.is_some() && k.repeat == Repeat::Never && k.time.is_none())
            .unwrap();
        (k.id, k.day.unwrap())
    });
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.day = day;
        s.prefs.calendar.span = "week".into();
        s.prefs.calendar.weekends = true;
        cx.notify();
        a.show_work(None, Some(task), cx);
    });
    cx.run_until_parked();
    // Remark of 13:54: condensed first; its pen unfolds the lines.
    assert!(!window_has(cx, h, "detail-title"), "condensed at first");
    act(cx, h, |w, cx| w.click("detail-edit", cx));
    cx.run_until_parked();
    assert!(
        window_has(cx, h, "detail-title"),
        "the title typed in place"
    );
    let of = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let k = s.agenda.tasks.iter().find(|k| k.id == task).unwrap();
            (k.title.clone(), k.repeat, k.time, k.notes.clone())
        })
    };
    // The title.
    act(cx, h, |w, cx| w.click("detail-title", cx));
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("Thumbnails for example-shop.com", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    assert_eq!(of(cx).0, "Thumbnails for example-shop.com");
    // 17/12/2026 (user's request): Enter ends the editing, as ✓ does.
    assert!(!window_has(cx, h, "detail-title"), "condensed after Enter");
    act(cx, h, |w, cx| w.click("detail-edit", cx));
    cx.run_until_parked();
    // Repeat: its menu under the line, a choice saves it.
    act(cx, h, |w, cx| w.click("line-repeat", cx));
    assert!(
        window_has(cx, h, "repeat-Weekly"),
        "the form's menu under the line"
    );
    act(cx, h, |w, cx| w.click("repeat-Weekly", cx));
    cx.run_until_parked();
    act(cx, h, |_, _| {});
    assert_eq!(of(cx).1, Repeat::Weekly, "saved at once");
    assert!(
        app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.agenda.form.is_none())
        ),
        "no form left open"
    );
    act(cx, h, |w, cx| w.press("ctrl-z", cx));
    assert_eq!(of(cx).1, Repeat::Never, "one Ctrl+Z");
    // When: the form's day and time under the line; ✓ saves.
    act(cx, h, |w, cx| w.click("line-when", cx));
    assert!(
        window_has(cx, h, "form-time-set"),
        "the form's time under the line"
    );
    act(cx, h, |w, cx| w.click("form-time-set", cx));
    act(cx, h, |w, cx| w.click("line-done", cx));
    assert_eq!(of(cx).2, Some(9 * 60));
    // The notes, typed in place, saved when the box is left.
    act(cx, h, |w, _| w.activate_window());
    act(cx, h, |w, cx| w.click("detail-notes-box", cx));
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("Three sizes", cx);
    });
    act(cx, h, |w, cx| w.click("detail-title", cx));
    cx.run_until_parked();
    assert_eq!(of(cx).3, "Three sizes");
    // ✓ folds it back to the condensed card.
    act(cx, h, |w, cx| w.click("detail-edit-done", cx));
    cx.run_until_parked();
    assert!(!window_has(cx, h, "detail-title"), "condensed again");

    // An event of My calendar: its place typed in place.
    let ev = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.outside.is_none() && e.day == day)
            .or_else(|| s.agenda.events.iter().find(|e| e.outside.is_none()))
            .map(|e| (e.id, e.day))
            .unwrap()
    });
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.agenda.day = ev.1;
        a.show_work(Some(ev.0), None, cx);
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("detail-edit", cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, "line-calendar"), "an event's own lines");
    act(cx, h, |w, cx| w.click("detail-place", cx));
    act(cx, h, |w, cx| {
        w.input("Room 99", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    let place = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.agenda
            .events
            .iter()
            .find(|e| e.id == ev.0)
            .unwrap()
            .place
            .clone()
    });
    assert_eq!(place, "Room 99");
}

/// Mockup 82b (15/12/2026, 11:40): a contact field holds a person, a company of the contacts
/// or a name typed. The name typed opens the list with it in the search (18/12/2026), the list shows
/// the companies, a company lists its contacts.
#[gpui_kit::test]
fn contact_field_typed_value_and_companies(cx: &mut TestAppContext) {
    use cleis_core::library::{Cell, FieldKind};
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let (table, field, rows, company) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let (id, n) = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.trashed.is_none() && n.fields.iter().any(|f| f.kind == FieldKind::Contact)
            })
            .unwrap();
        let f = n
            .fields
            .iter()
            .find(|f| f.kind == FieldKind::Contact)
            .unwrap();
        let rows = cleis_app::screens::lib_table::view_rows(
            s,
            *id,
            n,
            cleis_app::screens::lib_table::current_view(s, *id, n),
        );
        let co = cleis_app::screens::lib_table::companies(s)
            .into_iter()
            .max_by_key(|(_, n)| *n)
            .unwrap()
            .0;
        (*id, f.id.clone(), rows, co)
    });
    app.update(cx, |a, cx| {
        a.set_cell(
            rows[0],
            &field,
            Some(Cell::Text("Pierre Lanier - 1977".into())),
            cx,
        );
        a.set_cell(rows[1], &field, Some(Cell::Text(company.clone())), cx);
    });
    open_lib_page(cx, h, &app, table);
    let value = |cx: &mut TestAppContext, r| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&r].cells.get(&field).cloned()
        })
    };
    // The name typed (18/12/2026): the contact menu, its name in the search box.
    act(cx, h, |w, cx| {
        w.click(format!("lib-cell-{}-{field}", rows[0]), cx)
    });
    assert!(!window_has(cx, h, "lib-cell-input"), "the list, not a box");
    let query = app.read_with(cx, |a, cx| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .table
            .pick
            .as_ref()
            .unwrap()
            .query
            .read(cx)
            .value()
            .to_string()
    });
    assert!(!query.is_empty(), "the name typed is in the search");
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("Pierre Lanier - 1978", cx);
        w.press("enter", cx);
    });
    assert_eq!(
        value(cx, rows[0]),
        Some(Cell::Text("Pierre Lanier - 1978".into()))
    );
    // The list again, its companies first (search emptied).
    act(cx, h, |w, cx| {
        w.click(format!("lib-cell-{}-{field}", rows[0]), cx)
    });
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.press("backspace", cx);
    });
    let fold = cleis_core::text::fold(&company);
    assert!(
        window_has(cx, h, &format!("lib-pick-company-{fold}")),
        "the companies in the list"
    );
    act(cx, h, |w, cx| {
        w.click(format!("lib-pick-company-{fold}"), cx)
    });
    assert_eq!(value(cx, rows[0]), Some(Cell::Text(company.clone())));
    // A company: its contacts under it; Change… opens the list.
    act(cx, h, |w, cx| {
        w.click(format!("lib-company-{}-{field}", rows[1]), cx)
    });
    assert!(window_has(cx, h, "lib-company-card"), "its contacts");
    let one = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.contacts
            .iter()
            .find(|c| cleis_core::text::fold(c.company.trim()) == fold)
            .unwrap()
            .id
    });
    assert!(window_has(cx, h, &format!("lib-company-contact-{one}")));
    act(cx, h, |w, cx| {
        w.click(format!("lib-company-contact-{one}"), cx)
    });
    let shown = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (s.tab, s.selected_contact)
    });
    assert_eq!(
        shown,
        (Tab::Contacts, Some(one)),
        "a click opens the contact"
    );
}

/// Mockup 82c (validated 15/12/2026, 12:52): rows of project tables with the same file
/// number are one project: the link logo beside each, a click lists the others, a click on one
/// opens it; their tasks are the project's.
#[gpui_kit::test]
fn projects_sharing_a_file_number(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let projects = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.kind == cleis_core::library::NodeKind::Table && n.meta.projects)
            .map(|(id, _)| *id)
            .unwrap()
    });
    open_lib_page(cx, h, &app, projects);
    let rows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            let n = &s.library.nodes[&projects];
            cleis_app::screens::lib_table::view_rows(
                s,
                projects,
                n,
                cleis_app::screens::lib_table::current_view(s, projects, n),
            )
        })
    };
    let first = rows(cx)[0];
    let alone = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::page_blocks::same_project(s, first).len()
    });
    assert_eq!(alone, 1, "alone before");
    // A copy keeps its number: the same project.
    act(cx, h, |w, cx| w.click(format!("lib-tick-{first}"), cx));
    act(cx, h, |w, cx| w.click("lib-ticked-dup", cx));
    let copy = rows(cx).into_iter().find(|r| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            *r != first && cleis_app::screens::page_blocks::same_project(s, first).contains(r)
        })
    });
    let copy = copy.expect("the copy shares the number");
    assert!(
        window_has(cx, h, &format!("lib-same-{first}")),
        "the link logo"
    );
    act(cx, h, |w, cx| w.click(format!("lib-same-{first}"), cx));
    assert!(
        window_has(cx, h, &format!("lib-same-to-{copy}")),
        "the other row listed"
    );
    // A task of the copy is the project's: the first row's page lists it.
    let task = app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let k = cleis_core::Task {
            space: s.vault.home_space(),
            title: "Grading".into(),
            page: Some(copy),
            ..Default::default()
        };
        s.vault.put_task(&k).unwrap();
        s.agenda.tasks.push(k.clone());
        cx.notify();
        k.id
    });
    let listed = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        cleis_app::screens::lib_tasks::task_pages(s, first).contains(&copy)
    });
    assert!(
        listed,
        "the first row's tasks take in the copy's ({task:?})"
    );
    act(cx, h, |w, cx| w.click(format!("lib-same-to-{copy}"), cx));
    let open = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.open
    });
    assert_eq!(open, Some(copy), "a click opens the other row");
}

/// Mockup 83a-A (15/12/2026): Settings is a gear at the top right, not a tab; the gear or
/// Ctrl+, opens them and goes back to the tab shown before. Calendar, Library and Mailbox list
/// no sub-sections in the settings' navigation (request of 18:40).
#[gpui_kit::test]
fn settings_open_from_the_gear(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let tab = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.tab,
            _ => panic!(),
        })
    };
    act(cx, h, |w, cx| w.click("tab-Contacts", cx));
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    assert_eq!(tab(cx), cleis_app::app::Tab::Settings);
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    assert_eq!(
        tab(cx),
        cleis_app::app::Tab::Contacts,
        "back to the tab shown before"
    );
    act(cx, h, |w, cx| w.press("ctrl-,", cx));
    assert_eq!(tab(cx), cleis_app::app::Tab::Settings);
    act(cx, h, |w, cx| w.click("set-Calendar", cx));
    assert!(
        !window_has(cx, h, "sub-Accounts"),
        "no sub-sections under Calendar"
    );
    act(cx, h, |w, cx| w.press("ctrl-,", cx));
    assert_eq!(tab(cx), cleis_app::app::Tab::Contacts);
}

/// Mockup 84c: the span in one button with its menu (Day, Work week, Week, Month); Split view
/// of what the sidebar ticks (a pane each, a name under People brings its pane to the middle);
/// the hours' scale.
#[gpui_kit::test]
fn calendar_span_menu_split_view_and_scale(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::agenda_shared(s);
    });
    // Mockup 94: no group listed first, each person their own pane.
    app.update(cx, |a, cx| a.calendar_prefs_with(|p| p.groups.clear(), cx));
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let prefs = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.prefs.calendar.clone(),
            _ => panic!(),
        })
    };
    // Day, then Week (no Work week: the filter shows or hides the weekends).
    act(cx, h, |w, cx| {
        w.click("cal-span", cx);
        w.click("span-day", cx)
    });
    assert_eq!(prefs(cx).span, "day");
    assert!(!window_has(cx, h, "span-day"), "the menu closed");
    act(cx, h, |w, cx| w.click("cal-span", cx));
    assert!(!window_has(cx, h, "span-workweek"));
    act(cx, h, |w, cx| w.click("span-week", cx));
    assert_eq!(prefs(cx).span, "week");
    // Split view by person: me, then each person ticked.
    act(cx, h, |w, cx| {
        w.click("cal-span", cx);
        w.click("cal-split", cx)
    });
    assert_eq!(prefs(cx).split, "person");
    assert!(window_has(cx, h, "cal-split"), "the menu stays open");
    assert!(
        !window_has(cx, h, "cal-split-group"),
        "no By person / By group"
    );
    act(cx, h, |w, cx| w.press("escape", cx));
    // Mockup 94: the people in no group listed have a pane each; a group's, its group's.
    let people: Vec<_> = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => cleis_app::screens::agenda_org::ungrouped(s)
            .into_iter()
            .filter(|m| !s.prefs.calendar.hidden.contains(m))
            .collect(),
        _ => panic!(),
    });
    assert!(!people.is_empty());
    assert!(window_has(cx, h, "pane-me"));
    for m in &people {
        assert!(window_has(cx, h, &format!("pane-p-{m}")));
    }
    // A name under People: its pane glides to the middle, outlined a moment.
    let last = *people.last().unwrap();
    act(cx, h, |w, cx| w.click(format!("person-{last}"), cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.agenda.pane_flash.as_ref().map(|(k, _)| k.clone()),
            Some(format!("p-{last}"))
        );
        assert!(s.agenda.solo.is_none(), "not shown alone");
        assert!(f32::from(s.scrolls.handle("cal-split").offset().x) < 0.);
    });
    // 17/12/2026: a group ticked in the sidebar gets its pane too, beside the people.
    let groups: Vec<_> = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.agenda.groups.iter().map(|g| g.id).collect(),
        _ => panic!(),
    });
    app.update(cx, |a, cx| {
        a.calendar_prefs_with(
            move |p| {
                p.groups = groups.clone();
                p.groups_on = groups.into_iter().collect();
            },
            cx,
        )
    });
    let g0 = prefs(cx).groups[0];
    assert!(window_has(cx, h, &format!("pane-g-{g0}")));
    assert!(window_has(cx, h, "pane-me"));
    // 18/12/2026: its box unticks it in Split view too (the click went to its pane before).
    act(cx, h, |w, cx| {
        w.click(gpui_kit::SharedString::from(format!("group-tick-{g0}")), cx)
    });
    // Mockup 94: unticking a group unticks its members, and its pane goes.
    let members: Vec<_> = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s
            .agenda
            .groups
            .iter()
            .find(|g| g.id == g0)
            .map(|g| cleis_app::screens::agenda_org::group_people(s, g))
            .unwrap(),
        _ => panic!(),
    });
    assert!(!members.is_empty());
    assert!(members.iter().all(|m| prefs(cx).hidden.contains(m)));
    assert!(!window_has(cx, h, &format!("pane-g-{g0}")));
    // Its members under it, folded by its arrow.
    let m0 = members[0];
    assert!(window_has(cx, h, &format!("gperson-{g0}-{m0}")));
    act(cx, h, |w, cx| {
        w.click(gpui_kit::SharedString::from(format!("group-fold-{g0}")), cx)
    });
    assert!(!window_has(cx, h, &format!("gperson-{g0}-{m0}")));
    act(cx, h, |w, cx| {
        w.click(gpui_kit::SharedString::from(format!("group-fold-{g0}")), cx)
    });
    // A member ticked alone: the group's pane comes back with that member only.
    act(cx, h, |w, cx| {
        w.click(
            gpui_kit::SharedString::from(format!("gperson-tick-{g0}-{m0}")),
            cx,
        )
    });
    assert!(window_has(cx, h, &format!("pane-g-{g0}")));
    assert!(!prefs(cx).hidden.contains(&m0));
    act(cx, h, |w, cx| {
        w.click(
            gpui_kit::SharedString::from(format!("gperson-tick-{g0}-{m0}")),
            cx,
        )
    });
    act(cx, h, |w, cx| {
        w.click(gpui_kit::SharedString::from(format!("group-tick-{g0}")), cx)
    });
    assert!(window_has(cx, h, &format!("pane-g-{g0}")));
    // Mockup 95: no time scale (60 minutes); the hours in use fill the height.
    assert_eq!(cleis_app::screens::agenda::hour_h(), 40.);
    if !prefs(cx).hours {
        app.update(cx, |a, cx| a.calendar_prefs_with(|p| p.hours = true, cx));
    }
    assert!(window_has(cx, h, "cal-band-grip"));
    act(cx, h, |w, cx| w.click("cal-span", cx));
    assert!(!window_has(cx, h, "cal-scale"));
    act(cx, h, |w, cx| w.click("cal-fit", cx));
    assert!(prefs(cx).fit_hours);
    act(cx, h, |w, cx| w.press("escape", cx));
    // Split view off: one calendar again.
    act(cx, h, |w, cx| {
        w.click("cal-span", cx);
        w.click("cal-split", cx)
    });
    act(cx, h, |w, cx| w.press("escape", cx));
    assert_eq!(prefs(cx).split, "");
    // 16/12/2026: what members see of an account's calendar, from its right-click.
    let cal = prefs(cx)
        .outside
        .iter()
        .find(|c| c.is_account() && c.writable() && c.owner().is_none())
        .map(|c| c.key.clone())
        .unwrap();
    act(cx, h, |w, cx| w.right_click(format!("out-{cal}"), cx));
    act(cx, h, |w, cx| w.click("cx-out-share", cx));
    act(cx, h, |w, cx| w.click("share-nobody", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            cleis_app::screens::agenda_org::cal_share(s, &cal),
            cleis_core::work::Share::Nobody
        );
    });
    assert!(!window_has(cx, h, &format!("pane-g-{g0}")));
}

/// Mockup 84g: at the opening, My calendar's events move to a calendar of an account (or My
/// calendar stays, as the Cleis calendar); Later asks again at the next opening.
#[gpui_kit::test]
fn my_calendar_moved_to_an_account(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let key = "ms:lea@example-studio.com:work".to_owned();
    let cal: cleis_core::outside::OutsideCal = serde_json::from_value(serde_json::json!({
        "key": key,
        "source": {
            "from": "outlook", "account": "lea@example-studio.com", "calendar": "work",
            "can_edit": true, "default": true,
        },
        "name": "Work",
        "colour": "blue",
    }))
    .unwrap();
    let mine = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s
                .agenda
                .events
                .iter()
                .filter(|e| e.outside.is_none() && e.cal.is_none())
                .count(),
            _ => 0,
        })
    };
    let before = mine(cx);
    assert!(before > 0);
    let open = |cx: &mut TestAppContext| {
        app.update(cx, |a, cx| {
            if let Phase::Main(s) = &mut a.phase {
                s.agenda.transfer.settled = true;
                s.agenda.transfer.later = false;
            }
            cx.notify();
        })
    };
    app.update(cx, |a, cx| {
        let c = cal.clone();
        a.calendar_prefs_with(move |p| p.outside.push(c), cx)
    });
    open(cx);
    assert!(window_has(cx, h, "transfer"));
    // Later: nothing moves.
    act(cx, h, |w, cx| w.click("transfer-later", cx));
    assert!(!window_has(cx, h, "transfer"));
    assert_eq!(mine(cx), before);
    // At the next opening: Keep as Cleis calendar.
    open(cx);
    act(cx, h, |w, cx| w.click("transfer-pick-0", cx));
    let keep = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => cleis_app::screens::transfer::targets(s, "mine")
            .iter()
            .position(|(t, _)| *t == cleis_app::screens::agenda::MoveTarget::Mine)
            .unwrap(),
        _ => panic!(),
    });
    act(cx, h, |w, cx| w.click(format!("transfer-to-0-{keep}"), cx));
    act(cx, h, |w, cx| w.click("transfer-move", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.calendar.moved && !s.prefs.calendar.no_local);
        assert_eq!(
            cleis_app::screens::agenda::cleis_main_name(s),
            "Cleis calendar"
        );
    });
    assert_eq!(mine(cx), before, "kept in the Cleis calendar");
    assert!(window_has(cx, h, "cal-mine"));
    // Undone, then moved to the account this time.
    app.update(cx, |a, cx| {
        a.calendar_prefs_with(
            |p| {
                p.moved = false;
            },
            cx,
        )
    });
    open(cx);
    let work = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => cleis_app::screens::transfer::targets(s, "mine")
            .iter()
            .position(|(t, _)| *t == cleis_app::screens::agenda::MoveTarget::Outside(key.clone()))
            .unwrap(),
        _ => panic!(),
    });
    act(cx, h, |w, cx| {
        w.click("transfer-pick-0", cx);
        w.click(format!("transfer-to-0-{work}"), cx);
        w.click("transfer-move", cx)
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert!(s.prefs.calendar.moved && s.prefs.calendar.no_local);
        assert_eq!(
            s.agenda
                .events
                .iter()
                .filter(|e| e.outside.as_ref().is_some_and(|r| r.calendar == key))
                .count(),
            before
        );
        assert_eq!(s.prefs.calendar.new_in.as_deref(), Some(key.as_str()));
    });
    assert_eq!(mine(cx), 0);
    assert!(
        !window_has(cx, h, "cal-mine"),
        "no My calendar in the sidebar"
    );
    assert!(!window_has(cx, h, "transfer"));
}

/// 85a (D-292): Settings › Devices › Add a phone. The code and its QR; a phone that knows it
/// asks with three words (the same on the phone), Approve sends the vault sealed to the phone's
/// key; the phone opens it with the key it received, and is listed, New.
#[gpui_kit::test]
fn phone_added_from_settings(cx: &mut TestAppContext) {
    use cleis_places::pair;
    let (_dir, h, app) = demo_open(cx);
    let probe = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    app.update(cx, |a, _| {
        a.demo = false;
        a.pair_beacon_to = Some(std::net::SocketAddr::from(([127, 0, 0, 1], port)));
    });
    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Account", cx));
    act(cx, h, |w, cx| w.click("sub-Devices", cx));
    // 21/12/2026: the page's scroll to the card may not be over yet (seen on Windows).
    reveal(cx, h, "add-phone-open");
    act(cx, h, |w, cx| w.click("add-phone-open", cx));
    assert!(window_has(cx, h, "add-phone-qr") && window_has(cx, h, "add-phone-waiting"));
    let (code, payload) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let p = s.add_phone.as_ref().unwrap();
        (p.code.clone(), p.payload.clone())
    });
    let code = pair::Code::parse(&code).expect("16 characters");
    assert_eq!(
        pair::parse_scanned(&payload).map(|x| x.1),
        Some(code.clone())
    );

    // The phone: finds the computer by its beacon, shows its words, receives the vault.
    let (tx, rx) = std::sync::mpsc::channel();
    let c = code.clone();
    let phone = std::thread::spawn(move || {
        let stop = std::sync::atomic::AtomicBool::new(false);
        let at = pair::find(&c, port, std::time::Duration::from_secs(20), &stop).unwrap();
        let j = pair::join(
            at,
            &c,
            &pair::Phone {
                name: "Pixel 8".into(),
                os: "Android".into(),
                device: "phone-test".into(),
            },
        )
        .unwrap();
        tx.send(j.words).unwrap();
        j.receive(&stop).unwrap()
    });
    let words = rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("the phone met the computer");
    let mut asking = false;
    for _ in 0..200 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(300));
        cx.run_until_parked();
        if window_has(cx, h, "add-phone-asking") {
            asking = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(asking, "Pixel 8 asks to join");
    let shown = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        match &s.add_phone.as_ref().unwrap().stage {
            cleis_app::screens::add_phone::Stage::Asking { words, .. } => *words,
            _ => panic!(),
        }
    });
    assert_eq!(shown, words, "the same words on both screens");
    act(cx, h, |w, cx| w.click("add-phone-approve", cx));
    let gift = phone.join().unwrap().expect("approved");
    for _ in 0..200 {
        cx.run_until_parked();
        if app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Main(s) if s.add_phone.is_none()),
        ) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!window_has(cx, h, "add-phone-asking"));
    // The phone opens the vault with its own key, and finds itself among the devices.
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("phone.cleis");
    std::fs::write(&p, &gift.vault).unwrap();
    let v = cleis_store::LockedVault::open(&p)
        .and_then(|l| l.unlock_device(&gift.key, &gift.sealed))
        .expect("opened with the phone's key");
    assert!(v.devices().unwrap().iter().any(|d| d.id == "phone-test"));
    assert!(gift.password);
    let row = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let me = cleis_app::screens::devices::this_device(&a.path);
        let mut l: Vec<_> = s
            .vault
            .devices()
            .unwrap()
            .into_iter()
            .filter(|d| !d.forgotten)
            .collect();
        l.sort_by_key(|d| (d.id != me, std::cmp::Reverse(d.last_seen)));
        l.iter().position(|d| d.name == "Pixel 8").unwrap()
    });
    assert!(
        window_has(cx, h, &format!("device-new-{row}")),
        "listed, New"
    );
}

/// Mockup 86 (D-293): Calendars holds the accounts' calendars (no Accounts heading); a person
/// dragged in People takes that place, and Split view follows; a category dragged by its
/// heading goes above another; "only" goes off with its person; the filter is marked while it
/// hides a kind; a sync's message is framed green; the Stack's sections roll up when folded.
#[gpui_kit::test]
fn calendar_sidebar_in_your_order(cx: &mut TestAppContext) {
    use cleis_app::screens::agenda::{Pane, Solo, split_panes};
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        cleis_app::demo::agenda_shared(s);
        // Mockup 94: no group listed, the people in their own order.
        s.prefs.calendar.groups.clear();
    });
    act(cx, h, |w, cx| w.click("tab-Calendar", cx));
    let cal = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.prefs.calendar.clone(),
            _ => panic!(),
        })
    };
    let first_account = cal(cx)
        .outside
        .iter()
        .find(|c| c.is_account() && c.used)
        .map(|c| c.key.clone())
        .expect("an account's calendar in the demo");
    assert!(window_has(cx, h, &format!("out-{first_account}")));
    assert!(
        !window_has(cx, h, "cal-sec-accounts"),
        "no Accounts heading"
    );
    assert!(
        window_has(cx, h, "cal-sec-accounts-sync"),
        "its ⟳ in Calendars"
    );
    // Ines dragged onto Hugo: first in People, and first of the colleagues in Split view.
    let people = cal(cx).people;
    let (hugo, ines) = (people[0], people[1]);
    act(cx, h, |w, cx| {
        w.drag_to(format!("person-{ines}"), format!("person-{hugo}"), cx)
    });
    assert_eq!(cal(cx).people, vec![ines, hugo]);
    app.update(cx, |a, cx| {
        a.calendar_prefs_with(|p| p.split = "person".into(), cx)
    });
    let panes = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => split_panes(s),
        _ => panic!(),
    });
    assert_eq!(
        panes,
        vec![Pane::Me, Pane::Person(ines), Pane::Person(hugo)]
    );
    app.update(cx, |a, cx| a.calendar_prefs_with(|p| p.split.clear(), cx));
    // People dragged above Calendars.
    act(cx, h, |w, cx| {
        w.drag_to("cal-sec-people", "cal-sec-calendars", cx)
    });
    assert_eq!(
        cleis_app::screens::agenda_org::side_order(&cal(cx)),
        vec!["people", "cal", "subs"]
    );
    // Hugo shown alone, then removed from People: everyone again.
    act(cx, h, |w, cx| w.click(format!("person-{hugo}"), cx));
    assert!(app.read_with(cx, |a, _| matches!(&a.phase,
        Phase::Main(s) if s.agenda.solo == Some(Solo::Person(hugo)))));
    act(cx, h, |w, cx| {
        w.hover(format!("person-{hugo}"), cx);
        w.click(format!("person-x-{hugo}"), cx)
    });
    assert!(app.read_with(cx, |a, _| matches!(&a.phase,
        Phase::Main(s) if s.agenda.solo.is_none())));
    assert!(!cal(cx).people.contains(&hugo));
    // The filter marked while Events is unticked.
    assert!(!window_has(cx, h, "cal-filter-mark"));
    app.update(cx, |a, cx| {
        a.calendar_prefs_with(|p| p.no_events = true, cx)
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "cal-filter-mark"));
    // A sync's message, its tone kept with its text.
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.toast_tone("Devices synced", true);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "toast"));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(
            s.toast_tone.as_ref().map(|(m, ok)| (m.to_string(), *ok)),
            Some(("Devices synced".into(), true))
        );
    });
    // Stack: a page's pages roll up into it, still drawn while they go.
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let (parent, kid) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.parent.is_some_and(|p| {
                    s.library.nodes.get(&p).is_some_and(|x| {
                        x.meta.parent.is_none()
                            && x.meta.kind == cleis_core::library::NodeKind::Page
                            && s.prefs.library.open.contains(&p.to_string())
                    })
                }) && n.meta.trashed.is_none()
            })
            .map(|(id, n)| (n.meta.parent.unwrap(), *id))
            .expect("an open page with pages in the demo")
    });
    let _ = parent;
    assert!(window_has(cx, h, &format!("lib-node-{kid}")));
    app.update(cx, |a, cx| a.toggle_node(parent, cx));
    cx.run_until_parked();
    assert!(window_has(cx, h, &format!("lib-node-{kid}")), "rolling up");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(500));
    cx.run_until_parked();
    act(cx, h, |w, _| w.refresh());
    assert!(!window_has(cx, h, &format!("lib-node-{kid}")), "folded");
}

/// D-296 (mockup 87b): the Readable folders written in the Stack folder — a page as Markdown,
/// a file as itself — an Encrypted folder left out, a renamed page written under its new name
/// and its old file removed.
#[gpui_kit::test]
fn stack_folder_holds_the_readable_tree(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    let stack = tempfile::tempdir().unwrap();
    let root = stack.path().join("Stack");
    let r2 = root.clone();
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.stack.stand_in = Some(r2);
    });
    let round = |cx: &mut TestAppContext| {
        for _ in 0..200 {
            app.update(cx, |a, cx| a.stack_tick(cx));
            cx.run_until_parked();
            let idle = app.read_with(cx, |a, _| {
                let Phase::Main(s) = &a.phase else { panic!() };
                !s.stack.busy && !s.stack.dirty
            });
            if idle {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    round(cx);
    let files: Vec<String> = walk(&root);
    // D-296, step 2: the files' pieces out of the vault file, in the folder.
    assert!(
        files.iter().any(|f| f.starts_with("/.encrypted/")),
        "pieces in the folder: {files:?}"
    );
    let inline = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.vault.blob_dir().is_some()
    });
    assert!(inline);
    let files: Vec<String> = files
        .into_iter()
        .filter(|f| !f.starts_with("/.encrypted/"))
        .collect();
    assert!(
        files.iter().any(|f| f.ends_with("/Notes.md")),
        "a page as Markdown: {files:?}"
    );
    assert!(
        files
            .iter()
            .any(|f| !f.ends_with(".md") && !f.ends_with(".csv") && !f.contains(".cleis")),
        "a file as itself: {files:?}"
    );
    assert!(
        !files.iter().any(|f| f.contains("/Contracts")),
        "an Encrypted folder stays out: {files:?}"
    );
    let notes = files
        .iter()
        .find(|f| f.ends_with("/Notes.md"))
        .unwrap()
        .trim_start_matches('/')
        .to_owned();
    assert!(
        std::fs::read_to_string(root.join(&notes))
            .unwrap()
            .starts_with("# Notes")
    );
    // Renamed in Cleis: written again under its new name, the old file gone.
    let page = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Notes" && n.meta.trashed.is_none())
            .unwrap()
            .0
    });
    app.update(cx, |a, cx| {
        a.lib_change(page, |d| d.set_title("Meeting notes"), cx);
    });
    round(cx);
    let files = walk(&root);
    assert!(
        files.iter().any(|f| f.ends_with("/Meeting notes.md")),
        "{files:?}"
    );
    assert!(!root.join(&notes).exists(), "the old name removed");
    // Edited outside Cleis: a line added, the page follows (merged).
    let md = files
        .iter()
        .find(|f| f.ends_with("/Meeting notes.md"))
        .unwrap()
        .trim_start_matches('/')
        .to_owned();
    let before = std::fs::read_to_string(root.join(&md)).unwrap();
    std::fs::write(
        root.join(&md),
        format!("{before}\n\nWritten in another editor\n"),
    )
    .unwrap();
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.stack.scanned = None;
    });
    round(cx);
    let merged = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.library.nodes[&page]
            .blocks
            .iter()
            .any(|b| b.text == "Written in another editor")
    });
    assert!(merged, "the line written outside is in the page");
    // A table's CSV given a new line; a file put in a folder; a file's content changed.
    // A table's CSV (a .csv put in a page is a file: CI found one first, 17/12/2026), and a
    // CSV file.
    let kind_of = |cx: &mut TestAppContext, rel: &str| {
        let i = cleis_app::stack_dir::Index::read(&root);
        let id = cleis_core::PageId(i.files[rel].id.parse().unwrap());
        let k = app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library.nodes[&id].meta.kind
        });
        (id, k)
    };
    let mut csvs: Vec<String> = files
        .iter()
        .filter(|f| f.ends_with(".csv"))
        .map(|f| f.trim_start_matches('/').to_owned())
        .collect();
    csvs.sort();
    let mut table_csv = None;
    let mut file_csv = None;
    for c in csvs {
        match kind_of(cx, &c) {
            (id, cleis_core::library::NodeKind::Table) if table_csv.is_none() => {
                table_csv = Some((c, id))
            }
            (id, cleis_core::library::NodeKind::File) if file_csv.is_none() => {
                file_csv = Some((c, id))
            }
            _ => {}
        }
    }
    let (csv, table) = table_csv.expect("a table's CSV");
    let rows = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            s.library
                .nodes
                .values()
                .filter(|n| n.meta.parent == Some(table) && n.meta.trashed.is_none())
                .count()
        })
    };
    let before_rows = rows(cx);
    if let Some((c, _)) = &file_csv {
        let t = std::fs::read_to_string(root.join(c)).unwrap();
        std::fs::write(root.join(c), format!("{t}not a row\r\n")).unwrap();
    }
    let text = std::fs::read_to_string(root.join(&csv)).unwrap();
    std::fs::write(root.join(&csv), format!("{text}Added outside\r\n")).unwrap();
    let private = files
        .iter()
        .find(|f| f.starts_with("/Private/"))
        .map(|_| root.join("Private"))
        .unwrap();
    std::fs::write(private.join("dropped.txt"), "hello").unwrap();
    let file = files
        .iter()
        .find(|f| {
            !f.ends_with(".md")
                && !f.ends_with(".csv")
                && !f.contains(".cleis")
                && !f.contains(".encrypted")
        })
        .unwrap()
        .trim_start_matches('/')
        .to_owned();
    let fid = app.read_with(cx, |_, _| {
        let i = cleis_app::stack_dir::Index::read(&root);
        cleis_core::PageId(i.files[&file].id.parse().unwrap())
    });
    std::fs::write(root.join(&file), "changed").unwrap();
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        s.stack.scanned = None;
    });
    round(cx);
    for _ in 0..50 {
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(rows(cx), before_rows + 1, "a row for the new line");
    if let Some((_, fid)) = file_csv {
        app.read_with(cx, |a, _| {
            let Phase::Main(s) = &a.phase else { panic!() };
            assert!(
                !s.library.nodes.values().any(|n| n.meta.parent == Some(fid)),
                "a CSV file stays a file"
            );
        });
    }
    let (dropped, size) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        (
            s.library
                .nodes
                .values()
                .any(|n| n.meta.title == "dropped.txt" && n.meta.trashed.is_none()),
            s.library.nodes[&fid].meta.file.as_ref().unwrap().size,
        )
    });
    assert!(dropped, "the file put in the folder is in the Library");
    assert_eq!(size, 7, "the file's new content read in");
    // Mockup 87b: an Encrypted folder made Readable asks first; confirmed, it is written.
    let contracts = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        *s.library
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Contracts" && n.meta.trashed.is_none())
            .unwrap()
            .0
    });
    app.update(cx, |a, cx| {
        a.set_protection(
            contracts,
            Some(cleis_core::library::Protection::Readable),
            cx,
        )
    });
    cx.run_until_parked();
    assert!(window_has(cx, h, "confirm-ok"), "asked first");
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    round(cx);
    let files = walk(&root);
    assert!(files.iter().any(|f| f.contains("/Contracts")), "{files:?}");
}

fn walk(root: &std::path::Path) -> Vec<String> {
    fn go(d: &std::path::Path, base: &std::path::Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                go(&p, base, out);
            } else {
                out.push(
                    p.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/")
                        .to_string(),
                );
            }
        }
    }
    let mut out = vec![];
    go(root, root, &mut out);
    out.iter().map(|f| format!("/{f}")).collect()
}

/// Mockup 97: the bar's messages kept in Settings › Logs; a message that comes back is one line
/// with its count, Details opens it, Shift+click picks a run, Copy copies it, Ignore clears the
/// count of errors.
#[gpui_kit::test]
fn logs_kept_picked_copied_and_ignored(cx: &mut TestAppContext) {
    use cleis_app::client_log::Level;
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        let now = cleis_core::now();
        s.client_log
            .add_at(now - 600, Level::Info, "Sync", "Synced · 3 rows", "", "");
        s.client_log.add_at(
            now - 300,
            Level::Warning,
            "Accounts",
            "Outlook: 1 event not written",
            "",
            "",
        );
    });
    let msg = "1 change not taken by the server (label colours): its copy put back";
    for _ in 0..3 {
        app.update(cx, |a, cx| a.toast_for(msg, 60, cx));
        act(cx, h, |_, _| {});
        // Within 3 s the same message is one (a refusal logged with its details first): the
        // line is made older.
        app.update(cx, |a, _| {
            if let Phase::Main(s) = &mut a.phase {
                s.toast = None;
                if let Some(l) = s.client_log.lines.first_mut() {
                    l.last -= 10;
                }
            }
        });
        act(cx, h, |_, _| {});
    }
    let (count, level) = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        let l = s.client_log.line_of(msg).expect("logged");
        (l.count, l.level)
    });
    assert_eq!(count, 3, "one line, its count");
    assert_eq!(level, Level::Error);
    // Details, from the bar.
    app.update(cx, |a, cx| a.toast_for(msg, 60, cx));
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "toast-times"), "×4 in the bar");
    act(cx, h, |w, cx| w.click("toast-details", cx));
    assert!(window_has(cx, h, "logs-page"));
    assert!(window_has(cx, h, "logs-detail"), "its line open");
    assert!(
        window_has(cx, h, "set-logs-unseen"),
        "an error not reviewed"
    );
    // A run: the first line, then Shift on the third.
    act(cx, h, |w, cx| w.click("logs-row-0", cx));
    act(cx, h, |w, cx| {
        w.click_with_modifiers("logs-row-2", gpui_kit::Modifiers::shift(), cx)
    });
    let picked = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.logs.selected.len()
    });
    assert_eq!(picked, 3);
    act(cx, h, |w, cx| w.click("logs-copy", cx));
    let clip = cx
        .update(|cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default();
    assert!(clip.contains(msg) && clip.contains("Outlook: 1 event not written"));
    assert!(clip.contains("Synced · 3 rows"));
    // Reviewed: the count at the bottom of the navigation goes.
    act(cx, h, |w, cx| w.click("logs-row-0", cx));
    act(cx, h, |w, cx| w.click("logs-ignore", cx));
    assert!(!window_has(cx, h, "set-logs-unseen"), "reviewed");
    let ignored = app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        s.client_log.line_of(msg).is_some_and(|l| l.ignored)
    });
    assert!(ignored);
}

/// 21/12/2026 (request of 17:02): the Activity tab opens Settings › Logs, with the count of
/// errors not reviewed; the gear goes back to Activity.
#[gpui_kit::test]
fn activity_opens_the_logs(cx: &mut TestAppContext) {
    let (_dir, h, app) = demo_open(cx);
    app.update(cx, |a, cx| {
        let Phase::Main(s) = &mut a.phase else {
            panic!()
        };
        cleis_app::demo::org(s);
        s.client_log.add(
            cleis_app::client_log::Level::Error,
            "Sync",
            "1 change not taken by the server (label colours): its copy put back",
            "",
            "",
        );
        a.open_tab(cleis_app::app::Tab::Activity, None, cx);
    });
    act(cx, h, |_, _| {});
    assert!(window_has(cx, h, "act-Logs") && window_has(cx, h, "act-logs-unseen"));
    act(cx, h, |w, cx| w.click("act-Logs", cx));
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else { panic!() };
        assert_eq!(s.tab, cleis_app::app::Tab::Settings);
        assert!(cleis_app::screens::settings::on_page(
            s,
            cleis_app::screens::logs::PAGE
        ));
        assert!(matches!(
            s.before_settings,
            Some((cleis_app::app::Tab::Activity, _))
        ));
    });
}

/// 22/12/2026 (user's report: the contacts' label colours lost with a deleted
/// "Uncategorized"): an organization's colours follow when their folder is deleted, and an
/// organization left without any gets this member's own back.
#[gpui_kit::test]
fn label_colours_kept_when_their_folder_goes(cx: &mut TestAppContext) {
    let (_dir, _h, app) = demo_open(cx);
    app.update(cx, |a, _| {
        let s = a.session().unwrap();
        cleis_app::demo::org(s);
        let key = s.org.as_ref().unwrap().m.key();
        let spaces: Vec<_> = s
            .spaces
            .iter()
            .filter(|sp| sp.for_contacts && s.org_of(sp.id).is_some_and(|o| o.m.key() == key))
            .map(|sp| sp.id)
            .collect();
        assert!(
            spaces.len() >= 2,
            "two contacts folders in the demo organization"
        );
        // The colours kept in the first folder, which is then deleted.
        let mut x = cleis_core::contact::SharedLabels {
            space: spaces[0],
            ..Default::default()
        };
        x.set("Prestataire", "orange", 100);
        s.vault.put_shared_labels(&x).unwrap();
        s.shared_labels = vec![x];
        cleis_app::screens::contact_labels::keep_colours_of(s, spaces[0]);
        let moved = s
            .shared_labels
            .iter()
            .find(|y| y.space != spaces[0])
            .expect("kept elsewhere");
        assert_eq!(moved.color("Prestataire"), Some("orange"));
        // Nothing left anywhere: this member's own colours go back to the organization.
        s.shared_labels.clear();
        let c = s
            .contacts
            .iter_mut()
            .find(|c| spaces.contains(&c.space))
            .expect("a contact of the organization");
        c.labels.insert("Prestataire".into());
        s.prefs
            .contact_label_colors
            .insert("Prestataire".into(), "green".into());
        cleis_app::screens::contact_labels::share_mine_if_none(s);
        let back = s
            .shared_labels
            .iter()
            .find(|y| y.color("Prestataire").is_some())
            .expect("shared again");
        assert_eq!(back.color("Prestataire"), Some("green"));
        // Once the organization has colours, its own stand.
        s.prefs
            .contact_label_colors
            .insert("Prestataire".into(), "blue".into());
        cleis_app::screens::contact_labels::share_mine_if_none(s);
        assert!(
            s.shared_labels
                .iter()
                .all(|y| y.color("Prestataire") != Some("blue"))
        );
    });
}

/// Scenario (22/12/2026, D-313): Settings › Sync & backups › Restore asks, writes a backup of the
/// vault as it is, then brings it back to the one chosen: an item changed, one erased, one made
/// since, a page changed; the copy of an event in an account is taken away, never doubled. The
/// backup made just before gives everything back.
#[gpui_kit::test]
fn backup_restored_after_a_backup(cx: &mut TestAppContext) {
    use cleis_core::outside::OutsideRef;
    let (dir, h, app) = demo_open(cx);
    let path = dir.path().join("demo.cleis");
    let bdir = cleis_app::sync::backups_dir(&path);
    std::fs::create_dir_all(&bdir).unwrap();
    let old = bdir.join("vault-2026-12-01-090000.cleis");
    act(cx, h, |w, cx| w.click("tab-Library", cx));
    let session = |cx: &mut TestAppContext, f: &mut dyn FnMut(&mut cleis_app::app::Session)| {
        app.update(cx, |a, _| {
            let Phase::Main(s) = &mut a.phase else {
                panic!()
            };
            f(s)
        })
    };
    let (mut changed, mut erased, mut page, mut had) = (None, None, None, 0);
    let mut event = cleis_core::work::Event {
        title: "Quarterly review".into(),
        day: 20_000,
        end_day: 20_000,
        ..Default::default()
    };
    let mut cal = String::new();
    session(cx, &mut |s| {
        let c = &s.prefs.calendar.outside;
        cal = c.iter().find(|c| c.writable()).unwrap().key.clone();
    });
    let link = |id: &str| {
        Some(OutsideRef {
            calendar: cal.clone(),
            id: id.into(),
            seen: "x".into(),
            ..Default::default()
        })
    };
    session(cx, &mut |s| {
        event.space = s.vault.home_space();
        s.vault.put_event(&event).unwrap();
        changed = Some(s.entries[0].clone());
        erased = Some(s.entries[1].clone());
        had = s.entries.len();
        page = s
            .library
            .nodes
            .iter()
            .find(|(_, n)| {
                n.meta.kind == cleis_core::library::NodeKind::Page && n.meta.trashed.is_none()
            })
            .map(|(id, n)| (*id, n.meta.title.clone()));
        s.vault.copy_to(&old).unwrap();
    });
    let (changed, erased, page) = (changed.unwrap(), erased.unwrap(), page.unwrap());
    let made = cleis_core::work::Event {
        id: cleis_core::EventId::new(),
        title: "Made since".into(),
        copy: link("copy-2"),
        ..event.clone()
    };
    app.update(cx, |a, cx| {
        a.lib_change(page.0, |d| d.set_title("Renamed since"), cx);
    });
    session(cx, &mut |s| {
        let mut e = changed.clone();
        e.name = "Changed since".into();
        s.vault.put_entry(&e).unwrap();
        s.vault.purge_entry(erased.id).unwrap();
        s.vault
            .put_entry(&cleis_core::Entry::new(s.vault.home_space(), "Made since"))
            .unwrap();
        // Copied to an account since; another made and copied.
        let mut x = event.clone();
        x.title = "Review moved".into();
        x.copy = link("copy-1");
        s.vault.put_event(&x).unwrap();
        s.vault.put_event(&made).unwrap();
        cleis_app::sync::reload(s).unwrap();
    });

    act(cx, h, |w, cx| w.click("tab-Settings", cx));
    act(cx, h, |w, cx| w.click("set-Sync & backups", cx));
    act(cx, h, |w, cx| w.click("restore-0", cx));
    assert!(window_has(cx, h, "confirm-ok"));
    act(cx, h, |w, cx| w.click("confirm-cancel", cx));
    session(cx, &mut |s| {
        assert!(s.entries.iter().any(|e| e.name == "Changed since"));
    });
    act(cx, h, |w, cx| w.click("restore-0", cx));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    cx.run_until_parked();
    assert_eq!(cleis_app::sync::backups(&path).len(), 2, "one made first");
    session(cx, &mut |s| {
        let toast = s.toast.clone().unwrap_or_default();
        assert!(toast.contains("Backup restored"), "{toast}");
        assert_eq!(s.entries.len(), had);
        assert!(s.entries.iter().any(|e| e.id == erased.id));
        assert!(
            s.entries
                .iter()
                .any(|e| e.id == changed.id && e.name == changed.name)
        );
        assert_eq!(s.library.nodes[&page.0].meta.title, page.1);
        let e = s.agenda.events.iter().find(|e| e.id == event.id).unwrap();
        assert_eq!(e.title, "Quarterly review");
        assert_eq!(e.copy.as_ref().unwrap().id, "copy-1", "the copy is known");
        assert!(!s.agenda.events.iter().any(|e| e.id == made.id));
        assert!(
            s.agenda
                .trash_events
                .iter()
                .any(|e| e.outside.as_ref().is_some_and(|r| r.id == "copy-2")),
            "its copy is taken away in the account"
        );
    });
    // The one made just before (the newest, first of the list).
    act(cx, h, |w, cx| w.click("restore-0", cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1100));
    act(cx, h, |w, cx| w.click("confirm-ok", cx));
    cx.run_until_parked();
    session(cx, &mut |s| {
        let names: Vec<_> = s.entries.iter().map(|e| e.name.clone()).collect();
        assert!(names.contains(&"Changed since".into()) && names.contains(&"Made since".into()));
        assert!(!s.entries.iter().any(|e| e.id == erased.id));
        assert_eq!(s.library.nodes[&page.0].meta.title, "Renamed since");
    });
}

/// 22/12/2026 (D-313): one damaged record no longer keeps the vault shut: the others are shown,
/// the log says which.
#[gpui_kit::test]
fn a_damaged_record_is_left_aside(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_app::demo::create(&path).unwrap();
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        let n = c
            .execute(
                "UPDATE records SET sealed = x'00' WHERE kind = 'entry'
                   AND id = (SELECT min(id) FROM records WHERE kind = 'entry' AND deleted IS NULL)",
                [],
            )
            .unwrap();
        assert_eq!(n, 1);
    }
    let (h, app) = open(cx, &path);
    cx.run_until_parked();
    act(cx, h, |w, cx| {
        w.click("master-password", cx);
        w.input(cleis_app::demo::PASSWORD, cx);
        w.press("enter", cx);
    });
    app.read_with(cx, |a, _| {
        let Phase::Main(s) = &a.phase else {
            panic!("opened")
        };
        assert!(s.entries.len() > 3);
        assert_eq!(
            s.client_log
                .lines
                .iter()
                .filter(|l| l.message.starts_with("An item cannot be read"))
                .count(),
            1
        );
    });
}
