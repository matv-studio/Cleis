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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => 0,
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
        Phase::Welcome(_) | Phase::Added(_) => panic!("no vault"),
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => panic!(),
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => panic!(),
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => None,
    });
    assert_eq!(sheet, Some(Sheet::Place));
    assert!(has(cx, h, "m-place-all"));
    act(cx, h, |w, cx| w.click("m-place-all", cx));
    act(cx, h, |w, cx| w.click("m-tab-More", cx));
    let tab = app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.tab,
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => Tab::Vault,
    });
    assert_eq!(tab, Tab::More);
    act(cx, h, |w, cx| w.click("m-lock", cx));
    assert!(app.read_with(cx, |a, _| matches!(a.phase, Phase::Unlock(_))));
}

fn entry(cx: &mut TestAppContext, app: &Entity<MobileApp>, name: &str) -> cleis_core::Entry {
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.entries.iter().find(|e| e.name == name).unwrap().clone(),
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => panic!(),
    })
}

fn swiped(cx: &mut TestAppContext, app: &Entity<MobileApp>) -> Option<f32> {
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => s.swipe.map(|w| w.dx),
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => panic!(),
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
            Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => false,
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => false,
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
            Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => vec![],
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => unreachable!(),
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => unreachable!(),
    });
    act(cx, h, |w, cx| w.click(format!("m-clink-{dropbox}"), cx));
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => {
            assert_eq!(s.tab, Tab::Vault);
            assert_eq!(s.open, Some(dropbox));
        }
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => unreachable!(),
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => unreachable!(),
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
            Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => vec![],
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
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => unreachable!(),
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

fn session<R>(
    cx: &mut TestAppContext,
    app: &Entity<MobileApp>,
    f: impl FnOnce(&cleis_mobile::app::Session) -> R,
) -> R {
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => f(s),
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => panic!("locked"),
    })
}

/// 78c, 78j: the day's events and tasks under the week; another day tapped; the next week by a
/// sideways swipe; Week and Month; an event (join the call, its place in the maps); a task
/// ticked; My tasks by when, a task moved to tomorrow by a swipe; a calendar hidden from the
/// place button, tasks from Filters.
#[gpui_kit::test]
fn calendar_days_events_and_tasks(cx: &mut TestAppContext) {
    use cleis_mobile::calendar::{CalView, Opened, TaskSpan, calendars, day_events, day_tasks};
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| w.click("m-tab-Calendar", cx));
    let today = session(cx, &app, |s| s.today);
    let titles = |cx: &mut TestAppContext, day: i64| {
        app.read_with(cx, |a, _| match &a.phase {
            Phase::Main(s) => {
                let cals = calendars(s, &a.tokens);
                day_events(s, &cals, day)
                    .iter()
                    .map(|e| e.title.clone())
                    .collect::<Vec<_>>()
            }
            Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => vec![],
        })
    };
    assert_eq!(
        titles(cx, today),
        [
            "Shoot day: Spring campaign",
            "Call with Example Print",
            "Colour grading review"
        ]
    );
    assert!(has(cx, h, "m-place"), "calendars and filters on the tab");
    assert_eq!(session(cx, &app, |s| day_tasks(s, today).len()), 3);
    // Tomorrow tapped in the week: the stand-up (every weekday).
    act(cx, h, |w, cx| w.click(format!("m-day-{}", today + 1), cx));
    assert_eq!(session(cx, &app, |s| s.cal.day), today + 1);
    // The next week, by a swipe over the week.
    act(cx, h, |w, cx| {
        let b = w.find("m-week").bounds();
        let y = b.center().y;
        w.drag(
            gpui_kit::point(b.right() - px(20.), y),
            gpui_kit::point(b.left() + px(40.), y),
            cx,
        );
    });
    assert_eq!(session(cx, &app, |s| s.cal.day), today + 8);
    act(cx, h, |w, cx| w.click(format!("m-day-{}", today + 8), cx));
    assert!(titles(cx, today + 8).contains(&"Delivery: Example Films teaser".to_owned()));
    // Week and Month.
    act(cx, h, |w, cx| w.click("m-cal-view-week", cx));
    assert_eq!(session(cx, &app, |s| s.cal.view), CalView::Week);
    assert!(has(cx, h, "m-week-area"));
    act(cx, h, |w, cx| w.click("m-cal-view-month", cx));
    assert!(has(cx, h, &format!("m-mday-{}", today + 8)));
    // (Eight days later may be the next month: back to today's.)
    app.update(cx, |a, cx| {
        if let Phase::Main(s) = &mut a.phase {
            s.cal.day = today;
        }
        cx.notify();
    });
    cx.run_until_parked();
    assert!(has(cx, h, &format!("m-mday-{today}")));
    act(cx, h, |w, cx| w.click(format!("m-mday-{today}"), cx));
    assert_eq!(session(cx, &app, |s| s.cal.day), today);
    // An event: the call joined; the shoot's place opened in the maps.
    let (call, shoot) = session(cx, &app, |s| {
        let id = |t: &str| s.events.iter().find(|e| e.title == t).unwrap().id;
        (
            id("Call with Example Print"),
            id("Shoot day: Spring campaign"),
        )
    });
    act(cx, h, |w, cx| w.click(format!("m-event-{call}"), cx));
    assert!(has(cx, h, "m-event-title"));
    assert!(!has(cx, h, "m-place"), "no thin buttons on an event");
    act(cx, h, |w, cx| w.click("m-ev-join", cx));
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://teams.example-studio.com/l/meetup-join/demo")
    );
    act(cx, h, |w, cx| w.click("m-event-back", cx));
    act(cx, h, |w, cx| w.click(format!("m-event-{shoot}"), cx));
    act(cx, h, |w, cx| w.click("m-ev-place", cx));
    assert_eq!(cx.opened_url().as_deref(), Some("geo:0,0?q=Studio+2"));
    act(cx, h, |w, cx| w.click("m-event-back", cx));
    // A task ticked from the day, kept in the vault.
    act(cx, h, |w, cx| w.click("m-cal-view-day", cx));
    let venue = session(cx, &app, |s| {
        s.tasks
            .iter()
            .find(|x| x.title == "Book the venue")
            .unwrap()
            .id
    });
    act(cx, h, |w, cx| w.click(format!("m-tick-{venue}"), cx));
    let done = session(cx, &app, |s| {
        s.vault
            .tasks()
            .unwrap()
            .into_iter()
            .find(|x| x.id == venue)
            .unwrap()
            .done
    });
    assert!(done.is_some(), "ticked and saved");
    assert_eq!(
        session(cx, &app, |s| s.cal.open),
        None,
        "the box only ticks"
    );
    act(cx, h, |w, cx| w.click(format!("m-tick-{venue}"), cx));
    // My tasks: overdue, today, no date; a task moved to tomorrow by a full swipe left.
    act(cx, h, |w, cx| w.click("m-my-tasks", cx));
    assert_eq!(session(cx, &app, |s| s.cal.my_tasks), Some(TaskSpan::Today));
    assert!(has(cx, h, "m-tgroup-overdue"));
    assert!(has(cx, h, "m-tgroup-none"));
    swipe(cx, h, &format!("m-task-{venue}"), -340.);
    let day = session(cx, &app, |s| {
        s.vault
            .tasks()
            .unwrap()
            .into_iter()
            .find(|x| x.id == venue)
            .unwrap()
            .day
    });
    assert_eq!(day, Some(today + 1), "moved to tomorrow");
    act(cx, h, |w, cx| w.click("m-tasks-span-week", cx));
    assert!(has(cx, h, &format!("m-tgroup-day-{}", today + 1)));
    // A task opened: a subtask ticked.
    act(cx, h, |w, cx| w.click(format!("m-task-{venue}"), cx));
    assert_eq!(session(cx, &app, |s| s.cal.open), Some(Opened::Task(venue)));
    act(cx, h, |w, cx| w.click("m-task-back", cx));
    act(cx, h, |w, cx| w.click("m-tasks-back", cx));
    // Example Studio hidden: the call is gone; tasks hidden from Filters.
    act(cx, h, |w, cx| {
        w.click("m-place", cx);
        w.click("m-calp-ms:studio@example-studio.com:studio", cx);
        w.click("m-scrim", cx);
    });
    assert_eq!(
        titles(cx, today),
        ["Shoot day: Spring campaign", "Colour grading review"]
    );
    act(cx, h, |w, cx| {
        w.click("m-filters", cx);
        w.click("m-calf-tasks", cx);
        w.click("m-scrim", cx);
    });
    assert_eq!(session(cx, &app, |s| day_tasks(s, today).len()), 0);
    assert_eq!(session(cx, &app, |s| s.cal.filters()), 1);
}

/// 78c "New event": a title, the hours from their sheet, a person; added to My calendar and
/// saved; edited (the title), then deleted. A new task from My tasks; a task moved to a date
/// by its swipe action (the date sheet).
#[gpui_kit::test]
fn events_and_tasks_made_edited_and_deleted(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| {
        w.click("m-tab-Calendar", cx);
        w.click("m-cal-new", cx);
    });
    assert!(has(cx, h, "m-form-name"));
    assert!(!has(cx, h, "m-place"), "no thin buttons on the form");
    // Nothing saved without a title.
    act(cx, h, |w, cx| w.click("m-form-save", cx));
    assert!(has(cx, h, "m-form-name"));
    act(cx, h, |w, cx| {
        w.click("m-form-title", cx);
        w.input("Visit Example Print", cx);
        w.click("m-form-start", cx);
        w.click("m-pick-h-14", cx);
        w.click("m-pick-m-15", cx);
        w.click("m-pick-done", cx);
        w.click("m-form-people", cx);
    });
    let clara = session(cx, &app, |s| {
        s.contacts.iter().find(|c| c.given == "Clara").unwrap().id
    });
    act(cx, h, |w, cx| {
        w.click(format!("m-pick-person-{clara}"), cx);
        w.click("m-pick-people-done", cx);
        w.click("m-form-save", cx);
    });
    let saved = session(cx, &app, |s| {
        s.vault
            .events()
            .unwrap()
            .into_iter()
            .find(|e| e.title == "Visit Example Print")
    })
    .expect("saved in the vault");
    assert_eq!(saved.start, Some(14 * 60 + 15));
    assert_eq!(saved.end, Some(15 * 60 + 15), "the end follows the start");
    assert_eq!(saved.people, [cleis_core::work::Person::Contact(clara)]);
    assert!(saved.outside.is_none(), "in My calendar");
    assert!(session(cx, &app, |s| s.form.is_none()));
    // Edited from its screen.
    act(cx, h, |w, cx| {
        w.click(format!("m-event-{}", saved.id), cx);
        w.click("m-edit", cx);
        w.click("m-form-title", cx);
        w.press("ctrl-a", cx);
        w.input("Visit Example Print, Lyon", cx);
        w.click("m-form-save", cx);
    });
    let title = session(cx, &app, |s| {
        s.vault
            .events()
            .unwrap()
            .into_iter()
            .find(|e| e.id == saved.id)
            .unwrap()
            .title
    });
    assert_eq!(title, "Visit Example Print, Lyon");
    // Deleted.
    act(cx, h, |w, cx| {
        w.click("m-edit", cx);
        w.click("m-form-delete", cx);
    });
    assert!(session(cx, &app, |s| {
        s.vault.events().unwrap().iter().all(|e| e.id != saved.id)
    }));
    assert_eq!(session(cx, &app, |s| s.cal.open), None);
    // A new task from My tasks: today.
    act(cx, h, |w, cx| {
        w.click("m-my-tasks", cx);
        w.click("m-cal-new", cx);
        w.click("m-form-title", cx);
        w.input("Call the printer", cx);
        w.click("m-form-save", cx);
    });
    let (task, today) = session(cx, &app, |s| {
        (
            s.vault
                .tasks()
                .unwrap()
                .into_iter()
                .find(|x| x.title == "Call the printer")
                .expect("saved"),
            s.today,
        )
    });
    assert_eq!(task.day, Some(today));
    // Moved to a date: its swipe action opens the date sheet (left side: Tomorrow, Date…).
    swipe(cx, h, &format!("m-task-{}", task.id), -150.);
    act(cx, h, |w, cx| {
        w.click(format!("m-swipe-date-{}", task.id), cx)
    });
    assert!(has(cx, h, "m-sheet-form"));
    act(cx, h, |w, cx| {
        w.click("m-pick-next", cx);
    });
    let (y, m, _) = cleis_core::work::ymd(today);
    let n = y * 12 + i64::from(m);
    let next = cleis_core::work::days(n.div_euclid(12), n.rem_euclid(12) as u32 + 1, 10);
    act(cx, h, |w, cx| w.click(format!("m-pick-day-{next}"), cx));
    let day = session(cx, &app, |s| {
        s.vault
            .tasks()
            .unwrap()
            .into_iter()
            .find(|x| x.id == task.id)
            .unwrap()
            .day
    });
    assert_eq!(day, Some(next));
}

/// A stand-in for Microsoft's sign-in and the OneDrive app folder: `/token`, the vault's item
/// and its content (`If-Match` checked against the eTag).
struct FakeDrive {
    base: String,
    file: std::sync::Arc<std::sync::Mutex<(Vec<u8>, u32)>>,
}

fn fake_drive(bytes: Vec<u8>) -> FakeDrive {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let file = std::sync::Arc::new(std::sync::Mutex::new((bytes, 1u32)));
    let state = file.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let mut length = 0usize;
            let mut if_match = None;
            let mut if_none = false;
            loop {
                let mut h = String::new();
                if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
                    break;
                }
                let (k, v) = h.split_once(':').unwrap_or((&h, ""));
                match k.trim().to_ascii_lowercase().as_str() {
                    "content-length" => length = v.trim().parse().unwrap_or(0),
                    "if-match" => if_match = Some(v.trim().to_owned()),
                    "if-none-match" => if_none = true,
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            let mut parts = line.split_whitespace();
            let method = parts.next().unwrap_or("").to_owned();
            let target = parts.next().unwrap_or("").to_owned();
            let mut f = state.lock().unwrap();
            let etag = format!("\"v{}\"", f.1);
            let (status, ctype, out): (u16, &str, Vec<u8>) = if method == "POST"
                && target.ends_with("/token")
            {
                let claims =
                    data_encoding::BASE64URL_NOPAD.encode(br#"{"email":"lea@example-studio.com"}"#);
                let json = format!(
                    r#"{{"access_token":"tok","refresh_token":"ref","expires_in":3600,"id_token":"e30.{claims}.sig"}}"#
                );
                (200, "application/json", json.into_bytes())
            } else if method == "GET" && target.ends_with("approot:/vault.cleis") {
                let json = format!(r#"{{"eTag":{}}}"#, serde_json::json!(etag));
                (200, "application/json", json.into_bytes())
            } else if method == "GET" && target.ends_with("approot:/vault.cleis:/content") {
                (200, "application/octet-stream", f.0.clone())
            } else if method == "PUT" && target.ends_with("approot:/vault.cleis:/content") {
                if if_match.as_deref().is_some_and(|m| m != etag) || if_none {
                    (412, "application/json", b"{}".to_vec())
                } else {
                    f.0 = body;
                    f.1 += 1;
                    (200, "application/json", b"{}".to_vec())
                }
            } else {
                (404, "application/json", b"{}".to_vec())
            };
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                out.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&out);
        }
    });
    FakeDrive { base, file }
}

/// The browser's answer to the sign-in page: the code sent to the phone's loopback address.
fn browser_answers(url: &str) {
    use std::io::{Read, Write};
    let query = url.split_once('?').unwrap().1;
    let param = |k: &str| {
        query
            .split('&')
            .find_map(|kv| kv.strip_prefix(&format!("{k}=")))
            .unwrap()
            .to_owned()
    };
    let redirect = param("redirect_uri")
        .replace("%3A", ":")
        .replace("%2F", "/");
    let state = param("state");
    let host = redirect
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned();
    std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(&host).unwrap();
        let _ = s.write_all(
            format!("GET /?code=abc&state={state} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes(),
        );
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
    });
}

fn open_vault_bytes(bytes: &[u8]) -> cleis_store::Vault {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("copy.cleis");
    std::fs::write(&p, bytes).unwrap();
    let v = cleis_store::LockedVault::open(&p)
        .and_then(|l| l.unlock(cleis_mobile::demo::PASSWORD))
        .unwrap();
    std::mem::forget(dir);
    v
}

/// 78d, 78k: the first launch opens the vault the computers keep in OneDrive (sign-in in the
/// browser, the file read from Cleis' folder), the password opens it; a change on the phone is
/// sent to the place, one made on a computer comes back to the phone.
#[gpui_kit::test]
fn vault_opened_from_onedrive_and_synced(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let computer = dir.path().join("computer.cleis");
    cleis_mobile::demo::create(&computer).unwrap();
    let drive = fake_drive(std::fs::read(&computer).unwrap());
    let phone = dir.path().join("phone").join("vault.cleis");
    std::fs::create_dir_all(phone.parent().unwrap()).unwrap();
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
        let path = phone.clone();
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| MobileApp::new(path.clone(), window, cx))
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    });
    cx.run_until_parked();
    assert!(has(cx, h, "m-welcome-title"), "the first launch");
    let base = drive.base.clone();
    app.update(cx, |a, _| {
        a.hosts = cleis_places::cloud::CloudHosts::stand_in(&base)
    });
    // The browser answers before the phone waits for it (the test executor runs one thread).
    cx.update_window(h.into(), |_, w, cx| w.click("m-open-onedrive", cx))
        .unwrap();
    let url = cx.opened_url().expect("the sign-in page");
    assert!(url.starts_with(&format!("{base}/authorize")));
    browser_answers(&url);
    for _ in 0..100 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Unlock(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(phone.exists(), "the vault read from the place");
    let note = app.read_with(cx, |a, _| match &a.phase {
        Phase::Unlock(u) => u.note.as_ref().map(|n| n.to_string()),
        _ => None,
    });
    assert_eq!(
        note.as_deref(),
        Some("From OneDrive · lea@example-studio.com")
    );
    unlock(cx, h, &app);
    cx.run_until_parked();
    let place = session(cx, &app, |s| s.kept_at.clone()).expect("synced with the place");
    assert_eq!(place.last_error, None);
    // A favorite made on the phone goes to the place (the first sync may have sent the phone's
    // own settings already).
    let before = drive.file.lock().unwrap().1;
    let github = entry(cx, &app, "GitHub");
    swipe(cx, h, &format!("m-item-{}", github.id), 340.);
    assert!(session(cx, &app, |s| s.dirty));
    app.update(cx, |a, cx| a.sync_place(cx));
    cx.run_until_parked();
    let sent = drive.file.lock().unwrap().clone();
    assert_eq!(sent.1, before + 1, "written once");
    let on_place = open_vault_bytes(&sent.0);
    let fav = on_place
        .entries()
        .unwrap()
        .into_iter()
        .find(|e| e.id == github.id)
        .unwrap()
        .favorite;
    assert_eq!(fav, !github.favorite);
    // A computer renames an item: the phone gets it at its next sync.
    let mut renamed = on_place
        .entries()
        .unwrap()
        .into_iter()
        .find(|e| e.name == "Notion")
        .unwrap();
    renamed.name = "Notion (team)".into();
    renamed.touch(None);
    on_place.put_entry(&renamed).unwrap();
    let path = on_place.path().unwrap();
    drop(on_place);
    {
        let mut f = drive.file.lock().unwrap();
        f.0 = std::fs::read(path).unwrap();
        f.1 += 1;
    }
    app.update(cx, |a, cx| a.sync_place(cx));
    cx.run_until_parked();
    assert!(
        session(cx, &app, |s| s
            .entries
            .iter()
            .any(|e| e.name == "Notion (team)")),
        "received from the place"
    );
    // 78k: the same item changed on the phone (username, password) and on a computer
    // (password, notes) before they meet: the username and the notes merged, the password
    // asked; the phone's kept.
    let figma = entry(cx, &app, "Figma");
    act(cx, h, |w, cx| w.click(format!("m-item-{}", figma.id), cx));
    act(cx, h, |w, cx| w.click("m-edit-item", cx));
    act(cx, h, |w, cx| {
        w.click("m-edit-user-box", cx);
        w.input(".phone", cx);
        w.click("m-edit-pass-box", cx);
        w.input("-phone", cx);
        w.click("m-edit-save", cx);
    });
    let on_place = open_vault_bytes(&drive.file.lock().unwrap().0);
    let mut theirs = on_place
        .entries()
        .unwrap()
        .into_iter()
        .find(|e| e.id == figma.id)
        .unwrap();
    theirs.set_password("Figma-from-the-computer".into(), None);
    theirs.notes = "Workspace admin: Lea".into();
    theirs.touch(None);
    theirs.updated += 5;
    on_place.put_entry(&theirs).unwrap();
    let path = on_place.path().unwrap();
    drop(on_place);
    {
        let mut f = drive.file.lock().unwrap();
        f.0 = std::fs::read(path).unwrap();
        f.1 += 1;
    }
    app.update(cx, |a, cx| a.sync_place(cx));
    cx.run_until_parked();
    let now = entry(cx, &app, "Figma");
    assert_eq!(
        now.username,
        format!("{}.phone", figma.username),
        "the phone's change kept"
    );
    assert_eq!(
        now.notes, "Workspace admin: Lea",
        "the computer's change kept"
    );
    assert!(has(cx, h, "m-conflict-banner"), "the password asked");
    act(cx, h, |w, cx| w.click("m-conflict-banner", cx));
    act(cx, h, |w, cx| w.click("m-conflict-password-mine", cx));
    act(cx, h, |w, cx| w.click("m-conflict-keep", cx));
    assert_eq!(
        entry(cx, &app, "Figma").password,
        format!("{}-phone", figma.password)
    );
    assert!(session(cx, &app, |s| s.conflicts.is_empty()));
    assert!(!has(cx, h, "m-conflict-banner"));
    act(cx, h, |w, cx| w.click("m-back", cx));

    // More › Sync says where and when.
    act(cx, h, |w, cx| {
        w.click("m-tab-More", cx);
        w.click("m-more-sync", cx);
    });
    assert!(has(cx, h, "m-sync-when"));
    act(cx, h, |w, cx| w.click("m-sync-stop", cx));
    assert!(session(cx, &app, |s| s.kept_at.is_none()));
    assert!(!cleis_mobile::places::config_path(&phone).exists());
}

fn session_of<T>(
    cx: &mut TestAppContext,
    app: &Entity<MobileApp>,
    f: impl FnOnce(&cleis_mobile::app::Session) -> T,
) -> T {
    app.read_with(cx, |a, _| match &a.phase {
        Phase::Main(s) => f(s),
        Phase::Unlock(_) | Phase::Welcome(_) | Phase::Added(_) => panic!("not open"),
    })
}

/// 78g "Edit", 78b "New item": an item's username changed and saved in the vault; a new item
/// made with a generated password; a 2FA key that cannot be read is said and nothing is
/// written; "Add a field" adds a column of the vault, kept with the item.
#[gpui_kit::test]
fn items_edited_and_made(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    let github = entry(cx, &app, "GitHub");
    act(cx, h, |w, cx| w.click(format!("m-item-{}", github.id), cx));
    act(cx, h, |w, cx| w.click("m-edit-item", cx));
    assert!(has(cx, h, "m-edit-title"));
    assert!(!has(cx, h, "m-place"), "no thin buttons on a form");
    act(cx, h, |w, cx| {
        w.click("m-edit-user-box", cx);
        w.input("x", cx);
        w.click("m-edit-save", cx);
    });
    let saved = entry(cx, &app, "GitHub");
    assert_eq!(saved.username, format!("{}x", github.username));
    let stored = session_of(cx, &app, |s| {
        s.vault
            .entries()
            .unwrap()
            .into_iter()
            .find(|e| e.id == github.id)
            .unwrap()
    });
    assert_eq!(stored.username, saved.username, "written in the vault");
    assert!(has(cx, h, "m-item-name"), "back on the item");

    // A new item, its password from the generator.
    act(cx, h, |w, cx| w.click("m-back", cx));
    act(cx, h, |w, cx| w.click("m-new-item", cx));
    act(cx, h, |w, cx| {
        w.click("m-edit-name-box", cx);
        w.input("Example Print", cx);
        w.click("m-edit-generate", cx);
    });
    assert!(has(cx, h, "m-sheet-generator"));
    act(cx, h, |w, cx| w.click("m-gen-longer", cx));
    let generated = session_of(cx, &app, |s| s.edit.as_ref().unwrap().generated.clone());
    assert_eq!(generated.chars().count(), 21);
    act(cx, h, |w, cx| w.click("m-gen-use", cx));
    // A 2FA key that is not one: said, nothing written.
    act(cx, h, |w, cx| w.click("m-edit-add-field", cx));
    act(cx, h, |w, cx| w.click("m-add-totp", cx));
    act(cx, h, |w, cx| {
        w.click("m-edit-totp-box", cx);
        w.input("not a key!", cx);
        w.click("m-edit-save", cx);
    });
    assert!(has(cx, h, "m-edit-error"));
    assert!(session_of(cx, &app, |s| !s
        .entries
        .iter()
        .any(|e| e.name == "Example Print")));
    act(cx, h, |w, cx| {
        w.click("m-edit-totp-box", cx);
        for _ in 0..10 {
            w.press("backspace", cx);
        }
        w.input("JBSWY3DPEHPK3PXP", cx);
    });
    // A field of its own (a new column of the vault).
    act(cx, h, |w, cx| w.click("m-edit-add-field", cx));
    act(cx, h, |w, cx| {
        w.click("m-add-new-name", cx);
        w.input("Account number", cx);
        w.click("m-add-new", cx);
    });
    let col = session_of(cx, &app, |s| s.edit.as_ref().unwrap().cols[0].0.id.clone());
    act(cx, h, |w, cx| {
        w.click(format!("m-edit-col-{}-box", col.0), cx);
        w.input("990012", cx);
        w.click("m-edit-save", cx);
    });
    let made = entry(cx, &app, "Example Print");
    assert_eq!(made.password, generated);
    assert!(made.totp.is_some());
    assert_eq!(
        made.fields.get(&col),
        Some(&cleis_core::column::Value::Text("990012".into()))
    );
    assert!(has(cx, h, &format!("m-col-{}", col.0)), "shown on its page");
}

/// 78g "Long press": a row held still opens its menu; the password copied from it; the item
/// moved to the trash (gone from the list, in the vault's trash); its history restores an
/// earlier password.
#[gpui_kit::test]
fn long_press_menu_and_history(cx: &mut TestAppContext) {
    use gpui_kit::test::TestEventExt;
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    let figma = entry(cx, &app, "Figma");
    let row = format!("m-item-{}", figma.id);
    let r = row.clone();
    act(cx, h, move |w, cx| {
        let c = w.find(r).bounds().center();
        w.pointer_down(c, gpui_kit::MouseButton::Left, cx);
    });
    cx.executor()
        .advance_clock(cleis_mobile::swipe::HOLD + std::time::Duration::from_millis(50));
    cx.run_until_parked();
    assert!(has(cx, h, "m-hold-menu"), "the menu of a long press");
    let r = row.clone();
    act(cx, h, move |w, cx| {
        let c = w.find(r).bounds().center();
        w.pointer_up(c, gpui_kit::MouseButton::Left, cx);
    });
    assert!(
        session_of(cx, &app, |s| s.open.is_none()),
        "lifting does not open the item"
    );
    act(cx, h, |w, cx| w.click("m-hold-password", cx));
    let clip = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert_eq!(clip, figma.password);

    // History: a password changed, the earlier one restored.
    act(cx, h, |w, cx| w.click(format!("m-item-{}", figma.id), cx));
    act(cx, h, |w, cx| w.click("m-edit-item", cx));
    act(cx, h, |w, cx| {
        w.click("m-edit-pass-box", cx);
        w.input("-2", cx);
        w.click("m-edit-save", cx);
    });
    assert_eq!(
        entry(cx, &app, "Figma").password,
        format!("{}-2", figma.password)
    );
    act(cx, h, |w, cx| w.click("m-history", cx));
    act(cx, h, |w, cx| w.click("m-restore-0", cx));
    assert_eq!(entry(cx, &app, "Figma").password, figma.password);
    act(cx, h, |w, cx| w.click("m-hist-back", cx));
    act(cx, h, |w, cx| w.click("m-back", cx));

    // To the trash, from the menu (the computer's right-click opens it too).
    act(cx, h, |w, cx| w.right_click(row.clone(), cx));
    act(cx, h, |w, cx| w.click("m-hold-trash", cx));
    assert!(session_of(cx, &app, |s| !s
        .entries
        .iter()
        .any(|e| e.id == figma.id)));
    let trashed = session_of(cx, &app, |s| s.vault.trashed_entries().unwrap());
    assert!(trashed.iter().any(|e| e.id == figma.id));
}

/// 78a "Search everywhere": the Vault's search finds contacts too; one opens in Contacts.
/// 78d Health: the shared password on one line; an item opened from it in the Vault.
#[gpui_kit::test]
fn search_everywhere_and_health(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| {
        w.click("m-search", cx);
        w.input("clara", cx);
    });
    let clara = session_of(cx, &app, |s| {
        s.contacts.iter().find(|c| c.given == "Clara").unwrap().id
    });
    act(cx, h, |w, cx| {
        w.click(format!("m-found-contact-{clara}"), cx)
    });
    assert!(session_of(cx, &app, |s| s.tab == Tab::Contacts
        && s.contact_open == Some(clara)));

    act(cx, h, |w, cx| w.click("m-tab-More", cx));
    act(cx, h, |w, cx| w.click("m-more-health", cx));
    act(cx, h, |w, cx| w.click("m-health-reused", cx));
    let slack = entry(cx, &app, "Slack");
    let notion = entry(cx, &app, "Notion");
    let first = [slack.id, notion.id]
        .into_iter()
        .find(|id| has(cx, h, &format!("m-health-item-{id}")))
        .expect("the shared password listed");
    let lines = [slack.id, notion.id]
        .into_iter()
        .filter(|id| has(cx, h, &format!("m-health-item-{id}")))
        .count();
    assert_eq!(lines, 1, "one line for the two items");
    act(cx, h, |w, cx| w.click("m-health-weak", cx));
    let wifi = entry(cx, &app, "Wi-Fi studio");
    act(cx, h, |w, cx| {
        w.click(format!("m-health-item-{}", wifi.id), cx)
    });
    assert!(session_of(cx, &app, |s| s.tab == Tab::Vault && s.open == Some(wifi.id)));
    assert!(has(cx, h, "m-item-health"), "its weakness said on the item");
    let _ = first;
}

/// 78k Security, 78d Appearance: the phone's own settings, kept beside the vault (never in the
/// synced preferences); the clipboard's delay said when a password is copied; the light theme;
/// "Forget this phone" erases the vault and comes back to the first launch.
#[gpui_kit::test]
fn phone_settings_and_forget(cx: &mut TestAppContext) {
    let (dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| w.click("m-tab-More", cx));
    act(cx, h, |w, cx| w.click("m-more-security", cx));
    act(cx, h, |w, cx| w.click("m-sec-clear", cx));
    act(cx, h, |w, cx| w.click("m-clear-1", cx));
    assert_eq!(app.read_with(cx, |a, _| a.phone.clear_after), Some(60));
    let kept = std::fs::read_to_string(dir.path().join("demo.cleis.phone.json")).unwrap();
    assert!(kept.contains("\"clear_after\": 60"));
    act(cx, h, |w, cx| w.click("m-sec-lock", cx));
    act(cx, h, |w, cx| w.click("m-lock-2", cx));
    assert_eq!(app.read_with(cx, |a, _| a.phone.lock_after), Some(300));
    act(cx, h, |w, cx| w.click("m-sec-secure", cx));
    assert!(!app.read_with(cx, |a, _| a.phone.secure));

    act(cx, h, |w, cx| w.click("m-sec-back", cx));
    act(cx, h, |w, cx| w.click("m-more-appearance", cx));
    act(cx, h, |w, cx| w.click("m-look-2", cx));
    assert!(app.read_with(cx, |a, _| a.tokens.light));
    act(cx, h, |w, cx| w.click("m-look-back", cx));

    // 78d Language: French at once, kept on this phone, back to English.
    act(cx, h, |w, cx| w.click("m-more-language", cx));
    act(cx, h, |w, cx| w.click("m-lang-fr", cx));
    assert_eq!(app.read_with(cx, |a, _| a.phone.lang.clone()), "fr");
    assert_eq!(cleis_mobile::i18n::tr("Lock Cleis"), "Verrouiller Cleis");
    let kept = std::fs::read_to_string(dir.path().join("demo.cleis.phone.json")).unwrap();
    assert!(kept.contains("\"lang\": \"fr\""));
    act(cx, h, |w, cx| w.click("m-lang-en", cx));
    assert_eq!(cleis_mobile::i18n::tr("Lock Cleis"), "Lock Cleis");
    act(cx, h, |w, cx| w.click("m-lang-back", cx));

    act(cx, h, |w, cx| w.click("m-tab-Vault", cx));
    let github = entry(cx, &app, "GitHub");
    act(cx, h, |w, cx| w.click(format!("m-item-{}", github.id), cx));
    act(cx, h, |w, cx| w.click("m-copy-pass", cx));
    let toast = session_of(cx, &app, |s| s.toast.clone().unwrap_or_default());
    assert!(toast.contains("1 min"), "{toast}");

    act(cx, h, |w, cx| w.click("m-tab-More", cx));
    act(cx, h, |w, cx| w.click("m-more-security", cx));
    act(cx, h, |w, cx| w.click("m-sec-forget", cx));
    act(cx, h, |w, cx| w.click("m-forget-yes", cx));
    assert!(app.read_with(cx, |a, _| matches!(a.phase, Phase::Welcome(_))));
    assert!(!dir.path().join("demo.cleis").exists());
    assert!(!dir.path().join("demo.cleis.phone.json").exists());
}

/// 78j Team: one line per person, a day tapped lists their items, a group from the place
/// button narrows the people; an invitation answered (Going) is a reply in the vault.
#[gpui_kit::test]
fn team_and_answers(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    app.update(cx, |a, cx| {
        if let Some(s) = a.session() {
            cleis_mobile::demo::team(s);
        }
        cx.notify();
    });
    act(cx, h, |w, cx| w.click("m-tab-Calendar", cx));
    act(cx, h, |w, cx| w.click("m-cal-view-team", cx));
    let (anouk, monday, me) = session_of(cx, &app, |s| {
        (
            s.orgs[0].members[0].0,
            s.cal.day - i64::from(cleis_core::work::weekday(s.cal.day)),
            s.orgs[0].m.member,
        )
    });
    act(cx, h, move |w, cx| {
        w.click(format!("m-team-{anouk}-{monday}"), cx)
    });
    assert_eq!(
        session_of(cx, &app, |s| s.cal.team_day),
        Some((anouk, monday))
    );
    let planned = session_of(cx, &app, |s| cleis_mobile::team::items_of(s, anouk, monday));
    assert_eq!(planned, vec![("Shoot day".to_owned(), 420)]);
    act(cx, h, |w, cx| w.click("m-place", cx));
    let group = session_of(cx, &app, |s| s.groups[0].id);
    act(cx, h, move |w, cx| w.click(format!("m-teamp-{group}"), cx));
    assert_eq!(
        session_of(cx, &app, |s| cleis_mobile::team::people(s).len()),
        2
    );
    assert!(!has(cx, h, &format!("m-team-{anouk}-{monday}")));

    // An invitation of the organization's calendar, answered.
    let event = app.update(cx, |a, _| {
        let s = a.session().unwrap();
        let home = s.vault.home_space();
        s.org_cals.push((home, "Example Studio".into(), me));
        let e = cleis_core::work::Event {
            id: cleis_core::EventId::new(),
            space: home,
            title: "Call with Example Print".into(),
            day: s.today,
            end_day: s.today,
            start: Some(690),
            end: Some(720),
            invite: true,
            people: vec![cleis_core::work::Person::Member(me)],
            author: Some(anouk),
            ..Default::default()
        };
        s.vault.put_event(&e).unwrap();
        s.events.push(e.clone());
        s.cal.open = Some(cleis_mobile::calendar::Opened::Event(e.id, e.day));
        e.id
    });
    cx.run_until_parked();
    act(cx, h, |w, cx| w.click("m-ev-answer-yes", cx));
    let replies = session_of(cx, &app, |s| s.vault.replies().unwrap());
    assert!(
        replies.iter().any(|r| r.event == event
            && r.member == me
            && r.answer == cleis_core::work::Answer::Yes)
    );
}

fn lib_page(cx: &mut TestAppContext, app: &Entity<MobileApp>, title: &str) -> cleis_core::PageId {
    session_of(cx, app, |s| {
        *s.lib
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == title)
            .expect("the page")
            .0
    })
}

fn stored_blocks(
    cx: &mut TestAppContext,
    app: &Entity<MobileApp>,
    id: cleis_core::PageId,
) -> Vec<cleis_core::library::Block> {
    session_of(cx, app, |s| {
        let (_, _, bytes) = s
            .vault
            .pages()
            .unwrap()
            .into_iter()
            .find(|(p, _, _)| *p == id)
            .unwrap();
        cleis_core::library::PageDoc::from_bytes(id, &bytes)
            .unwrap()
            .blocks()
    })
}

/// 78d, 78i: the tree with its favorites; a page read and written (a block changed, Enter makes
/// the next one, "+" adds a to-do, a to-do ticked), saved in the vault; a new page made with its
/// title; a table as cards, as a board, filtered by its status; a row opened as its page with
/// its fields and tasks.
#[gpui_kit::test]
fn library_read_and_written(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| w.click("m-tab-Library", cx));
    let handbook = lib_page(cx, &app, "Studio handbook");
    assert!(has(cx, h, &format!("m-lib-{handbook}")));
    act(cx, h, |w, cx| w.click(format!("m-lib-{handbook}"), cx));
    let blocks = stored_blocks(cx, &app, handbook);
    let text = blocks
        .iter()
        .find(|b| b.kind == cleis_core::library::BlockKind::Text)
        .unwrap()
        .clone();
    act(cx, h, |w, cx| w.click(format!("m-block-{}", text.id), cx));
    assert!(has(cx, h, "m-block-box"));
    act(cx, h, |w, cx| {
        w.input(" Rush jobs cost more.", cx);
        w.press("enter", cx);
    });
    act(cx, h, |w, cx| w.input("Payment in 30 days.", cx));
    act(cx, h, |w, cx| w.click("m-bar-add", cx));
    act(cx, h, |w, cx| w.click("m-ins-todo", cx));
    act(cx, h, |w, cx| w.input("Check the bleed", cx));
    act(cx, h, |w, cx| w.click("m-bar-done", cx));
    let after = stored_blocks(cx, &app, handbook);
    let changed = after.iter().find(|b| b.id == text.id).unwrap();
    assert!(
        changed.text.ends_with("Rush jobs cost more."),
        "{}",
        changed.text
    );
    assert!(
        changed.text.contains("**print run**"),
        "its bold kept: {}",
        changed.text
    );
    let i = after.iter().position(|b| b.id == text.id).unwrap();
    assert_eq!(after[i + 1].text, "Payment in 30 days.");
    let todo = &after[i + 2];
    assert_eq!(
        (todo.kind, todo.text.as_str()),
        (cleis_core::library::BlockKind::Task, "Check the bleed")
    );
    let todo_id = todo.id.clone();
    act(cx, h, move |w, cx| {
        w.click(format!("m-check-{todo_id}"), cx)
    });
    assert!(stored_blocks(cx, &app, handbook)[i + 2].checked);

    // A new page from the tree.
    act(cx, h, |w, cx| w.click("m-lib-back", cx));
    act(cx, h, |w, cx| w.click("m-lib-new", cx));
    act(cx, h, |w, cx| w.input("Shoot checklist", cx));
    act(cx, h, |w, cx| w.press("enter", cx));
    let made = lib_page(cx, &app, "Shoot checklist");
    assert!(session_of(cx, &app, |s| s
        .vault
        .pages()
        .unwrap()
        .iter()
        .any(|(p, _, _)| *p == made)));

    // The Projects table.
    act(cx, h, |w, cx| w.click("m-lib-back", cx));
    let projects = lib_page(cx, &app, "Projects");
    act(cx, h, move |w, cx| w.click(format!("m-lib-{projects}"), cx));
    let site = lib_page(cx, &app, "Site redesign");
    let hotel = lib_page(cx, &app, "Hotel brochure");
    assert!(has(cx, h, &format!("m-card-{hotel}")));
    act(cx, h, |w, cx| w.click("m-filters", cx));
    let done = session_of(cx, &app, |s| {
        s.lib.nodes[&projects]
            .doc
            .fields()
            .into_iter()
            .find(|f| f.id == "status")
            .and_then(|f| match f.kind {
                cleis_core::library::FieldKind::Choice { options } => options
                    .into_iter()
                    .find(|o| o.label == "Done")
                    .map(|o| o.id),
                _ => None,
            })
            .unwrap()
    });
    act(cx, h, move |w, cx| w.click(format!("m-libf-{done}"), cx));
    act(cx, h, |w, cx| w.click("m-scrim", cx));
    assert!(!has(cx, h, &format!("m-card-{hotel}")), "Done left out");
    act(cx, h, |w, cx| w.click("m-place", cx));
    act(cx, h, |w, cx| w.click("m-show-board", cx));
    assert!(has(cx, h, "m-lib-board"));
    act(cx, h, |w, cx| w.click("m-place", cx));
    act(cx, h, |w, cx| w.click("m-show-cards", cx));
    act(cx, h, move |w, cx| w.click(format!("m-card-{site}"), cx));
    assert!(has(cx, h, "m-field-status"), "its fields");
    let wire = session_of(cx, &app, |s| {
        s.tasks
            .iter()
            .find(|x| x.title == "Homepage wireframes")
            .unwrap()
            .id
    });
    act(cx, h, move |w, cx| {
        w.click(format!("m-page-task-{wire}"), cx)
    });
    assert!(session_of(cx, &app, |s| s
        .tasks
        .iter()
        .find(|x| x.id == wire)
        .unwrap()
        .done
        .is_some()));
}

/// Android's back (its gesture arrives as escape): the item closes, then a tab goes back to
/// the Vault. 78l: on a tablet the places, the list and the item side by side.
#[gpui_kit::test]
fn back_and_tablet(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    let github = entry(cx, &app, "GitHub");
    act(cx, h, |w, cx| w.click(format!("m-item-{}", github.id), cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(
        session_of(cx, &app, |s| s.open.is_none()),
        "back to the list"
    );
    act(cx, h, |w, cx| w.click("m-tab-Contacts", cx));
    act(cx, h, |w, cx| w.press("escape", cx));
    assert!(session_of(cx, &app, |s| s.tab == Tab::Vault));

    // A tablet.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tablet.cleis");
    cleis_mobile::demo::create(&path).unwrap();
    let (th, tapp) = cx.update(|cx| {
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(1180.), px(820.)),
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
    unlock(cx, th, &tapp);
    assert!(has(cx, th, "m-tablet"));
    assert!(has(cx, th, "m-tablet-side"));
    let figma = entry(cx, &tapp, "Figma");
    act(cx, th, |w, cx| w.click(format!("m-item-{}", figma.id), cx));
    assert!(has(cx, th, "m-item-name"), "the item beside the list");
    assert!(has(cx, th, "m-count"), "the list still shown");
}

/// 85a (D-292): the phone added from a computer. The code typed, the computer found by its
/// beacon, the same words on both sides, the vault received sealed to the phone's key with its
/// place; a PIN chosen, then asked at the next opening (a wrong one counted).
#[gpui_kit::test]
fn phone_added_from_a_computer(cx: &mut TestAppContext) {
    use cleis_places::pair;
    let dir = tempfile::tempdir().unwrap();
    let computer = dir.path().join("computer.cleis");
    cleis_mobile::demo::create(&computer).unwrap();
    let drive = fake_drive(std::fs::read(&computer).unwrap());
    let phone = dir.path().join("phone").join("vault.cleis");
    std::fs::create_dir_all(phone.parent().unwrap()).unwrap();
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
        let path = phone.clone();
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| MobileApp::new(path.clone(), window, cx))
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    });
    cx.run_until_parked();
    let probe = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = probe.local_addr().unwrap().port();
    drop(probe);
    app.update(cx, |a, _| {
        a.pair_port = port;
        a.pin_kdf = seamline_crypto::KdfParams::insecure_for_tests();
    });

    // The computer: its code, its beacons, Approve once the test has seen the words.
    let code = pair::Code::new().unwrap();
    let (words_tx, words_rx) = std::sync::mpsc::channel();
    let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
    let (c, base, vault_path) = (code.clone(), drive.base.clone(), computer.clone());
    let computer_side = std::thread::spawn(move || {
        let mut host =
            pair::Host::open(c, Some(std::net::SocketAddr::from(([127, 0, 0, 1], port)))).unwrap();
        let asking = loop {
            host.beacon();
            if let Some(a) = host.poll("Studio PC").unwrap() {
                break a;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        words_tx.send((asking.phone.clone(), asking.words)).unwrap();
        go_rx.recv().unwrap();
        let v = cleis_store::LockedVault::open(&vault_path)
            .and_then(|l| l.unlock(cleis_mobile::demo::PASSWORD))
            .unwrap();
        let key = [7u8; 32];
        let gift = pair::Gift {
            vault: std::fs::read(&vault_path).unwrap(),
            key: zeroize::Zeroizing::new(key),
            sealed: v.seal_for_device(&key).unwrap(),
            password: true,
            place: Some(pair::GiftPlace {
                cloud: cleis_places::cloud::Cloud::Microsoft,
                api: base,
                account: "lea@example-studio.com".into(),
                folder: None,
                file: "vault.cleis".into(),
            }),
            secret: Some(pair::GiftSecret {
                token: "tok".into(),
                refresh: "ref".into(),
                expires: cleis_core::now() + 3600,
            }),
        };
        asking.approve(&gift).unwrap();
    });

    assert!(has(cx, h, "m-pair-camera"));
    act(cx, h, |w, cx| w.click("m-pair-type", cx));
    assert!(has(cx, h, "m-pair-title"));
    act(cx, h, |w, cx| {
        w.click("m-pair-code", cx);
        w.input(&code.plain().to_lowercase(), cx);
    });
    let shown = app.read_with(cx, |a, cx| match &a.phase {
        Phase::Welcome(w) => w.pair.as_ref().unwrap().input.read(cx).value().to_string(),
        _ => panic!(),
    });
    assert_eq!(shown, code.text(), "typed as the computer shows it");
    act(cx, h, |w, cx| w.click("m-pair-continue", cx));
    let (who, words) = words_rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the computer found");
    assert_eq!(who.os, "Android");
    let mut seen = None;
    for _ in 0..200 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(250));
        cx.run_until_parked();
        seen = app.read_with(cx, |a, _| match &a.phase {
            Phase::Welcome(w) => match &w.pair.as_ref().unwrap().stage {
                cleis_mobile::pairing::PairStage::Asking { computer, words } => {
                    Some((computer.clone(), *words))
                }
                _ => None,
            },
            _ => None,
        });
        if seen.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(
        seen,
        Some(("Studio PC".to_owned(), words)),
        "the same words"
    );
    assert!(has(cx, h, "m-pair-words"));
    go_tx.send(()).unwrap();
    for _ in 0..300 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(250));
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Added(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    computer_side.join().unwrap();
    assert!(has(cx, h, "m-added-title"), "Phone added");
    assert!(has(cx, h, "m-added-password"));
    act(cx, h, |w, cx| w.click("m-added-pin", cx));
    act(cx, h, |w, cx| {
        w.click("m-added-pin-box", cx);
        w.input("12", cx);
        w.click("m-added-pin-save", cx);
    });
    assert!(has(cx, h, "m-added-error"), "4 to 8 digits");
    act(cx, h, |w, cx| {
        w.click("m-added-pin-box", cx);
        w.input("34", cx);
        w.click("m-added-pin-save", cx);
    });
    for _ in 0..200 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(cleis_mobile::pairing::pin_path(&phone).exists());
    let place = session(cx, &app, |s| s.kept_at.clone()).expect("kept at OneDrive");
    assert_eq!(place.account, "lea@example-studio.com");
    assert_eq!(place.last_error, None, "synced with the place");

    // The next opening asks for the PIN; a wrong one is counted.
    act(cx, h, |w, cx| app.update(cx, |a, cx| a.lock(w, cx)));
    assert!(app.read_with(cx, |a, _| matches!(&a.phase, Phase::Unlock(u) if u.pin)));
    act(cx, h, |w, cx| {
        w.click("m-password", cx);
        w.input("0000", cx);
        w.click("m-unlock", cx);
    });
    let mut err = None;
    for _ in 0..200 {
        cx.run_until_parked();
        err = app.read_with(cx, |a, _| match &a.phase {
            Phase::Unlock(u) => u.error.as_ref().map(|e| e.to_string()),
            _ => None,
        });
        if err.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(err.as_deref(), Some("Wrong PIN · 4 tries left"));
    act(cx, h, |w, cx| {
        w.click("m-password", cx);
        w.input("1234", cx);
        w.click("m-unlock", cx);
    });
    for _ in 0..200 {
        cx.run_until_parked();
        if app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_))),
        "opened with the PIN"
    );
}

/// D-294: the computer's QR read by the camera of the first screen. The frame a camera would
/// give (grey, the QR off centre, turned), the picture shown in the camera's box, then the
/// computer joined at the address the QR gave (no beacon needed) and the same words.
#[gpui_kit::test]
fn computer_qr_read_by_the_camera(cx: &mut TestAppContext) {
    use cleis_places::pair;
    let dir = tempfile::tempdir().unwrap();
    let phone = dir.path().join("phone").join("vault.cleis");
    std::fs::create_dir_all(phone.parent().unwrap()).unwrap();
    let camera: cleis_mobile::scan::StandIn = Default::default();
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
        let path = phone.clone();
        let (w, app) = gpui_kit::open_window(opts, cx, move |window, cx| {
            cx.new(|cx| MobileApp::new(path.clone(), window, cx))
        })
        .expect("window");
        (w.downcast::<Root>().expect("root"), app)
    });
    // No beacon port in use: the address can only come from the QR.
    let probe = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let silent = probe.local_addr().unwrap().port();
    app.update(cx, |a, cx| {
        a.pair_port = silent;
        a.camera_stand_in = Some(camera.clone());
        cx.notify();
    });
    cx.run_until_parked();
    assert!(has(cx, h, "m-pair-camera"));

    let code = pair::Code::new().unwrap();
    let mut host = pair::Host::open(code.clone(), None).unwrap();
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], host.port()));
    let text = pair::payload(at, &code);

    // 1280 × 720 as a phone's camera gives, the QR at 6 px a module, turned like a sensor.
    let q = qrcode::QrCode::new(text.as_bytes()).unwrap();
    let (n, colors) = (q.width(), q.to_colors());
    let (fw, fh, m, ox, oy) = (1280usize, 720usize, 6usize, 500usize, 160usize);
    let mut gray = vec![180u8; fw * fh];
    for y in 0..fh {
        for x in 0..fw {
            if x >= ox && y >= oy && (x - ox) / m < n && (y - oy) / m < n {
                let i = ((y - oy) / m) * n + (x - ox) / m;
                gray[y * fw + x] = if colors[i] == qrcode::Color::Dark {
                    25
                } else {
                    215
                };
            }
        }
    }
    *camera.lock().unwrap() = Some(cleis_mobile::scan::Frame {
        width: fw,
        height: fh,
        gray,
        rotation: 90,
    });

    let mut asked = None;
    let mut pictured = false;
    for _ in 0..400 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
        pictured |= has(cx, h, "m-pair-picture");
        if let Some(a) = host.poll("Studio PC").unwrap() {
            asked = Some(a);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(pictured, "the camera's picture in its box");
    let asking = asked.expect("the phone joined the computer at the QR's address");
    let mut seen = None;
    for _ in 0..200 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(250));
        cx.run_until_parked();
        seen = app.read_with(cx, |a, _| match &a.phase {
            Phase::Welcome(w) => match &w.pair.as_ref()?.stage {
                cleis_mobile::pairing::PairStage::Asking { words, .. } => Some(*words),
                _ => None,
            },
            _ => None,
        });
        if seen.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(seen, Some(asking.words), "the same words");
    let camera_off = app.read_with(cx, |a, _| a.scan.is_none());
    assert!(camera_off, "the camera stopped once the code was read");
    asking.refuse();
}

/// A phone's Java for the tests (D-295): a fingerprint that always matches, a keystore that
/// "seals" by a mark, the lists kept here.
#[derive(Default)]
struct FakeJava {
    bio: std::sync::Mutex<Option<String>>,
    kept: std::sync::Mutex<Option<String>>,
    calls: std::sync::Mutex<Vec<String>>,
}

impl cleis_mobile::native::Java for FakeJava {
    fn call(&self, name: &str, args: &[&str]) -> Option<String> {
        self.calls.lock().unwrap().push(name.to_owned());
        match name {
            "bioState" => Some("ready".into()),
            "bioSeal" => {
                *self.bio.lock().unwrap() = Some(format!("ok:AAAA:{}", args[2]));
                Some(String::new())
            }
            "bioOpen" => {
                *self.bio.lock().unwrap() = Some(format!("ok:{}", args[3]));
                Some(String::new())
            }
            "bioTake" => self.bio.lock().unwrap().take(),
            "ksSeal" => Some(format!("ks{}", args[0])),
            "ksOpen" => args[0].strip_prefix("ks").map(str::to_owned),
            "keep" => {
                *self.kept.lock().unwrap() = Some(args[0].to_owned());
                Some("ok".into())
            }
            "autofillOn" | "permitted" => Some("no".into()),
            "callerOn" => Some("no".into()),
            "permission" => Some("asked".into()),
            _ => Some(String::new()),
        }
    }
}

/// 78a, D-295: Security › Open with › Fingerprint, then the lock screen asks for it and opens
/// the vault; the widget's names and the caller names handed to the Java at the unlock;
/// Password again forgets it.
#[gpui_kit::test]
fn fingerprint_opens_the_vault(cx: &mut TestAppContext) {
    let (dir, h, app) = open(cx);
    let java = std::sync::Arc::new(FakeJava::default());
    app.update(cx, |a, _| a.java = java.clone());
    unlock(cx, h, &app);
    let kept: serde_json::Value =
        serde_json::from_str(&java.kept.lock().unwrap().clone().expect("lists kept")).unwrap();
    let codes: Vec<&str> = kept["codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        codes,
        ["GitHub"],
        "the favourites with a 2FA key, names only"
    );
    assert!(
        kept["calls"].as_object().is_some_and(|c| !c.is_empty()),
        "contacts' numbers"
    );
    act(cx, h, |w, cx| {
        w.click("m-tab-More", cx);
        w.click("m-more-security", cx);
    });
    assert!(has(cx, h, "m-sec-autofill"), "the phone's own services");
    act(cx, h, |w, cx| {
        w.click("m-sec-open", cx);
        w.click("m-open-bio", cx);
    });
    for _ in 0..10 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
    }
    let bio = dir.path().join("demo.cleis.bio");
    assert!(bio.exists(), "the key kept behind the fingerprint");
    act(cx, h, |w, cx| app.update(cx, |a, cx| a.lock(w, cx)));
    assert!(
        has(cx, h, "m-bio"),
        "the fingerprint offered on the lock screen"
    );
    let mut opened = false;
    for _ in 0..50 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
        opened = app.read_with(cx, |a, _| matches!(a.phase, Phase::Main(_)));
        if opened {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(opened, "opened by the fingerprint, nothing typed");
    act(cx, h, |w, cx| {
        w.click("m-tab-More", cx);
        w.click("m-more-security", cx);
        w.click("m-sec-open", cx);
        w.click("m-open-password", cx);
    });
    assert!(!bio.exists(), "Password: the fingerprint's key forgotten");
}

/// 78b, D-295: a new item's 2FA key read by the camera (the QR a site shows), then saved.
#[gpui_kit::test]
fn totp_key_read_by_the_camera(cx: &mut TestAppContext) {
    let (_dir, h, app) = open(cx);
    unlock(cx, h, &app);
    let camera: cleis_mobile::scan::StandIn = Default::default();
    app.update(cx, |a, _| a.camera_stand_in = Some(camera.clone()));
    act(cx, h, |w, cx| {
        w.click("m-new-item", cx);
        w.click("m-edit-name-box", cx);
        w.input("Example Shop", cx);
        w.click("m-edit-add-field", cx);
    });
    act(cx, h, |w, cx| w.click("m-add-totp", cx));
    act(cx, h, |w, cx| w.click("m-edit-totp-scan", cx));
    assert!(has(cx, h, "m-scan-totp"), "the camera's sheet");
    let uri = "otpauth://totp/Example%20Shop:lea@example-studio.com?secret=JBSWY3DPEHPK3PXP&issuer=Example%20Shop";
    let q = qrcode::QrCode::new(uri.as_bytes()).unwrap();
    let (n, colors) = (q.width(), q.to_colors());
    let (fw, fh, m, ox, oy) = (1280usize, 720usize, 7usize, 420usize, 120usize);
    let mut gray = vec![170u8; fw * fh];
    for y in 0..fh {
        for x in 0..fw {
            if x >= ox && y >= oy && (x - ox) / m < n && (y - oy) / m < n {
                let i = ((y - oy) / m) * n + (x - ox) / m;
                gray[y * fw + x] = if colors[i] == qrcode::Color::Dark {
                    20
                } else {
                    220
                };
            }
        }
    }
    *camera.lock().unwrap() = Some(cleis_mobile::scan::Frame {
        width: fw,
        height: fh,
        gray,
        rotation: 90,
    });
    let mut read = false;
    for _ in 0..200 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
        read = !has(cx, h, "m-scan-totp");
        if read {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(read, "the sheet closed once the QR was read");
    act(cx, h, |w, cx| w.click("m-edit-save", cx));
    let made = entry(cx, &app, "Example Shop");
    assert!(made.totp.is_some(), "the key kept");
    assert!(app.read_with(cx, |a, _| a.scan.is_none()), "the camera off");
}

/// 78i Media, D-295: pictures chosen on the phone become files of the page and blocks; a
/// picture opens whole over the page.
#[gpui_kit::test]
fn pictures_added_to_a_page(cx: &mut TestAppContext) {
    let (dir, h, app) = open(cx);
    unlock(cx, h, &app);
    act(cx, h, |w, cx| w.click("m-tab-Library", cx));
    let handbook = lib_page(cx, &app, "Studio handbook");
    act(cx, h, |w, cx| w.click(format!("m-lib-{handbook}"), cx));
    let text = stored_blocks(cx, &app, handbook)
        .into_iter()
        .find(|b| b.kind == cleis_core::library::BlockKind::Text)
        .unwrap();
    act(cx, h, |w, cx| w.click(format!("m-block-{}", text.id), cx));
    act(cx, h, |w, cx| w.click("m-bar-add", cx));
    act(cx, h, |w, cx| w.click("m-ins-tab-media", cx));
    assert!(has(cx, h, "m-ins-pictures"), "+ › Media › Pictures");
    // What the picker hands back: copies named "<n>-<name>".
    let pic = dir.path().join("0-Set photo.png");
    image::RgbaImage::from_pixel(8, 6, image::Rgba([200, 40, 40, 255]))
        .save(&pic)
        .unwrap();
    app.update(cx, |a, cx| a.add_files(std::slice::from_ref(&pic), cx));
    cx.run_until_parked();
    assert!(!pic.exists(), "the picker's copy erased once kept");
    let blocks = stored_blocks(cx, &app, handbook);
    let block = blocks
        .iter()
        .find(|b| b.kind == cleis_core::library::BlockKind::File)
        .expect("a file block")
        .clone();
    let file = session_of(cx, &app, |s| {
        s.lib
            .nodes
            .iter()
            .find(|(_, n)| n.meta.title == "Set photo.png")
            .map(|(id, n)| (*id, n.meta.file.clone().unwrap()))
    })
    .expect("a file of the page");
    assert_eq!(file.1.ext, "png");
    assert_eq!(
        block.target.as_deref(),
        Some(format!("page:{}", file.0).as_str())
    );
    // The toast gone (it covers the page's bottom for a moment).
    app.update(cx, |a, _| {
        if let Some(s) = a.session() {
            s.toast = None;
        }
    });
    act(cx, h, |w, cx| w.click(format!("m-block-{}", block.id), cx));
    let mut shown = false;
    for _ in 0..50 {
        cx.run_until_parked();
        shown = has(cx, h, "m-picture");
        if shown {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(shown, "the picture over the page");
    act(cx, h, |w, cx| w.click("m-picture-close", cx));
    assert!(!has(cx, h, "m-picture"));
}
