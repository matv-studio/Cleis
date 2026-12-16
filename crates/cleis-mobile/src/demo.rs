//! A vault of fictitious data for the desktop runner, the captures and the tests (domains
//! `example-*.com`, as everywhere in Cleis).

use anyhow::Result;
use cleis_core::contact::{Address, ContactKind, Labeled};
use cleis_core::{Contact, Entry};
use cleis_store::Vault;
use std::path::Path;

pub const PASSWORD: &str = "correct horse battery staple";

/// Creates the demo vault at `path`: a dozen items, some favourites, two with a 2FA key; eight
/// contacts, one linked to an item (78c).
pub fn create(path: &Path) -> Result<()> {
    let v = Vault::create(
        path,
        PASSWORD,
        seamline_crypto::KdfParams::insecure_for_tests(),
    )?;
    let home = v.home_space();
    let items: [(&str, &str, &str, bool, bool); 12] = [
        (
            "Slack",
            "team@example-studio.com",
            "slack.example-saas.com",
            true,
            false,
        ),
        (
            "Dropbox",
            "studio@example-studio.com",
            "dropbox.example-saas.com",
            false,
            true,
        ),
        (
            "Notion",
            "team@example-studio.com",
            "notion.example-saas.com",
            true,
            false,
        ),
        (
            "GitHub",
            "lea@example-studio.com",
            "github.example-saas.com",
            true,
            true,
        ),
        (
            "Microsoft 365",
            "accounting@example-studio.com",
            "office.example-saas.com",
            false,
            false,
        ),
        (
            "Vimeo",
            "studio@example-studio.com",
            "vimeo.example-saas.com",
            false,
            false,
        ),
        (
            "Figma",
            "lea@example-studio.com",
            "figma.example-saas.com",
            false,
            false,
        ),
        (
            "Frame.io",
            "post@example-studio.com",
            "frame.example-saas.com",
            false,
            false,
        ),
        (
            "Adobe",
            "lea@example-studio.com",
            "adobe.example-saas.com",
            false,
            false,
        ),
        ("Bank", "990012345", "bank.example-bank.com", false, false),
        ("Wi-Fi studio", "", "", false, false),
        (
            "Zoom",
            "studio@example-studio.com",
            "zoom.example-saas.com",
            false,
            false,
        ),
    ];
    for (i, (name, user, site, fav, totp)) in items.into_iter().enumerate() {
        let mut e = Entry::new(home, name);
        e.username = user.into();
        e.password = format!("Demo-{i:02}-example-pass");
        // Something for Health to show (78d): one password on two items, a weak one, an old one.
        match name {
            "Slack" | "Notion" => e.password = "Shared-Studio-Pass-2025!".into(),
            "Wi-Fi studio" => e.password = "studio2024".into(),
            "Adobe" => e.password_changed = cleis_core::now() - 500 * 86_400,
            _ => {}
        }
        if !site.is_empty() {
            e.urls = vec![format!("https://{site}")];
        }
        e.favorite = fav;
        if totp {
            e.totp = cleis_core::totp::Totp::from_base32("JBSWY3DPEHPK3PXP").ok();
        }
        v.put_entry(&e)?;
    }
    contacts(&v)?;
    calendar(&v)?;
    library(&v)?;
    Ok(())
}

/// The contacts of mockup 78c and a few more (numbers in `99 00`, domains `example-*.com`).
fn contacts(v: &Vault) -> Result<()> {
    let space = v
        .spaces()?
        .into_iter()
        .find(|s| s.for_contacts)
        .map(|s| s.id)
        .unwrap_or_else(|| v.home_space());
    let dropbox = v
        .entries()?
        .into_iter()
        .find(|e| e.name == "Dropbox")
        .map(|e| e.id);
    // Given, family, company, job, phone, e-mail, label, favourite.
    type Person<'a> = (
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        &'a str,
        bool,
    );
    let people: [Person; 7] = [
        (
            "Anouk",
            "Bellamy",
            "Example Films",
            "Producer",
            "+33 6 99 00 41 07",
            "anouk@example-films.com",
            "Client",
            true,
        ),
        (
            "Arno",
            "Elden",
            "Example Light",
            "Gaffer",
            "+33 6 99 00 58 21",
            "",
            "Supplier",
            false,
        ),
        (
            "Clara",
            "Fontaine",
            "Example Print",
            "Account manager",
            "+33 6 99 00 12 34",
            "clara@example-print.com",
            "Supplier",
            true,
        ),
        (
            "Gilles",
            "Marchand",
            "",
            "Colorist",
            "+33 6 99 00 77 10",
            "gilles@example-mail.com",
            "",
            false,
        ),
        (
            "Hugo",
            "Laurent",
            "Example Studio",
            "Editor",
            "+33 6 99 00 30 62",
            "hugo@example-studio.com",
            "",
            false,
        ),
        (
            "Léa",
            "Martin",
            "Example Studio",
            "Producer",
            "+33 6 99 00 28 45",
            "lea@example-studio.com",
            "",
            false,
        ),
        (
            "Nadia",
            "Petit",
            "Example Agency",
            "Art director",
            "",
            "nadia@example-agency.com",
            "Client",
            false,
        ),
    ];
    for (given, family, company, job, phone, mail, label, fav) in people {
        let mut c = Contact::person(space, given, family);
        c.company = company.into();
        c.job_title = job.into();
        if !phone.is_empty() {
            c.phones.push(Labeled::new("Mobile", phone.into()));
        }
        if !mail.is_empty() {
            c.emails.push(Labeled::new("Work", mail.into()));
        }
        if !label.is_empty() {
            c.labels.insert(label.into());
        }
        c.favorite = fav;
        if given == "Clara" {
            c.addresses.push(Labeled::new(
                "Work",
                Address::parse_line("12 Example Street, 69002 Lyon"),
            ));
            c.linked_entries.extend(dropbox);
        }
        v.put_contact(&c)?;
    }
    let mut bank = Contact::new(space);
    bank.kind = ContactKind::Organization;
    bank.company = "Example Bank".into();
    bank.emails
        .push(Labeled::new("Accounts", "accounts@example-bank.com".into()));
    v.put_contact(&bank)?;
    Ok(())
}

/// The events and tasks of mockups 78c and 78j, around today; an Outlook calendar "Example
/// Studio" (its events read from the account on the computer).
fn calendar(v: &Vault) -> Result<()> {
    use cleis_core::outside::{OutsideCal, OutsideRef, Source};
    use cleis_core::work::{Colour, Event, Person, Repeat, Subtask, Task};
    let today = crate::calendar::local_today();
    let home = v.home_space();
    let acc = "studio@example-studio.com";
    let key = format!("ms:{acc}:studio");
    let mut prefs = v.preferences()?;
    prefs.calendar.outside = vec![OutsideCal {
        key: key.clone(),
        source: Source::Outlook {
            account: acc.into(),
            calendar: "studio".into(),
            can_edit: true,
            default: true,
            work: true,
            owner: None,
        },
        name: "Example Studio".into(),
        colour: Colour::Teal,
        own: None,
        shown: true,
        used: true,
        every: 5,
        read: None,
        error: None,
        rename: None,
        org: None,
        tasks: false,
        mine: false,
        share: None,
        keep: true,
    }];
    v.set_preferences(&mut prefs)?;
    let contact = |given: &str| -> Option<Person> {
        v.contacts()
            .ok()?
            .into_iter()
            .find(|c| c.given == given)
            .map(|c| Person::Contact(c.id))
    };
    let outside = |id: &str, join: Option<&str>| OutsideRef {
        calendar: key.clone(),
        id: id.into(),
        join: join.map(str::to_owned),
        ..OutsideRef::default()
    };
    let event = |title: &str, day: i64, start: Option<u16>, end: Option<u16>| Event {
        space: home,
        title: title.into(),
        day,
        end_day: day,
        start,
        end,
        ..Event::default()
    };
    let mut shoot = event("Shoot day: Spring campaign", today, Some(540), Some(1080));
    shoot.place = "Studio 2".into();
    shoot.people = [contact("Anouk"), contact("Gilles")]
        .into_iter()
        .flatten()
        .collect();
    shoot.reminder = Some(30);
    let mut call = event("Call with Example Print", today, Some(690), Some(720));
    call.outside = Some(outside(
        "evt-call",
        Some("https://teams.example-studio.com/l/meetup-join/demo"),
    ));
    call.people = [contact("Clara"), contact("Léa"), contact("Hugo")]
        .into_iter()
        .flatten()
        .collect();
    call.reminder = Some(15);
    call.notes = "Agenda: the six services, the case studies.".into();
    let mut grading = event("Colour grading review", today, Some(840), Some(960));
    grading.colour = Colour::Purple;
    grading.place = "Grading suite".into();
    let mut standup = event("Team stand-up", today + 1, Some(570), Some(585));
    standup.repeat = Repeat::Weekdays;
    standup.outside = Some(outside("evt-standup", None));
    let mut fair = event("Example Print fair", today + 3, None, None);
    fair.end_day = today + 4;
    fair.colour = Colour::Orange;
    let delivery = event(
        "Delivery: Example Films teaser",
        today + 8,
        Some(600),
        Some(630),
    );
    let mut lunch = event("Lunch with Nadia", today - 2, Some(750), Some(840));
    lunch.people = contact("Nadia").into_iter().collect();
    for e in [shoot, call, grading, standup, fair, delivery, lunch] {
        v.put_event(&e)?;
    }
    let task = |title: &str, day: Option<i64>, duration: Option<u32>| Task {
        space: home,
        title: title.into(),
        day,
        duration,
        ..Task::default()
    };
    let mut wire = task("Homepage wireframes", Some(today), Some(120));
    wire.subtasks = ["Home", "Services", "Case studies", "Contact"]
        .iter()
        .enumerate()
        .map(|(n, t)| Subtask {
            title: (*t).into(),
            done: n < 2,
        })
        .collect();
    let mut guide = task("Brand guidelines", Some(today), None);
    guide.done = Some(cleis_core::now());
    for t in [
        task("Send the revised quote", Some(today - 3), Some(30)),
        wire,
        task("Book the venue", Some(today), None),
        guide,
        task("Send the posters to print", Some(today + 1), Some(45)),
        task("Order business cards", None, None),
    ] {
        v.put_task(&t)?;
    }
    Ok(())
}

/// An organization with its people, a group and their published calendars for this week, for
/// the captures of Team (78j); this phone is Léa (the demo's member id).
pub fn team(s: &mut crate::app::Session) {
    use cleis_core::MemberId;
    use cleis_core::work::{Group, Mirror, MirrorItem, Share};
    let mut o = crate::org::OrgLink::demo("Example Studio");
    let me = o.m.member;
    let id = |n: u128| MemberId(uuid::Uuid::from_u128(n));
    o.members = vec![
        (id(1), "Anouk Bellamy".into()),
        (id(2), "Gilles Marchand".into()),
        (id(3), "Hugo Laurent".into()),
        (id(4), "Ines Petit".into()),
        (me, "Léa Martin".into()),
    ];
    s.orgs = vec![o];
    let monday = s.cal.day - i64::from(cleis_core::work::weekday(s.cal.day));
    let item = |d: i64, minutes: u32, title: &str| MirrorItem {
        day: monday + d,
        end_day: monday + d,
        start: None,
        end: None,
        title: title.into(),
        minutes: Some(minutes),
        private: false,
        task: true,
    };
    let plan: [(u128, Vec<MirrorItem>); 4] = [
        (
            1,
            vec![
                item(0, 420, "Shoot day"),
                item(1, 300, "Shoot day"),
                item(3, 120, "Casting"),
            ],
        ),
        (
            2,
            vec![
                item(1, 240, "Grading"),
                item(2, 420, "Grading"),
                item(4, 60, "Review"),
            ],
        ),
        (
            3,
            vec![item(0, 180, "Edit"), item(4, 400, "Edit: final cut")],
        ),
        (
            4,
            vec![item(2, 90, "Quote"), item(3, 300, "Brochure layout")],
        ),
    ];
    s.mirrors = plan
        .into_iter()
        .map(|(n, items)| Mirror {
            member: id(n),
            space: None,
            share: Share::default(),
            items,
            updated: cleis_core::now(),
        })
        .collect();
    s.groups = vec![Group {
        id: cleis_core::GroupId::new(),
        space: None,
        name: "Post-prod".into(),
        members: vec![id(2), id(3)],
        updated: 0,
    }];
}

/// An invitation of the organization's calendar to this phone's member (78j "An event"), open;
/// the vault's own space stands for the organization's calendar.
pub fn invite(s: &mut crate::app::Session) {
    team(s);
    let me = s.orgs[0].m.member;
    let home = s.vault.home_space();
    s.org_cals.push((home, "Example Studio".into(), me));
    let e = cleis_core::work::Event {
        id: cleis_core::EventId::new(),
        space: home,
        title: "Review: Spring campaign".into(),
        notes: "The six films, the case studies.".into(),
        day: s.today,
        end_day: s.today,
        start: Some(690),
        end: Some(720),
        invite: true,
        people: vec![
            cleis_core::work::Person::Member(me),
            cleis_core::work::Person::Member(s.orgs[0].members[0].0),
        ],
        author: Some(s.orgs[0].members[0].0),
        reminder: Some(15),
        ..Default::default()
    };
    let _ = s.vault.put_event(&e);
    s.events.push(e.clone());
    s.cal.open = Some(crate::calendar::Opened::Event(e.id, e.day));
}

/// The Library of mockups 78d and 78i: a Projects table (three rows, their tasks), the Studio
/// handbook, a folder, two private pages; Projects and the handbook as favorites.
fn library(v: &Vault) -> Result<()> {
    use cleis_core::PageId;
    use cleis_core::library::{Block, BlockKind, Cell, FieldKind, NodeKind, PageDoc, Place};
    use cleis_core::templates::{self, Template};
    let home = v.home_space();
    let tr = |s: &str| s.to_owned();
    let save = |d: &PageDoc| v.put_page(d.id, home, cleis_core::now(), &d.to_bytes());
    let today = crate::calendar::local_today();

    let projects = templates::build(
        Template::ProjectTable,
        PageId::new(),
        "Projects",
        None,
        None,
        &tr,
    );
    let _ = projects.set_order(1.);
    let fields = projects.fields();
    let choice = |field: &str, label: &str| {
        fields
            .iter()
            .find(|f| f.id == field)
            .and_then(|f| match &f.kind {
                FieldKind::Choice { options } => options
                    .iter()
                    .find(|o| o.label == label)
                    .map(|o| Cell::Choice(o.id.clone())),
                _ => None,
            })
    };
    let print = v
        .contacts()?
        .into_iter()
        .find(|c| c.company == "Example Print")
        .map(|c| c.id);
    let mut site = None;
    for (n, (title, no, status, due)) in [
        ("Site redesign", 5751., "In progress", 45),
        ("Spring campaign", 5752., "To do", 60),
        ("Hotel brochure", 5749., "Done", -14),
    ]
    .into_iter()
    .enumerate()
    {
        let row = templates::new_row(&projects, PageId::new(), title);
        let _ = row.set_order(n as f64);
        let _ = row.set_cell("no", Some(&Cell::Number(no)));
        if let Some(c) = choice("status", status) {
            let _ = row.set_cell("status", Some(&c));
        }
        let _ = row.set_cell("due", Some(&Cell::Date(today + due)));
        if n == 0 {
            if let Some(p) = print {
                let _ = row.set_cell("client", Some(&Cell::Contact(p)));
            }
            let _ = row.insert(
                Place::End,
                &Block::new(
                    BlockKind::Text,
                    "A new site for Example Print: six services, case studies, a contact block.",
                ),
            );
            site = Some(row.id);
        }
        save(&row)?;
    }
    save(&projects)?;
    // The project's tasks.
    if let Some(site) = site {
        for mut t in v.tasks()? {
            if ["Homepage wireframes", "Brand guidelines"].contains(&t.title.as_str()) {
                t.page = Some(site);
                v.put_task(&t)?;
            }
        }
    }

    let handbook = PageDoc::new(PageId::new(), NodeKind::Page, "Studio handbook", None);
    let _ = handbook.set_order(2.);
    let _ = handbook.set_icon(Some("emoji:📘"));
    let mut proof = Block::new(BlockKind::Task, "Ask for a proof first");
    proof.checked = true;
    for b in [
        Block::new(BlockKind::H2, "Rates"),
        Block::new(
            BlockKind::Text,
            "Posters, flyers and books: priced by the **print run**, delivery included.",
        ),
        proof,
        Block::new(BlockKind::Task, "Pantone on the order"),
        Block::new(BlockKind::H2, "Shoots"),
        Block::new(BlockKind::Bullet, "Call sheet the day before"),
        Block::new(BlockKind::Bullet, "Two batteries per camera"),
        Block::new(
            BlockKind::Quote,
            "Proofs are checked before each print run.",
        ),
    ] {
        let _ = handbook.insert(Place::End, &b);
    }
    save(&handbook)?;

    let folder = PageDoc::new(PageId::new(), NodeKind::Folder, "Workflows", None);
    let _ = folder.set_order(3.);
    save(&folder)?;
    for (n, title) in ["Delivery checklist", "Colour grading"]
        .into_iter()
        .enumerate()
    {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, title, Some(folder.id));
        let _ = p.set_order(n as f64);
        save(&p)?;
    }
    for (n, title) in ["Notes", "Reading list"].into_iter().enumerate() {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, title, None);
        let _ = p.set_order(10. + n as f64);
        save(&p)?;
    }
    let mut prefs = v.preferences()?;
    prefs.library.favorites = vec![projects.id.to_string(), handbook.id.to_string()];
    v.set_preferences(&mut prefs)?;
    Ok(())
}
