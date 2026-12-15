//! The phone's scenarios (D-282), on GPUI's headless test platform in a phone-sized window:
//! the scenarios of `docs/CONCEPTION-telephone.md` become these tests as screens are built.

use cleis_mobile::app::{MobileApp, Phase, Sheet, Tab};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowHandle, WindowOptions,
    base::Root, px, size,
};

fn open(cx: &mut TestAppContext) -> (tempfile::TempDir, WindowHandle<Root>, Entity<MobileApp>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.cleis");
    cleis_mobile::demo::create(&path).unwrap();
    let (h, app) = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(390.), px(844.)),
            })),
            ..Default::default()
        };
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| MobileApp::new(path.clone(), window, cx))
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    });
    cx.run_until_parked();
    (dir, h, app)
}

fn act(
    cx: &mut TestAppContext,
    h: WindowHandle<Root>,
    f: impl FnOnce(&mut gpui_kit::Window, &mut gpui_kit::App),
) {
    cx.update_window(h.into(), |_, w, cx| f(w, cx)).unwrap();
    cx.run_until_parked();
}

fn has(cx: &mut TestAppContext, h: WindowHandle<Root>, id: &str) -> bool {
    let id = gpui_kit::SharedString::from(id.to_owned());
    cx.update_window(h.into(), move |_, w, _| w.try_find(id).is_some())
        .unwrap()
}

fn unlock(cx: &mut TestAppContext, h: WindowHandle<Root>, app: &Entity<MobileApp>) {
    act(cx, h, |w, cx| {
        w.click("m-password", cx);
        w.input(cleis_mobile::demo::PASSWORD, cx);
        w.click("m-unlock", cx);
    });
    for _ in 0..50 {
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        cx.run_until_parked();
    }
    panic!("not unlocked");
}

fn count_text(cx: &mut TestAppContext, app: &Entity<MobileApp>) -> usize {
    app.read_with(cx, |a, cx| match &a.phase {
        Phase::Main(s) => cleis_mobile::app::shown(s, s.search.read(cx).value().as_ref()).len(),
        Phase::Unlock(_) => 0,
    })
}

/// 78a: the password opens the vault (a wrong one is said), the list shows every item.
#[gpui_kit::test]
fn unlock_then_list(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    act(cx, h, |w, cx| {
        w.click("m-password", cx);
        w.input("not the password", cx);
        w.click("m-unlock", cx);
    });
    for _ in 0..50 {
        let failed = app.read_with(
            cx,
            |a, _| matches!(&a.phase, Phase::Unlock(u) if u.error.is_some()),
        );
        if failed {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        cx.run_until_parked();
    }
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Unlock(u) => assert_eq!(u.error.as_deref(), Some("Wrong password")),
        Phase::Main(_) => panic!("opened with a wrong password"),
    });
    act(cx, h, |w, cx| {
        w.click("m-password", cx);
        w.press("ctrl-a", cx);
        w.press("backspace", cx);
    });
    unlock(cx, h, &app);
    assert_eq!(count_text(cx, &app), 12);
    assert!(has(cx, h, "m-tab-Vault"), "the tab bar");
    assert!(has(cx, h, "m-place"), "the place's thin button");
}

/// 78a, 78f: search, then the filters' sheet (Favorites), the count in the title; a filter
/// that empties the list is taken off from the list itself.
#[gpui_kit::test]
fn search_and_filters(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| {
        w.click("m-search", cx);
        w.input("git", cx);
    });
    assert_eq!(count_text(cx, &app), 1, "GitHub alone");
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.press("backspace", cx);
    });
    assert_eq!(count_text(cx, &app), 12);
    act(cx, h, |w, cx| w.click("m-filters", cx));
    assert!(has(cx, h, "m-sheet-filters"), "the sheet rises");
    act(cx, h, |w, cx| w.click("m-filter-fav", cx));
    assert_eq!(count_text(cx, &app), 3, "three favourites");
    act(cx, h, |w, cx| w.click("m-scrim", cx));
    assert!(!has(cx, h, "m-sheet-filters"), "closed by a tap beside it");
    // Favorites and a search with nothing: the list says which filter, and drops it.
    act(cx, h, |w, cx| {
        w.click("m-search", cx);
        w.input("zoom", cx);
    });
    assert_eq!(count_text(cx, &app), 0);
    act(cx, h, |w, cx| w.click("m-drop-filter", cx));
    assert_eq!(count_text(cx, &app), 1, "Zoom, once Favorites is off");
}

/// 78a, 78g: an item opened; its password copied (and the toast), shown, the 2FA code there;
/// the thin buttons leave while the item is open; back to the list.
#[gpui_kit::test]
fn item_opened_and_copied(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    let github = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s
            .entries
            .iter()
            .find(|e| e.name == "GitHub")
            .unwrap()
            .clone(),
        Phase::Unlock(_) => panic!(),
    });
    act(cx, h, |w, cx| w.click(format!("m-item-{}", github.id), cx));
    assert!(has(cx, h, "m-field-2fa"), "its 2FA code");
    assert!(!has(cx, h, "m-place"), "no thin buttons on an item");
    act(cx, h, |w, cx| w.click("m-copy-pass", cx));
    let clip = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert_eq!(clip, github.password);
    assert!(has(cx, h, "m-toast"));
    act(cx, h, |w, cx| w.click("m-reveal", cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => assert!(s.revealed),
        Phase::Unlock(_) => panic!(),
    });
    act(cx, h, |w, cx| w.click("m-back", cx));
    assert!(has(cx, h, "m-place"), "the thin buttons are back");
}

/// 78f: the place's sheet shows the vault's spaces; More › Lock Cleis closes the vault.
#[gpui_kit::test]
fn place_sheet_and_lock(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| w.click("m-place", cx));
    let sheet = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.sheet,
        Phase::Unlock(_) => None,
    });
    assert_eq!(sheet, Some(Sheet::Place));
    assert!(has(cx, h, "m-place-all"));
    act(cx, h, |w, cx| w.click("m-place-all", cx));
    act(cx, h, |w, cx| w.click("m-tab-More", cx));
    let tab = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.tab,
        Phase::Unlock(_) => Tab::Vault,
    });
    assert_eq!(tab, Tab::More);
    act(cx, h, |w, cx| w.click("m-lock", cx));
    assert!(app.read_with(cx, |a, _| matches!(a.phase, Phase::Unlock(_))));
}

fn entry(cx: &mut TestAppContext, app: &Entity<MobileApp>, name: &str) -> cleis_core::Entry {
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries.iter().find(|e| e.name == name).unwrap().clone(),
        Phase::Unlock(_) => panic!(),
    })
}

fn swiped(cx: &mut TestAppContext, app: &Entity<MobileApp>) -> Option<f32> {
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.swipe.map(|w| w.dx),
        Phase::Unlock(_) => panic!(),
    })
}

/// A row dragged sideways from its middle by `by` pixels.
fn swipe(cx: &mut TestAppContext, h: WindowHandle<Root>, id: &str, by: f32) {
    let id = id.to_owned();
    act(cx, h, move |w, cx| {
        // From the side it leaves, so that a long drag stays in the window.
        let b = w.find(id).bounds();
        let y = b.center().y;
        let x = if by > 0. {
            b.left() + px(30.)
        } else {
            b.right() - px(30.)
        };
        w.drag(gpui_kit::point(x, y), gpui_kit::point(x + px(by), y), cx);
    });
}

/// 78g / 78n: swiping a row left uncovers Password and Code, a tap copies; a full swipe right
/// makes a favorite (kept in the vault); a short drag falls back.
#[gpui_kit::test]
fn rows_swiped_to_their_actions(cx: &mut TestAppContext) {
    let (dir, h, app) = open(cx);
    unlock(cx, h, &app);
    let github = entry(cx, &app, "GitHub");
    let row = format!("m-item-{}", github.id);

    swipe(cx, h, &row, -100.);
    assert_eq!(swiped(cx, &app), Some(-140.), "rests on its two actions");
    assert!(has(cx, h, &format!("m-swipe-code-{}", github.id)));
    act(cx, h, |w, cx| {
        w.click(format!("m-swipe-password-{}", github.id), cx)
    });
    let clip = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert_eq!(clip, github.password);
    assert!(has(cx, h, "m-toast"));
    assert_eq!(swiped(cx, &app), None, "the row closed");

    swipe(cx, h, &row, 20.);
    assert_eq!(swiped(cx, &app), None, "a short drag falls back");
    assert!(
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.open.is_none(),
            Phase::Unlock(_) => false,
        }),
        "a drag does not open the item"
    );

    let figma = entry(cx, &app, "Figma");
    assert!(!figma.favorite);
    swipe(cx, h, &format!("m-item-{}", figma.id), 260.);
    assert!(entry(cx, &app, "Figma").favorite, "full swipe: favorite");
    assert_eq!(swiped(cx, &app), None);
    let path = dir.path().join("demo.cleis");
    let kept = cleis_store::LockedVault::open(&path)
        .unwrap()
        .unlock(cleis_mobile::demo::PASSWORD)
        .unwrap()
        .entries()
        .unwrap();
    assert!(kept.iter().any(|e| e.name == "Figma" && e.favorite), "kept");

    // A row left open: a tap closes it rather than opening the item.
    swipe(cx, h, &row, -100.);
    act(cx, h, |w, cx| w.click(row.clone(), cx));
    assert_eq!(swiped(cx, &app), None);
    assert!(app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.open.is_none(),
        Phase::Unlock(_) => false,
    }));
}

/// 78c: the Contacts list by letter, searched by company or number, a filter by label; a
/// contact opens with call, message, mail and map (what it lacks is dimmed and does nothing),
/// and its linked item opens in the Vault.
#[gpui_kit::test]
fn contacts_listed_searched_and_reached(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| w.click("m-tab-Contacts", cx));
    let shown = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, cx| match &a.phase {
            Phase::Main(s) => cleis_mobile::contacts::shown_contacts(
                s,
                s.contact_search.read(cx).value().as_ref(),
            )
            .into_iter()
            .map(|c| c.display_name())
            .collect::<Vec<_>>(),
            Phase::Unlock(_) => vec![],
        })
    };
    assert_eq!(shown(cx).len(), 8);
    assert_eq!(shown(cx)[0], "Anouk Bellamy", "by name");
    assert!(has(cx, h, "m-place"), "the thin buttons on the list");
    // By company, then by number.
    act(cx, h, |w, cx| {
        w.click("m-contact-search", cx);
        w.input("print", cx);
    });
    assert_eq!(shown(cx), ["Clara Fontaine"]);
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.input("0058", cx);
    });
    assert_eq!(shown(cx), ["Arno Elden"]);
    act(cx, h, |w, cx| {
        w.press("ctrl-a", cx);
        w.press("backspace", cx);
    });
    // One label from the filters' sheet.
    act(cx, h, |w, cx| w.click("m-filters", cx));
    assert!(has(cx, h, "m-sheet-filters"));
    act(cx, h, |w, cx| w.click("m-clabel-Client", cx));
    assert_eq!(shown(cx), ["Anouk Bellamy", "Nadia Petit"]);
    act(cx, h, |w, cx| {
        w.click("m-cfilters-clear", cx);
        w.click("m-scrim", cx);
    });
    // Clara: call, map; the linked item.
    let clara = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.contacts.iter().find(|c| c.given == "Clara").unwrap().id,
        Phase::Unlock(_) => unreachable!(),
    });
    act(cx, h, |w, cx| w.click(format!("m-contact-{clara}"), cx));
    assert!(has(cx, h, "m-contact-name"));
    assert!(!has(cx, h, "m-place"), "no thin buttons on a contact");
    act(cx, h, |w, cx| w.click("m-act-call", cx));
    assert_eq!(cx.opened_url().as_deref(), Some("tel:+33699001234"));
    act(cx, h, |w, cx| w.click("m-act-map", cx));
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("geo:0,0?q=12+Example+Street%2C+69002+Lyon")
    );
    let dropbox = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries.iter().find(|e| e.name == "Dropbox").unwrap().id,
        Phase::Unlock(_) => unreachable!(),
    });
    act(cx, h, |w, cx| w.click(format!("m-clink-{dropbox}"), cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert_eq!(s.tab, Tab::Vault);
            assert_eq!(s.open, Some(dropbox));
        }
        Phase::Unlock(_) => unreachable!(),
    });
    // Back in Contacts, Clara is still open; the bank has no number: call does nothing.
    act(cx, h, |w, cx| w.click("m-tab-Contacts", cx));
    act(cx, h, |w, cx| w.click("m-contact-back", cx));
    let bank = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            s.contacts
                .iter()
                .find(|c| c.company == "Example Bank")
                .unwrap()
                .id
        }
        Phase::Unlock(_) => unreachable!(),
    });
    act(cx, h, |w, cx| w.click(format!("m-contact-{bank}"), cx));
    act(cx, h, |w, cx| w.click("m-act-call", cx));
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("geo:0,0?q=12+Example+Street%2C+69002+Lyon"),
        "nothing opened"
    );
    act(cx, h, |w, cx| w.click("m-act-mail", cx));
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("mailto:accounts@example-bank.com")
    );
}

/// 78n: More › Swipe actions; the Vault's left side changed (Copy username added first, Code
/// taken off), kept in the vault's preferences and used by the rows; a contact row swiped left
/// calls; with full swipe off, a long swipe rests on the actions; Reset brings the defaults.
#[gpui_kit::test]
fn swipe_actions_chosen_in_settings(cx: &mut TestAppContext) {
    let (dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| {
        w.click("m-tab-More", cx);
        w.click("m-more-swipe", cx);
    });
    assert!(has(cx, h, "m-swipe-tab-vault"));
    act(cx, h, |w, cx| w.click("m-swipe-tab-vault", cx));
    assert!(has(cx, h, "m-swipe-preview"));
    assert!(has(cx, h, "m-act-line-password") && has(cx, h, "m-act-line-code"));
    // Copy username added, moved first; Code removed.
    act(cx, h, |w, cx| w.click("m-act-add", cx));
    assert!(has(cx, h, "m-sheet-pick"));
    act(cx, h, |w, cx| w.click("m-pick-username", cx));
    act(cx, h, |w, cx| w.click("m-act-up-username", cx));
    act(cx, h, |w, cx| w.click("m-act-up-username", cx));
    act(cx, h, |w, cx| w.click("m-act-remove-code", cx));
    let left = |cx: &mut TestAppContext| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => s.prefs.swipe.vault.left.clone(),
            Phase::Unlock(_) => vec![],
        })
    };
    assert_eq!(left(cx), ["username", "password"]);
    assert!(!has(cx, h, "m-act-add") || left(cx).len() < 3);
    // Kept in the vault: read again from the file.
    let saved = cleis_store::LockedVault::open(&dir.path().join("demo.cleis"))
        .and_then(|l| l.unlock(cleis_mobile::demo::PASSWORD))
        .unwrap()
        .preferences()
        .unwrap();
    assert_eq!(saved.swipe.vault.left, ["username", "password"]);
    // The Vault's rows follow: GitHub swiped left shows Username then Password, no Code.
    act(cx, h, |w, cx| w.click("m-tab-Vault", cx));
    let github = entry(cx, &app, "GitHub");
    swipe(cx, h, &format!("m-item-{}", github.id), -100.);
    assert!(has(cx, h, &format!("m-swipe-username-{}", github.id)));
    assert!(!has(cx, h, &format!("m-swipe-code-{}", github.id)));
    act(cx, h, |w, cx| {
        w.click(format!("m-swipe-username-{}", github.id), cx)
    });
    let clip = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(clip.as_deref(), Some("lea@example-studio.com"));
    // A contact: swiped left, Call.
    act(cx, h, |w, cx| w.click("m-tab-Contacts", cx));
    let clara = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.contacts.iter().find(|c| c.given == "Clara").unwrap().id,
        Phase::Unlock(_) => unreachable!(),
    });
    swipe(cx, h, &format!("m-contact-{clara}"), -100.);
    act(cx, h, |w, cx| w.click(format!("m-swipe-call-{clara}"), cx));
    assert_eq!(cx.opened_url().as_deref(), Some("tel:+33699001234"));
    // Full swipe off: a long swipe rests on the actions instead.
    // More keeps the page last open (the Vault's actions): back to the tabs' list.
    act(cx, h, |w, cx| w.click("m-tab-More", cx));
    assert!(has(cx, h, "m-swipe-reset"));
    act(cx, h, |w, cx| {
        w.click("m-page-back", cx);
        w.click("m-swipe-full", cx);
    });
    act(cx, h, |w, cx| w.click("m-tab-Contacts", cx));
    swipe(cx, h, &format!("m-contact-{clara}"), 300.);
    assert_eq!(swiped(cx, &app), Some(70.), "rests on Favorite");
    act(cx, h, |w, cx| {
        w.click(format!("m-swipe-favorite-{clara}"), cx)
    });
    // Reset: the Vault's defaults back.
    act(cx, h, |w, cx| {
        w.click("m-tab-More", cx);
        w.click("m-swipe-tab-vault", cx);
        w.click("m-swipe-reset", cx);
    });
    assert_eq!(left(cx), ["password", "code"]);
}
