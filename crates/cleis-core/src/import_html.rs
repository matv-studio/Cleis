//! Password exports in HTML (14/12/2026), read into the table the CSV import already reads.
//!
//! - A table with a header row (KeePass' HTML export, a printed list, a page saved from a
//!   spreadsheet): each row an item, each column a column of its header; a table under a
//!   heading takes the heading as its folder when it has no folder column.
//! - A table of two columns that names the fields on the left (a "details" export): one item
//!   per table, or a new item each time a field name comes back.
//! - Clipperz: its export keeps the cards as JSON in a `<textarea>` (label, notes,
//!   `currentVersion.fields` with `actionType`).
//!
//! HTML is read loosely (no full HTML parser): tags are found by their names, entities decoded,
//! `<br>` kept as a new line; scripts and styles are left out.

use crate::import_csv::{ImportError, Preview, Target, guess_target, preview_of};

/// Whether the text looks like an HTML page.
pub fn looks_like_html(text: &str) -> bool {
    let head: String = text
        .trim_start_matches('\u{feff}')
        .trim_start()
        .chars()
        .take(2000)
        .collect::<String>()
        .to_lowercase();
    head.starts_with("<!doctype html")
        || head.starts_with("<html")
        || head.contains("<html")
        || head.contains("<table")
}

/// Reads an HTML export into the import's table.
pub fn html_preview(text: &str) -> Result<Preview, ImportError> {
    let text = text.trim_start_matches('\u{feff}');
    if let Some(p) = clipperz(text) {
        return p;
    }
    let tables = tables(text);
    let mut headers: Vec<String> = vec![];
    let mut rows: Vec<Vec<String>> = vec![];
    let mut push = |row: Vec<(String, String)>| {
        let mut out = vec![String::new(); headers.len()];
        for (h, v) in row {
            let i = match headers.iter().position(|x| *x == h) {
                Some(i) => i,
                None => {
                    headers.push(h);
                    out.push(String::new());
                    headers.len() - 1
                }
            };
            if out[i].is_empty() {
                out[i] = v;
            } else if !v.is_empty() {
                out[i] = format!("{}\n{v}", out[i]);
            }
        }
        if out.iter().any(|v| !v.is_empty()) {
            rows.push(out);
        }
    };
    for t in &tables {
        let Some(first) = t.rows.first() else {
            continue;
        };
        let known = |h: &str| guess_target(h).is_some_and(|g| g != Target::Skip);
        let header_hits = first.iter().filter(|h| known(h)).count();
        let has_secret = first.iter().any(|h| {
            matches!(
                guess_target(h),
                Some(Target::Password | Target::Username | Target::Website)
            )
        });
        if header_hits >= 2 && has_secret {
            let has_folder = first
                .iter()
                .any(|h| guess_target(h) == Some(Target::Folder));
            for r in &t.rows[1..] {
                let mut row: Vec<(String, String)> = first
                    .iter()
                    .zip(r.iter().chain(std::iter::repeat(&String::new())))
                    .filter(|(h, _)| !h.is_empty())
                    .map(|(h, v)| (h.clone(), v.clone()))
                    .collect();
                if !has_folder && !t.heading.is_empty() {
                    row.insert(0, ("Folder".into(), t.heading.clone()));
                }
                push(row);
            }
            continue;
        }
        // Two columns, field names on the left.
        let two = t.rows.iter().all(|r| r.len() == 2);
        let labels = t.rows.iter().filter(|r| known(&r[0])).count();
        if two && labels >= 2 {
            let mut row: Vec<(String, String)> = vec![];
            for r in &t.rows {
                if row.iter().any(|(h, _)| *h == r[0]) {
                    push(std::mem::take(&mut row));
                }
                if row.is_empty() && !t.heading.is_empty() {
                    row.push(("Folder".into(), t.heading.clone()));
                }
                row.push((r[0].clone(), r[1].clone()));
            }
            push(row);
        }
    }
    if rows.is_empty() {
        return Err(ImportError::Empty);
    }
    for r in &mut rows {
        r.resize(headers.len(), String::new());
    }
    Ok(preview_of(headers, rows, b','))
}

/// A table of the page: its rows (cells as text) and the heading above it.
struct Table {
    heading: String,
    rows: Vec<Vec<String>>,
}

/// The page with scripts, styles and comments taken out.
fn cleaned(text: &str) -> String {
    let mut s = text.to_owned();
    for (open, close) in [
        ("<!--", "-->"),
        ("<script", "</script>"),
        ("<style", "</style>"),
    ] {
        loop {
            let low = s.to_lowercase();
            let Some(a) = low.find(open) else { break };
            let b = low[a..]
                .find(close)
                .map_or(s.len(), |b| a + b + close.len());
            s.replace_range(a..b, " ");
        }
    }
    s
}

/// The tags of the page in order: (lowercase name with `/` for an end tag, byte range).
fn tags(s: &str) -> Vec<(String, usize, usize)> {
    let mut out = vec![];
    let bytes = s.as_bytes();
    let mut i = 0;
    while let Some(a) = s[i..].find('<').map(|a| i + a) {
        let Some(b) = s[a..].find('>').map(|b| a + b + 1) else {
            break;
        };
        let inner = &s[a + 1..b - 1];
        let name: String = inner
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '/')
            .collect::<String>()
            .to_lowercase();
        if !name.is_empty() && bytes[a + 1] != b'!' {
            out.push((name, a, b));
        }
        i = b;
    }
    out
}

/// Text between tags: `<br>`, `<p>`, `<div>`, `<li>` give new lines; entities decoded; spaces
/// folded.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (name, a, b) in tags(s) {
        out.push_str(&s[last..a]);
        if matches!(
            name.as_str(),
            "br" | "p" | "/p" | "div" | "/div" | "li" | "/li"
        ) {
            out.push('\n');
        }
        last = b;
    }
    out.push_str(&s[last..]);
    let decoded = entities(&out);
    decoded
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// HTML entities: the common names and the numbered ones.
fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let end = after.find(';').filter(|e| *e <= 10);
        let decoded = end.and_then(|e| {
            let name = &after[..e];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n if n.starts_with("#x") || n.starts_with("#X") => {
                    char::from_u32(u32::from_str_radix(&n[2..], 16).ok()?)?
                }
                n if n.starts_with('#') => char::from_u32(n[1..].parse().ok()?)?,
                _ => return None,
            };
            Some((c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &after[e + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn tables(text: &str) -> Vec<Table> {
    let s = cleaned(text);
    let all = tags(&s);
    let mut out = vec![];
    let mut heading = String::new();
    let mut k = 0;
    while k < all.len() {
        let (name, _, b) = &all[k];
        if matches!(name.as_str(), "h1" | "h2" | "h3" | "h4" | "caption") {
            let close = format!("/{name}");
            if let Some(j) = all[k..].iter().position(|t| t.0 == close) {
                heading = plain(&s[*b..all[k + j].1]);
                k += j;
            }
        }
        if name == "table" {
            // The table ends at its matching end tag (a table inside a cell is its own).
            let mut depth = 0;
            let mut end = all.len();
            for (j, t) in all.iter().enumerate().skip(k) {
                if t.0 == "table" {
                    depth += 1;
                } else if t.0 == "/table" {
                    depth -= 1;
                    if depth == 0 {
                        end = j;
                        break;
                    }
                }
            }
            let mut rows: Vec<Vec<String>> = vec![];
            let mut cell: Option<usize> = None;
            let close_cell = |rows: &mut Vec<Vec<String>>, from: usize, to: usize| {
                if let Some(r) = rows.last_mut() {
                    r.push(plain(&s[from..to]));
                }
            };
            for t in &all[k + 1..end] {
                match t.0.as_str() {
                    "tr" => {
                        if let Some(c) = cell.take() {
                            close_cell(&mut rows, c, t.1);
                        }
                        rows.push(vec![]);
                    }
                    "td" | "th" => {
                        if let Some(c) = cell.take() {
                            close_cell(&mut rows, c, t.1);
                        }
                        if rows.is_empty() {
                            rows.push(vec![]);
                        }
                        cell = Some(t.2);
                    }
                    "/td" | "/th" | "/tr" => {
                        if let Some(c) = cell.take() {
                            close_cell(&mut rows, c, t.1);
                        }
                    }
                    _ => {}
                }
            }
            if let (Some(c), Some(e)) = (cell, all.get(end)) {
                close_cell(&mut rows, c, e.1);
            }
            rows.retain(|r| r.iter().any(|c| !c.is_empty()));
            if !rows.is_empty() {
                out.push(Table {
                    heading: heading.clone(),
                    rows,
                });
            }
            k = end;
        }
        k += 1;
    }
    out
}

/// Clipperz: the cards as JSON in the page's `<textarea>`.
fn clipperz(text: &str) -> Option<Result<Preview, ImportError>> {
    let low = text.to_lowercase();
    let a = low.find("<textarea")?;
    let a = a + low[a..].find('>')? + 1;
    let b = a + low[a..].find("</textarea>")?;
    let json = entities(&text[a..b]);
    let cards: serde_json::Value = serde_json::from_str(json.trim()).ok()?;
    let cards = cards.as_array()?;
    let mut headers: Vec<String> = [
        "name",
        "login_uri",
        "login_username",
        "login_password",
        "notes",
    ]
    .iter()
    .map(|h| (*h).to_owned())
    .collect();
    let mut rows: Vec<Vec<String>> = vec![];
    let str_of = |v: Option<&serde_json::Value>| {
        v.and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    for c in cards {
        let mut row = vec![String::new(); headers.len()];
        let mut set = |h: &str, v: String, headers: &mut Vec<String>| {
            if v.is_empty() {
                return;
            }
            let i = match headers.iter().position(|x| x == h) {
                Some(i) => i,
                None => {
                    headers.push(h.to_owned());
                    headers.len() - 1
                }
            };
            if row.len() <= i {
                row.resize(i + 1, String::new());
            }
            if row[i].is_empty() {
                row[i] = v;
            } else {
                row[i] = format!("{}\n{v}", row[i]);
            }
        };
        // Clipperz adds its tags after the label (`Example Bank #tag`).
        let label = str_of(c.get("label"));
        set(
            "name",
            label
                .split(" #")
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned(),
            &mut headers,
        );
        set(
            "notes",
            str_of(c.get("data").and_then(|d| d.get("notes"))).replace("\\n", "\n"),
            &mut headers,
        );
        if let Some(fields) = c
            .get("currentVersion")
            .and_then(|v| v.get("fields"))
            .and_then(serde_json::Value::as_object)
        {
            for f in fields.values() {
                let label = str_of(f.get("label"));
                let value = str_of(f.get("value"));
                let h = match str_of(f.get("actionType")).to_lowercase().as_str() {
                    "password" => "login_password",
                    "email" | "username" | "user" | "name" => "login_username",
                    "url" => "login_uri",
                    _ => label.as_str(),
                };
                let h = if h.is_empty() { "field" } else { h }.to_owned();
                set(&h, value, &mut headers);
            }
        }
        if row.iter().any(|v| !v.is_empty()) {
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return Some(Err(ImportError::Empty));
    }
    for r in &mut rows {
        r.resize(headers.len(), String::new());
    }
    Some(Ok(preview_of(headers, rows, b',')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(p: &Preview, h: &str, row: usize) -> String {
        let i = p.headers.iter().position(|x| x == h).unwrap();
        p.rows[row][i].clone()
    }

    #[test]
    fn keepass_html_tables_under_their_group() {
        let html = r#"<!DOCTYPE html><html><head><style>td{color:red}</style>
<script>var x = "<table>";</script></head><body>
<h2>Internet</h2>
<table><tr><th>Title</th><th>User Name</th><th>Password</th><th>URL</th><th>Notes</th></tr>
<tr><td>Example Forum</td><td>lea</td><td>a&amp;b&lt;c</td><td>https://forum.example-studio.com</td><td>line 1<br>line&nbsp;2</td></tr>
</table>
<h2>Bank</h2>
<table><tr><td><b>Title</b></td><td><b>User Name</b></td><td><b>Password</b></td></tr>
<tr><td>Example Bank</td><td>hugo</td><td>&#x42;ank&#33;</td></tr></table></body></html>"#;
        assert!(looks_like_html(html));
        assert!(!crate::import_xml::looks_like_xml(html));
        let p = html_preview(html).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(col(&p, "Password", 0), "a&b<c");
        assert_eq!(col(&p, "Notes", 0), "line 1\nline 2");
        assert_eq!(col(&p, "Folder", 0), "Internet");
        assert_eq!(col(&p, "Folder", 1), "Bank");
        assert_eq!(col(&p, "Password", 1), "Bank!");
        let m = |h: &str| {
            p.mappings
                .iter()
                .find(|m| m.header == h)
                .unwrap()
                .target
                .clone()
        };
        assert_eq!(m("User Name"), Target::Username);
        assert_eq!(m("Folder"), Target::Folder);
    }

    #[test]
    fn details_tables_of_two_columns() {
        let html = "<html><body><table>\
<tr><td>Title</td><td>Example Shop</td></tr><tr><td>Password</td><td>shop-1</td></tr>\
<tr><td>Title</td><td>Example Mail</td></tr><tr><td>Password</td><td>mail-1</td></tr>\
</table></body></html>";
        let p = html_preview(html).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(col(&p, "Title", 1), "Example Mail");
        assert_eq!(col(&p, "Password", 1), "mail-1");
    }

    #[test]
    fn clipperz_cards_in_the_textarea() {
        let html = r#"<html><body><textarea>[{"label":"Example Bank #money","data":{"notes":"a\\nb"},
"currentVersion":{"fields":{"f1":{"label":"Username","value":"lea","actionType":"TEXT"},
"f2":{"label":"Email","value":"lea@example-bank.com","actionType":"EMAIL"},
"f3":{"label":"Password","value":"Bank-1","actionType":"PASSWORD","hidden":true},
"f4":{"label":"Web","value":"https://example-bank.com","actionType":"URL"}}}}]</textarea></body></html>"#;
        let p = html_preview(html).unwrap();
        assert_eq!(col(&p, "name", 0), "Example Bank");
        assert_eq!(col(&p, "login_password", 0), "Bank-1");
        assert_eq!(col(&p, "login_username", 0), "lea@example-bank.com");
        assert_eq!(col(&p, "Username", 0), "lea");
        assert_eq!(col(&p, "notes", 0), "a\nb");
    }

    #[test]
    fn a_page_without_items_says_so() {
        assert!(matches!(
            html_preview("<html><body><p>Hello</p></body></html>"),
            Err(ImportError::Empty)
        ));
    }
}
