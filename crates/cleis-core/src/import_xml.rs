//! Password exports in XML (14/12/2026), read into the table the CSV import already reads (the
//! same columns as Bitwarden's: folder, name, login_uri, login_username, login_password,
//! login_totp, notes), so the steps after (columns, review, folders) are the same.
//!
//! - KeePass 2.x XML (`KeePassFile > Root > Group > Entry > String{Key, Value}`): nested groups
//!   become the folder (`A/B`), the recycle bin and each entry's history are left out, other
//!   strings become columns of their name.
//! - SafeInCloud (`database > card > field[type]`, `label` / `label_id` for the folder);
//!   templates and deleted cards are left out.
//! - Sticky Password (`root > Database > Logins > Login`, joined to `Accounts > Account` by
//!   `LoginLinks > Login[SourceLoginID]`, groups by `ParentID`).
//! - Anything else (KeePass 1.x `pwlist > pwentry`, Password Safe `passwordsafe > entry`,
//!   Password Dragon, …): the element repeated most often that holds fields is one item, each
//!   of its fields (child elements, attributes) a column of its name; the column step names them.
//!
//! Formats read from their published exports and from the importers of Bitwarden
//! (`bitwarden/clients`, `libs/importer`), read for the format only (no code taken).

use crate::import_csv::{ImportError, Preview, preview_of};
use std::collections::HashMap;

const BASE: [&str; 7] = [
    "folder",
    "name",
    "login_uri",
    "login_username",
    "login_password",
    "login_totp",
    "notes",
];

/// Whether the text looks like an XML document (not an HTML page).
pub fn looks_like_xml(text: &str) -> bool {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    if !t.starts_with('<') {
        return false;
    }
    let head: String = t.chars().take(400).collect::<String>().to_lowercase();
    !(head.starts_with("<!doctype html") || head.starts_with("<html") || head.contains("<html"))
}

/// A table being filled: the base columns first, others added as they come.
struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

impl Table {
    fn new() -> Table {
        Table {
            headers: BASE.iter().map(|h| (*h).to_owned()).collect(),
            rows: vec![],
        }
    }

    fn col(&mut self, h: &str) -> usize {
        match self.headers.iter().position(|x| x == h) {
            Some(i) => i,
            None => {
                self.headers.push(h.to_owned());
                self.headers.len() - 1
            }
        }
    }

    /// A value in the row: added after what is there (a second address, a second note).
    fn set(&mut self, row: &mut Vec<String>, h: &str, v: &str) {
        let v = v.trim();
        if v.is_empty() {
            return;
        }
        let i = self.col(h);
        if row.len() <= i {
            row.resize(i + 1, String::new());
        }
        if row[i].is_empty() {
            row[i] = v.to_owned();
        } else {
            row[i] = format!("{}\n{v}", row[i]);
        }
    }

    fn push(&mut self, mut row: Vec<String>) {
        if row.iter().all(String::is_empty) {
            return;
        }
        row.resize(self.headers.len(), String::new());
        self.rows.push(row);
    }

    fn done(mut self) -> Result<Preview, ImportError> {
        if self.rows.is_empty() {
            return Err(ImportError::Empty);
        }
        let n = self.headers.len();
        for r in &mut self.rows {
            r.resize(n, String::new());
        }
        // Base columns nobody filled are left out (the column step shows what the file has).
        let used: Vec<bool> = (0..n)
            .map(|i| self.rows.iter().any(|r| !r[i].is_empty()))
            .collect();
        let headers = self
            .headers
            .iter()
            .zip(&used)
            .filter(|(_, u)| **u)
            .map(|(h, _)| h.clone())
            .collect();
        let rows = self
            .rows
            .into_iter()
            .map(|r| {
                r.into_iter()
                    .zip(&used)
                    .filter(|(_, u)| **u)
                    .map(|(v, _)| v)
                    .collect()
            })
            .collect();
        Ok(preview_of(headers, rows, b','))
    }
}

fn text_of(n: roxmltree::Node) -> String {
    n.descendants()
        .filter(|d| d.is_text())
        .filter_map(|d| d.text())
        .collect::<String>()
}

fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

fn children<'a, 'i>(
    n: roxmltree::Node<'a, 'i>,
    name: &'a str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> + 'a {
    n.children()
        .filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// Reads an XML export into the import's table.
pub fn xml_preview(text: &str) -> Result<Preview, ImportError> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let opts = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(text, opts)
        .map_err(|e| ImportError::Xml(e.to_string()))?;
    let root = doc.root_element();
    match root.tag_name().name() {
        "KeePassFile" => keepass2(root),
        "database" if child(root, "card").is_some() => safeincloud(root),
        "root" if child(root, "Database").is_some() => sticky(root),
        _ => generic(root),
    }
}

/// KeePass 2.x XML.
fn keepass2(root: roxmltree::Node) -> Result<Preview, ImportError> {
    let bin = child(root, "Meta")
        .and_then(|m| child(m, "RecycleBinUUID"))
        .map(text_of)
        .filter(|u| !u.is_empty() && u != "AAAAAAAAAAAAAAAAAAAAAA==");
    let mut t = Table::new();
    let Some(top) = child(root, "Root").and_then(|r| child(r, "Group")) else {
        return Err(ImportError::Empty);
    };
    fn walk(t: &mut Table, g: roxmltree::Node, path: &str, bin: Option<&str>) {
        for e in children(g, "Entry") {
            let mut row = vec![];
            t.set(&mut row, "folder", path);
            for s in children(e, "String") {
                let key = child(s, "Key").map(text_of).unwrap_or_default();
                let value = child(s, "Value").map(text_of).unwrap_or_default();
                let h = match key.as_str() {
                    "Title" => "name",
                    "UserName" => "login_username",
                    "Password" => "login_password",
                    "URL" => "login_uri",
                    "Notes" => "notes",
                    "otp" | "TOTP Seed" => "login_totp",
                    other => other,
                };
                t.set(&mut row, h, &value);
            }
            t.push(row);
        }
        for sub in children(g, "Group") {
            let uuid = child(sub, "UUID").map(text_of).unwrap_or_default();
            if bin.is_some_and(|b| b == uuid) {
                continue;
            }
            let name = child(sub, "Name").map(text_of).unwrap_or_default();
            let p = if path.is_empty() {
                name
            } else {
                format!("{path}/{name}")
            };
            walk(t, sub, &p, bin);
        }
    }
    // The top group is the database itself: its entries have no folder.
    walk(&mut t, top, "", bin.as_deref());
    t.done()
}

/// SafeInCloud XML.
fn safeincloud(root: roxmltree::Node) -> Result<Preview, ImportError> {
    let labels: HashMap<String, String> = children(root, "label")
        .map(|l| {
            (
                l.attribute("id").unwrap_or_default().to_owned(),
                l.attribute("name").unwrap_or_default().to_owned(),
            )
        })
        .collect();
    let mut t = Table::new();
    for card in children(root, "card") {
        if card.attribute("template") == Some("true") || card.attribute("deleted") == Some("true") {
            continue;
        }
        let mut row = vec![];
        if let Some(l) = children(card, "label_id")
            .map(text_of)
            .find_map(|id| labels.get(id.trim()).cloned())
        {
            t.set(&mut row, "folder", &l);
        }
        t.set(
            &mut row,
            "name",
            card.attribute("title").unwrap_or_default(),
        );
        let mut password_named = false;
        for f in children(card, "field") {
            let v = text_of(f);
            let name = f.attribute("name").unwrap_or_default();
            let named = crate::text::fold(name).contains("password")
                || crate::text::fold(name).contains("mot de passe");
            match f.attribute("type").unwrap_or_default() {
                "login" => {
                    let h = if row_has(&t, &row, "login_username") {
                        name
                    } else {
                        "login_username"
                    };
                    t.set(&mut row, h, &v);
                }
                "password" | "secret" => {
                    // Several passwords: the one named so, else the first.
                    if !row_has(&t, &row, "login_password") || named && !password_named {
                        if row_has(&t, &row, "login_password") {
                            let old = row[t.col("login_password")].clone();
                            row[t.col("login_password")].clear();
                            t.set(&mut row, "password (other)", &old);
                        }
                        t.set(&mut row, "login_password", &v);
                        password_named = named;
                    } else {
                        t.set(&mut row, name, &v);
                    }
                }
                "one_time_password" => t.set(&mut row, "login_totp", &v),
                "notes" => t.set(&mut row, "notes", &v),
                "website" | "weblogin" => t.set(&mut row, "login_uri", &v),
                _ => t.set(&mut row, name, &v),
            }
        }
        for n in children(card, "notes") {
            t.set(&mut row, "notes", &text_of(n));
        }
        t.push(row);
    }
    t.done()
}

fn row_has(t: &Table, row: &[String], h: &str) -> bool {
    t.headers
        .iter()
        .position(|x| x == h)
        .and_then(|i| row.get(i))
        .is_some_and(|v| !v.is_empty())
}

/// Sticky Password XML.
fn sticky(root: roxmltree::Node) -> Result<Preview, ImportError> {
    let Some(db) = child(root, "Database") else {
        return Err(ImportError::Empty);
    };
    let groups: HashMap<String, (String, String)> = child(db, "Groups")
        .map(|g| {
            children(g, "Group")
                .map(|g| {
                    (
                        g.attribute("ID").unwrap_or_default().to_owned(),
                        (
                            g.attribute("Name").unwrap_or_default().to_owned(),
                            g.attribute("ParentID").unwrap_or_default().to_owned(),
                        ),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let path_of = |mut id: String| {
        let mut parts = vec![];
        // A loop of parents (a broken file) ends after as many steps as there are groups.
        for _ in 0..=groups.len() {
            let Some((name, parent)) = groups.get(&id) else {
                break;
            };
            parts.push(name.clone());
            id = parent.clone();
        }
        parts.reverse();
        parts.join("/")
    };
    // Each login's account: SourceLoginID → the account element.
    let mut accounts: HashMap<String, roxmltree::Node> = HashMap::new();
    if let Some(a) = child(db, "Accounts") {
        for acc in children(a, "Account") {
            if let Some(links) = child(acc, "LoginLinks") {
                for l in children(links, "Login") {
                    if let Some(id) = l.attribute("SourceLoginID") {
                        accounts.insert(id.to_owned(), acc);
                    }
                }
            }
        }
    }
    let mut t = Table::new();
    let Some(logins) = child(db, "Logins") else {
        return Err(ImportError::Empty);
    };
    for login in children(logins, "Login") {
        let Some(id) = login.attribute("ID").filter(|i| !i.trim().is_empty()) else {
            continue;
        };
        let mut row = vec![];
        // A remark moves the login name to RealName and puts itself in Name.
        let user = login
            .attribute("RealName")
            .filter(|r| !r.trim().is_empty())
            .or(login.attribute("Name"))
            .unwrap_or_default();
        if let Some(acc) = accounts.get(id) {
            if let Some(p) = acc.attribute("ParentID") {
                t.set(&mut row, "folder", &path_of(p.to_owned()));
            }
            t.set(&mut row, "name", acc.attribute("Name").unwrap_or_default());
            t.set(
                &mut row,
                "login_uri",
                acc.attribute("Link").unwrap_or_default(),
            );
            t.set(
                &mut row,
                "notes",
                &acc.attribute("Comments")
                    .unwrap_or_default()
                    .replace("/n", "\n"),
            );
        }
        t.set(&mut row, "login_username", user);
        t.set(
            &mut row,
            "login_password",
            login.attribute("Password").unwrap_or_default(),
        );
        t.push(row);
    }
    t.done()
}

/// Any other export: the repeated element that holds fields is one item.
fn generic(root: roxmltree::Node) -> Result<Preview, ImportError> {
    // A field: a child element with text only, or an attribute.
    let fields = |n: roxmltree::Node| -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = n
            .attributes()
            .map(|a| (a.name().to_owned(), a.value().to_owned()))
            .collect();
        for c in n.children().filter(|c| c.is_element()) {
            if c.children().all(|d| !d.is_element()) {
                out.push((c.tag_name().name().to_owned(), text_of(c)));
            }
        }
        out
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    for n in root.descendants().filter(|n| n.is_element()) {
        if fields(n).len() >= 2 {
            *counts.entry(n.tag_name().name().to_owned()).or_default() += 1;
        }
    }
    let Some((item, _)) = counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
    else {
        return Err(ImportError::Empty);
    };
    let mut headers: Vec<String> = vec![];
    let mut rows: Vec<Vec<String>> = vec![];
    for n in root
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == item)
    {
        let mut row = vec![String::new(); headers.len()];
        for (k, v) in fields(n) {
            let i = match headers.iter().position(|h| *h == k) {
                Some(i) => i,
                None => {
                    headers.push(k.clone());
                    headers.len() - 1
                }
            };
            if row.len() <= i {
                row.resize(i + 1, String::new());
            }
            let v = v.trim();
            if row[i].is_empty() {
                row[i] = v.to_owned();
            } else if !v.is_empty() {
                row[i] = format!("{}\n{v}", row[i]);
            }
        }
        if row.iter().any(|v| !v.is_empty()) {
            rows.push(row);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import_csv::Target;

    fn col(p: &Preview, h: &str, row: usize) -> String {
        let i = p.headers.iter().position(|x| x == h).unwrap();
        p.rows[row][i].clone()
    }

    fn target(p: &Preview, h: &str) -> Target {
        p.mappings
            .iter()
            .find(|m| m.header == h)
            .unwrap()
            .target
            .clone()
    }

    #[test]
    fn keepass2_groups_bin_and_history() {
        let xml = r#"<?xml version="1.0" encoding="utf-8" standalone="yes"?>
<KeePassFile><Meta><RecycleBinUUID>YmluYmluYmluYmluYmluYg==</RecycleBinUUID></Meta>
<Root><Group><UUID>cm9vdHJvb3Ryb290cm9vdA==</UUID><Name>Database</Name>
 <Entry><String><Key>Title</Key><Value>Example Mail</Value></String>
  <String><Key>UserName</Key><Value>lea@example-studio.com</Value></String>
  <String><Key>Password</Key><Value ProtectInMemory="True">Mail-2026!</Value></String>
  <String><Key>URL</Key><Value>https://mail.example-studio.com</Value></String>
  <String><Key>PIN</Key><Value>9900</Value></String>
  <History><Entry><String><Key>Title</Key><Value>Old</Value></String></Entry></History>
 </Entry>
 <Group><UUID>d29ya3dvcmt3b3Jrd29yaw==</UUID><Name>Work</Name>
  <Group><UUID>ZGV2ZGV2ZGV2ZGV2ZGV2ZA==</UUID><Name>Dev</Name>
   <Entry><String><Key>Title</Key><Value>Example Git</Value></String>
    <String><Key>Password</Key><Value>git-pass</Value></String>
    <String><Key>otp</Key><Value>otpauth://totp/x?secret=JBSWY3DPEHPK3PXP</Value></String>
   </Entry></Group></Group>
 <Group><UUID>YmluYmluYmluYmluYmluYg==</UUID><Name>Recycle Bin</Name>
  <Entry><String><Key>Title</Key><Value>Gone</Value></String></Entry></Group>
</Group></Root></KeePassFile>"#;
        assert!(looks_like_xml(xml));
        let p = xml_preview(xml).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(col(&p, "name", 0), "Example Mail");
        assert_eq!(col(&p, "login_password", 0), "Mail-2026!");
        assert_eq!(col(&p, "PIN", 0), "9900");
        assert_eq!(col(&p, "folder", 0), "");
        assert_eq!(col(&p, "folder", 1), "Work/Dev");
        assert!(col(&p, "login_totp", 1).starts_with("otpauth://"));
        assert_eq!(target(&p, "login_username"), Target::Username);
        assert_eq!(target(&p, "login_uri"), Target::Website);
    }

    #[test]
    fn safeincloud_cards_labels_and_passwords() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<database><label name="Banks" id="3"/>
<card title="Example Bank" type="login"><label_id>3</label_id>
 <field name="Login" type="login">lea</field>
 <field name="PIN" type="password">9900</field>
 <field name="Password" type="password">Bank-2026!</field>
 <field name="Website" type="website">https://example-bank.com</field>
 <notes>Branch 12</notes></card>
<card title="Template" template="true"><field name="Login" type="login">x</field></card>
<card title="Deleted" deleted="true"><field name="Login" type="login">y</field></card>
</database>"#;
        let p = xml_preview(xml).unwrap();
        assert_eq!(p.rows.len(), 1);
        assert_eq!(col(&p, "folder", 0), "Banks");
        assert_eq!(col(&p, "login_password", 0), "Bank-2026!");
        assert_eq!(col(&p, "password (other)", 0), "9900");
        assert_eq!(col(&p, "notes", 0), "Branch 12");
    }

    #[test]
    fn sticky_logins_joined_to_accounts() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<root><Database>
 <Logins><Login ID="L1" Name="lea" Password="Sticky-1"/>
  <Login ID="L2" Name="remark" RealName="hugo" Password="Sticky-2"/></Logins>
 <Groups><Group ID="G1" Name="Work" ParentID=""/><Group ID="G2" Name="Web" ParentID="G1"/></Groups>
 <Accounts><Account Name="Example Shop" Link="https://shop.example-studio.com" ParentID="G2" Comments="a/nb">
   <LoginLinks><Login SourceLoginID="L1"/><Login SourceLoginID="L2"/></LoginLinks></Account></Accounts>
</Database></root>"#;
        let p = xml_preview(xml).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(col(&p, "folder", 0), "Work/Web");
        assert_eq!(col(&p, "login_username", 1), "hugo");
        assert_eq!(col(&p, "notes", 0), "a\nb");
    }

    #[test]
    fn other_exports_read_by_their_repeated_element() {
        // KeePass 1.x XML, and Password Safe's (fields as child elements).
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<pwlist><pwentry><group>Internet</group><title>Example Forum</title>
 <username>lea</username><url>https://forum.example-studio.com</url>
 <password>forum-pass</password><notes>line 1
line 2</notes></pwentry>
<pwentry><group>Internet</group><title>Example Wiki</title><username>hugo</username>
 <password>wiki</password></pwentry></pwlist>"#;
        let p = xml_preview(xml).unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(target(&p, "password"), Target::Password);
        assert_eq!(target(&p, "group"), Target::Folder);
        assert_eq!(col(&p, "notes", 0), "line 1\nline 2");
        let html = "<!DOCTYPE html><html><body><table></table></body></html>";
        assert!(!looks_like_xml(html));
    }
}
