//! vCard import/export. Reads 2.1, 3.0 (RFC 2426) and 4.0 (RFC 6350); writes 4.0.
//! On import (D-161), Apple's labels (`item1.X-ABLabel`) name the values they go with, and the
//! properties Cleis has no field for (instant messaging, social profiles, related people, dates)
//! become custom fields; Cleis-only data (custom columns, links) is not exported to vCard.

use crate::contact::{Address, Contact, ContactKind, Labeled, PartialDate};
use crate::ids::SpaceId;

/// One logical property line after unfolding.
#[derive(Debug, Clone, PartialEq)]
struct Prop {
    /// Apple's `item1.` before the name: its `X-ABLabel` names the value.
    group: Option<String>,
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Prop {
    fn types(&self) -> Vec<String> {
        let mut out = vec![];
        for (k, v) in &self.params {
            if k == "TYPE" {
                out.extend(
                    v.split(',')
                        .map(|s| s.trim_matches('"').to_ascii_lowercase()),
                );
            } else if v.is_empty() {
                // vCard 2.1: `TEL;WORK;VOICE:…`
                out.push(k.to_ascii_lowercase());
            }
        }
        out
    }
    fn pref(&self) -> bool {
        self.types().iter().any(|t| t == "pref")
            || self.params.iter().any(|(k, v)| k == "PREF" && v == "1")
    }
    /// Single-byte Western charsets named by Outlook and old phones.
    fn charset_latin(&self) -> bool {
        self.params.iter().any(|(k, v)| {
            k == "CHARSET"
                && matches!(
                    v.to_ascii_lowercase().as_str(),
                    "windows-1252" | "cp1252" | "iso-8859-1" | "iso-8859-15" | "latin1"
                )
        })
    }
    fn charset_qp(&self) -> bool {
        self.params.iter().any(|(k, v)| {
            (k == "ENCODING" && v.eq_ignore_ascii_case("QUOTED-PRINTABLE"))
                || (v.is_empty() && k == "QUOTED-PRINTABLE")
        })
    }
}

/// Undoes line folding (CRLF/LF followed by a space or tab) and quoted-printable soft breaks.
fn unfold(src: &str) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for raw in src.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix([' ', '\t'])
            && let Some(last) = lines.last_mut()
        {
            last.push_str(rest);
            continue;
        }
        if let Some(last) = lines.last_mut()
            && last.ends_with('=')
            && last.to_ascii_uppercase().contains("QUOTED-PRINTABLE")
        {
            last.pop();
            last.push_str(line);
            continue;
        }
        lines.push(line.to_owned());
    }
    lines.into_iter().filter(|l| !l.trim().is_empty()).collect()
}

fn parse_line(line: &str) -> Option<Prop> {
    // Find the first ':' not inside double quotes.
    let mut in_q = false;
    let mut colon = None;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_q = !in_q,
            ':' if !in_q => {
                colon = Some(i);
                break;
            }
            _ => {}
        }
    }
    let colon = colon?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?;
    let (group, name) = match name.rsplit_once('.') {
        Some((g, n)) => (Some(g.trim().to_ascii_lowercase()), n),
        None => (None, name),
    };
    let name = name.trim().to_ascii_uppercase();
    let params = parts
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (k.trim().to_ascii_uppercase(), v.trim().to_owned()),
            None => (p.trim().to_ascii_uppercase(), String::new()),
        })
        .collect();
    Some(Prop {
        group,
        name,
        params,
        value: value.to_owned(),
    })
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Splits on unescaped `sep`, then unescapes each component.
fn split_components(s: &str, sep: char) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut esc = false;
    for c in s.chars() {
        if esc {
            cur.push('\\');
            cur.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == sep {
            out.push(unescape(&cur));
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(unescape(&cur));
    out
}

/// Quoted-printable bytes as text: in the charset the property names, else UTF-8 when the bytes
/// are valid UTF-8, else Windows-1252 (Outlook "Save as vCard").
fn decode_qp(s: &str, latin: bool) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'='
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    if latin {
        out.iter().map(|&b| crate::import_csv::cp1252(b)).collect()
    } else {
        crate::import_csv::decode(&out)
    }
}

fn label_from(types: &[String], fallback: &str) -> String {
    for (t, l) in [
        ("cell", "Mobile"),
        ("mobile", "Mobile"),
        ("work", "Work"),
        ("home", "Personal"),
        ("fax", "Fax"),
        ("pager", "Pager"),
        ("main", "Main"),
    ] {
        if types.iter().any(|x| x == t) {
            return l.to_owned();
        }
    }
    types
        .iter()
        .find(|t| !["pref", "voice", "internet", "x400", "text", "uri"].contains(&t.as_str()))
        .map(|t| {
            let t = t.trim_start_matches("x-");
            let mut c = t.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
        .unwrap_or_else(|| fallback.to_owned())
}

/// Apple's label: `_$!<Mobile>!$_` (a standard one) or the words typed.
fn apple_label(v: &str) -> String {
    let v = v.trim();
    let inner = v
        .strip_prefix("_$!<")
        .and_then(|r| r.strip_suffix(">!$_"))
        .unwrap_or(v);
    match inner.to_ascii_lowercase().as_str() {
        "mobile" | "iphone" => "Mobile".into(),
        "home" => "Home".into(),
        "work" => "Work".into(),
        "other" => "Other".into(),
        "homepage" => "Personal".into(),
        "main" => "Main".into(),
        "homefax" | "workfax" | "otherfax" => "Fax".into(),
        _ => inner.to_owned(),
    }
}

/// Where the last value of a group went, for its `X-ABLabel`.
#[derive(Clone, Copy)]
enum Slot {
    Email(usize),
    Phone(usize),
    Address(usize),
    Url(usize),
    /// A custom field (related name, date…) waiting for its label as name.
    Pending(usize),
}

/// Parses every `BEGIN:VCARD … END:VCARD` block into contacts placed in `space`; properties
/// Cleis has no field for are dropped (see `parse_into`).
pub fn parse(src: &str, space: SpaceId) -> Vec<Contact> {
    let mut cs = parse_into(src, space, &mut vec![], &|x: &str| x.to_owned()).contacts;
    for c in &mut cs {
        c.fields.clear();
    }
    cs
}

/// As `parse`, the properties Cleis has no field for kept as custom fields (made in `cols`, the
/// contacts columns, or reused by name). `tr` names them in the user's language (a field made
/// is the user's data, as if typed: "Spouse" becomes "Conjoint").
pub fn parse_into(
    src: &str,
    space: SpaceId,
    cols: &mut Vec<crate::column::ColumnDef>,
    tr: &dyn Fn(&str) -> String,
) -> crate::import_contacts::ContactImport {
    use crate::import_contacts::{field_column, kind_of, value_of};
    let mut out = crate::import_contacts::ContactImport::default();
    let mut cur: Option<Contact> = None;
    let mut fn_value = String::new();
    let mut groups: std::collections::HashMap<String, Slot> = Default::default();
    // Values whose field is named by their group's label: (default name, value).
    let mut pending: Vec<(String, String)> = vec![];
    let mut named: Vec<Option<String>> = vec![];
    for line in unfold(src.trim_start_matches('\u{feff}')) {
        let Some(mut p) = parse_line(&line) else {
            continue;
        };
        if p.charset_qp() {
            p.value = decode_qp(&p.value, p.charset_latin());
        }
        match p.name.as_str() {
            "BEGIN" if p.value.eq_ignore_ascii_case("VCARD") => {
                cur = Some(Contact::new(space));
                fn_value.clear();
                groups.clear();
                pending.clear();
                named.clear();
            }
            "END" if p.value.eq_ignore_ascii_case("VCARD") => {
                if let Some(mut c) = cur.take() {
                    if c.given.is_empty()
                        && c.family.is_empty()
                        && !fn_value.is_empty()
                        && c.kind == ContactKind::Person
                    {
                        let mut words: Vec<&str> = fn_value.split_whitespace().collect();
                        if words.len() >= 2 {
                            c.family = words.pop().unwrap_or_default().to_owned();
                            c.given = words.join(" ");
                        } else if c.company.is_empty() {
                            c.given = fn_value.clone();
                        }
                    }
                    // Fields named by a label, or by what they are.
                    for (i, (name, v)) in pending.drain(..).enumerate() {
                        let name = named.get(i).cloned().flatten().unwrap_or(name);
                        if (name.eq_ignore_ascii_case("anniversary") || name == tr("Anniversary"))
                            && let Some(d) = PartialDate::parse(&v)
                        {
                            c.anniversary = Some(d);
                            continue;
                        }
                        let kind = kind_of(&[v.as_str()], true);
                        if let Some(id) = field_column(cols, &mut out.new_fields, &name, kind) {
                            let kind = cols
                                .iter()
                                .find(|x| x.id == id)
                                .map(|x| x.kind.clone())
                                .unwrap_or(crate::column::ColumnKind::Text);
                            let val = match (&kind, PartialDate::parse(&v)) {
                                (crate::column::ColumnKind::Date, Some(d)) => {
                                    crate::column::Value::Date(format!(
                                        "{:04}-{:02}-{:02}",
                                        d.year.unwrap_or(0),
                                        d.month,
                                        d.day
                                    ))
                                }
                                _ => value_of(&kind, &v, true),
                            };
                            c.fields.insert(id, val);
                        }
                    }
                    out.contacts.push(c);
                }
            }
            _ => {
                let Some(c) = cur.as_mut() else { continue };
                let types = p.types();
                let pref = p.pref();
                let mut slot = None;
                match p.name.as_str() {
                    "FN" => fn_value = unescape(&p.value),
                    "N" => {
                        let n = split_components(&p.value, ';');
                        let g = |i: usize| {
                            n.get(i)
                                .cloned()
                                .unwrap_or_default()
                                .replace(',', " ")
                                .trim()
                                .to_owned()
                        };
                        c.family = g(0);
                        c.given = g(1);
                        c.additional = g(2);
                        c.prefix = g(3);
                        c.suffix = g(4);
                    }
                    "NICKNAME" => c.nickname = unescape(&p.value),
                    "ORG" => {
                        let o = split_components(&p.value, ';');
                        c.company = o.first().cloned().unwrap_or_default();
                        c.department = o.get(1).cloned().unwrap_or_default();
                    }
                    "TITLE" => c.job_title = unescape(&p.value),
                    "ROLE" if c.job_title.is_empty() => c.job_title = unescape(&p.value),
                    "KIND" | "X-ABSHOWAS"
                        if p.value.eq_ignore_ascii_case("org")
                            || p.value.eq_ignore_ascii_case("company") =>
                    {
                        c.kind = ContactKind::Organization
                    }
                    "EMAIL" => {
                        c.emails.push(Labeled {
                            label: label_from(&types, "Email"),
                            value: unescape(&p.value).trim().to_owned(),
                            preferred: pref,
                        });
                        slot = Some(Slot::Email(c.emails.len() - 1));
                    }
                    "TEL" => {
                        let v = unescape(&p.value);
                        let v = v.strip_prefix("tel:").unwrap_or(&v).trim().to_owned();
                        c.phones.push(Labeled {
                            label: label_from(&types, "Phone"),
                            value: v,
                            preferred: pref,
                        });
                        slot = Some(Slot::Phone(c.phones.len() - 1));
                    }
                    "ADR" => {
                        let a = split_components(&p.value, ';');
                        let g = |i: usize| a.get(i).cloned().unwrap_or_default().trim().to_owned();
                        c.addresses.push(Labeled {
                            label: label_from(&types, "Address"),
                            value: Address {
                                po_box: g(0),
                                extended: g(1),
                                street: g(2),
                                city: g(3),
                                region: g(4),
                                postal_code: g(5),
                                country: g(6),
                            },
                            preferred: pref,
                        });
                        slot = Some(Slot::Address(c.addresses.len() - 1));
                    }
                    "URL" => {
                        c.urls.push(Labeled {
                            label: label_from(&types, "Website"),
                            value: unescape(&p.value),
                            preferred: pref,
                        });
                        slot = Some(Slot::Url(c.urls.len() - 1));
                    }
                    // Apple writes 1604 for a birthday without its year.
                    "BDAY" => {
                        c.birthday = PartialDate::parse(&p.value)
                            .or_else(|| crate::import_contacts::read_date(&p.value, true))
                            .map(|mut d| {
                                if d.year == Some(1604) {
                                    d.year = None;
                                }
                                d
                            })
                    }
                    "ANNIVERSARY" | "X-ANNIVERSARY" => c.anniversary = PartialDate::parse(&p.value),
                    "NOTE" => {
                        if !c.notes.is_empty() {
                            c.notes.push('\n');
                        }
                        c.notes.push_str(&unescape(&p.value));
                    }
                    // vCard 4: `PHOTO:data:image/jpeg;base64,…`; 3.0: `PHOTO;ENCODING=b;TYPE=JPEG:…`.
                    // A photo given by its web address is not fetched.
                    "PHOTO" => {
                        let v = p.value.trim();
                        let url = if v.starts_with("data:image/") {
                            Some(v.to_owned())
                        } else if p.params.iter().any(|(k, x)| {
                            k == "ENCODING"
                                && matches!(x.to_ascii_lowercase().as_str(), "b" | "base64")
                        }) {
                            let kind = p
                                .params
                                .iter()
                                .find(|(k, _)| k == "TYPE")
                                .map(|(_, x)| x.to_ascii_lowercase())
                                .unwrap_or_else(|| "jpeg".into());
                            Some(format!("data:image/{kind};base64,{v}"))
                        } else {
                            None
                        };
                        c.photo = url.filter(|u| crate::contact::photo_bytes(u).is_some());
                    }
                    "CATEGORIES" => c.labels.extend(
                        split_components(&p.value, ',')
                            .into_iter()
                            .map(|s| s.trim().to_owned())
                            .filter(|s| {
                                !s.is_empty()
                                    && !matches!(
                                        s.to_ascii_lowercase().as_str(),
                                        "mycontacts" | "starred"
                                    )
                            }),
                    ),
                    // A label for the value of the same group (Apple, Google).
                    "X-ABLABEL" => {
                        let label = apple_label(&unescape(&p.value));
                        if let Some(g) = &p.group
                            && !label.is_empty()
                        {
                            match groups.get(g).copied() {
                                Some(Slot::Email(i)) => c.emails[i].label = label,
                                Some(Slot::Phone(i)) => c.phones[i].label = label,
                                Some(Slot::Address(i)) => c.addresses[i].label = label,
                                Some(Slot::Url(i)) => c.urls[i].label = label,
                                Some(Slot::Pending(i)) => {
                                    if let Some(n) = named.get_mut(i) {
                                        // Apple's own labels ("Spouse") in the user's language.
                                        let standard = p.value.trim().starts_with("_$!<");
                                        *n = Some(if standard { tr(&label) } else { label });
                                    }
                                }
                                None => {}
                            }
                        }
                    }
                    // Kept as custom fields (D-161).
                    name => {
                        let v = unescape(&p.value).trim().to_owned();
                        let field = match name {
                            "IMPP" | "X-AIM" | "X-ICQ" | "X-JABBER" | "X-MSN" | "X-YAHOO"
                            | "X-SKYPE" | "X-SKYPE-USERNAME" | "X-GOOGLE-TALK" | "X-QQ" => {
                                let service = types
                                    .iter()
                                    .find(|t| {
                                        !["pref", "home", "work", "other"].contains(&t.as_str())
                                    })
                                    .cloned()
                                    .or_else(|| {
                                        name.strip_prefix("X-").map(|n| n.to_ascii_lowercase())
                                    });
                                Some(match service {
                                    Some(s) if !s.is_empty() => {
                                        format!("{} · {}", tr("Messaging"), capital(&s))
                                    }
                                    _ => tr("Messaging"),
                                })
                            }
                            "X-SOCIALPROFILE" => Some(
                                types
                                    .iter()
                                    .find(|t| !["pref"].contains(&t.as_str()))
                                    .map(|s| format!("{} · {}", tr("Profile"), capital(s)))
                                    .unwrap_or_else(|| tr("Profile")),
                            ),
                            "RELATED" | "X-ABRELATEDNAMES" => Some(
                                types
                                    .iter()
                                    .find(|t| !["pref", "text", "uri"].contains(&t.as_str()))
                                    .map(|s| tr(&capital(s)))
                                    .unwrap_or_else(|| tr("Related")),
                            ),
                            "X-ABDATE" => Some(tr("Date")),
                            "GENDER" if !v.is_empty() && !v.eq_ignore_ascii_case("u") => {
                                Some(tr("Gender"))
                            }
                            "ROLE" => Some(tr("Role")),
                            "X-ASSISTANT" | "X-MS-ASSISTANT" => Some(tr("Assistant")),
                            "X-MANAGER" | "X-MS-MANAGER" => Some(tr("Manager")),
                            "X-SPOUSE" | "X-MS-SPOUSE" => Some(tr("Spouse")),
                            "LANG" => Some(tr("Language")),
                            "TZ" => Some(tr("Time zone")),
                            _ => None,
                        };
                        if let Some(f) = field
                            && !v.is_empty()
                        {
                            let v = v
                                .strip_prefix("xmpp:")
                                .or_else(|| v.strip_prefix("skype:"))
                                .or_else(|| v.strip_prefix("aim:"))
                                .unwrap_or(&v)
                                .to_owned();
                            pending.push((f, v));
                            named.push(None);
                            slot = Some(Slot::Pending(pending.len() - 1));
                        }
                    }
                }
                if let (Some(g), Some(sl)) = (&p.group, slot) {
                    groups.insert(g.clone(), sl);
                }
            }
        }
    }
    out
}

fn capital(s: &str) -> String {
    let s = s.trim_start_matches("x-");
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

/// Folds at 75 octets without splitting a UTF-8 character (RFC 6350 §3.2).
fn fold_line(line: &str, out: &mut String) {
    let mut count = 0;
    for ch in line.chars() {
        let n = ch.len_utf8();
        if count + n > 75 {
            out.push_str("\r\n ");
            count = 1;
        }
        out.push(ch);
        count += n;
    }
    out.push_str("\r\n");
}

fn type_param(label: &str) -> String {
    match crate::text::fold(label).as_str() {
        "mobile" => ";TYPE=cell".into(),
        "work" => ";TYPE=work".into(),
        "personal" | "home" => ";TYPE=home".into(),
        "fax" => ";TYPE=fax".into(),
        _ => String::new(),
    }
}

/// Serialises contacts as vCard 4.0.
pub fn write(contacts: &[&Contact]) -> String {
    let mut out = String::new();
    for c in contacts {
        let mut lines = vec!["BEGIN:VCARD".to_owned(), "VERSION:4.0".to_owned()];
        if c.kind == ContactKind::Organization {
            lines.push("KIND:org".into());
        }
        lines.push(format!("FN:{}", escape(&c.display_name())));
        lines.push(format!(
            "N:{};{};{};{};{}",
            escape(&c.family),
            escape(&c.given),
            escape(&c.additional),
            escape(&c.prefix),
            escape(&c.suffix)
        ));
        if !c.nickname.is_empty() {
            lines.push(format!("NICKNAME:{}", escape(&c.nickname)));
        }
        if !c.company.is_empty() || !c.department.is_empty() {
            lines.push(
                format!("ORG:{};{}", escape(&c.company), escape(&c.department))
                    .trim_end_matches(';')
                    .to_owned(),
            );
        }
        if !c.job_title.is_empty() {
            lines.push(format!("TITLE:{}", escape(&c.job_title)));
        }
        let pref = |p: bool| if p { ";PREF=1" } else { "" };
        for e in &c.emails {
            lines.push(format!(
                "EMAIL{}{}:{}",
                type_param(&e.label),
                pref(e.preferred),
                escape(&e.value)
            ));
        }
        for t in &c.phones {
            lines.push(format!(
                "TEL;VALUE=uri{}{}:tel:{}",
                type_param(&t.label),
                pref(t.preferred),
                t.value.replace(' ', "-")
            ));
        }
        for a in &c.addresses {
            let v = &a.value;
            lines.push(format!(
                "ADR{}{}:{};{};{};{};{};{};{}",
                type_param(&a.label),
                pref(a.preferred),
                escape(&v.po_box),
                escape(&v.extended),
                escape(&v.street),
                escape(&v.city),
                escape(&v.region),
                escape(&v.postal_code),
                escape(&v.country)
            ));
        }
        for u in &c.urls {
            lines.push(format!("URL{}:{}", type_param(&u.label), u.value));
        }
        if let Some(b) = c.birthday {
            lines.push(format!("BDAY:{}", b.to_vcard()));
        }
        if let Some(b) = c.anniversary {
            lines.push(format!("ANNIVERSARY:{}", b.to_vcard()));
        }
        if !c.labels.is_empty() {
            lines.push(format!(
                "CATEGORIES:{}",
                c.labels
                    .iter()
                    .map(|l| escape(l))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        if !c.notes.is_empty() {
            lines.push(format!("NOTE:{}", escape(&c.notes)));
        }
        if let Some(p) = &c.photo {
            lines.push(format!("PHOTO:{p}"));
        }
        lines.push(format!("UID:urn:uuid:{}", c.id));
        lines.push("END:VCARD".into());
        for l in lines {
            fold_line(&l, &mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const V3: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Dubois;Camille;;;\r\nFN:Camille Dubois\r\nORG:Example Print;Sales\r\nTITLE:Account manager\r\nitem1.EMAIL;TYPE=INTERNET;TYPE=WORK;TYPE=pref:camille@example-print.com\r\nEMAIL;TYPE=HOME:camille.d@example.com\r\nTEL;TYPE=CELL:+33 6 99 00 12 35\r\nTEL;TYPE=WORK,VOICE:+33 1 99 00 12 34\r\nADR;TYPE=WORK:;;12 rue de l'Exemple;Lyon;;69002;France\r\nBDAY:--0312\r\nCATEGORIES:Supplier,VIP\r\nNOTE:Quotes within 48 h\\, prefers email\\nSecond line which is long enough to be folded by\r\n  the writer of this card\r\nEND:VCARD\r\n";

    #[test]
    fn parses_v3() {
        let cs = parse(V3, SpaceId::new());
        assert_eq!(cs.len(), 1);
        let c = &cs[0];
        assert_eq!(c.display_name(), "Camille Dubois");
        assert_eq!(
            (
                c.company.as_str(),
                c.department.as_str(),
                c.job_title.as_str()
            ),
            ("Example Print", "Sales", "Account manager")
        );
        assert_eq!(
            c.primary_email().as_deref(),
            Some("camille@example-print.com")
        );
        assert_eq!(c.emails[1].label, "Personal");
        assert_eq!(c.phones[0].label, "Mobile");
        assert_eq!(c.phones[1].label, "Work");
        assert_eq!(c.city().as_deref(), Some("Lyon"));
        assert_eq!(c.addresses[0].value.street, "12 rue de l'Exemple");
        assert_eq!(c.birthday, PartialDate::parse("--0312"));
        assert!(c.labels.contains("VIP"));
        assert_eq!(
            c.notes,
            "Quotes within 48 h, prefers email\nSecond line which is long enough to be folded by the writer of this card"
        );
    }

    #[test]
    fn round_trip_v4() {
        let mut c = parse(V3, SpaceId::new()).remove(0);
        c.notes = "Ligne avec accents éèà et ; virgule, et un texte assez long pour dépasser soixante-quinze octets".into();
        let s = write(&[&c]);
        assert!(s.lines().all(|l| l.len() <= 75));
        let back = parse(&s, c.space).remove(0);
        assert_eq!(back.display_name(), c.display_name());
        assert_eq!(back.notes, c.notes);
        assert_eq!(back.emails, c.emails);
        assert_eq!(back.phones.len(), 2);
        assert_eq!(back.addresses, c.addresses);
        assert_eq!(back.labels, c.labels);
        assert_eq!(back.birthday, c.birthday);
    }

    #[test]
    fn v21_and_fn_only() {
        let src = "BEGIN:VCARD\nVERSION:2.1\nFN:Paul Lef=C3=A8vre\nTEL;WORK;VOICE:0199001234\nEND:VCARD\nBEGIN:VCARD\nVERSION:2.1\nFN;ENCODING=QUOTED-PRINTABLE;CHARSET=UTF-8:Paul Lef=C3=A8vre\nEND:VCARD\n";
        let cs = parse(src, SpaceId::new());
        assert_eq!(cs.len(), 2);
        assert_eq!(cs[0].phones[0].label, "Work");
        assert_eq!(cs[1].display_name(), "Paul Lefèvre");
    }

    #[test]
    fn apple_labels_and_custom_fields() {
        let src = "BEGIN:VCARD\r\nVERSION:3.0\r\nPRODID:-//Apple Inc.//iPhone OS 17.0//EN\r\nN:Rossi;Sofia;;;\r\nFN:Sofia Rossi\r\nitem1.EMAIL;type=INTERNET;type=pref:sofia@example-films.com\r\nitem1.X-ABLabel:_$!<Other>!$_\r\nitem2.TEL:+39 02 9900 1122\r\nitem2.X-ABLabel:Studio\r\nitem3.X-ABRELATEDNAMES:Marco\r\nitem3.X-ABLabel:_$!<Spouse>!$_\r\nitem4.X-ABDATE;type=pref:2016-09-10\r\nitem4.X-ABLabel:_$!<Anniversary>!$_\r\nIMPP;X-SERVICE-TYPE=Skype;type=skype:skype:sofia.example\r\nX-SOCIALPROFILE;type=twitter:https://example-social.com/sofia\r\nBDAY;X-APPLE-OMIT-YEAR=1604:1604-07-21\r\nCATEGORIES:myContacts,Client\r\nEND:VCARD\r\n";
        let mut cols = vec![];
        let r = parse_into(src, SpaceId::new(), &mut cols, &|x: &str| x.to_owned());
        let c = &r.contacts[0];
        assert_eq!(c.emails[0].label, "Other");
        assert_eq!(c.phones[0].label, "Studio");
        let b = c.birthday.unwrap();
        assert_eq!((b.day, b.month, b.year), (21, 7, None));
        assert_eq!(c.anniversary.unwrap().year, Some(2016));
        assert!(c.labels.contains("Client") && c.labels.len() == 1);
        assert_eq!(
            r.new_fields,
            vec![
                "Spouse".to_owned(),
                "Messaging · Skype".to_owned(),
                "Profile · Twitter".to_owned()
            ]
        );
        assert_eq!(c.fields.len(), 3);
        // Without columns to fill, the same card loses only those fields.
        assert_eq!(parse(src, SpaceId::new())[0].phones[0].label, "Studio");
    }

    #[test]
    fn photos() {
        // 3.0 inline photo (base64 of a few bytes), folded over two lines.
        let src = "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Camille Dubois\r\nPHOTO;ENCODING=b;TYPE=JPEG:/9j/4AAQSkZJRg\r\n ABAQ==\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:4.0\r\nFN:Web photo\r\nPHOTO:https://example-print.com/p.jpg\r\nEND:VCARD\r\n";
        let cs = parse(src, SpaceId::new());
        let url = cs[0].photo.clone().unwrap();
        assert_eq!(url, "data:image/jpeg;base64,/9j/4AAQSkZJRgABAQ==");
        let (kind, bytes) = crate::contact::photo_bytes(&url).unwrap();
        assert_eq!((kind.as_str(), &bytes[..2]), ("jpeg", &[0xff, 0xd8][..]));
        assert_eq!(cs[1].photo, None);
        // Written as vCard 4 and read back.
        let back = parse(&write(&[&cs[0]]), cs[0].space).remove(0);
        assert_eq!(back.photo, cs[0].photo);
    }
}
