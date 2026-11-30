//! Notion's "Markdown & CSV" export read into the Library (D-152). The export is a tree of files:
//! a page is `Title <32 hex>.md` and its subpages are in the folder `Title <32 hex>/`; a database
//! is `Title <32 hex>.csv` (or `…_all.csv`, every row) with its rows' pages in the folder of the
//! same name. Pages become pages with their blocks; databases become tables, their columns typed
//! from their values (dates, numbers, boxes, choices, long text, links), each row a page.
//!
//! The Markdown is Notion's: `#` titles, `- [ ]` boxes, `-` lists (a list item with text under it
//! is a toggle), `1.` numbered, `>` quotes, fenced code, `---`, `<aside>` callouts.

use crate::PageId;
use crate::library::{
    Block, BlockKind, Cell, Choice, Field, FieldKind, NodeKind, PageDoc, Place, TITLE, View,
    ViewKind, new_id, order_between,
};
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
    // Notion's paths: the folder of a page has the page's file name without `.md`.
    let mut md: BTreeMap<String, &File> = BTreeMap::new();
    let mut csv: BTreeMap<String, &File> = BTreeMap::new();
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
            let (table, rows) = table_from(id, &title, parent, &text, &rows_md, tr);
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
        let (doc_title, blocks) = parse_page(&text);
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

/// A database: its columns typed from the values, a row page for each line.
fn table_from(
    id: PageId,
    title: &str,
    parent: Option<PageId>,
    text: &str,
    rows_md: &BTreeMap<String, &File>,
    tr: &dyn Fn(&str) -> String,
) -> (PageDoc, Vec<PageDoc>) {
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
        let kind = if i == 0 {
            FieldKind::Title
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
            if let Some(c) = cell_for(&f.kind, v) {
                let _ = r.set_cell(&f.id, Some(&c));
            }
        }
        if let Some(f) = rows_md.get(&name) {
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
        rows.push(r);
    }
    (t, rows)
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
        if target.starts_with("http://") || target.starts_with("https://") {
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
        // Callout: <aside> … </aside>
        if t.starts_with("<aside>") {
            flush(&mut para, &mut out);
            let mut body = vec![t.trim_start_matches("<aside>").to_owned()];
            while !body.last().is_some_and(|b| b.contains("</aside>")) && i + 1 < lines.len() {
                i += 1;
                body.push(lines[i].trim().to_owned());
            }
            i += 1;
            let text = body.join("\n").replace("</aside>", "").trim().to_owned();
            let mut chars = text.chars();
            let first = chars.next();
            let mut b = Block::new(BlockKind::Callout, "");
            match first {
                Some(c) if !c.is_alphanumeric() && !c.is_ascii() => {
                    b.icon = Some(c.to_string());
                    b.text = inline_of(chars.as_str().trim());
                }
                _ => b.text = inline_of(&text),
            }
            out.push(b);
            continue;
        }
        if t == "---" || t == "***" {
            flush(&mut para, &mut out);
            out.push(Block::new(BlockKind::Divider, ""));
            i += 1;
            continue;
        }
        let heading = [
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
        if let Some(r) = t.strip_prefix("> ") {
            flush(&mut para, &mut out);
            out.push(Block::new(BlockKind::Quote, &inline_of(r)));
            i += 1;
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
