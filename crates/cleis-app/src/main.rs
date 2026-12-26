//! `cleis [--vault PATH] [--theme dark|light] [--demo [--no-org]] [--unlocked] [--tab T]
//! [--page P] [--quick-access] [--menu columns|new-column|open-code|filter|invite|invite-code|
//! new-space|new-role|rekey|server-code] [--import FILE [--review]] [--try-autofill]
//! [--background] [--restore] [--org-welcome] [--lang fr] [--update VERSION [--menu update]]`

// Release builds on Windows are a GUI program: no console window behind Cleis.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use cleis_app::app::CleisApp;
use cleis_app::theme::{self, Mode};
use gpui_kit::{AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use std::path::PathBuf;

fn main() {
    note_crashes();
    let args: Vec<String> = std::env::args().collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let value = |f: &str| {
        args.iter()
            .position(|a| a == f)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let forced_mode = match value("--theme").as_deref() {
        Some("light") => Some(Mode::Light),
        Some("dark") => Some(Mode::Dark),
        _ => None,
    };
    // D-209: the default vault is chosen once the running copy is known (it may move first).
    let chosen = value("--vault").map(PathBuf::from);
    let mut path = chosen.clone().unwrap_or_default();
    // `--try-autofill`: demo vault with real shortcuts and fills, plus a sample item for the test
    // form `design/tools/autofill-form.hta` (Windows).
    let try_autofill = flag("--try-autofill");
    let demo = flag("--demo") || try_autofill;
    if demo {
        path = std::env::temp_dir().join(format!("cleis-demo-{}.cleis", std::process::id()));
        let made = cleis_app::demo::create(&path).and_then(|()| {
            if try_autofill {
                cleis_app::demo::add_autofill_sample(&path)
            } else {
                Ok(())
            }
        });
        if let Err(e) = made {
            eprintln!("cleis: demo vault: {e}");
            std::process::exit(1);
        }
        // Screenshots of mockup 37g: the demo vault opens with the PIN 123456 here.
        if args
            .windows(2)
            .any(|w| w[0] == "--unlock-with" && w[1] == "pin")
            && let Ok(v) = cleis_store::LockedVault::open(&path)
                .and_then(|l| l.unlock(cleis_app::demo::PASSWORD))
        {
            let _ = cleis_app::opening::set_pin(&path, &v, "123456", 6, 5);
        }
    }
    if try_autofill {
        // Steps and field kinds of each fill, never values, next to the program.
        let log = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("cleis-autofill.log")));
        cleis_autofill::set_log_file(log);
    } else if cfg!(target_os = "macos") {
        // D-126: on a Mac the fills are new; their steps (never values) go to the user's logs
        // (Console.app shows them), kept under 512 KB.
        let log = std::env::var_os("HOME").map(|h| {
            PathBuf::from(h)
                .join("Library")
                .join("Logs")
                .join("Cleis")
                .join("autofill.log")
        });
        if let Some(l) = &log {
            if let Some(d) = l.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if std::fs::metadata(l).is_ok_and(|m| m.len() > 512 * 1024) {
                let _ = std::fs::rename(l, l.with_extension("old.log"));
            }
        }
        cleis_autofill::set_log_file(log);
    }
    let unlocked = flag("--unlocked") && demo;
    let tab = value("--tab");
    let cal = value("--cal");
    let lib = value("--lib");
    let page = value("--page");
    // Lot 70: Billing's captures (`--bill overview|projects|project|quote|…`).
    let bill = value("--bill");
    let quick_access = flag("--quick-access") && unlocked;
    // Mockup 68b for screenshots: the small window of a fill while Cleis is locked.
    let fill_locked = flag("--fill-locked") && demo;
    let menu = value("--menu").filter(|_| unlocked);
    // Screenshots of the unlock screen as Windows Hello or "nothing" shows it (D-76).
    let unlock_with = value("--unlock-with").filter(|_| demo);
    // Screenshots: a newer version shown as published (`--update 0.2.1`).
    let fake_update = value("--update");
    let import = value("--import").filter(|_| unlocked);
    let review = flag("--review");
    let background = flag("--background");
    // D-75: one Cleis per user. The installer's `--quit` closes the running copy; another launch
    // brings it in front (not at login: it is already there). The demo and the screenshots run
    // beside it.
    use cleis_app::instance::{self, Request};
    let old = cleis_app::folders::old();
    if flag("--quit") {
        if instance::ask(Request::Quit) {
            instance::wait_gone(std::time::Duration::from_secs(15));
        }
        // D-209: a 0.3.8 or earlier keeps its lock in the old folder.
        if let Some(o) = &old
            && instance::ask_in(&o.local, Request::Quit)
        {
            instance::wait_gone_in(&o.local, std::time::Duration::from_secs(15));
        }
        return;
    }
    // D-209: a 0.3.8 or earlier still running (an update started it again, or the tray) quits
    // before this one moves its folder; if it stays, it is shown and this one stops.
    if !demo
        && let Some(o) = &old
        && !instance::wait_gone_in(&o.local, std::time::Duration::ZERO)
    {
        instance::ask_in(&o.local, Request::Quit);
        if !instance::wait_gone_in(&o.local, std::time::Duration::from_secs(15)) {
            instance::ask_in(&o.local, Request::Show);
            return;
        }
    }
    // D-211: started again by the copy that is quitting (vault moved at this start).
    if flag("--restarted") {
        instance::wait_gone(std::time::Duration::from_secs(20));
    }
    let single = if demo {
        None
    } else {
        match instance::claim() {
            Ok(Some(g)) => Some(g),
            Ok(None) => {
                if !background {
                    instance::ask(Request::Show);
                }
                return;
            }
            // The lock cannot be taken (unusual profile): Cleis runs anyway.
            Err(e) => {
                eprintln!("cleis: single instance: {e}");
                None
            }
        }
    };
    if !demo && chosen.is_none() {
        path = cleis_app::folders::start();
        if let Some(o) = &old {
            cleis_app::folders::tidy_old_local(o);
        }
    }
    let restore = flag("--restore");
    let welcome_have = value("--welcome-have");
    let welcome_place = value("--welcome-place");
    let welcome_local = flag("--welcome-local");
    let welcome_signin = flag("--welcome-signin");
    let no_org = flag("--no-org");
    // D-69 captures: a second organization, the vaults in their own tabs.
    let two_orgs = flag("--two-orgs");
    let vault_tab = value("--vault-tab");
    // U-9 captures: `--lang fr`.
    let lang = value("--lang");
    let org_welcome = flag("--org-welcome");
    let win_size = value("--size").and_then(|v| {
        let (w, h) = v.split_once('x')?;
        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
    });
    gpui_kit::platform::application()
        .with_assets(cleis_app::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // Windows "Show animations" off: Cleis' own motion stays still too.
            cx.set_reduce_motion(!cleis_autofill::animations_enabled());
            cleis_app::assets::load_fonts(cx);
            let mut appearance = cleis_app::app::load_appearance();
            if let Some(l) = &lang {
                cleis_app::i18n::set_language(l);
            }
            if let Some(m) = forced_mode {
                appearance.mode = m;
            }
            theme::apply(&appearance, cx);
            // `--size 1100x700`: a smaller window, for the captures of small screens.
            let (w, h) = win_size.unwrap_or((1440., 900.));
            let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // Cleis draws its title bar (gpui-component `TitleBar`): the top bar of the
                // charter, with the system window buttons.
                titlebar: Some(TitlebarOptions {
                    title: Some("Cleis".into()),
                    traffic_light_position: Some(gpui_kit::point(px(14.), px(16.))),
                    ..gpui_kit::component::TitleBar::title_bar_options()
                }),
                app_owns_titlebar_drag: true,
                window_min_size: Some(size(px(960.), px(600.))),
                // Started at login: only the tray icon until the user opens Cleis.
                show: !background,
                ..Default::default()
            };
            let path = path.clone();
            let (tab, page, menu, import) =
                (tab.clone(), page.clone(), menu.clone(), import.clone());
            gpui_kit::open_window(opts, cx, move |window, cx| {
                let view = cx.new(|cx| {
                    let mut app = CleisApp::new(path.clone(), forced_mode, window, cx);
                    app.demo = demo;
                    cleis_app::screens::org_move::show_mockup(demo);
                    // D-74: GitHub looked at for a newer version (never in the demo).
                    app.update.enabled = !demo;
                    if let Some(v) = &fake_update {
                        app.update.available = Some(cleis_app::update::Release {
                            version: v.clone(),
                            prerelease: true,
                            page: String::new(),
                            package: Some(cleis_app::update::Package {
                                name: String::new(),
                                url: String::new(),
                                sums: String::new(),
                            }),
                        });
                        app.update.confirm = menu.as_deref() == Some("update");
                    }
                    if demo && !try_autofill {
                        // Demo and screenshots: never take the system's shortcuts or type.
                        app.no_shortcuts = true;
                        app.autofill.dry_run = Some(vec![]);
                    }
                    if let (Some(m), cleis_app::app::Phase::Unlock(u)) =
                        (unlock_with.as_deref(), &mut app.phase)
                    {
                        u.mode = match m {
                            "nothing" => cleis_app::opening::Mode::Nothing,
                            "pin" => cleis_app::opening::Mode::Pin,
                            _ => cleis_app::opening::Mode::Hello,
                        };
                    }
                    if unlocked
                        && let Ok(v) = cleis_store::LockedVault::open(&path)
                            .and_then(|l| l.unlock(cleis_app::demo::PASSWORD))
                    {
                        app.enter(v, window, cx);
                        if let Some(s) = app.session() {
                            if !no_org {
                                cleis_app::demo::org(s);
                                cleis_app::demo::agenda_shared(s);
                            }
                            cleis_app::demo::library(s);
                            cleis_app::demo::leaks(s);
                            cleis_app::demo::logs(s);
                            if !no_org {
                                cleis_app::demo::billing(s);
                            }
                            // Calendar captures: `--cal week|month|day|tasks`.
                            if let Some(c) = cal.clone() {
                                match c.as_str() {
                                    "tasks" => {
                                        s.prefs.calendar.panel = true;
                                        // The week: the task chosen is in the list.
                                        s.prefs.calendar.tasks_span = "week".into();
                                        s.agenda.task = s
                                            .agenda
                                            .tasks
                                            .iter()
                                            .find(|t| !t.subtasks.is_empty())
                                            .map(|t| t.id);
                                    }
                                    "team" => s.prefs.calendar.view = "team".into(),
                                    // Mockup 66b: Week or Day with their hours.
                                    "week-hours" => s.prefs.calendar.hours = true,
                                    // Mockup 84c: Split view by person, by group.
                                    "split" => s.prefs.calendar.split = "person".into(),
                                    // Mockup 95: Split view with the hours.
                                    "split-hours" => {
                                        s.prefs.calendar.split = "person".into();
                                        s.prefs.calendar.hours = true;
                                    }
                                    "split-month" => {
                                        s.prefs.calendar.split = "person".into();
                                        s.prefs.calendar.span = "month".into();
                                    }
                                    "split-group" => {
                                        s.prefs.calendar.split = "person".into();
                                        let gs: Vec<_> =
                                            s.agenda.groups.iter().map(|g| g.id).collect();
                                        s.prefs.calendar.groups = gs.clone();
                                        s.prefs.calendar.groups_on = gs.into_iter().collect();
                                    }
                                    "day-hours" => {
                                        s.prefs.calendar.hours = true;
                                        s.prefs.calendar.span = "day".into();
                                    }
                                    // 07/12/2026: the Team view's tasks, a colleague's among them.
                                    "team-tasks" => {
                                        s.prefs.calendar.view = "team".into();
                                        s.prefs.calendar.panel = true;
                                        s.prefs.calendar.tasks_span = "day".into();
                                        if let Some(m) = s.agenda.mirrors.first().map(|m| m.member)
                                            && !s.prefs.calendar.people.contains(&m)
                                        {
                                            s.prefs.calendar.people.push(m);
                                        }
                                    }
                                    "detail" => {
                                        s.agenda.detail =
                                            s.agenda.events.iter().find(|e| e.invite).map(|e| {
                                                cleis_app::screens::agenda::Detail::Event(e.id)
                                            });
                                    }
                                    // D-163: an Outlook Teams meeting, its Join and answer.
                                    "detail-outlook" => {
                                        s.agenda.detail = s
                                            .agenda
                                            .events
                                            .iter()
                                            .find(|e| {
                                                e.outside.as_ref().is_some_and(|r| {
                                                    r.join.as_deref().is_some_and(|j| {
                                                        j.contains("teams.microsoft.com")
                                                    })
                                                })
                                            })
                                            .map(|e| {
                                                cleis_app::screens::agenda::Detail::Event(e.id)
                                            });
                                    }
                                    // D-165: a Google Meet call, its Join and answer.
                                    "detail-google" => {
                                        s.agenda.detail = s
                                            .agenda
                                            .events
                                            .iter()
                                            .find(|e| {
                                                e.outside.as_ref().is_some_and(|r| {
                                                    r.join.as_deref().is_some_and(|j| {
                                                        j.contains("meet.google.com")
                                                    })
                                                })
                                            })
                                            .map(|e| {
                                                cleis_app::screens::agenda::Detail::Event(e.id)
                                            });
                                    }
                                    // Mockup 81c-A: `detail-task-<line>`, a line open.
                                    c if c.starts_with("detail-task") => {
                                        s.agenda.detail = s
                                            .agenda
                                            .tasks
                                            .iter()
                                            .find(|t| !t.subtasks.is_empty())
                                            .map(|t| {
                                                cleis_app::screens::agenda::Detail::Task(t.id)
                                            });
                                    }
                                    // D-167: three cards picked together.
                                    "picked" => {
                                        let today = cleis_app::screens::agenda::today();
                                        let picks: Vec<_> = s
                                            .agenda
                                            .events
                                            .iter()
                                            .filter(|e| {
                                                e.outside.is_none()
                                                    && (today..today + 3).contains(&e.day)
                                            })
                                            .take(3)
                                            .map(|e| (Some(e.id), None))
                                            .collect();
                                        s.agenda.several = picks;
                                    }
                                    // 01/12: the From Cleis panel open.
                                    "cleis-open" => {
                                        s.prefs.folded_sections.insert("cal-sec-cleis-open".into());
                                    }
                                    "month-weekends" => {
                                        s.prefs.calendar.span = "month".into();
                                        s.prefs.calendar.weekends = true;
                                    }
                                    span => s.prefs.calendar.span = span.into(),
                                }
                            }
                            // Screenshots of a vault opened with nothing: the open padlock (27/11/2026).
                            if unlock_with.as_deref() == Some("nothing") {
                                s.opening = cleis_app::opening::Mode::Nothing;
                            }
                            // Screenshots: the first item open in the panel on the right.
                            if s.selected.is_none() {
                                s.selected = s.visible.first().map(|i| s.entries[*i].id);
                            }
                            if let Some(l) = &lang {
                                s.prefs.language = l.clone();
                                cleis_app::i18n::set_language(l);
                            }
                            if two_orgs {
                                cleis_app::demo::second_org(s);
                                s.prefs.vault_tabs = true;
                                s.scope = match vault_tab.as_deref() {
                                    Some("personal") => cleis_app::app::Scope::Personal,
                                    _ => s
                                        .org
                                        .as_ref()
                                        .map_or(cleis_app::app::Scope::Personal, |o| {
                                            cleis_app::app::Scope::Org(o.m.key())
                                        }),
                                };
                                s.refilter();
                            }
                            s.tab = match tab.as_deref() {
                                Some("contacts") => cleis_app::app::Tab::Contacts,
                                Some("calendar") => cleis_app::app::Tab::Calendar,
                                Some("library") => cleis_app::app::Tab::Library,
                                Some("health") => cleis_app::app::Tab::Health,
                                Some("billing") => cleis_app::app::Tab::Billing,
                                Some("activity") => cleis_app::app::Tab::Activity,
                                Some("settings") => cleis_app::app::Tab::Settings,
                                _ => cleis_app::app::Tab::Vault,
                            };
                            if matches!(page.as_deref(), Some("merge") | Some("merge-many")) {
                                // 21/12/2026: six copies of one person (the cards wrap).
                                if page.as_deref() == Some("merge-many")
                                    && let Some(c) = s.contacts.first().cloned()
                                {
                                    for _ in 0..5 {
                                        let mut copy = c.clone();
                                        copy.id = cleis_core::ContactId::new();
                                        let _ = s.vault.put_contact(&copy);
                                        s.contacts.push(copy);
                                    }
                                }
                                s.contacts_ui.filter =
                                    cleis_app::screens::contacts::ContactFilter::Merge;
                            } else if let Some(p) = page.as_deref() {
                                s.settings_page = match p {
                                    "autofill" => "Autofill",
                                    "account" => "Account",
                                    "sync" => "Sync & backups",
                                    "org-backups" => cleis_app::screens::org::SYNC_PAGE,
                                    "security" => "Account",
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
                                    "org-contacts" => {
                                        cleis_app::screens::org_contacts::ORG_CONTACTS
                                    }
                                    "shortcuts" => "Shortcuts",
                                    "accounts" => "Accounts",
                                    "calendar" => "Calendar",
                                    "files" => "Library files",
                                    "org-stack" => cleis_app::screens::settings::ORG_STACK,
                                    "billing" => "Billing",
                                    "logs" => cleis_app::screens::logs::PAGE,
                                    _ => "Preferences",
                                };
                                if p == "server-here"
                                    && let Some(o) = s.org.as_mut()
                                {
                                    // Screen 24b: the server runs on this computer.
                                    o.local.host_dir = Some("server".into());
                                    o.ui.host = Some((
                                        true,
                                        vec!["192.168.1.24:8443".into(), "10.8.0.3:8443".into()],
                                    ));
                                }
                            }
                        }
                    }
                    // Mockup 81c-A: a line of the opened task card open.
                    if let Some(line) = cal.as_deref().and_then(|c| c.strip_prefix("detail-task-"))
                    {
                        use cleis_app::screens::agenda::Line;
                        let line = match line {
                            "people" => Line::People,
                            "project" => Line::Project,
                            "repeat" => Line::Repeat,
                            _ => Line::When,
                        };
                        app.open_line(line, window, cx);
                    }
                    if restore {
                        // Screen 22 for screenshots.
                        app.welcome_choose(cleis_app::screens::welcome::Start::Have, window, cx);
                    }
                    // D-314 (mockup 100): "I already have a vault", its folder chosen.
                    if let Some(d) = welcome_have.as_deref() {
                        app.welcome_choose(cleis_app::screens::welcome::Start::Have, window, cx);
                        app.restore_found(d.into(), cx);
                    }
                    // "New vault" made in that folder.
                    if let Some(d) = welcome_place.as_deref() {
                        app.welcome_choose(cleis_app::screens::welcome::Start::Local, window, cx);
                        app.set_vault_place(d.into(), cx);
                    }
                    // Mockups 40: the first screen with "New vault" chosen.
                    if welcome_local {
                        app.welcome_choose(cleis_app::screens::welcome::Start::Local, window, cx);
                    }
                    // D-104: "Sign in" chosen, its Microsoft, Google and GitHub buttons.
                    if welcome_signin {
                        app.welcome_choose(cleis_app::screens::welcome::Start::Account, window, cx);
                    }
                    if let Some(f) = import.as_deref() {
                        // Screen 14 for screenshots: `--import FILE [--review]`.
                        cleis_app::screens::import::preload(&mut app, f.into(), cx);
                        if review && let Some(s) = app.session() {
                            s.import.step = 3;
                        }
                    }
                    if let Some(m) = menu.as_deref() {
                        cleis_app::screens::org::demo_dialog(&mut app, m, window, cx);
                    }
                    if unlocked && let Some(b) = bill.as_deref() {
                        cleis_app::demo::billing_shot(&mut app, b, window, cx);
                    }
                    if unlocked && (lib.is_some() || tab.as_deref() == Some("library")) {
                        let what = lib.clone().unwrap_or_else(|| "projects".into());
                        cleis_app::demo::library_shot(&mut app, &what, window, cx);
                    }
                    if org_welcome {
                        app.demo = true;
                        // Screen 03 with the server option chosen, for screenshots.
                        cleis_app::screens::org::demo_welcome(&mut app, window, cx);
                    }
                    if let Some(m) = menu
                        .as_deref()
                        .filter(|m| m.starts_with("leave-") || *m == "leave")
                    {
                        cleis_app::screens::leaving::demo(&mut app, m, window, cx);
                    }
                    if menu.as_deref() == Some("filter") {
                        // Screen 01b for screenshots.
                        if let Some(s) = app.session() {
                            s.filter_menu = true;
                            s.vault_filter.subs.insert(cleis_core::Subscription::Active);
                            s.refilter();
                        }
                    } else if menu.as_deref() == Some("open-code") {
                        // Screen 06 dialog for screenshots.
                        app.toggle_open_code(window, cx);
                    } else if let Some(m) = menu
                        .as_deref()
                        .filter(|m| matches!(*m, "columns" | "new-column"))
                    {
                        // Screen 02 for screenshots.
                        if let Some(s) = app.session() {
                            s.selected = None;
                        }
                        app.toggle_columns_menu(cleis_core::column::Table::Vault, cx);
                        if m == "new-column" {
                            app.start_new_column(window, cx);
                            app.demo_new_column(window, cx);
                        }
                    }
                    if fill_locked {
                        app.open_fill_popup(
                            cleis_autofill::Foreground {
                                window: cleis_autofill::WindowRef(0),
                                monitor: None,
                                context: cleis_core::autofill::Context {
                                    program: "chrome.exe".into(),
                                    app_name: "Google Chrome".into(),
                                    title: "Sign in · Figma".into(),
                                    url: None,
                                },
                            },
                            Some(cleis_autofill::hotkeys::Shortcut::QuickAccess),
                            cx,
                        );
                    }
                    if quick_access {
                        // Screen 17 for screenshots: as if pressed over a desktop app.
                        app.open_quick_access(
                            cleis_autofill::Foreground {
                                window: cleis_autofill::WindowRef(0),
                                monitor: None,
                                context: cleis_core::autofill::Context {
                                    program: "figma.exe".into(),
                                    app_name: "Figma".into(),
                                    title: "Figma".into(),
                                    url: None,
                                },
                            },
                            cx,
                        );
                    }
                    if !(demo && !try_autofill) {
                        app.install_tray(cx);
                    }
                    if let Some(g) = single {
                        app.serve_instance(g, cx);
                    }
                    app
                });
                // 04/12/2026: the menu bar of macOS.
                if cfg!(target_os = "macos") {
                    let handle = window.window_handle();
                    let v = view.clone();
                    cx.defer(move |cx| cleis_app::mac_menu::install(cx, v, handle));
                }
                let weak = view.downgrade();
                window.on_window_should_close(cx, move |window, cx| {
                    weak.update(cx, |app, cx| app.on_main_close(window, cx))
                        .unwrap_or(true)
                });
                view
            })
            .expect("open window");
            if !background {
                cx.activate(true);
            }
        });
}

/// 07/12/2026: a release build on Windows has no console, and a panic inside the window's
/// drawing stops Cleis at once: its message, place and stack go to `crash.log` in Cleis' local
/// folder (no vault data: the panic's own text), the last ten kept.
fn note_crashes() {
    let Some(dir) = cleis_app::folders::local_dir() else {
        return;
    };
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let stack = std::backtrace::Backtrace::force_capture();
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let entry = format!(
            "== {when} Cleis {} panicked at {at}: {what}\n{stack}\n",
            env!("CARGO_PKG_VERSION")
        );
        let path = dir.join("crash.log");
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let mut kept: Vec<&str> = old.split("\n== ").collect();
        let skip = kept.len().saturating_sub(9);
        kept.drain(..skip);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, format!("{}{}", kept.join("\n== "), entry));
        before(info);
    }));
}
