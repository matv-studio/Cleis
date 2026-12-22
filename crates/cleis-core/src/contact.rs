//! Contacts (D-39): people and organisations, multi-valued typed fields, folders (spaces),
//! labels, custom columns, links to vault entries.

use crate::column::{ColumnDef, Value};
use crate::ids::{ColumnId, ContactId, EntryId, MemberId, SpaceId, Timestamp, now};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContactKind {
    #[default]
    Person,
    Organization,
}

/// A value with a type label: `Work`, `Mobile`, `Personal`, or anything the user types.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Labeled<T> {
    pub label: String,
    pub value: T,
    /// Preferred value of its kind (vCard PREF=1).
    pub preferred: bool,
}

impl<T> Labeled<T> {
    pub fn new(label: &str, value: T) -> Self {
        Self {
            label: label.to_owned(),
            value,
            preferred: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Address {
    pub street: String,
    pub extended: String,
    pub po_box: String,
    pub city: String,
    pub region: String,
    pub postal_code: String,
    pub country: String,
}

impl Address {
    /// Reads an address typed on one line: `12 rue de l'Exemple, 69002 Lyon, France`. The first
    /// part is the street; a part starting with digits is the postal code and city; a last part
    /// after that is the country.
    pub fn parse_line(s: &str) -> Self {
        let parts: Vec<&str> = s
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        let mut a = Address::default();
        let Some((first, rest)) = parts.split_first() else {
            return a;
        };
        a.street = (*first).to_owned();
        let mut after_city = false;
        for p in rest {
            let starts_digit = p.chars().next().is_some_and(|c| c.is_ascii_digit());
            if !after_city && starts_digit {
                let (code, city) = p.split_once(' ').unwrap_or((p, ""));
                a.postal_code = code.to_owned();
                a.city = city.trim().to_owned();
                after_city = true;
            } else if after_city {
                if a.country.is_empty() {
                    a.country = (*p).to_owned();
                } else {
                    a.country = format!("{}, {p}", a.country);
                }
            } else if a.city.is_empty() && rest.len() == 1 {
                a.city = (*p).to_owned();
            } else if a.extended.is_empty() {
                a.extended = (*p).to_owned();
            } else {
                a.city = (*p).to_owned();
            }
        }
        a
    }

    pub fn one_line(&self) -> String {
        let city = [self.postal_code.as_str(), self.city.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        [
            self.street.as_str(),
            self.extended.as_str(),
            city.as_str(),
            self.region.as_str(),
            self.country.as_str(),
        ]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(", ")
    }
}

/// A date possibly without year (vCard `--0312`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartialDate {
    pub year: Option<i32>,
    pub month: u8,
    pub day: u8,
}

impl PartialDate {
    /// `1990-03-12`, `19900312`, `--03-12`, `--0312`.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        let (year, rest) = if let Some(r) = s.strip_prefix("--") {
            (None, r.replace('-', ""))
        } else {
            let digits = s.replace('-', "");
            let d = digits.split('T').next()?.to_owned();
            if d.len() != 8 {
                return None;
            }
            (Some(d[..4].parse().ok()?), d[4..].to_owned())
        };
        if rest.len() != 4 {
            return None;
        }
        let month: u8 = rest[..2].parse().ok()?;
        let day: u8 = rest[2..].parse().ok()?;
        ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some(Self { year, month, day })
    }

    /// Reads a date as people type it: ISO and vCard forms, `12/03` or `12/03/1990` (day first),
    /// `Mar 12`, `12 mars`, `March 12, 1990`.
    pub fn read(s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some(d) = Self::parse(s) {
            return Some(d);
        }
        let ok = |y: Option<i32>, m: u32, d: u32| {
            ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some(Self {
                year: y,
                month: m as u8,
                day: d as u8,
            })
        };
        let year = |w: &str| w.parse::<i32>().ok().filter(|y| (1000..=9999).contains(y));
        let nums: Vec<&str> = s.split(['/', '.', '-']).map(str::trim).collect();
        if nums.len() >= 2
            && nums
                .iter()
                .all(|n| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty())
        {
            let d = nums[0].parse().ok()?;
            let m = nums[1].parse().ok()?;
            let y = match nums.get(2) {
                Some(w) => Some(year(w)?),
                None => None,
            };
            return ok(y, m, d);
        }
        let words: Vec<&str> = s
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| !w.is_empty())
            .collect();
        let m = words.iter().find_map(|w| crate::import_csv::month(w))?;
        let mut digits = words
            .iter()
            .filter(|w| w.chars().all(|c| c.is_ascii_digit()) || w.ends_with("er"));
        let d = digits.next()?.trim_end_matches("er").parse().ok()?;
        let y = digits.next().and_then(|w| year(w));
        ok(y, m, d)
    }

    /// `Mar 12` or `Mar 12, 1990`.
    pub fn display(&self) -> String {
        const M: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let m = M[usize::from(self.month.clamp(1, 12) - 1)];
        match self.year {
            Some(y) => format!("{m} {}, {y}", self.day),
            None => format!("{m} {}", self.day),
        }
    }

    pub fn to_vcard(&self) -> String {
        match self.year {
            Some(y) => format!("{y:04}{:02}{:02}", self.month, self.day),
            None => format!("--{:02}{:02}", self.month, self.day),
        }
    }

    /// Days from (month, day) `today` to the next occurrence (0 = today), ignoring leap days.
    pub fn days_until(&self, today_month: u8, today_day: u8) -> u32 {
        const CUM: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        let doy = |m: u8, d: u8| CUM[usize::from(m.clamp(1, 12) - 1)] + u32::from(d);
        let (a, b) = (doy(today_month, today_day), doy(self.month, self.day));
        if b >= a { b - a } else { 365 - a + b }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contact {
    pub id: ContactId,
    /// Folder: a personal or organisation space.
    pub space: SpaceId,
    pub kind: ContactKind,
    pub prefix: String,
    pub given: String,
    pub additional: String,
    pub family: String,
    pub suffix: String,
    pub nickname: String,
    pub company: String,
    pub department: String,
    pub job_title: String,
    pub emails: Vec<Labeled<String>>,
    pub phones: Vec<Labeled<String>>,
    pub addresses: Vec<Labeled<Address>>,
    pub urls: Vec<Labeled<String>>,
    pub birthday: Option<PartialDate>,
    pub anniversary: Option<PartialDate>,
    pub labels: BTreeSet<String>,
    /// D-252 (mockup 79a): what the person does (Editor, Colorist…), apart from the labels
    /// (where you stand with them). Kept like them; absent from older records.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub trades: BTreeSet<String>,
    pub favorite: bool,
    pub notes: String,
    pub linked_entries: Vec<EntryId>,
    pub fields: BTreeMap<ColumnId, Value>,
    /// 14/12/2026 (types retired): the name and kind of each of its fields, so a field travels
    /// with the contact (another member, an import, a sync know it without a shared list).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub field_defs: Vec<crate::column::FieldDef>,
    /// Photo as a `data:image/…;base64,…` URL (vCard 4 `PHOTO`), scaled down by the app
    /// (mockup 36e, 26/11/2026).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    pub created: Timestamp,
    pub updated: Timestamp,
    pub updated_by: Option<MemberId>,
    /// Mockup 69d: versions set aside when the contact changed on two sides at once (the
    /// newest first, a few kept); shown in its History.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<SetAside>,
    /// Mockup 70g: what an invoice needs of a company (SIREN, VAT number, addresses, terms), a
    /// freelancer's rate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing: Option<crate::billing::ContactBilling>,
}

/// A version of a contact set aside: where it came from, when, and its fields then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetAside {
    pub at: Timestamp,
    /// `Cleis`, `Outlook` or `Google`.
    pub from: String,
    pub fields: Box<Contact>,
}

/// Versions kept per contact.
pub const VERSIONS_KEPT: usize = 5;

impl Contact {
    /// Keeps `other`'s fields as a version set aside.
    pub fn set_aside(&mut self, other: &Contact, from: &str) {
        let mut fields = other.clone();
        fields.versions.clear();
        fields.photo = None;
        self.versions.insert(
            0,
            SetAside {
                at: now(),
                from: from.to_owned(),
                fields: Box::new(fields),
            },
        );
        self.versions.truncate(VERSIONS_KEPT);
    }
}

/// Largest photo kept (encoded image, before base64): a scaled-down portrait is far smaller.
pub const PHOTO_MAX: usize = 512 * 1024;

/// `data:` URL of an image (`mime` such as `image/jpeg`).
pub fn photo_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", data_encoding::BASE64.encode(bytes))
}

/// The image of a `data:image/…;base64,…` URL: its type (`jpeg`, `png`…) and bytes.
pub fn photo_bytes(url: &str) -> Option<(String, Vec<u8>)> {
    let rest = url.strip_prefix("data:image/")?;
    let (kind, data) = rest.split_once(";base64,")?;
    let bytes = data_encoding::BASE64
        .decode(data.trim().as_bytes())
        .ok()
        .filter(|b| !b.is_empty() && b.len() <= PHOTO_MAX)?;
    Some((kind.to_ascii_lowercase(), bytes))
}

impl Contact {
    pub fn new(space: SpaceId) -> Self {
        let t = now();
        Self {
            id: ContactId::new(),
            space,
            kind: ContactKind::Person,
            prefix: String::new(),
            given: String::new(),
            additional: String::new(),
            family: String::new(),
            suffix: String::new(),
            nickname: String::new(),
            company: String::new(),
            department: String::new(),
            job_title: String::new(),
            emails: vec![],
            phones: vec![],
            addresses: vec![],
            urls: vec![],
            birthday: None,
            anniversary: None,
            labels: BTreeSet::new(),
            trades: BTreeSet::new(),
            favorite: false,
            notes: String::new(),
            linked_entries: vec![],
            fields: BTreeMap::new(),
            field_defs: vec![],
            photo: None,
            created: t,
            updated: t,
            updated_by: None,
            versions: vec![],
            billing: None,
        }
    }

    pub fn person(space: SpaceId, given: &str, family: &str) -> Self {
        let mut c = Self::new(space);
        c.given = given.to_owned();
        c.family = family.to_owned();
        c
    }

    /// Sets the name from one box: the last word is the family name, the rest the given names
    /// (`Camille Dubois`, `Jean-Pierre de La Tour` → given `Jean-Pierre de La`, family `Tour`).
    /// An organisation keeps the text as its company name.
    pub fn set_full_name(&mut self, s: &str) {
        let s = s.trim();
        if self.kind == ContactKind::Organization {
            self.company = s.to_owned();
            return;
        }
        self.prefix.clear();
        self.additional.clear();
        self.suffix.clear();
        match s.rsplit_once(char::is_whitespace) {
            Some((g, f)) => {
                self.given = g.trim().to_owned();
                self.family = f.to_owned();
            }
            None => {
                self.given = s.to_owned();
                self.family.clear();
            }
        }
    }

    /// Plain text card (Copy button): name, title, emails, phones, addresses.
    pub fn text_card(&self) -> String {
        let mut lines = vec![self.display_name()];
        let sub = [self.job_title.as_str(), self.company.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        if !sub.is_empty() && sub != lines[0] {
            lines.push(sub);
        }
        for e in &self.emails {
            lines.push(format!("{}: {}", e.label, e.value));
        }
        for p in &self.phones {
            lines.push(format!("{}: {}", p.label, p.value));
        }
        for a in &self.addresses {
            lines.push(format!("{}: {}", a.label, a.value.one_line()));
        }
        lines.join("\n")
    }

    /// Name as displayed and sorted: "Given Family", or the company for organisations.
    pub fn display_name(&self) -> String {
        if self.kind == ContactKind::Organization
            || (self.given.is_empty() && self.family.is_empty())
        {
            if !self.company.is_empty() {
                return self.company.clone();
            }
            if !self.nickname.is_empty() {
                return self.nickname.clone();
            }
            return self
                .emails
                .first()
                .map(|e| e.value.clone())
                .unwrap_or_default();
        }
        [
            self.prefix.as_str(),
            self.given.as_str(),
            self.additional.as_str(),
            self.family.as_str(),
            self.suffix.as_str(),
        ]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
    }

    pub fn initials(&self) -> String {
        // A person's initials come from the first and last names, not the title (M., Dr.).
        let n = if self.kind == ContactKind::Person
            && (!self.given.is_empty() || !self.family.is_empty())
        {
            format!("{} {}", self.given, self.family)
        } else {
            self.display_name()
        };
        let mut it = n
            .split_whitespace()
            .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
        let a = it.next();
        let b = it.next_back();
        a.into_iter()
            .chain(b)
            .flat_map(char::to_uppercase)
            .collect()
    }

    fn preferred<T: Clone>(v: &[Labeled<T>]) -> Option<T> {
        v.iter()
            .find(|x| x.preferred)
            .or_else(|| v.first())
            .map(|x| x.value.clone())
    }

    pub fn primary_email(&self) -> Option<String> {
        Self::preferred(&self.emails)
    }
    /// The preferred phone number, in its country's format (0.2.4).
    pub fn primary_phone(&self) -> Option<String> {
        Self::preferred(&self.phones).map(|p| crate::phone::format(&p))
    }
    pub fn city(&self) -> Option<String> {
        Self::preferred(&self.addresses)
            .map(|a| a.city)
            .filter(|c| !c.is_empty())
    }

    pub fn search_text(&self) -> String {
        let mut s = format!(
            "{} {} {} {} {}",
            self.display_name(),
            self.nickname,
            self.company,
            self.job_title,
            self.notes
        );
        for e in &self.emails {
            s.push(' ');
            s.push_str(&e.value);
        }
        for p in &self.phones {
            s.push(' ');
            s.push_str(&p.value);
            s.push(' ');
            s.push_str(
                &p.value
                    .chars()
                    .filter(char::is_ascii_digit)
                    .collect::<String>(),
            );
        }
        for a in &self.addresses {
            s.push(' ');
            s.push_str(&a.value.one_line());
        }
        for l in self.labels.iter().chain(&self.trades) {
            s.push(' ');
            s.push_str(l);
        }
        s
    }

    pub fn cell(&self, col: &ColumnDef) -> Option<Value> {
        if !col.builtin {
            return self.fields.get(&col.id).cloned();
        }
        let t = |s: String| (!s.is_empty()).then_some(Value::Text(s));
        match col.id.0.as_str() {
            "name" => t(self.display_name()),
            "company" => t(self.company.clone()),
            "job_title" => t(self.job_title.clone()),
            "email" => self.primary_email().map(Value::Text),
            "phone" => self.primary_phone().map(Value::Text),
            "labels" => t(self.labels.iter().cloned().collect::<Vec<_>>().join(", ")),
            "trades" => t(self.trades.iter().cloned().collect::<Vec<_>>().join(", ")),
            "city" => self.city().map(Value::Text),
            "birthday" => self.birthday.map(|b| Value::Date(b.to_vcard())),
            "website" => Self::preferred(&self.urls).map(Value::Text),
            "notes" => t(self.notes.clone()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_values() {
        let a = Address::parse_line("12 rue de l'Exemple, 69002 Lyon, France");
        assert_eq!(
            (
                a.street.as_str(),
                a.postal_code.as_str(),
                a.city.as_str(),
                a.country.as_str()
            ),
            ("12 rue de l'Exemple", "69002", "Lyon", "France")
        );
        assert_eq!(a.one_line(), "12 rue de l'Exemple, 69002 Lyon, France");
        let d = |s| PartialDate::read(s).map(|d| (d.year, d.month, d.day));
        assert_eq!(d("12/03"), Some((None, 3, 12)));
        assert_eq!(d("12/03/1990"), Some((Some(1990), 3, 12)));
        assert_eq!(d("Mar 12"), Some((None, 3, 12)));
        assert_eq!(d("12 mars 1990"), Some((Some(1990), 3, 12)));
        assert_eq!(d("1er avril"), Some((None, 4, 1)));
        assert_eq!(d("1990-03-12"), Some((Some(1990), 3, 12)));
        assert_eq!(d("31/02/x"), None);
        assert_eq!(
            PartialDate::read("Mar 12, 1990").unwrap().display(),
            "Mar 12, 1990"
        );
        let mut c = Contact::new(SpaceId::new());
        c.set_full_name("Jean-Pierre de La Tour");
        assert_eq!(
            (c.given.as_str(), c.family.as_str()),
            ("Jean-Pierre de La", "Tour")
        );
    }

    #[test]
    fn names_and_dates() {
        let mut c = Contact::person(SpaceId::new(), "Camille", "Dubois");
        assert_eq!(c.display_name(), "Camille Dubois");
        assert_eq!(c.initials(), "CD");
        c.kind = ContactKind::Organization;
        c.company = "Example Print".into();
        assert_eq!(c.display_name(), "Example Print");
        let b = PartialDate::parse("--0312").unwrap();
        assert_eq!((b.year, b.month, b.day), (None, 3, 12));
        assert_eq!(
            PartialDate::parse("1990-03-12").unwrap().to_vcard(),
            "19900312"
        );
        assert_eq!(PartialDate::parse("1990-13-12"), None);
        assert_eq!(b.days_until(3, 1), 11);
        assert_eq!(b.days_until(3, 13), 364);
    }
}

/// The colours of the labels of an organization's contacts (10/12/2026), one record (`clabel`)
/// per organization: every member sees a label in the same colour. A colour cleared stays as
/// an empty name, dated, so a merge does not bring the old one back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedLabels {
    /// The organization's space the record is kept in.
    pub space: SpaceId,
    pub colors: BTreeMap<String, String>,
    /// When each label's colour was set (Unix seconds).
    pub stamps: BTreeMap<String, Timestamp>,
    pub updated: Timestamp,
}

impl SharedLabels {
    pub fn record_id(space: SpaceId) -> String {
        format!("labels-{space}")
    }

    /// The colour of `label` (`None`: none chosen here).
    pub fn color(&self, label: &str) -> Option<&str> {
        self.colors
            .get(label)
            .map(String::as_str)
            .filter(|c| !c.is_empty())
    }

    pub fn set(&mut self, label: &str, colour: &str, at: Timestamp) {
        self.colors.insert(label.to_owned(), colour.to_owned());
        self.stamps.insert(label.to_owned(), at);
        self.updated = self.updated.max(at);
    }

    /// `old` renamed `new`: its colour follows, `old` left cleared.
    pub fn rename(&mut self, old: &str, new: &str, at: Timestamp) {
        if let Some(c) = self.color(old).map(str::to_owned) {
            self.set(new, &c, at);
            self.set(old, "", at);
        }
    }

    /// Mockup 88a: the protection of what is made in the organization, kept in this record
    /// under a key no label can have (merged like a colour, by its date).
    pub const ENCRYPT_NEW: &'static str = "\u{1}stack:encrypt_new";

    /// Whether what is made in the organization starts Encrypted (Readable by default).
    pub fn encrypt_new(&self) -> bool {
        self.color(Self::ENCRYPT_NEW).is_some()
    }

    pub fn set_encrypt_new(&mut self, on: bool, at: Timestamp) {
        self.set(Self::ENCRYPT_NEW, if on { "1" } else { "" }, at);
    }

    /// D-310: an organization's own columns (their name, kind and options), kept in the record
    /// of each space whose items use them, under a key no label can have.
    const COLUMN: &'static str = "\u{1}vault:col:";

    fn column_key(id: &crate::ColumnId) -> String {
        format!("{}{}", Self::COLUMN, id.0)
    }

    /// What of a column is the organization's: where it stands and whether it shows is each
    /// person's.
    fn column_text(c: &crate::column::ColumnDef) -> String {
        let mut c = c.clone();
        (c.visible, c.width, c.order) = (false, None, 0);
        serde_json::to_string(&c).unwrap_or_default()
    }

    /// The columns kept here, each with the date of its last change.
    pub fn columns(&self) -> Vec<(crate::column::ColumnDef, Timestamp)> {
        self.colors
            .iter()
            .filter(|(k, v)| k.starts_with(Self::COLUMN) && !v.is_empty())
            .filter_map(|(k, v)| {
                let c: crate::column::ColumnDef = serde_json::from_str(v).ok()?;
                (Self::column_key(&c.id) == *k)
                    .then(|| (c, self.stamps.get(k).copied().unwrap_or(0)))
            })
            .collect()
    }

    /// Whether `id` was ever kept here (its column deleted since included).
    pub fn knew_column(&self, id: &crate::ColumnId) -> bool {
        self.stamps.contains_key(&Self::column_key(id))
    }

    pub fn has_column(&self, id: &crate::ColumnId) -> bool {
        self.color(&Self::column_key(id)).is_some()
    }

    /// Keeps `c` as it is now; false when it already is.
    pub fn set_column(&mut self, c: &crate::column::ColumnDef, at: Timestamp) -> bool {
        let (k, v) = (Self::column_key(&c.id), Self::column_text(c));
        if self.color(&k) == Some(v.as_str()) {
            return false;
        }
        self.set(&k, &v, at);
        true
    }

    pub fn drop_column(&mut self, id: &crate::ColumnId, at: Timestamp) {
        self.set(&Self::column_key(id), "", at);
    }

    /// The labels that have a colour (the organization's own choices left out).
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.colors
            .keys()
            .map(String::as_str)
            .filter(|l| !l.starts_with('\u{1}'))
    }

    /// Both versions label by label, the later choice of each kept. Two choices of the same
    /// second keep the greater colour (21/12/2026): every computer ends with the same record,
    /// whatever the order the copies came in (each kept its own and sent it again, endlessly).
    pub fn merged(&self, other: &SharedLabels) -> SharedLabels {
        let mut out = self.clone();
        for (l, c) in &other.colors {
            let theirs = other.stamps.get(l).copied().unwrap_or(0);
            let mine = out.stamps.get(l).copied().unwrap_or(-1);
            let tie_won = theirs == mine && out.colors.get(l).is_some_and(|m| c > m);
            if theirs > mine || tie_won {
                out.colors.insert(l.clone(), c.clone());
                out.stamps.insert(l.clone(), theirs);
            }
        }
        out.updated = self.updated.max(other.updated);
        out
    }

    /// The same colours, chosen at the same dates (`updated` left out): nothing to send.
    pub fn same_choices(&self, other: &SharedLabels) -> bool {
        self.colors == other.colors && self.stamps == other.stamps
    }

    /// `other` (a copy a sync set aside) merged into this one: the record to write and send,
    /// or `None` when the merge changes nothing kept here.
    pub fn to_write(&self, other: &SharedLabels) -> Option<SharedLabels> {
        let m = self.merged(other);
        (!m.same_choices(self)).then_some(m)
    }
}

#[cfg(test)]
mod shared_labels_tests {
    use super::*;

    #[test]
    fn later_choice_of_each_label_kept() {
        let mut a = SharedLabels::default();
        let mut b = SharedLabels::default();
        a.set("Client", "blue", 10);
        b.set("Client", "green", 20);
        b.set("VIP", "orange", 5);
        a.set("VIP", "", 8);
        let m = a.merged(&b);
        assert_eq!(m.color("Client"), Some("green"));
        assert_eq!(m.color("VIP"), None, "cleared later than set elsewhere");
        let mut r = m.clone();
        r.rename("Client", "Customer", 30);
        assert_eq!(r.color("Customer"), Some("green"));
        assert_eq!(r.color("Client"), None);
    }

    /// 21/12/2026: four computers sent the label colours back and forth every second. Merging
    /// in any order gives one record, and merging it again changes nothing.
    #[test]
    fn merges_meet_whatever_the_order() {
        let mut a = SharedLabels::default();
        let mut b = SharedLabels::default();
        a.set("Client", "blue", 10);
        b.set("Client", "green", 10);
        a.set("VIP", "orange", 4);
        b.set("Tech", "grey", 7);
        let ab = a.merged(&b);
        let ba = b.merged(&a);
        assert!(ab.same_choices(&ba), "same record on both computers");
        assert!(ab.merged(&a).same_choices(&ab));
        assert!(ab.merged(&b).same_choices(&ab));
        assert!(ab.merged(&ab).same_choices(&ab));
        assert!(ab.to_write(&a).is_none() && ab.to_write(&b).is_none());
        assert!(a.to_write(&b).is_some());
    }
}
