//! Notion's "Markdown & CSV" export read into the Library (D-152). The export is a tree of files:
//! a page is `Title <32 hex>.md` and its subpages are in the folder `Title <32 hex>/`; a database
//! is `Title <32 hex>.csv` (or `…_all.csv`, every row) with its rows' pages in the folder of the
//! same name. Pages become pages with their blocks; databases become tables, their columns typed
//! from their values (dates, numbers, boxes, choices, long text, links), each row a page.
//!
//! The Markdown is Notion's: `#` titles, `- [ ]` boxes, `-` lists (a list item with text under it
//! is a toggle), `1.` numbered, `>` quotes, fenced code, `---`, `<aside>` callouts.

use crate::contact::ContactKind;
use crate::library::{
    Block, BlockKind, Cell, Choice, Field, FieldKind, NodeKind, PageDoc, Place, TITLE, View,
    ViewKind, new_id, order_between,
};
use crate::templates::{self, Template};
use crate::{Contact, ContactId, MemberId, PageId};
use std::collections::BTreeMap;

/// A file of the export: its path inside it (`/`-separated) and its bytes.
pub struct File {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// What an import made: the pages, in the order to save them (parents first); the top ones have
/// no parent and go where the import was asked for.
pub struct Imported {
    pub pages: Vec<PageDoc>,
    pub tables: usize,
    pub rows: usize,
    /// Files of the export shown in a page (an image, a script; 10/12/2026): the page, its
    /// block (target `notion:<path>` until the file is kept), the file's index in the export.
    pub attachments: Vec<Attachment>,
}

/// A file of the export placed in a page by one of its blocks.
pub struct Attachment {
    pub page: PageId,
    pub block: String,
    pub file: usize,
    pub name: String,
}

/// `image%201.png` → `image 1.png`.
pub fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(hex) = std::str::from_utf8(&b[i + 1..i + 3])
            && let Ok(v) = u8::from_str_radix(hex, 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `a/b/../c.png` → `a/c.png`.
fn normal_path(p: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            x => parts.push(x),
        }
    }
    parts.join("/")
}

/// The file blocks of a page's blocks (in toggles too) that name a file of the export: their
/// target set to the file's path from the export's top, each noted to be kept.
fn attach(
    page: PageId,
    dir: &str,
    blocks: &mut [Block],
    by_path: &BTreeMap<String, usize>,
    out: &mut Vec<Attachment>,
) {
    for b in blocks.iter_mut() {
        if b.kind == BlockKind::File
            && let Some(href) = b.target.as_deref().and_then(|t| t.strip_prefix("notion:"))
        {
            let path = normal_path(&if dir.is_empty() {
                href.to_owned()
            } else {
                format!("{dir}/{href}")
            });
            match by_path.get(&path) {
                Some(i) => {
                    b.target = Some(format!("notion:{path}"));
                    out.push(Attachment {
                        page,
                        block: b.id.clone(),
                        file: *i,
                        name: path.rsplit('/').next().unwrap_or(&path).to_owned(),
                    });
                }
                // Not in the export: its name stays, as text.
                None => {
                    b.kind = BlockKind::Text;
                    b.text = href.rsplit('/').next().unwrap_or(href).to_owned();
                    b.target = None;
                }
            }
        }
        attach(page, dir, &mut b.children, by_path, out);
    }
}

/// `Title 0123…abcd` → `Title`.
pub fn clean_name(stem: &str) -> String {
    let s = stem.trim();
    if let Some((head, tail)) = s.rsplit_once(' ')
        && tail.len() == 32
        && tail.chars().all(|c| c.is_ascii_hexdigit())
    {
        return head.trim().to_owned();
    }
    s.to_owned()
}

fn stem_of(path: &str) -> (&str, &str) {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((s, e)) => (s, e),
        None => (name, ""),
    }
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

/// Length of the folders every path is in that are no page (the export's `Export-…/`, the
/// folder the zip was unpacked into), left out of the tree.
fn common_folder<'a>(paths: impl Iterator<Item = &'a str> + Clone) -> usize {
    let mut cut = 0;
    loop {
        let mut first: Option<&str> = None;
        let mut same = true;
        for p in paths.clone() {
            let rest = &p[cut..];
            let Some((seg, _)) = rest.split_once('/') else {
                same = false;
                break;
            };
            match first {
                None => first = Some(seg),
                Some(f) if f == seg => {}
                _ => {
                    same = false;
                    break;
                }
            }
        }
        match first {
            // A page of that name (`Wiki <id>.md` beside `Wiki <id>/`) would be at the level
            // above, which every path already passed: there is none.
            Some(seg) if same => cut += seg.len() + 1,
            _ => return cut,
        }
    }
}

/// Reads an export.
pub fn import(files: &[File], tr: &dyn Fn(&str) -> String) -> Imported {
    import_with(files, tr, &|_| None)
}

/// [`import`], with the members a name stands for (a People column: `Fab` → a member's id).
pub fn import_with(
    files: &[File],
    tr: &dyn Fn(&str) -> String,
    people: &dyn Fn(&str) -> Option<MemberId>,
) -> Imported {
    import_linked(files, tr, people, &|_| None)
}

/// [`import_with`], with the contacts a value stands for (10/12/2026): a column whose values are
/// mostly contacts of Cleis (`Charly Martin - charly@example-media.com`) becomes a Contact
/// column; a value that is no contact stays as typed.
pub fn import_linked(
    files: &[File],
    tr: &dyn Fn(&str) -> String,
    people: &dyn Fn(&str) -> Option<MemberId>,
    contacts: &dyn Fn(&str) -> Option<ContactId>,
) -> Imported {
    // Notion's paths: the folder of a page has the page's file name without `.md`.
    let mut md: BTreeMap<String, &File> = BTreeMap::new();
    let mut csv: BTreeMap<String, &File> = BTreeMap::new();
    let mut by_path: BTreeMap<String, usize> = BTreeMap::new();
    let index: BTreeMap<*const File, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (f as *const File, i))
        .collect();
    let kept: Vec<(String, &File)> = files
        .iter()
        .map(|f| {
            (
                f.path
                    .replace('\\', "/")
                    .trim_start_matches("./")
                    .to_owned(),
                f,
            )
        })
        .filter(|(p, _)| !p.split('/').any(|seg| seg.starts_with("__MACOSX")))
        .collect();
    let strip = common_folder(kept.iter().map(|(p, _)| p.as_str()));
    for (p, f) in kept {
        let p = p[strip..].to_owned();
        let (stem, ext) = stem_of(&p);
        let key = if dir_of(&p).is_empty() {
            stem.to_owned()
        } else {
            format!("{}/{}", dir_of(&p), stem)
        };
        if let Some(i) = index.get(&(f as *const File)) {
            by_path.insert(normal_path(&p), *i);
        }
        match ext.to_ascii_lowercase().as_str() {
            "md" => {
                md.insert(key, f);
            }
            "csv" => {
                // `X_all.csv` holds every row; `X.csv` only the view exported.
                if let Some(k) = key.strip_suffix("_all") {
                    csv.insert(k.to_owned(), f);
                } else {
                    csv.entry(key).or_insert(f);
                }
            }
            _ => {}
        }
    }
    let mut out = Imported {
        pages: vec![],
        tables: 0,
        rows: 0,
        attachments: vec![],
    };
    // Every node by its key (path without extension).
    let mut ids: BTreeMap<String, PageId> = BTreeMap::new();
    let mut keys: Vec<String> = md.keys().chain(csv.keys()).cloned().collect();
    keys.sort_by_key(|k| (k.matches('/').count(), k.clone()));
    keys.dedup();
    // Folders that hold pages but are no page themselves (the export's top folder…).
    let mut order: BTreeMap<Option<PageId>, f64> = BTreeMap::new();
    let mut next_order = |parent: Option<PageId>| {
        let o = order.entry(parent).or_insert(-1.);
        *o = order_between(Some(*o), None);
        *o
    };
    let folder_of = |dir: &str,
                     ids: &mut BTreeMap<String, PageId>,
                     out: &mut Imported,
                     next_order: &mut dyn FnMut(Option<PageId>) -> f64|
     -> Option<PageId> {
        if dir.is_empty() {
            return None;
        }
        // Each level of the path: an existing page, or a folder made for it.
        let mut parent = None;
        let mut path = String::new();
        for seg in dir.split('/') {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(seg);
            parent = Some(match ids.get(&path) {
                Some(id) => *id,
                None => {
                    let id = PageId::new();
                    let d = PageDoc::new(id, NodeKind::Folder, &clean_name(seg), parent);
                    let _ = d.set_order(next_order(parent));
                    out.pages.push(d);
                    ids.insert(path.clone(), id);
                    id
                }
            });
        }
        parent
    };
    for key in keys {
        if ids.contains_key(&key) {
            continue;
        }
        // A row's page is read with its table.
        let dir = dir_of(&key).to_owned();
        if csv.contains_key(&dir) {
            continue;
        }
        let parent = folder_of(&dir, &mut ids, &mut out, &mut next_order);
        let title = clean_name(stem_of(&key).0);
        let id = PageId::new();
        ids.insert(key.clone(), id);
        if let Some(f) = csv.get(&key) {
            let text = crate::import_csv::decode(&f.bytes);
            let rows_md: BTreeMap<String, &File> = md
                .iter()
                .filter(|(k, _)| dir_of(k) == key)
                .map(|(k, f)| (clean_name(stem_of(k).0), *f))
                .collect();
            let (table, rows) = social_from(id, &title, parent, &text, &rows_md, tr, people)
                .or_else(|| {
                    projects_from(
                        id,
                        &title,
                        parent,
                        &text,
                        &rows_md,
                        tr,
                        Links { people, contacts },
                    )
                })
                .unwrap_or_else(|| {
                    table_from(
                        id,
                        &title,
                        parent,
                        &text,
                        &rows_md,
                        tr,
                        Links { people, contacts },
                    )
                });
            let _ = table.set_order(next_order(parent));
            out.tables += 1;
            out.rows += rows.len();
            out.pages.push(table);
            out.pages.extend(rows);
            // The rows' own subpages, if any, are not kept apart: their folder is the table's.
            ids.insert(key.clone(), id);
            continue;
        }
        let Some(f) = md.get(&key) else { continue };
        let text = crate::import_csv::decode(&f.bytes);
        let (doc_title, mut blocks) = parse_page(&text);
        attach(id, &dir, &mut blocks, &by_path, &mut out.attachments);
        let d = PageDoc::new(
            id,
            NodeKind::Page,
            if doc_title.is_empty() {
                &title
            } else {
                &doc_title
            },
            parent,
        );
        for b in &blocks {
            let _ = d.insert(Place::End, b);
        }
        let _ = d.set_order(next_order(parent));
        out.pages.push(d);
    }
    out
}

/// Who a table's values stand for: members, contacts.
#[derive(Clone, Copy)]
struct Links<'a> {
    people: &'a dyn Fn(&str) -> Option<MemberId>,
    contacts: &'a dyn Fn(&str) -> Option<ContactId>,
}

/// A database: its columns typed from the values, a row page for each line.
fn table_from(
    id: PageId,
    title: &str,
    parent: Option<PageId>,
    text: &str,
    rows_md: &BTreeMap<String, &File>,
    tr: &dyn Fn(&str) -> String,
    links: Links,
) -> (PageDoc, Vec<PageDoc>) {
    let Links { people, contacts } = links;
    let t = PageDoc::new(id, NodeKind::Table, title, parent);
    let _ = t.set_icon(Some("cleis:table"));
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers: Vec<String> = rdr
        .headers()
        .map(|h| h.iter().map(|x| x.trim().to_owned()).collect())
        .unwrap_or_default();
    let lines: Vec<Vec<String>> = rdr
        .records()
        .filter_map(Result::ok)
        .map(|r| r.iter().map(|c| c.trim().to_owned()).collect())
        .collect();
    let mut fields: Vec<Field> = vec![];
    for (i, h) in headers.iter().enumerate() {
        let values: Vec<&str> = lines
            .iter()
            .map(|l| l.get(i).map(String::as_str).unwrap_or(""))
            .filter(|v| !v.is_empty())
            .collect();
        let found = values.iter().filter(|v| contacts(v).is_some()).count();
        let members =
            |v: &str| -> Option<Vec<MemberId>> { v.split(',').map(|n| people(n.trim())).collect() };
        let kind = if i == 0 {
            FieldKind::Title
        } else if !values.is_empty() && values.iter().all(|v| members(v).is_some()) {
            // Members of the organization (`Assigned to`).
            FieldKind::People
        } else if found > 0 && found * 2 >= values.len() {
            FieldKind::Contact
        } else {
            guess_kind(h, &values)
        };
        fields.push(Field {
            id: if i == 0 { TITLE.to_owned() } else { new_id() },
            name: if h.is_empty() { tr("Name") } else { h.clone() },
            kind,
            width: None,
        });
    }
    if fields.is_empty() {
        fields.push(Field {
            id: TITLE.into(),
            name: tr("Name"),
            kind: FieldKind::Title,
            width: None,
        });
    }
    for f in &fields {
        let _ = t.put_field(f);
    }
    let _ = t.put_view(&View::new(&tr("Table"), ViewKind::Table));
    let mut rows = vec![];
    for (n, l) in lines.iter().enumerate() {
        let name = l.first().cloned().unwrap_or_default();
        let r = PageDoc::new(PageId::new(), NodeKind::Page, &name, Some(id));
        let _ = r.set_order(n as f64);
        for (i, f) in fields.iter().enumerate().skip(1) {
            let v = l.get(i).map(String::as_str).unwrap_or("");
            if f.kind == FieldKind::People && !v.is_empty() {
                let m: Vec<MemberId> = v.split(',').filter_map(|n| people(n.trim())).collect();
                let _ = r.set_cell(&f.id, Some(&Cell::People(m)));
                continue;
            }
            if f.kind == FieldKind::Contact && !v.is_empty() {
                // Not a contact (a brand…): the name as typed (D-154).
                let c = contacts(v).map_or_else(|| Cell::Text(v.to_owned()), Cell::Contact);
                let _ = r.set_cell(&f.id, Some(&c));
                continue;
            }
            if let Some(c) = cell_for(&f.kind, v) {
                let _ = r.set_cell(&f.id, Some(&c));
            }
        }
        row_blocks(&r, &name, &headers, rows_md);
        rows.push(r);
    }
    (t, rows)
}

/// A row's own page, when the export has one: its blocks.
fn row_blocks(r: &PageDoc, name: &str, headers: &[String], rows_md: &BTreeMap<String, &File>) {
    let Some(f) = rows_md.get(name) else { return };
    let text = crate::import_csv::decode(&f.bytes);
    let (_, blocks) = parse_page(&text);
    // The row's properties, written again at the top of its page by Notion, are left
    // out: they are its values.
    let props: Vec<String> = headers.iter().map(|h| format!("{h}:")).collect();
    for b in blocks.iter().filter(|b| {
        !(b.kind == BlockKind::Text
            && b.text
                .lines()
                .all(|line| props.iter().any(|p| line.starts_with(p.as_str()))))
    }) {
        let _ = r.insert(Place::End, b);
    }
}

/// The contact a table's value stands for (10/12/2026): its e-mail address, or its name when
/// only one contact has it — `Charly Martin - charly@example-media.com`,
/// `Julia Dupont (imp DELTA)`, `mailto:a@example-print.com`. A sentence, a link or two contacts
/// stand for none.
pub fn contact_in(v: &str, list: &[Contact]) -> Option<ContactId> {
    let v = v.trim();
    if v.is_empty() || v.chars().count() > 120 || v.contains('\n') {
        return None;
    }
    let pieces: Vec<&str> = v
        .split(" - ")
        .flat_map(|p| p.split(" / "))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if pieces.len() > 3 {
        return None;
    }
    let mut found = None;
    for p in pieces {
        let p = p.trim_start_matches("mailto:");
        let id = if p.contains('@') && !p.contains(' ') {
            list.iter()
                .find(|c| {
                    c.emails
                        .iter()
                        .any(|e| e.value.trim().eq_ignore_ascii_case(p))
                })
                .map(|c| c.id)
        } else if p.contains("://") || p.split_whitespace().count() > 5 {
            return None;
        } else {
            let n = name_key(p);
            let hits: Vec<&Contact> = list
                .iter()
                .filter(|c| !n.is_empty() && names_of(c).contains(&n))
                .collect();
            (hits.len() == 1).then(|| hits[0].id)
        };
        match (found, id) {
            (None, Some(i)) => found = Some(i),
            (Some(a), Some(b)) if a != b => return None,
            _ => {}
        }
    }
    found
}

/// A name compared: no case, no accents, no `(…)`, single spaces.
fn name_key(n: &str) -> String {
    let cut = match n.find('(') {
        Some(i) if i > 0 => &n[..i],
        _ => n,
    };
    plain(cut).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The names a contact goes by: as shown, given then family, family then given.
fn names_of(c: &Contact) -> Vec<String> {
    let mut v = vec![name_key(&c.display_name())];
    if c.kind != ContactKind::Organization {
        v.push(name_key(&format!("{} {}", c.given, c.family)));
        v.push(name_key(&format!("{} {}", c.family, c.given)));
    }
    if !c.company.is_empty() && c.given.is_empty() && c.family.is_empty() {
        v.push(name_key(&c.company));
    }
    v
}

/// `État` → `etat`: a column's name or a value, compared without case or accents.
fn plain(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// The template's field a column of a social media planning stands for (English or French).
fn social_role(header: &str) -> Option<&'static str> {
    Some(match plain(header).as_str() {
        "date" | "publication date" | "date de publication" => "date",
        "network" | "networks" | "reseau" | "reseaux" | "platform" | "plateforme" => "network",
        "state" | "status" | "etat" | "statut" => "state",
        "format" | "contenu" | "content" | "type" => "format",
        "text" | "texte" | "caption" | "legende" | "copy" => "text",
        "person" | "people" | "personne" | "personnes" | "owner" | "responsable" => "person",
        "subject" | "sujet" | "name" | "nom" | "title" | "titre" | "post" => TITLE,
        _ => return None,
    })
}

/// The template's own option a value is, in English or French (`Carrousel` → `Carousel`).
fn social_option(field: &str, v: &str) -> Option<&'static str> {
    let v = plain(v);
    Some(match (field, v.as_str()) {
        ("network", "instagram" | "insta") => "Instagram",
        ("network", "linkedin") => "LinkedIn",
        ("network", "facebook" | "fb") => "Facebook",
        ("network", "tiktok") => "TikTok",
        ("network", "youtube") => "YouTube",
        ("format", "post" | "publication") => "Post",
        ("format", "carousel" | "carrousel") => "Carousel",
        ("format", "video") => "Video",
        ("format", "reel" | "reels") => "Reel",
        ("format", "story" | "stories") => "Story",
        ("state", "draft" | "brouillon" | "idea" | "idee") => "Draft",
        ("state", "scheduled" | "programme" | "planned" | "planifie") => "Scheduled",
        ("state", "published" | "publie" | "posted" | "done") => "Published",
        _ => return None,
    })
}

/// A Notion export of a social media planning (09/12/2026, user's request): a table with a
/// date, a network and a state or a format becomes the template's table — its fields, views
/// (by date, calendar, by state) and icon. Networks and formats are its options, others are
/// added; several networks are tags; people are members when a name is one, else kept as text
/// in a column of their own. Columns the template has not (a theme, remarks) are kept, typed
/// from their values.
fn social_from(
    id: PageId,
    title: &str,
    parent: Option<PageId>,
    text: &str,
    rows_md: &BTreeMap<String, &File>,
    tr: &dyn Fn(&str) -> String,
    people: &dyn Fn(&str) -> Option<MemberId>,
) -> Option<(PageDoc, Vec<PageDoc>)> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers: Vec<String> = rdr
        .headers()
        .ok()?
        .iter()
        .map(|x| x.trim().to_owned())
        .collect();
    let lines: Vec<Vec<String>> = rdr
        .records()
        .filter_map(Result::ok)
        .map(|r| r.iter().map(|c| c.trim().to_owned()).collect())
        .collect();
    // Each role taken by its first column.
    let mut role: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (i, h) in headers.iter().enumerate() {
        if let Some(r) = social_role(h) {
            role.entry(r).or_insert(i);
        }
    }
    if !(role.contains_key("date")
        && role.contains_key("network")
        && (role.contains_key("state") || role.contains_key("format")))
    {
        return None;
    }
    let opts = templates::options(Template::SocialPlanning, "EUR", tr)?;
    let t = templates::build(Template::SocialPlanning, id, title, parent, Some(&opts), tr);
    let cell = |l: &Vec<String>, i: Option<&usize>| -> String {
        i.and_then(|i| l.get(*i)).cloned().unwrap_or_default()
    };
    let parts = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .collect()
    };
    // Options: the template's, then each other value met, in the order met.
    let mut options: BTreeMap<&str, Vec<Choice>> = BTreeMap::new();
    for f in t.fields() {
        if let FieldKind::Choice { options: o } | FieldKind::Multi { options: o } = f.kind {
            options.insert(
                match f.id.as_str() {
                    "network" => "network",
                    "format" => "format",
                    "state" => "state",
                    _ => continue,
                },
                o,
            );
        }
    }
    let label_of = |field: &str, v: &str| -> String {
        social_option(field, v).map_or_else(|| v.to_owned(), tr)
    };
    for l in &lines {
        for field in ["network", "format", "state"] {
            let raw = cell(l, role.get(field));
            let values = if field == "network" {
                parts(&raw)
            } else {
                vec![raw].into_iter().filter(|v| !v.is_empty()).collect()
            };
            let o = options.get_mut(field).expect("template option");
            for v in values {
                let label = label_of(field, &v);
                if !o.iter().any(|c| plain(&c.label) == plain(&label)) {
                    o.push(Choice::new(&label, None));
                }
            }
        }
    }
    let pick = |field: &str, v: &str| -> Option<String> {
        let label = label_of(field, v);
        options[field]
            .iter()
            .find(|c| plain(&c.label) == plain(&label))
            .map(|c| c.id.clone())
    };
    // People: names no member has go to a text column.
    let mut unknown = false;
    let person: Vec<(Vec<MemberId>, Vec<String>)> = lines
        .iter()
        .map(|l| {
            let mut ids = vec![];
            let mut names = vec![];
            for n in parts(&cell(l, role.get("person"))) {
                match people(&n) {
                    Some(m) if !ids.contains(&m) => ids.push(m),
                    Some(_) => {}
                    None => names.push(n),
                }
            }
            unknown |= !names.is_empty();
            (ids, names)
        })
        .collect();
    for mut f in t.fields() {
        let key = match f.id.as_str() {
            "network" | "format" | "state" => f.id.clone(),
            _ => continue,
        };
        let o = options[key.as_str()].clone();
        f.kind = match f.kind {
            FieldKind::Multi { .. } => FieldKind::Multi { options: o },
            _ => FieldKind::Choice { options: o },
        };
        let _ = t.put_field(&f);
    }
    if let Some(i) = role.get(TITLE) {
        let mut f = t.fields().into_iter().find(|f| f.id == TITLE)?;
        f.name = headers[*i].clone();
        let _ = t.put_field(&f);
    }
    let person_text = unknown.then(|| {
        let name = role
            .get("person")
            .map_or_else(|| tr("Person"), |i| headers[*i].clone());
        let f = Field {
            id: new_id(),
            name: format!("{name} ({})", tr("names")),
            kind: FieldKind::Text,
            width: None,
        };
        let _ = t.put_field(&f);
        f.id
    });
    // The other columns, typed from their values as in any table.
    let taken: Vec<usize> = role.values().copied().collect();
    let mut extra: Vec<(usize, Field)> = vec![];
    for (i, h) in headers.iter().enumerate() {
        if taken.contains(&i) || h.is_empty() {
            continue;
        }
        let values: Vec<&str> = lines
            .iter()
            .map(|l| l.get(i).map(String::as_str).unwrap_or(""))
            .filter(|v| !v.is_empty())
            .collect();
        // Remarks are free text, even when a few repeat.
        let notes = matches!(
            plain(h).as_str(),
            "remarques" | "remarque" | "remarks" | "notes" | "note" | "comments" | "commentaires"
        );
        let f = Field {
            id: new_id(),
            name: h.clone(),
            kind: if notes {
                FieldKind::Text
            } else {
                guess_kind(h, &values)
            },
            width: None,
        };
        let _ = t.put_field(&f);
        extra.push((i, f));
    }
    let fields = t.fields();
    let kind_of = |id: &str| fields.iter().find(|f| f.id == id).map(|f| f.kind.clone());
    let mut rows = vec![];
    for (n, l) in lines.iter().enumerate() {
        // A post without a subject is named by the start of its text.
        let mut name = cell(l, role.get(TITLE));
        if name.is_empty() {
            let body = cell(l, role.get("text"));
            let first = body.lines().find(|x| !x.trim().is_empty()).unwrap_or("");
            name = first.chars().take(60).collect::<String>().trim().to_owned();
            if first.chars().count() > 60 {
                name.push('…');
            }
        }
        let r = templates::new_row(&t, PageId::new(), &name);
        let _ = r.set_order(n as f64);
        if let Some(d) = date_of(&cell(l, role.get("date"))) {
            let _ = r.set_cell("date", Some(&Cell::Date(d)));
        }
        let nets: Vec<String> = parts(&cell(l, role.get("network")))
            .iter()
            .filter_map(|v| pick("network", v))
            .collect();
        if !nets.is_empty() {
            let _ = r.set_cell("network", Some(&Cell::Choices(nets)));
        }
        for field in ["format", "state"] {
            if let Some(c) = pick(field, &cell(l, role.get(field))) {
                let _ = r.set_cell(field, Some(&Cell::Choice(c)));
            }
        }
        let body = cell(l, role.get("text"));
        if !body.is_empty() {
            let _ = r.set_cell("text", Some(&Cell::Text(body)));
        }
        let (ids, names) = &person[n];
        if !ids.is_empty() {
            let _ = r.set_cell("person", Some(&Cell::People(ids.clone())));
        }
        if let (Some(f), false) = (&person_text, names.is_empty()) {
            let _ = r.set_cell(f, Some(&Cell::Text(names.join(", "))));
        }
        for (i, f) in &extra {
            let v = l.get(*i).map(String::as_str).unwrap_or("");
            if let Some(c) = kind_of(&f.id).and_then(|k| cell_for(&k, v)) {
                let _ = r.set_cell(&f.id, Some(&c));
            }
        }
        row_blocks(&r, &name, &headers, rows_md);
        rows.push(r);
    }
    // A view per month of the posts (09/12/2026, user's request), as Notion's months.
    let dates = rows.iter().filter_map(|r| match r.cell("date") {
        Some(Cell::Date(d)) => Some(d),
        _ => None,
    });
    let name = |y: i64, m: u32| format!("{} {y}", tr(crate::work::MONTHS[m as usize - 1]));
    for v in crate::library::missing_month_views(&t.views(), dates, &name) {
        let _ = t.put_view(&v);
    }
    Some((t, rows))
}

/// The field of a project table a column stands for (English or French, 10/12/2026).
fn project_role(header: &str) -> Option<&'static str> {
    Some(match plain(header).as_str() {
        "projet" | "project" | "nom" | "name" | "titre" | "title" => TITLE,
        "dossier" | "no" | "no." | "n°" | "numero" | "number" | "job" => "no",
        "client" | "clients" | "customer" => "client",
        "statut" | "status" | "etat" | "avancement" | "stage" => "status",
        "facturation" | "billing" | "invoicing" => "billing",
        "personne assignee" | "personnes" | "assigned to" | "people" | "equipe" | "team" => {
            "people"
        }
        "typologie" | "type" => "type",
        "echeance" | "due" | "date limite" | "deadline" => "due",
        "budget" => "budget",
        _ => return None,
    })
}

/// The template's own option a value is (`En cours` → In progress, `Facturé` → Billed).
fn project_option(field: &str, v: &str) -> Option<&'static str> {
    let v = plain(v);
    Some(match (field, v.as_str()) {
        ("status", "a faire" | "a venir" | "a faire - a venir" | "to do" | "todo") => "To do",
        ("status", "pas commence" | "not started" | "nouveau" | "new") => "To do",
        ("status", "en cours" | "in progress" | "doing") => "In progress",
        ("status", "stand-by" | "standby" | "en pause" | "en attente" | "on hold") => "Stand-by",
        ("status", "termine" | "fini" | "done" | "livre" | "complete") => "Done",
        ("billing", "ne pas facturer" | "non facturable" | "not billable") => "Not billable",
        ("billing", "a facturer" | "to bill") => "To bill",
        ("billing", "facture" | "billed" | "paye" | "paid") => "Billed",
        ("type", "projet" | "project") => "Project",
        ("type", "appel d'offre" | "appel d'offres" | "appel doffre" | "ao" | "tender") => "Tender",
        _ => return None,
    })
}

/// A Notion export of projects (10/12/2026, user's request): a table with a status and a client
/// or a job number becomes Cleis' project table — its fields (No., Client, Status, Billing,
/// People, Due, Tasks), views and row pages. Clients that are contacts are linked, people that
/// are members too; the others stay as typed.
fn projects_from(
    id: PageId,
    title: &str,
    parent: Option<PageId>,
    text: &str,
    rows_md: &BTreeMap<String, &File>,
    tr: &dyn Fn(&str) -> String,
    links: Links,
) -> Option<(PageDoc, Vec<PageDoc>)> {
    let Links { people, contacts } = links;
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers: Vec<String> = rdr
        .headers()
        .ok()?
        .iter()
        .map(|x| x.trim().to_owned())
        .collect();
    let lines: Vec<Vec<String>> = rdr
        .records()
        .filter_map(Result::ok)
        .map(|r| r.iter().map(|c| c.trim().to_owned()).collect())
        .filter(|l: &Vec<String>| l.iter().any(|c| !c.is_empty()))
        .collect();
    let mut role: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (i, h) in headers.iter().enumerate() {
        if let Some(r) = project_role(h) {
            role.entry(r).or_insert(i);
        }
    }
    role.entry(TITLE).or_insert(0);
    if !(role.contains_key("status") && (role.contains_key("no") || role.contains_key("client"))) {
        return None;
    }
    let mut opts = templates::options(Template::ProjectTable, "EUR", tr)?;
    // Type and Budget shown when the export has them.
    for (f, on) in opts.fields.iter_mut() {
        if role.contains_key(f.id.as_str()) {
            *on = true;
        }
    }
    let t = templates::build(Template::ProjectTable, id, title, parent, Some(&opts), tr);
    let cell = |l: &Vec<String>, r: &str| -> String {
        role.get(r)
            .and_then(|i| l.get(*i))
            .cloned()
            .unwrap_or_default()
    };
    // Choices: the template's, then each other value met.
    let mut options: BTreeMap<&str, Vec<Choice>> = BTreeMap::new();
    for f in t.fields() {
        if let FieldKind::Choice { options: o } = f.kind
            && let Some(k) = ["status", "billing", "type"]
                .into_iter()
                .find(|k| *k == f.id)
        {
            options.insert(k, o);
        }
    }
    let label_of = |field: &str, v: &str| -> String {
        project_option(field, v).map_or_else(|| v.to_owned(), tr)
    };
    for l in &lines {
        for (field, o) in options.iter_mut() {
            let v = cell(l, field);
            if v.is_empty() {
                continue;
            }
            let label = label_of(field, &v);
            if !o.iter().any(|c| plain(&c.label) == plain(&label)) {
                o.push(Choice::new(&label, None));
            }
        }
    }
    for mut f in t.fields() {
        if let Some(o) = options.get(f.id.as_str()) {
            f.kind = FieldKind::Choice { options: o.clone() };
            let _ = t.put_field(&f);
        }
    }
    let pick = |field: &str, v: &str| -> Option<String> {
        let label = label_of(field, v);
        options
            .get(field)?
            .iter()
            .find(|c| plain(&c.label) == plain(&label))
            .map(|c| c.id.clone())
    };
    if let Some(i) = role.get(TITLE) {
        let mut f = t.fields().into_iter().find(|f| f.id == TITLE)?;
        f.name = headers[*i].clone();
        let _ = t.put_field(&f);
    }
    let parts = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|p| p.trim().to_owned())
            .filter(|p| !p.is_empty())
            .collect()
    };
    // People no member is: a text column of names.
    let person: Vec<(Vec<MemberId>, Vec<String>)> = lines
        .iter()
        .map(|l| {
            let mut ids = vec![];
            let mut names = vec![];
            for n in parts(&cell(l, "people")) {
                match people(&n) {
                    Some(m) if !ids.contains(&m) => ids.push(m),
                    Some(_) => {}
                    None => names.push(n),
                }
            }
            (ids, names)
        })
        .collect();
    let person_text = person.iter().any(|(_, n)| !n.is_empty()).then(|| {
        let name = role
            .get("people")
            .map_or_else(|| tr("People"), |i| headers[*i].clone());
        let f = Field {
            id: new_id(),
            name: format!("{name} ({})", tr("names")),
            kind: FieldKind::Text,
            width: None,
        };
        let _ = t.put_field(&f);
        f.id
    });
    // The other columns, typed from their values; remarks as free text.
    let taken: Vec<usize> = role.values().copied().collect();
    let mut extra: Vec<(usize, Field)> = vec![];
    for (i, h) in headers.iter().enumerate() {
        if taken.contains(&i) || h.is_empty() {
            continue;
        }
        let values: Vec<&str> = lines
            .iter()
            .map(|l| l.get(i).map(String::as_str).unwrap_or(""))
            .filter(|v| !v.is_empty())
            .collect();
        // An empty column, or Notion's own "État" left at its first value: not kept.
        if values.is_empty() {
            continue;
        }
        let notes = matches!(
            plain(h).as_str(),
            "remarques" | "remarque" | "remarks" | "notes" | "note" | "comments" | "commentaires"
        );
        let f = Field {
            id: new_id(),
            name: h.clone(),
            kind: if notes {
                FieldKind::Text
            } else {
                guess_kind(h, &values)
            },
            width: None,
        };
        let _ = t.put_field(&f);
        extra.push((i, f));
    }
    let fields = t.fields();
    let kind_of = |id: &str| fields.iter().find(|f| f.id == id).map(|f| f.kind.clone());
    let mut rows = vec![];
    for (n, l) in lines.iter().enumerate() {
        let name = cell(l, TITLE)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let r = templates::new_row(&t, PageId::new(), &name);
        let _ = r.set_order(n as f64);
        let no = cell(l, "no");
        if !no.is_empty() {
            let c = no
                .replace([' ', '\u{a0}'], "")
                .parse::<f64>()
                .map_or_else(|_| Cell::Text(no.clone()), Cell::Number);
            let _ = r.set_cell("no", Some(&c));
        }
        let client = cell(l, "client");
        if !client.is_empty() {
            // Not a contact (a brand…): the name as typed (D-154).
            let c = contacts(&client).map_or_else(|| Cell::Text(client.clone()), Cell::Contact);
            let _ = r.set_cell("client", Some(&c));
        }
        for field in ["status", "billing", "type"] {
            if let Some(c) = pick(field, &cell(l, field)) {
                let _ = r.set_cell(field, Some(&Cell::Choice(c)));
            }
        }
        if let Some(d) = date_of(&cell(l, "due")) {
            let _ = r.set_cell("due", Some(&Cell::Date(d)));
        }
        let (ids, names) = &person[n];
        if !ids.is_empty() {
            let _ = r.set_cell("people", Some(&Cell::People(ids.clone())));
        }
        if let (Some(f), false) = (&person_text, names.is_empty()) {
            let _ = r.set_cell(f, Some(&Cell::Text(names.join(", "))));
        }
        for (i, f) in &extra {
            let v = l.get(*i).map(String::as_str).unwrap_or("");
            if let Some(c) = kind_of(&f.id).and_then(|k| cell_for(&k, v)) {
                let _ = r.set_cell(&f.id, Some(&c));
            }
        }
        row_blocks(&r, &name, &headers, rows_md);
        rows.push(r);
    }
    Some((t, rows))
}

fn guess_kind(name: &str, values: &[&str]) -> FieldKind {
    if values.is_empty() {
        return FieldKind::Text;
    }
    let all = |f: &dyn Fn(&str) -> bool| values.iter().all(|v| f(v));
    if all(&|v| matches!(v, "Yes" | "No" | "yes" | "no" | "Oui" | "Non")) {
        return FieldKind::Checkbox;
    }
    if all(&|v| v.starts_with("http://") || v.starts_with("https://")) {
        return FieldKind::Url;
    }
    if all(&|v| {
        v.replace([' ', '\u{a0}'], "")
            .replace(',', ".")
            .parse::<f64>()
            .is_ok()
    }) {
        let decimals = values
            .iter()
            .map(|v| v.rsplit_once(['.', ',']).map_or(0, |(_, d)| d.len()))
            .max()
            .unwrap_or(0)
            .min(4) as u8;
        return FieldKind::Number { decimals };
    }
    if all(&|v| date_of(v).is_some()) {
        return FieldKind::Date;
    }
    let avg = values.iter().map(|v| v.chars().count()).sum::<usize>() / values.len();
    if avg > 80 {
        return FieldKind::LongText;
    }
    // Short lists, their items met on several rows (`Graphiste, Monteur`): tags (10/12/2026).
    let items: Vec<&str> = values
        .iter()
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect();
    let mut kinds: Vec<&str> = items.clone();
    kinds.sort();
    kinds.dedup();
    if values.iter().any(|v| v.contains(','))
        && items
            .iter()
            .all(|x| x.chars().count() <= 30 && x.split_whitespace().count() <= 3)
        && kinds.len() * 2 <= items.len()
        && kinds.len() <= 30
    {
        return FieldKind::Multi {
            options: kinds.iter().map(|d| Choice::new(d, None)).collect(),
        };
    }
    // Few short values, some repeated, or a column named like Notion's selects: a choice.
    let mut distinct: Vec<&str> = values.to_vec();
    distinct.sort();
    distinct.dedup();
    let select = [
        "status",
        "type",
        "priority",
        "stage",
        "category",
        "état",
        "statut",
        "priorité",
    ]
    .contains(&name.to_lowercase().as_str());
    if distinct.len() <= 12 && avg <= 40 && (distinct.len() < values.len() || select) {
        return FieldKind::Choice {
            options: distinct.iter().map(|d| Choice::new(d, None)).collect(),
        };
    }
    FieldKind::Text
}

/// Notion's dates (`November 30, 2026`, `30/11/2026`, a range by its start): the CSV import's.
fn date_of(v: &str) -> Option<i64> {
    crate::import_csv::parse_date(v).and_then(|d| crate::work::parse_iso(&d))
}

fn cell_for(kind: &FieldKind, v: &str) -> Option<Cell> {
    if v.is_empty() {
        return None;
    }
    match kind {
        FieldKind::Date => date_of(v).map(Cell::Date),
        FieldKind::Checkbox => Some(Cell::Bool(matches!(v, "Yes" | "yes" | "Oui"))),
        FieldKind::Choice { options } => options
            .iter()
            .find(|o| o.label == v)
            .map(|o| Cell::Choice(o.id.clone())),
        FieldKind::Multi { options } => Some(Cell::Choices(
            v.split(',')
                .filter_map(|x| options.iter().find(|o| o.label == x.trim()))
                .map(|o| o.id.clone())
                .collect(),
        )),
        FieldKind::Number { .. } => v
            .replace([' ', '\u{a0}'], "")
            .replace(',', ".")
            .parse()
            .ok()
            .map(Cell::Number),
        _ => Some(Cell::Text(v.to_owned())),
    }
}

/// Notion's links between pages (`[Text](Other%20Page%20<id>.md)`) become their text: the page
/// they point at gets another id here. Web links stay; an image (`![name](file.png)`) leaves its
/// name.
fn inline_of(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let after = &rest[i..];
        let Some(close) = after.find("](") else {
            break;
        };
        let Some(end) = after[close..].find(')') else {
            break;
        };
        let label = &after[1..close];
        let target = &after[close + 2..close + end];
        let head = &rest[..i];
        if label.is_empty() {
            // Notion writes `[](https://…)https://…`: the empty link adds nothing.
            out.push_str(head.strip_suffix('!').unwrap_or(head));
        } else if target.starts_with("http://") || target.starts_with("https://") {
            out.push_str(head);
            out.push_str(&after[..close + end + 1]);
        } else {
            out.push_str(head.strip_suffix('!').unwrap_or(head));
            out.push_str(label);
        }
        rest = &after[close + end + 1..];
    }
    out.push_str(rest);
    out
}

/// A page's Markdown: its title and its blocks.
pub fn parse_page(text: &str) -> (String, Vec<Block>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    let mut title = String::new();
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }
    if i < lines.len()
        && let Some(t) = lines[i].strip_prefix("# ")
    {
        title = t.trim().to_owned();
        i += 1;
    }
    (title, parse_blocks(&lines[i..]))
}

/// The cells of a Markdown table's line (`\|` keeps a bar in a cell).
fn split_row(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|');
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut cells = vec![];
    let mut cur = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cur.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cur).trim().to_owned()),
            _ => cur.push(c),
        }
    }
    cells.push(cur.trim().to_owned());
    cells
}

fn indent_of(l: &str) -> usize {
    let mut n = 0;
    for c in l.chars() {
        match c {
            ' ' => n += 1,
            '\t' => n += 4,
            _ => break,
        }
    }
    n
}

/// `![alt](file.png)` or `[name](file.bat)` alone on its line: a file of the export shown in
/// the page (10/12/2026). Web links and pages (`.md`, `.csv`) are not files.
fn file_line(t: &str) -> Option<(String, String)> {
    let t = t.trim();
    let body = t.strip_prefix('!').unwrap_or(t);
    let body = body.strip_prefix('[')?;
    let close = body.rfind("](")?;
    let href = body[close + 2..].strip_suffix(')')?;
    let alt = &body[..close];
    let href = url_decode(href.trim());
    let lower = href.to_ascii_lowercase();
    if href.is_empty()
        || href.contains("://")
        || lower.starts_with("mailto:")
        || lower.ends_with(".md")
        || lower.ends_with(".csv")
        || !href.contains('.')
    {
        return None;
    }
    Some((alt.to_owned(), href))
}

/// A callout's icon on its own first line (`0️⃣`, `🧭`): a few characters, no letter.
fn icon_line(t: &str) -> bool {
    let t = t.trim();
    !t.is_empty()
        && t.chars().count() <= 8
        && !t.chars().any(|c| c.is_alphabetic())
        && !t.is_ascii()
}

fn parse_blocks(lines: &[&str]) -> Vec<Block> {
    parse_blocks_with(lines, false)
}

/// Text pasted in a page (D-155): Markdown becomes its blocks, each plain line a paragraph of
/// its own (as Notion does).
pub fn pasted_blocks(text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    parse_blocks_with(&lines, true)
}

/// `apart`: each line of plain text its own paragraph.
fn parse_blocks_with(lines: &[&str], apart: bool) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    let mut i = 0;
    let mut para: Vec<String> = vec![];
    let flush = |para: &mut Vec<String>, out: &mut Vec<Block>| {
        if !para.is_empty() {
            out.push(Block::new(BlockKind::Text, &inline_of(&para.join("\n"))));
            para.clear();
        }
    };
    while i < lines.len() {
        let raw = lines[i];
        let l = raw.trim_end();
        let t = l.trim_start();
        if t.is_empty() {
            flush(&mut para, &mut out);
            i += 1;
            continue;
        }
        // Fenced code.
        if t.starts_with("```") {
            flush(&mut para, &mut out);
            let mut code = vec![];
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            out.push(Block::new(BlockKind::Code, &code.join("\n")));
            continue;
        }
        // Callout: <aside> … </aside>; its icon on its first line, its text, then what it
        // holds (a list, a picture, a toggle), in it (22/12/2026).
        if t.starts_with("<aside>") {
            flush(&mut para, &mut out);
            let mut body: Vec<String> = vec![t.trim_start_matches("<aside>").to_owned()];
            while !body.last().is_some_and(|b| b.contains("</aside>")) && i + 1 < lines.len() {
                i += 1;
                body.push(lines[i].to_owned());
            }
            i += 1;
            if let Some(last) = body.last_mut() {
                *last = last.replace("</aside>", "");
            }
            let mut icon = None;
            if let Some(f) = body.iter().position(|l| !l.trim().is_empty())
                && icon_line(&body[f])
            {
                icon = Some(body[f].trim().to_owned());
                body.remove(f);
            }
            let refs: Vec<&str> = body.iter().map(String::as_str).collect();
            let mut inner = parse_blocks_with(&refs, apart);
            let mut b = Block::new(BlockKind::Callout, "");
            let mut texts: Vec<String> = vec![];
            while inner
                .first()
                .is_some_and(|x| matches!(x.kind, BlockKind::Text | BlockKind::Quote))
            {
                texts.push(inner.remove(0).text);
            }
            let mut text = texts.join("\n");
            if icon.is_none() {
                let mut chars = text.chars();
                if let Some(c) = chars.next()
                    && !c.is_alphanumeric()
                    && !c.is_ascii()
                {
                    icon = Some(c.to_string());
                    text = chars.as_str().trim().to_owned();
                }
            }
            // An icon at the start of the first line (`💡 Ask first`) is taken above.
            b.icon = icon;
            b.text = text;
            b.children = inner;
            out.push(b);
            continue;
        }
        // A file of the export (a picture, a script), its alt text possibly over several lines.
        if !apart && (t.starts_with("![") || (t.starts_with('[') && !t.starts_with("[ ]"))) {
            let mut joined = t.to_owned();
            let mut j = i;
            while !(joined.contains("](") && joined.ends_with(')'))
                && j + 1 < lines.len()
                && !lines[j + 1].trim().is_empty()
                && j - i < 12
            {
                j += 1;
                joined.push('\n');
                joined.push_str(lines[j].trim());
            }
            if let Some((alt, href)) = file_line(&joined) {
                flush(&mut para, &mut out);
                let mut b = Block::new(BlockKind::File, "");
                b.target = Some(format!("notion:{href}"));
                // The caption Notion writes again under the picture stays there, as text.
                let _ = alt;
                out.push(b);
                i = j + 1;
                continue;
            }
        }
        if t == "---" || t == "***" {
            flush(&mut para, &mut out);
            out.push(Block::new(BlockKind::Divider, ""));
            i += 1;
            continue;
        }
        let heading = [
            ("###### ", BlockKind::H3),
            ("##### ", BlockKind::H3),
            ("#### ", BlockKind::H3),
            ("### ", BlockKind::H3),
            ("## ", BlockKind::H2),
            ("# ", BlockKind::H1),
        ]
        .into_iter()
        .find_map(|(p, k)| t.strip_prefix(p).map(|r| (k, r)));
        if let Some((k, r)) = heading {
            flush(&mut para, &mut out);
            out.push(Block::new(k, &inline_of(r.trim())));
            i += 1;
            continue;
        }
        // A quote: its `>` lines and the lines that follow it, up to a blank line or a `>`
        // alone (Notion's way of ending one).
        if t == ">" {
            flush(&mut para, &mut out);
            i += 1;
            continue;
        }
        if let Some(r) = t.strip_prefix('>') {
            flush(&mut para, &mut out);
            let bare = |l: &str| l.strip_prefix(' ').unwrap_or(l).trim_end().to_owned();
            let mut q = vec![r.trim().to_owned()];
            // As they are, for what the quote holds (22/12/2026): a list, a heading, code.
            let mut raw = vec![bare(r)];
            let mut j = i + 1;
            while j < lines.len() {
                let n = lines[j].trim();
                if n.is_empty() || n == ">" {
                    break;
                }
                let l = n.strip_prefix('>').unwrap_or(n);
                q.push(l.trim().to_owned());
                raw.push(bare(l));
                j += 1;
            }
            let refs: Vec<&str> = raw.iter().map(String::as_str).collect();
            let mut inner = parse_blocks_with(&refs, false);
            if inner.iter().all(|x| x.kind == BlockKind::Text) {
                out.push(Block::new(BlockKind::Quote, &inline_of(&q.join("\n"))));
            } else {
                let mut b = Block::new(BlockKind::Quote, "");
                if inner[0].kind == BlockKind::Text {
                    b.text = inner.remove(0).text;
                }
                b.children = inner;
                out.push(b);
            }
            i = j;
            continue;
        }
        // List items: their indented lines are theirs.
        let item = if let Some(r) = t
            .strip_prefix("- [ ] ")
            .or_else(|| t.strip_prefix("* [ ] "))
        {
            Some((BlockKind::Task, false, r))
        } else if let Some(r) = t
            .strip_prefix("- [x] ")
            .or_else(|| t.strip_prefix("- [X] "))
        {
            Some((BlockKind::Task, true, r))
        } else if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            Some((BlockKind::Bullet, false, r))
        } else {
            let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
            (digits > 0 && t[digits..].starts_with(". "))
                .then(|| (BlockKind::Number, false, &t[digits + 2..]))
        };
        if let Some((kind, checked, r)) = item {
            flush(&mut para, &mut out);
            let base = indent_of(l);
            let mut inner: Vec<&str> = vec![];
            let mut j = i + 1;
            while j < lines.len() && (lines[j].trim().is_empty() || indent_of(lines[j]) > base) {
                inner.push(lines[j]);
                j += 1;
            }
            while inner.last().is_some_and(|x| x.trim().is_empty()) {
                inner.pop();
                j -= 1;
            }
            let children = {
                let cut = inner
                    .iter()
                    .filter(|x| !x.trim().is_empty())
                    .map(|x| indent_of(x))
                    .min()
                    .unwrap_or(0);
                let owned: Vec<String> = inner
                    .iter()
                    .map(|x| x.chars().skip(cut.min(indent_of(x))).collect())
                    .collect();
                let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
                parse_blocks_with(&refs, apart)
            };
            let mut b = Block::new(kind, &inline_of(r));
            b.checked = checked;
            let lists_only = children.iter().all(|c| {
                matches!(
                    c.kind,
                    BlockKind::Bullet | BlockKind::Number | BlockKind::Task
                )
            });
            if !children.is_empty() && kind == BlockKind::Bullet && !lists_only {
                // Notion's toggles come out as list items with text under them.
                b.kind = BlockKind::Toggle;
                b.collapsed = true;
                b.children = children;
                out.push(b);
            } else if lists_only && kind.is_list() {
                // A sub-list stays under its item (10/12/2026).
                b.children = children;
                out.push(b);
            } else {
                out.push(b);
                out.extend(children);
            }
            i = j;
            continue;
        }
        // A Markdown table: a simple table, its first row a header when a `|---|` line follows.
        if t.starts_with('|') {
            flush(&mut para, &mut out);
            let mut rows: Vec<Vec<String>> = vec![];
            let mut header = false;
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                let line = lines[i].trim();
                let cells = split_row(line);
                if cells
                    .iter()
                    .all(|c| !c.is_empty() && c.chars().all(|x| matches!(x, '-' | ':' | ' ')))
                {
                    header |= rows.len() == 1;
                } else {
                    rows.push(cells);
                }
                i += 1;
            }
            let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
            let mut g = PageDoc::new_grid(0, 0);
            g.checked = header;
            g.children = rows
                .iter()
                .map(|r| {
                    Block::new(BlockKind::Row, "").with_children(
                        (0..cols)
                            .map(|c| {
                                Block::new(
                                    BlockKind::Text,
                                    &inline_of(r.get(c).map(String::as_str).unwrap_or("")),
                                )
                            })
                            .collect(),
                    )
                })
                .collect();
            out.push(g);
            continue;
        }
        para.push(t.to_owned());
        if apart {
            flush(&mut para, &mut out);
        }
        i += 1;
    }
    flush(&mut para, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10/12/2026 (the user's Workflows page): pictures and scripts of the export kept as
    /// files of the page, a callout's icon on its own line, a caption written over several
    /// lines, `####` titles, quotes over several lines, Notion's empty links.
    #[test]
    fn contacts_of_a_table() {
        use crate::{Contact, Labeled, SpaceId};
        let space = SpaceId::new();
        let mut a = Contact::new(space);
        a.set_full_name("Charly Martin");
        a.emails.push(Labeled {
            label: "work".into(),
            value: "charly@example-media.com".into(),
            preferred: false,
        });
        let mut b = Contact::new(space);
        b.set_full_name("Julia Dupont");
        let mut c = Contact::new(space);
        c.kind = ContactKind::Organization;
        c.company = "Agence Nord".into();
        let list = vec![a.clone(), b.clone(), c.clone()];
        let m = |v: &str| contact_in(v, &list);
        assert_eq!(m("Charly Martin - charly@example-media.com"), Some(a.id));
        assert_eq!(m("mailto:CHARLY@example-media.com"), Some(a.id));
        assert_eq!(m("Julia Dupont (imp DELTA)"), Some(b.id));
        assert_eq!(m("dupont  julia"), Some(b.id));
        assert_eq!(m("agence nord"), Some(c.id));
        assert_eq!(m("Charly Martin - Julia Dupont"), None);
        assert_eq!(
            m("https://www.example-social.com/charly / mailto:charly@example-media.com"),
            None
        );
        assert_eq!(
            m("Très bon DA, habitué de nos clients et de nos projets depuis"),
            None
        );
        let id = "0123456789abcdef0123456789abcdef";
        let csv = "Groupe,Contact,Description\nNord,Charly Martin - charly@example-media.com,Radio\nSud,Paul Inconnu - paul@example-sud.com,TV\nEst,Julia Dupont,\n";
        let files = vec![f(&format!("Achats {id}_all.csv"), csv)];
        let out = import_linked(&files, &|x| x.to_owned(), &|_| None, &m);
        let table = &out.pages[0];
        let field = table
            .fields()
            .into_iter()
            .find(|x| x.name == "Contact")
            .unwrap();
        assert_eq!(field.kind, FieldKind::Contact);
        let desc = table
            .fields()
            .into_iter()
            .find(|x| x.name == "Description")
            .unwrap();
        assert_ne!(desc.kind, FieldKind::Contact);
        let cells: Vec<Option<Cell>> = out.pages[1..].iter().map(|r| r.cell(&field.id)).collect();
        assert_eq!(cells[0], Some(Cell::Contact(a.id)));
        assert_eq!(
            cells[1],
            Some(Cell::Text("Paul Inconnu - paul@example-sud.com".into()))
        );
        assert_eq!(cells[2], Some(Cell::Contact(b.id)));
    }

    #[test]
    fn tags_people_and_sub_lists() {
        let fab = MemberId::new();
        let id = "0123456789abcdef0123456789abcdef";
        let csv = "Nom,Métiers,Référent,Description\nA,\"Graphiste, Monteur\",Fab,\"Bon, rapide, sérieux et très disponible\"\nB,Graphiste,Fab,Lent\nC,\"Monteur, Cadreur\",,\"Cher, peu dispo\"\nD,Cadreur,Fab,\n";
        let files = vec![f(&format!("Gens {id}_all.csv"), csv)];
        let out = import_linked(
            &files,
            &|x| x.to_owned(),
            &|n| (n == "Fab").then_some(fab),
            &|_| None,
        );
        let fields = out.pages[0].fields();
        let field = |n: &str| fields.iter().find(|x| x.name == n).unwrap().clone();
        let FieldKind::Multi { options } = field("Métiers").kind else {
            panic!("{:?}", field("Métiers").kind)
        };
        assert_eq!(options.len(), 3);
        assert_eq!(field("Référent").kind, FieldKind::People);
        assert!(!matches!(
            field("Description").kind,
            FieldKind::Multi { .. }
        ));
        let Some(Cell::Choices(a)) = out.pages[1].cell(&field("Métiers").id) else {
            panic!()
        };
        assert_eq!(a.len(), 2);
        assert_eq!(
            out.pages[1].cell(&field("Référent").id),
            Some(Cell::People(vec![fab]))
        );
        let (_, blocks) = parse_page("# P\n\n1. Étape\n    1. Oui\n    2. Non\n2. Suite\n");
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].children.len(), 2);
        assert_eq!(blocks[0].children[1].text, "Non");
    }

    #[test]
    fn a_project_table() {
        let lea = MemberId::new();
        let client = ContactId::new();
        let id = "caff503e1d0642229580a0740c1a5c88";
        let csv = "Projet,Dossier,Client,Statut,Facturation,Personne assignée,Typologie,Échéance,Commentaires\nCampagne sécurité,5738,Example Trucks,En cours,Ne pas facturer,\"Lea Martin, Paul Inconnu\",Projet,,yoan + rox\nTerritoire de marque,,Example Watches,A faire - A venir,Facturé,Lea Martin,Appel d'offre,30 mars 2026,\nEmob,5534,Example Trucks,Stand-by,Ne pas facturer,,Projet,,\n";
        let files = vec![f(&format!("Projets Stratégie {id}_all.csv"), csv)];
        let out = import_linked(
            &files,
            &|x| x.to_owned(),
            &|n| (n == "Lea Martin").then_some(lea),
            &|n| (n == "Example Trucks").then_some(client),
        );
        let t = &out.pages[0];
        let fields = t.fields();
        assert!(crate::library::is_projects(&fields), "Cleis' project table");
        assert!(t.meta_info().projects, "its rows are projects");
        let field = |id: &str| fields.iter().find(|x| x.id == id).unwrap().clone();
        let label = |fid: &str, c: Option<Cell>| -> String {
            let Some(Cell::Choice(o)) = c else {
                return String::new();
            };
            match field(fid).kind {
                FieldKind::Choice { options } => {
                    options.into_iter().find(|x| x.id == o).unwrap().label
                }
                _ => String::new(),
            }
        };
        let rows = &out.pages[1..];
        assert_eq!(rows[0].cell("no"), Some(Cell::Number(5738.)));
        assert_eq!(rows[0].cell("client"), Some(Cell::Contact(client)));
        assert_eq!(
            rows[1].cell("client"),
            Some(Cell::Text("Example Watches".into()))
        );
        assert_eq!(label("status", rows[0].cell("status")), "In progress");
        assert_eq!(label("status", rows[1].cell("status")), "To do");
        assert_eq!(label("status", rows[2].cell("status")), "Stand-by");
        assert_eq!(label("billing", rows[0].cell("billing")), "Not billable");
        assert_eq!(label("billing", rows[1].cell("billing")), "Billed");
        assert_eq!(label("type", rows[1].cell("type")), "Tender");
        assert_eq!(rows[0].cell("people"), Some(Cell::People(vec![lea])));
        assert!(rows[1].cell("due").is_some());
        let names = fields.iter().find(|x| x.name.ends_with("(names)")).unwrap();
        assert_eq!(
            rows[0].cell(&names.id),
            Some(Cell::Text("Paul Inconnu".into()))
        );
        let notes = fields.iter().find(|x| x.name == "Commentaires").unwrap();
        assert_eq!(
            rows[0].cell(&notes.id),
            Some(Cell::Text("yoan + rox".into()))
        );
    }

    #[test]
    fn pictures_and_files_of_the_export() {
        let page = "# Workflows\n\n<aside>\n🧭\n\n**Hub.**\n\n- Add a tab\n</aside>\n\n#### Le tracking\n\n![Une **légende**.](image.png)\n\nUne **légende**.\n\n<aside>\n0️⃣\n\nCréez l’arborescence:\n\n![**01 COLMAP\n02 VIDEOS**](image%201.png)\n\n**01 COLMAP\n02 VIDEOS**\n\n</aside>\n\n- Script Windows.bat\n    \n    [batch_reconstruct.bat](batch_reconstruct.bat)\n    \n\n> Dans blender **File > Import**\nDans le panneau de droite\n> \n\n[](https://ffmpeg.org/download.html)https://ffmpeg.org/download.html\n";
        let files = vec![
            File {
                path: "Workflows 356b56157a7380b392e7da34bc19c746.md".into(),
                bytes: page.as_bytes().to_vec(),
            },
            File {
                path: "image.png".into(),
                bytes: vec![1],
            },
            File {
                path: "image 1.png".into(),
                bytes: vec![2],
            },
            File {
                path: "batch_reconstruct.bat".into(),
                bytes: vec![3],
            },
        ];
        let out = import_with(&files, &|x| x.to_owned(), &|_| None);
        assert_eq!(out.pages.len(), 1);
        let names: Vec<&str> = out.attachments.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["image.png", "image 1.png", "batch_reconstruct.bat"]);
        assert_eq!(
            out.attachments.iter().map(|a| a.file).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        let b = out.pages[0].blocks();
        let kinds: Vec<BlockKind> = b.iter().map(|x| x.kind).collect();
        assert_eq!(kinds[0], BlockKind::Callout);
        assert_eq!(b[0].icon.as_deref(), Some("🧭"));
        assert_eq!(b[0].children[0].kind, BlockKind::Bullet, "its list in it");
        assert_eq!(kinds[1], BlockKind::H3);
        assert_eq!(kinds[2], BlockKind::File);
        assert_eq!(b[2].target.as_deref(), Some("notion:image.png"));
        assert_eq!(kinds[3], BlockKind::Text, "the caption");
        assert_eq!(kinds[4], BlockKind::Callout);
        assert_eq!(b[4].icon.as_deref(), Some("0️⃣"));
        assert!(
            b[4].children.iter().any(|x| x.kind == BlockKind::File),
            "its picture in it"
        );
        let toggle = b.iter().find(|x| x.kind == BlockKind::Toggle).unwrap();
        assert_eq!(toggle.children[0].kind, BlockKind::File);
        let quote = b.iter().find(|x| x.kind == BlockKind::Quote).unwrap();
        assert!(quote.text.contains("Dans le panneau"), "{}", quote.text);
        let last = b.last().unwrap();
        assert_eq!(last.text, "https://ffmpeg.org/download.html");
    }

    #[test]
    fn pasted_lines_are_blocks() {
        let b = pasted_blocks("First line\nSecond **bold**\n- one\n- two\n\n## Part");
        let kinds: Vec<BlockKind> = b.iter().map(|x| x.kind).collect();
        assert_eq!(
            kinds,
            [
                BlockKind::Text,
                BlockKind::Text,
                BlockKind::Bullet,
                BlockKind::Bullet,
                BlockKind::H2
            ]
        );
        assert_eq!(b[1].text, "Second **bold**");
    }

    fn f(path: &str, text: &str) -> File {
        File {
            path: path.into(),
            bytes: text.as_bytes().to_vec(),
        }
    }

    #[test]
    fn reads_pages_databases_and_rows() {
        let id = "0123456789abcdef0123456789abcdef";
        let files = vec![
            f(
                &format!("Wiki {id}.md"),
                "# Wiki\n\nWelcome **all**, see [Projects](Projects%20{id}.md).\n\n## Steps\n\n- [ ] Read\n- [x] Sign\n- Details\n    \n    More inside\n\n1. One\n2. Two\n\n<aside>\n💡 Ask first\n</aside>\n\n```\ncargo run\n```\n\n---\n> Said once\n",
            ),
            f(
                &format!("Wiki {id}/Onboarding {id}.md"),
                "# Onboarding\n\nHello",
            ),
            f(
                &format!("Projects {id}.csv"),
                "Name,Status,Due,Budget,Done\nSite redesign,In progress,\"November 30, 2026\",1200,No\nBrand film,Done,\"December 4, 2026\",800,Yes\nPackaging,In progress,\"January 8, 2027\",300,No\n",
            ),
            f(
                &format!("Projects {id}/Site redesign {id}.md"),
                "# Site redesign\n\nStatus: In progress\nDue: November 30, 2026\n\nSix services, a contact block.",
            ),
        ];
        let tr = |s: &str| s.to_owned();
        let out = import(&files, &tr);
        assert_eq!(out.tables, 1);
        assert_eq!(out.rows, 3);
        let wiki = out.pages.iter().find(|p| p.title() == "Wiki").unwrap();
        let b = wiki.blocks();
        assert_eq!(b[0].text, "Welcome **all**, see Projects.");
        assert_eq!(b[1].kind, BlockKind::H2);
        assert_eq!((b[2].kind, b[2].checked), (BlockKind::Task, false));
        assert!(b[3].checked);
        assert_eq!(b[4].kind, BlockKind::Toggle);
        assert_eq!(b[4].children[0].text, "More inside");
        assert_eq!(b[5].kind, BlockKind::Number);
        let callout = b.iter().find(|x| x.kind == BlockKind::Callout).unwrap();
        assert_eq!(
            (callout.icon.as_deref(), callout.text.as_str()),
            (Some("💡"), "Ask first")
        );
        assert!(
            b.iter()
                .any(|x| x.kind == BlockKind::Code && x.text == "cargo run")
        );
        assert!(b.iter().any(|x| x.kind == BlockKind::Divider));
        assert!(b.iter().any(|x| x.kind == BlockKind::Quote));
        let sub = out
            .pages
            .iter()
            .find(|p| p.title() == "Onboarding")
            .unwrap();
        assert_eq!(sub.meta_info().parent, Some(wiki.id));
        let table = out
            .pages
            .iter()
            .find(|p| p.kind() == NodeKind::Table)
            .unwrap();
        let fields = table.fields();
        let kinds: Vec<&str> = fields.iter().map(|f| f.kind.key()).collect();
        assert_eq!(kinds, ["title", "choice", "date", "number", "checkbox"]);
        let row = out
            .pages
            .iter()
            .find(|p| p.title() == "Site redesign")
            .unwrap();
        assert_eq!(row.meta_info().parent, Some(table.id));
        assert_eq!(
            row.cell(&fields[2].id),
            Some(Cell::Date(crate::work::days(2026, 11, 30)))
        );
        // Its properties are its values, not text again.
        assert_eq!(row.blocks().len(), 1);
        assert_eq!(row.blocks()[0].text, "Six services, a contact block.");
    }

    #[test]
    fn a_social_media_planning_becomes_the_template() {
        let id = "0123456789abcdef0123456789abcdef";
        let csv = "\u{feff}Remarques,Contenu,Date,Personne,Réseau,Sujet,Texte,Thème,État\n\
            LIEN,\"Reel, Vidéo\",25/09/2025,\"Hugo, Camille\",\"Instagram, Linkedin, Tiktok\",Teaser,\"Nouveau projet !\n\nRendez-vous\",Example Films,Publié\n\
            ,Carrousel,17/09/2026,,Linkedin,,\"Example Studio lance Example Lab, son offre dédiée à la création vidéo !\",,Programmé\n\
            ,Annonce,18/09/2026,Camille,Instagram,Annonce,,Example Films,Programmé\n";
        let files = vec![f(&format!("Septembre {id}_all.csv"), csv)];
        let tr = |s: &str| s.to_owned();
        let camille = MemberId::new();
        let out = import_with(&files, &tr, &|n| (n == "Camille").then_some(camille));
        let t = out
            .pages
            .iter()
            .find(|p| p.kind() == NodeKind::Table)
            .unwrap();
        assert_eq!(t.meta_info().icon.as_deref(), Some("cleis:megaphone"));
        let views: Vec<ViewKind> = t.views().iter().map(|v| v.kind).collect();
        assert!(views.contains(&ViewKind::Calendar));
        // A view per month of its posts.
        let names: Vec<String> = t.views().iter().map(|v| v.name.clone()).collect();
        assert!(names.contains(&"September 2025".to_owned()), "{names:?}");
        assert!(names.contains(&"September 2026".to_owned()));
        let fields = t.fields();
        let field = |id: &str| fields.iter().find(|f| f.id == id).unwrap();
        assert_eq!(field(TITLE).name, "Sujet");
        let FieldKind::Multi { options: nets } = &field("network").kind else {
            panic!("network as tags")
        };
        let FieldKind::Choice { options: formats } = &field("format").kind else {
            panic!()
        };
        // The template's own options, the others added.
        assert_eq!(formats.iter().filter(|o| o.label == "Carousel").count(), 1);
        assert!(formats.iter().any(|o| o.label == "Annonce"));
        let rows: Vec<&PageDoc> = out
            .pages
            .iter()
            .filter(|p| p.kind() == NodeKind::Page)
            .collect();
        assert_eq!(rows.len(), 3);
        let Some(Cell::Choices(c)) = rows[0].cell("network") else {
            panic!()
        };
        let labels: Vec<&str> = c
            .iter()
            .map(|id| nets.iter().find(|o| &o.id == id).unwrap().label.as_str())
            .collect();
        assert_eq!(labels, ["Instagram", "LinkedIn", "TikTok"]);
        assert_eq!(
            rows[0].cell("date"),
            Some(Cell::Date(crate::work::days(2025, 9, 25)))
        );
        assert_eq!(rows[0].cell("person"), Some(Cell::People(vec![camille])));
        let names = fields
            .iter()
            .find(|f| f.name == "Personne (names)")
            .unwrap();
        assert_eq!(rows[0].cell(&names.id), Some(Cell::Text("Hugo".into())));
        assert_eq!(rows[2].cell(&names.id), None);
        // No subject: the start of its text.
        assert_eq!(
            rows[1].title(),
            "Example Studio lance Example Lab, son offre dédiée à la créa…"
        );
        let theme = fields.iter().find(|f| f.name == "Thème").unwrap();
        assert_eq!(theme.kind.key(), "choice");
        let Some(Cell::Choice(state)) = rows[1].cell("state") else {
            panic!()
        };
        let FieldKind::Choice { options: states } = &field("state").kind else {
            panic!()
        };
        assert_eq!(
            states.iter().find(|o| o.id == state).unwrap().label,
            "Scheduled"
        );
    }

    #[test]
    fn the_export_folder_is_left_out() {
        let files = vec![
            f(
                "Export-1234/Notes 0123456789abcdef0123456789abcdef.md",
                "# Notes\n\nHi",
            ),
            f(
                "Export-1234/Notes 0123456789abcdef0123456789abcdef/Sub.md",
                "# Sub",
            ),
        ];
        let out = import(&files, &|s: &str| s.to_owned());
        assert_eq!(out.pages.len(), 2);
        let notes = out.pages.iter().find(|p| p.title() == "Notes").unwrap();
        assert_eq!(notes.meta_info().parent, None);
        let sub = out.pages.iter().find(|p| p.title() == "Sub").unwrap();
        assert_eq!(sub.meta_info().parent, Some(notes.id));
    }

    #[test]
    fn markdown_tables_become_tables() {
        let (_, b) = parse_page(
            "# Bike\n\n| Field | Value |\n| --- | --- |\n| Model | Giant x Cross 1500 |\n| Year | 1996 (July) |\n",
        );
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].kind, BlockKind::Grid);
        assert!(b[0].checked, "a header row");
        assert_eq!(b[0].children.len(), 3);
        assert_eq!(b[0].children[1].children[1].text, "Giant x Cross 1500");
        assert_eq!(b[0].children[0].children[0].text, "Field");
    }

    #[test]
    fn names_lose_their_ids() {
        assert_eq!(
            clean_name("Site redesign 0123456789abcdef0123456789abcdef"),
            "Site redesign"
        );
        assert_eq!(clean_name("Plain"), "Plain");
    }
}
