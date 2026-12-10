//! Ready-made pages of the Library (D-138, D-146; mockups Lib-New, Lib-Templates): a blank page,
//! a Project Table, a project page, meeting notes, a social media planning, a workflow. A table
//! template has options in plain words (its columns, its views, what each row's page holds);
//! the names it writes are in the user's language (`tr`), since they become the user's own text.

use crate::PageId;
use crate::library::{
    Block, BlockKind, BlockTab, Choice, Field, FieldKind, NodeKind, PageDoc, Place, TITLE, View,
    ViewKind, new_id,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Template {
    Blank,
    /// A table made by hand (08/12/2026, "/" › Table): a name, a box to tick, columns added
    /// afterwards.
    Table,
    ProjectTable,
    ProjectPage,
    MeetingNotes,
    SocialPlanning,
    Workflow,
}

impl Template {
    /// The templates of a new page; a Project Table is made in a page ("/", D-153).
    pub const ALL: [Template; 5] = [
        Template::Blank,
        Template::ProjectPage,
        Template::MeetingNotes,
        Template::SocialPlanning,
        Template::Workflow,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Template::Blank => "blank",
            Template::Table => "table",
            Template::ProjectTable => "project_table",
            Template::ProjectPage => "project_page",
            Template::MeetingNotes => "meeting_notes",
            Template::SocialPlanning => "social_planning",
            Template::Workflow => "workflow",
        }
    }
    pub fn from_key(k: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == k)
    }
    /// Its name (English, translated by the app).
    pub fn name(self) -> &'static str {
        match self {
            Template::Blank => "Blank page",
            // 08/12/2026 (user's request): "Advanced table".
            Template::Table => "Advanced table",
            Template::ProjectTable => "Project Table",
            Template::ProjectPage => "Project page",
            Template::MeetingNotes => "Meeting notes",
            Template::SocialPlanning => "Social media planning",
            Template::Workflow => "Workflow",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Template::Blank => "Text, toggles, tabs, tasks",
            Template::Table => "Rows with your own columns and boxes to tick",
            Template::ProjectTable => "Table of projects; each one gets its page",
            Template::ProjectPage => "Projects, tasks and notes",
            Template::MeetingNotes => "Agenda, then minutes",
            Template::SocialPlanning => "Posts by date, network, state",
            Template::Workflow => "Tabs and steps",
        }
    }
    /// Its icon: an emoji, or a Cleis icon (`cleis:`).
    pub fn icon(self) -> &'static str {
        match self {
            Template::Blank => "cleis:file",
            Template::Table | Template::ProjectTable => "cleis:table",
            // 03/12/2026: Cleis icons, not emoji (user's request).
            Template::ProjectPage => "cleis:briefcase",
            Template::MeetingNotes => "cleis:users",
            Template::SocialPlanning => "cleis:megaphone",
            Template::Workflow => "cleis:kanban",
        }
    }
    pub fn kind(self) -> NodeKind {
        match self {
            Template::Table | Template::ProjectTable | Template::SocialPlanning => NodeKind::Table,
            _ => NodeKind::Page,
        }
    }
}

/// A table template's choices before it is made.
#[derive(Clone, Debug, PartialEq)]
pub struct TableOptions {
    /// Its columns, ticked or not (the title is always there).
    pub fields: Vec<(Field, bool)>,
    pub views: Vec<(View, bool)>,
    /// What each row's page holds.
    pub row_blocks: Vec<(BlockKind, bool)>,
}

fn field(id: &str, name: String, kind: FieldKind) -> Field {
    Field {
        id: id.to_owned(),
        name,
        kind,
        width: None,
    }
}

fn choice(tr: &dyn Fn(&str) -> String, items: &[(&str, Option<&str>)]) -> FieldKind {
    FieldKind::Choice {
        options: items
            .iter()
            .map(|(label, tone)| Choice::new(&tr(label), *tone))
            .collect(),
    }
}

fn multi(tr: &dyn Fn(&str) -> String, items: &[(&str, Option<&str>)]) -> FieldKind {
    match choice(tr, items) {
        FieldKind::Choice { options } => FieldKind::Multi { options },
        k => k,
    }
}

/// The options of a table template (`None`: nothing to choose).
pub fn options(t: Template, currency: &str, tr: &dyn Fn(&str) -> String) -> Option<TableOptions> {
    match t {
        Template::Table => Some(TableOptions {
            fields: vec![
                (field("done", tr("Done"), FieldKind::Checkbox), true),
                (field("notes", tr("Notes"), FieldKind::Text), true),
            ],
            views: vec![(View::new(&tr("Table"), ViewKind::Table), true)],
            row_blocks: vec![],
        }),
        Template::ProjectTable => {
            let fields = vec![
                (
                    field("no", tr("No."), FieldKind::Number { decimals: 0 }),
                    true,
                ),
                (field("client", tr("Client"), FieldKind::Contact), true),
                // Offered, off by default (01/12/2026).
                (
                    field(
                        "type",
                        tr("Type"),
                        choice(tr, &[("Project", None), ("Tender", None)]),
                    ),
                    false,
                ),
                (
                    field(
                        "status",
                        tr("Status"),
                        choice(
                            tr,
                            &[
                                ("To do", None),
                                ("In progress", Some("set")),
                                ("Stand-by", Some("auto")),
                                ("Done", Some("ok")),
                            ],
                        ),
                    ),
                    true,
                ),
                (
                    field(
                        "billing",
                        tr("Billing"),
                        choice(
                            tr,
                            &[
                                ("Not billable", None),
                                ("To bill", Some("warn")),
                                ("Billed", None),
                            ],
                        ),
                    ),
                    true,
                ),
                (field("people", tr("People"), FieldKind::People), true),
                (field("due", tr("Due"), FieldKind::Date), true),
                (field("tasks", tr("Tasks"), FieldKind::Tasks), true),
                (
                    field(
                        "budget",
                        tr("Budget"),
                        FieldKind::Money {
                            currency: currency.to_owned(),
                        },
                    ),
                    false,
                ),
            ];
            let mut by_person = View::new(&tr("By person"), ViewKind::Table);
            by_person.group = Some("people".into());
            let mut by_status = View::new(&tr("By status"), ViewKind::Board);
            by_status.group = Some("status".into());
            let mut cal = View::new(&tr("Calendar"), ViewKind::Calendar);
            cal.date = Some("due".into());
            let mut all = View::new(&tr("All projects"), ViewKind::Table);
            all.sort = Some(("no".into(), false));
            Some(TableOptions {
                fields,
                views: vec![
                    (all, true),
                    (by_person, true),
                    (by_status, false),
                    (cal, true),
                ],
                // Notes (the row's pages) offered, off by default (10/12/2026, user's request).
                row_blocks: vec![(BlockKind::Tasks, true), (BlockKind::Pages, false)],
            })
        }
        Template::SocialPlanning => {
            let fields = vec![
                (field("date", tr("Date"), FieldKind::Date), true),
                (field("person", tr("Person"), FieldKind::People), true),
                // Tags (09/12/2026, user's request): a post often goes to several networks.
                (
                    field(
                        "network",
                        tr("Network"),
                        multi(
                            tr,
                            &[
                                ("Instagram", None),
                                ("LinkedIn", None),
                                ("Facebook", None),
                                ("TikTok", None),
                                ("YouTube", None),
                            ],
                        ),
                    ),
                    true,
                ),
                (
                    field(
                        "format",
                        tr("Format"),
                        choice(
                            tr,
                            &[
                                ("Post", None),
                                ("Carousel", None),
                                ("Video", None),
                                ("Reel", None),
                                ("Story", None),
                            ],
                        ),
                    ),
                    true,
                ),
                (field("text", tr("Text"), FieldKind::LongText), true),
                (
                    field(
                        "state",
                        tr("State"),
                        choice(
                            tr,
                            &[
                                ("Draft", None),
                                ("Scheduled", Some("warn")),
                                ("Published", Some("ok")),
                            ],
                        ),
                    ),
                    true,
                ),
            ];
            let mut year = View::new(&tr("This year"), ViewKind::Table);
            year.sort = Some(("date".into(), true));
            // The posts' text on several lines (mockup 68g).
            year.wrap = vec!["text".into()];
            let mut cal = View::new(&tr("Calendar"), ViewKind::Calendar);
            cal.date = Some("date".into());
            let mut board = View::new(&tr("By state"), ViewKind::Board);
            board.group = Some("state".into());
            Some(TableOptions {
                fields,
                views: vec![(year, true), (cal, true), (board, false)],
                row_blocks: vec![(BlockKind::Tasks, false), (BlockKind::Pages, false)],
            })
        }
        _ => None,
    }
}

/// Builds a page from a template.
pub fn build(
    t: Template,
    id: PageId,
    title: &str,
    parent: Option<PageId>,
    opts: Option<&TableOptions>,
    tr: &dyn Fn(&str) -> String,
) -> PageDoc {
    let p = PageDoc::new(id, t.kind(), title, parent);
    let icon = t.icon();
    if t != Template::Blank {
        let _ = p.set_icon(Some(icon));
    }
    let add = |b: Block| {
        let _ = p.insert(Place::End, &b);
    };
    let text = |k: BlockKind, s: &str| Block::new(k, s);
    match t {
        Template::Blank => {}
        Template::Table | Template::ProjectTable | Template::SocialPlanning => {
            let title_name = match t {
                Template::ProjectTable => tr("Project"),
                Template::Table => tr("Name"),
                _ => tr("Subject"),
            };
            let _ = p.put_field(&field(TITLE, title_name, FieldKind::Title));
            let fallback;
            let o = match opts {
                Some(o) => o,
                None => {
                    fallback = options(t, "EUR", tr).expect("table template");
                    &fallback
                }
            };
            for (f, on) in &o.fields {
                if *on {
                    let _ = p.put_field(f);
                }
            }
            // Its rows are projects; the planning's posts are on the Calendar (10/12/2026: the
            // table's switches, on for these two templates only).
            if t == Template::ProjectTable {
                let _ = p.set_projects(true);
            } else if t == Template::SocialPlanning && p.fields().iter().any(|f| f.id == "date") {
                let _ = p.set_calendar(Some("date"));
            }
            // No. › Project › Client (01/12/2026): the title right after the number.
            if t == Template::ProjectTable {
                let at = p
                    .fields()
                    .iter()
                    .filter(|f| f.id != TITLE)
                    .take_while(|f| f.id == "no")
                    .count();
                let _ = p.move_field(TITLE, at);
            } else if t == Template::Table {
                // Done first, at the far left (08/12/2026, user's request), then the name.
                let done = p.fields().iter().any(|f| f.id == "done");
                let _ = p.move_field(TITLE, 0);
                if done {
                    let _ = p.move_field("done", 0);
                }
            } else {
                let at = p
                    .fields()
                    .iter()
                    .filter(|f| f.id != TITLE)
                    .take_while(|f| f.id == "date")
                    .count();
                let _ = p.move_field(TITLE, at);
            }
            for (v, on) in &o.views {
                if *on {
                    let _ = p.put_view(v);
                }
            }
            if p.views().is_empty() {
                let _ = p.put_view(&View::new(&tr("Table"), ViewKind::Table));
            }
            let rows: Vec<BlockKind> = o
                .row_blocks
                .iter()
                .filter(|(_, on)| *on)
                .map(|(k, _)| *k)
                .collect();
            let _ = p.set_row_blocks(&rows);
        }
        Template::ProjectPage => {
            add(text(BlockKind::Text, ""));
            // Its table of projects (D-154): made by the app under the page when the page is
            // (a view block with no table yet).
            add(text(BlockKind::TableView, ""));
            add(text(BlockKind::Tasks, ""));
            add(text(BlockKind::Pages, ""));
        }
        Template::MeetingNotes => {
            add(text(BlockKind::H2, &tr("Agenda")));
            add(text(BlockKind::Bullet, ""));
            add(text(BlockKind::H2, &tr("Notes")));
            add(text(BlockKind::Text, ""));
            add(text(BlockKind::H2, &tr("Action items")));
            add(text(BlockKind::Task, ""));
        }
        Template::Workflow => {
            let mut c = text(
                BlockKind::Callout,
                &tr(
                    "One page per workflow: the steps, the settings, the files. To start another, duplicate this one.",
                ),
            );
            c.icon = Some("💡".into());
            add(c);
            let mut tabs = text(BlockKind::Tabs, "");
            let step = |name: &str, children: Vec<Block>| BlockTab {
                id: new_id(),
                title: tr(name),
                children,
            };
            tabs.tabs = vec![
                step(
                    "Prepare",
                    vec![
                        text(BlockKind::Number, &tr("Put the files in their folder")),
                        text(BlockKind::Number, &tr("Check their names")),
                    ],
                ),
                step(
                    "Run",
                    vec![
                        text(BlockKind::Number, &tr("Start the work")),
                        text(BlockKind::Toggle, &tr("If it fails")).with_children(vec![text(
                            BlockKind::Text,
                            &tr("Read the log, then start again."),
                        )]),
                    ],
                ),
                step(
                    "Deliver",
                    vec![
                        text(BlockKind::Task, &tr("Export")),
                        text(BlockKind::Task, &tr("Send the link")),
                    ],
                ),
            ];
            add(tabs);
        }
    }
    p
}

/// A new row of a table: its page, holding what the table asks for.
pub fn new_row(table: &PageDoc, id: PageId, title: &str) -> PageDoc {
    let p = PageDoc::new(id, NodeKind::Page, title, Some(table.id));
    for k in table.row_blocks() {
        let _ = p.insert(Place::End, &Block::new(k, ""));
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_build() {
        let tr = |s: &str| s.to_owned();
        for t in Template::ALL {
            let opts = options(t, "EUR", &tr);
            let p = build(t, PageId::new(), t.name(), None, opts.as_ref(), &tr);
            assert_eq!(p.kind(), t.kind());
            if t == Template::ProjectTable {
                let ids: Vec<_> = p.fields().iter().map(|f| f.id.clone()).collect();
                assert_eq!(
                    ids,
                    [
                        "no", TITLE, "client", "status", "billing", "people", "due", "tasks"
                    ]
                );
                assert_eq!(p.views().len(), 3);
                let row = new_row(&p, PageId::new(), "Site redesign");
                assert_eq!(row.blocks().len(), 2);
            }
            if t == Template::Workflow {
                assert_eq!(p.blocks()[1].tabs.len(), 3);
            }
        }
    }
}
