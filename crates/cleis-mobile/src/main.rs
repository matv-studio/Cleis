//! The phone's screens in a desktop window of a phone's size, to develop and capture them
//! (D-282). `--demo` makes a fictitious vault in a temporary folder (its password:
//! `cleis_mobile::demo::PASSWORD`); `--unlocked` opens it at once; `--size 390x844`.

#[cfg(any(target_os = "ios", target_os = "android"))]
fn main() {}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn main() {
    use cleis_mobile::app::MobileApp;
    use gpui_kit::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};

    let args: Vec<String> = std::env::args().collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let value = |f: &str| {
        args.iter()
            .position(|a| a == f)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let (w, h) = value("--size")
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
        })
        .unwrap_or((390., 844.));
    let path = match value("--vault") {
        Some(p) => std::path::PathBuf::from(p),
        // The first launch (78d): no vault yet.
        None if flag("--welcome") => {
            let dir = std::env::temp_dir().join(format!("cleis-mobile-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("temporary folder");
            dir.join("vault.cleis")
        }
        None => {
            let dir = std::env::temp_dir().join(format!("cleis-mobile-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("temporary folder");
            let p = dir.join("demo.cleis");
            cleis_mobile::demo::create(&p).expect("demo vault");
            p
        }
    };
    let unlocked = flag("--unlocked");
    // Captures: `--open <item name>`, `--sheet place|filters`, `--tab more|contacts`,
    // `--contact <name>` (a contact open in Contacts), `--page swipe|swipe-<tab>` (More ›
    // Swipe actions), `--sheet pick` (its sheet of actions),
    // `--swipe <item name>:<offset>` (a row left swiped: -140 on its actions, 120 past a full
    // swipe right). Calendar: `--tab calendar`, `--cal week|month|tasks|tasks-all`,
    // `--event <title>`, `--task <title>`, `--swipe-task <title>:<offset>`.
    let cal = value("--cal");
    let event = value("--event");
    let task = value("--task");
    let swipe_task = value("--swipe-task");
    // `--form event|task|edit` (a new event or task, the call edited), `--pick date|start|people`.
    let form = value("--form");
    let pick = value("--pick");
    let open_item = value("--open");
    let swipe = value("--swipe");
    let sheet = value("--sheet");
    let tab = value("--tab");
    let contact = value("--contact");
    let page = value("--page");
    let waiting = flag("--waiting");
    // `--join` (first launch: Join an organization), `--conflict <item>` (78k Changed twice).
    let join = flag("--join");
    // `--pair typing|asking|added` (85a: this phone added from a computer).
    let pair = value("--pair");
    let conflict = value("--conflict");
    let conflict_open = flag("--conflict-open");
    // The Vault (78a, 78b, 78g): `--edit <item>` (its form), `--new-item`, `--hold <item>` (the
    // menu of a long press), `--history <item>`; `--sheet generator|where|add-field|move`.
    let edit_item = value("--edit");
    let new_item = flag("--new-item");
    let hold = value("--hold");
    let history = value("--history");
    let search = value("--search");
    // The Library (78d, 78i): `--lib <page title>` (that page, a table or a row, open),
    // `--lib-edit` (its first text block written), `--sheet insert`, `--lib-board`.
    let lib_page = value("--lib");
    let lib_edit = flag("--lib-edit");
    let lib_board = flag("--lib-board");
    // `--look light`: the light theme (More › Appearance).
    let look = value("--look");
    // `--lang fr`: the interface in French (More › Language).
    let lang = value("--lang");
    gpui_kit::platform::application()
        .with_assets(cleis_mobile::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            cleis_mobile::assets::load_fonts(cx);
            let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            let path = path.clone();
            gpui_kit::open_window(opts, cx, move |window, cx| {
                cx.new(|cx| {
                    let mut app = MobileApp::new(path.clone(), window, cx);
                    if waiting && let cleis_mobile::app::Phase::Welcome(w) = &mut app.phase {
                        w.waiting = Some(cleis_places::cloud::Cloud::Microsoft);
                    }
                    if join {
                        app.open_join(window, cx);
                    }
                    if let Some(p) = pair.as_deref() {
                        app.pair_demo(p, window, cx);
                    }
                    if unlocked
                        && let Ok(v) = cleis_store::LockedVault::open(&path)
                            .and_then(|l| l.unlock(cleis_mobile::demo::PASSWORD))
                    {
                        app.enter(v, window, cx);
                        if let Some(s) = app.session() {
                            use cleis_mobile::app::{Sheet, Tab};
                            s.open = open_item.as_ref().and_then(|n| {
                                s.entries.iter().find(|e| &e.name == n).map(|e| e.id)
                            });
                            s.sheet = match sheet.as_deref() {
                                Some("place") => Some(Sheet::Place),
                                Some("filters") => Some(Sheet::Filters),
                                Some("pick") => Some(Sheet::SwipePick(Some(1))),
                                _ => None,
                            };
                            // A contact's row swiped (Contacts), else an item's.
                            if let Some((name, dx)) =
                                swipe.as_deref().and_then(|v| v.rsplit_once(':'))
                                && let Some(c) =
                                    s.contacts.iter().find(|c| c.display_name() == name)
                                && let Ok(dx) = dx.parse::<f32>()
                            {
                                s.tab = Tab::Contacts;
                                s.swipe = Some(cleis_mobile::swipe::Swipe {
                                    id: cleis_mobile::swipe::RowId::Contact(c.id),
                                    from: None,
                                    base: dx,
                                    dx,
                                    moved: false,
                                    past: false,
                                });
                            } else if let Some((name, dx)) =
                                swipe.as_deref().and_then(|v| v.rsplit_once(':'))
                                && let (Some(e), Ok(dx)) =
                                    (s.entries.iter().find(|e| e.name == name), dx.parse::<f32>())
                            {
                                s.swipe = Some(cleis_mobile::swipe::Swipe {
                                    id: cleis_mobile::swipe::RowId::Entry(e.id),
                                    from: None,
                                    base: dx,
                                    dx,
                                    moved: false,
                                    past: false,
                                });
                            }
                            match tab.as_deref() {
                                Some("more") => s.tab = Tab::More,
                                Some("contacts") => s.tab = Tab::Contacts,
                                Some("calendar") => s.tab = Tab::Calendar,
                                Some("library") => s.tab = Tab::Library,
                                _ => {}
                            }
                            {
                                use cleis_mobile::calendar::{CalView, Opened, TaskSpan};
                                if cal.is_some() || event.is_some() || task.is_some() {
                                    s.tab = Tab::Calendar;
                                }
                                match cal.as_deref() {
                                    Some("week") => s.cal.view = CalView::Week,
                                    Some("month") => s.cal.view = CalView::Month,
                                    Some("tasks") => s.cal.my_tasks = Some(TaskSpan::Today),
                                    Some("tasks-all") => s.cal.my_tasks = Some(TaskSpan::All),
                                    _ => {}
                                }
                                if let Some(e) = event
                                    .as_ref()
                                    .and_then(|n| s.events.iter().find(|e| &e.title == n))
                                {
                                    s.cal.open = Some(Opened::Event(e.id, e.day));
                                }
                                if let Some(x) = task
                                    .as_ref()
                                    .and_then(|n| s.tasks.iter().find(|x| &x.title == n))
                                {
                                    s.cal.open = Some(Opened::Task(x.id));
                                }
                                if let Some((name, dx)) =
                                    swipe_task.as_deref().and_then(|v| v.rsplit_once(':'))
                                    && let (Some(x), Ok(dx)) = (
                                        s.tasks.iter().find(|x| x.title == name),
                                        dx.parse::<f32>(),
                                    )
                                {
                                    s.tab = Tab::Calendar;
                                    s.swipe = Some(cleis_mobile::swipe::Swipe {
                                        id: cleis_mobile::swipe::RowId::Task(x.id),
                                        from: None,
                                        base: dx,
                                        dx,
                                        moved: false,
                                        past: false,
                                    });
                                }
                            }
                            match page.as_deref() {
                                Some("swipe") => {
                                    s.tab = Tab::More;
                                    s.page = Some(cleis_mobile::settings::Page::Swipe);
                                }
                                Some("org") => {
                                    s.tab = Tab::More;
                                    s.orgs =
                                        vec![cleis_mobile::org::OrgLink::demo("Example Studio")];
                                    s.page = Some(cleis_mobile::settings::Page::Org(0));
                                }
                                Some("more-org") => {
                                    s.tab = Tab::More;
                                    s.orgs =
                                        vec![cleis_mobile::org::OrgLink::demo("Example Studio")];
                                }
                                Some("team") => {
                                    s.tab = Tab::Calendar;
                                    cleis_mobile::demo::team(s);
                                    s.cal.view = cleis_mobile::calendar::CalView::Team;
                                }
                                Some("invite") => {
                                    s.tab = Tab::Calendar;
                                    cleis_mobile::demo::invite(s);
                                }
                                Some("team-day") => {
                                    s.tab = Tab::Calendar;
                                    cleis_mobile::demo::team(s);
                                    s.cal.view = cleis_mobile::calendar::CalView::Team;
                                    let m = s.orgs[0].members[0].0;
                                    let monday =
                                        s.cal.day - i64::from(cleis_core::work::weekday(s.cal.day));
                                    s.cal.team_day = Some((m, monday));
                                }
                                Some("security") => {
                                    s.tab = Tab::More;
                                    s.page = Some(cleis_mobile::settings::Page::Security);
                                }
                                Some("language") => {
                                    s.tab = Tab::More;
                                    s.page = Some(cleis_mobile::settings::Page::Language);
                                }
                                Some("appearance") => {
                                    s.tab = Tab::More;
                                    s.page = Some(cleis_mobile::settings::Page::Appearance);
                                }
                                Some("health") => {
                                    s.tab = Tab::More;
                                    s.page = Some(cleis_mobile::settings::Page::Health);
                                }
                                Some("sync") => {
                                    s.tab = Tab::More;
                                    s.page = Some(cleis_mobile::settings::Page::Sync);
                                    s.kept_at = Some(cleis_mobile::places::Place {
                                        cloud: cleis_places::cloud::Cloud::Microsoft,
                                        api: String::new(),
                                        account: "lea@example-studio.com".into(),
                                        folder: None,
                                        file: "vault.cleis".into(),
                                        version: None,
                                        device: "demo".into(),
                                        last_sync: Some(cleis_core::now() - 240),
                                        last_error: None,
                                        left: vec![],
                                        left_at: 0,
                                    });
                                }
                                Some(p) if p.starts_with("swipe-") => {
                                    s.tab = Tab::More;
                                    let tab = cleis_mobile::swipe::TABS
                                        .iter()
                                        .find(|(k, _)| p == format!("swipe-{k}"))
                                        .map_or("vault", |(k, _)| *k);
                                    s.page = Some(cleis_mobile::settings::Page::SwipeTab {
                                        tab,
                                        right: false,
                                    });
                                }
                                _ => {}
                            }
                            if let Some(n) = &contact {
                                s.tab = Tab::Contacts;
                                s.contact_open = s
                                    .contacts
                                    .iter()
                                    .find(|c| &c.display_name() == n)
                                    .map(|c| c.id);
                            }
                        }
                    }
                    let find = |app: &mut MobileApp, n: &str| {
                        app.session()
                            .and_then(|s| s.entries.iter().find(|e| e.name == n).map(|e| e.id))
                    };
                    if let Some(id) = edit_item.as_deref().and_then(|n| find(&mut app, n)) {
                        app.open_edit(Some(id), window, cx);
                    }
                    if new_item {
                        app.open_edit(None, window, cx);
                    }
                    if let Some(id) = hold.as_deref().and_then(|n| find(&mut app, n)) {
                        app.hold(cleis_mobile::swipe::RowId::Entry(id), cx);
                    }
                    if let Some(id) = history.as_deref().and_then(|n| find(&mut app, n))
                        && let Some(s) = app.session()
                    {
                        s.open = Some(id);
                        s.history = true;
                    }
                    if let Some(title) = lib_page.as_deref() {
                        let found = app.session().and_then(|s| {
                            s.tab = cleis_mobile::app::Tab::Library;
                            let id = s
                                .lib
                                .nodes
                                .iter()
                                .find(|(_, n)| n.meta.title == title)
                                .map(|(id, _)| *id)?;
                            let parent = s.lib.nodes[&id].meta.parent;
                            if let Some(p) = parent {
                                s.lib.path.push(p);
                            }
                            s.lib.path.push(id);
                            if lib_board {
                                s.lib
                                    .show
                                    .insert(id, cleis_mobile::library::TableShow::Board);
                            }
                            let first = s.lib.nodes[&id]
                                .doc
                                .blocks()
                                .into_iter()
                                .find(|b| b.kind == cleis_core::library::BlockKind::Text)
                                .map(|b| b.id);
                            Some((id, first))
                        });
                        if lib_edit && let Some((id, Some(b))) = found {
                            app.edit_block(id, &b, window, cx);
                        }
                    }
                    if let Some(l) = lang.clone() {
                        cleis_mobile::i18n::set_language(&l);
                        app.phone.lang = l;
                        app.relabel(window, cx);
                    }
                    if look.as_deref() == Some("light") {
                        app.phone.look = cleis_mobile::phone::Look::Light;
                        app.apply_look(window, cx);
                    }
                    if let Some(q) = search.clone()
                        && let Some(input) = app.session().map(|s| s.search.clone())
                    {
                        input.update(cx, |i, cx| i.set_value(q, window, cx));
                    }
                    if let Some(n) = conflict.as_deref()
                        && let Some(s) = app.session()
                        && let Some(e) = s.entries.iter().find(|e| e.name == n).cloned()
                    {
                        let now = cleis_core::now();
                        s.conflicts = vec![cleis_mobile::conflict::Conflict {
                            entry: e.id,
                            field: "password".into(),
                            mine: "m7#Qe-Lp2v!x9Rt".into(),
                            mine_at: now - 120,
                            theirs: "Figma-2026!".into(),
                            theirs_at: now - 240,
                        }];
                        s.open = Some(e.id);
                        s.conflict_open = conflict_open;
                    }
                    if let Some(s) = app.session() {
                        use cleis_mobile::app::Sheet;
                        match sheet.as_deref() {
                            Some("generator") => s.sheet = Some(Sheet::Generator),
                            Some("where") => s.sheet = Some(Sheet::Where),
                            Some("add-field") => s.sheet = Some(Sheet::AddField),
                            Some("move") => s.sheet = s.open.map(Sheet::MoveTo),
                            Some("insert") => s.sheet = Some(Sheet::Insert),
                            Some("lib-show") => s.sheet = Some(Sheet::Place),
                            _ => {}
                        }
                    }
                    if let Some(kind) = form.as_deref() {
                        use cleis_mobile::work_form::FormKind;
                        let call = app.session().and_then(|s| {
                            s.tab = cleis_mobile::app::Tab::Calendar;
                            s.events
                                .iter()
                                .find(|e| e.title == "Call with Example Print")
                                .map(|e| e.id)
                        });
                        match kind {
                            "task" => app.open_form(FormKind::Task, None, None, window, cx),
                            "edit" => app.open_form(FormKind::Event, call, None, window, cx),
                            _ => app.open_form(FormKind::Event, None, None, window, cx),
                        }
                        if let Some(s) = app.session() {
                            use cleis_mobile::work_form::Pick;
                            s.sheet = match pick.as_deref() {
                                Some("date") => Some(cleis_mobile::app::Sheet::Pick(Pick::Date)),
                                Some("start") => Some(cleis_mobile::app::Sheet::Pick(Pick::Start)),
                                Some("people") => {
                                    Some(cleis_mobile::app::Sheet::Pick(Pick::People))
                                }
                                _ => None,
                            };
                        }
                    }
                    app
                })
            })
            .expect("window");
            cx.activate(true);
        });
}
