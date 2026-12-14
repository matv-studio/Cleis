//! Contacts from a CSV file (D-161, 30/11/2026): Outlook (classic, new, Outlook.com; headers in
//! English or French), Google Contacts (current and older format), Thunderbird, LinkedIn
//! (Connections.csv), Yahoo, a spreadsheet. Columns are recognised by their header; a column
//! Cleis has no field for becomes a custom field (a contacts column) instead of being lost.
//!
//! Two steps, as the Vault's import: `preview` reads the file and proposes a target for each
//! column (the user may change it), `build` makes the contacts.

use crate::column::{ColumnDef, ColumnKind, ColumnScope, Table, Value};
use crate::contact::{Address, Contact, ContactKind, Labeled, PartialDate};
use crate::ids::SpaceId;
use crate::text::fold;

#[derive(Debug, Default)]
pub struct ContactImport {
    pub contacts: Vec<Contact>,
    /// (row number in the file, message)
    pub warnings: Vec<(usize, String)>,
    /// Custom fields made for columns Cleis has no field for.
    pub new_fields: Vec<String>,
}

/// The application that wrote the file, read from its headers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Outlook,
    /// Outlook in French: its headers and dates (day first).
    OutlookFr,
    Google,
    Thunderbird,
    LinkedIn,
    Other,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Outlook => "Outlook",
            Source::OutlookFr => "Outlook (French)",
            Source::Google => "Google Contacts",
            Source::Thunderbird => "Thunderbird",
            Source::LinkedIn => "LinkedIn",
            Source::Other => "Spreadsheet",
        }
    }
}

/// A part of a postal address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A street line (1 to 3: Outlook writes "Business Street 2").
    Street(u8),
    Extended,
    PoBox,
    City,
    Region,
    Postal,
    Country,
    /// The whole address on one or several lines (Google "Address 1 - Formatted").
    Formatted,
}

/// Where a column of the file goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Skip,
    FullName,
    Prefix,
    Given,
    Middle,
    Family,
    Suffix,
    Nickname,
    Company,
    Department,
    JobTitle,
    /// `label`: Work, Personal, Other; `group`: the Google slot ("e-mail 1") whose label column
    /// may name it instead.
    Email {
        label: String,
        group: Option<String>,
    },
    Phone {
        label: String,
        group: Option<String>,
    },
    Website {
        label: String,
        group: Option<String>,
    },
    /// `slot`: one address per slot (Work, Home, Other, or a Google "address 1").
    Address {
        slot: String,
        part: Part,
    },
    Birthday,
    Anniversary,
    /// Thunderbird keeps the birthday in three columns.
    BirthYear,
    BirthMonth,
    BirthDay,
    Notes,
    Labels,
    /// D-252: what the person does (a "Trade" / "Métier" column).
    Trades,
    /// The label of the values of a Google slot ("E-mail 1 - Label" for "E-mail 1 - Value").
    LabelOf(String),
    /// A custom field of this name: made, or the contacts column of the same name. Only when
    /// chosen in the review (10/12/2026: never made on its own any more).
    Field(String),
    /// A line "name: value" in the contact's notes: what a column Cleis has no field for
    /// becomes by default (10/12/2026).
    NoteLine(String),
    /// Google "Custom Field 1 - Value": a line in the notes named, row by row, by the label
    /// column of the same slot.
    NoteByLabel(String),
    /// Google "Custom Field 1 - Value" or "Event 1 - Value": the field is named, row by row,
    /// by the label column of the same slot.
    FieldByLabel(String),
}

impl Target {
    /// The label of the target, in English (the app translates it).
    pub fn describe(&self) -> String {
        let part = |p: &Part| match p {
            Part::Street(1) => "Street".to_owned(),
            Part::Street(n) => format!("Street line {n}"),
            Part::Extended => "Address, extra line".into(),
            Part::PoBox => "PO box".into(),
            Part::City => "City".into(),
            Part::Region => "Region".into(),
            Part::Postal => "Postal code".into(),
            Part::Country => "Country".into(),
            Part::Formatted => "Full address".into(),
        };
        match self {
            Target::Skip => "Not imported".into(),
            Target::FullName => "Full name".into(),
            Target::Prefix => "Title (Mr, Ms…)".into(),
            Target::Given => "First name".into(),
            Target::Middle => "Middle name".into(),
            Target::Family => "Last name".into(),
            Target::Suffix => "Suffix".into(),
            Target::Nickname => "Nickname".into(),
            Target::Company => "Company".into(),
            Target::Department => "Department".into(),
            Target::JobTitle => "Job title".into(),
            Target::Email { label, .. } => format!("Email · {label}"),
            Target::Phone { label, .. } => format!("Phone · {label}"),
            Target::Website { label, .. } => format!("Website · {label}"),
            Target::Address { slot, part: p } => format!("{} · {slot}", part(p)),
            Target::Birthday => "Birthday".into(),
            Target::Anniversary => "Anniversary".into(),
            Target::BirthYear => "Birthday · year".into(),
            Target::BirthMonth => "Birthday · month".into(),
            Target::BirthDay => "Birthday · day".into(),
            Target::Notes => "Notes".into(),
            Target::Labels => "Labels".into(),
            Target::Trades => "Trades".into(),
            Target::LabelOf(_) => "Label of the values beside".into(),
            Target::Field(name) => format!("Custom field · {name}"),
            Target::NoteLine(name) => format!("Notes · {name}"),
            Target::NoteByLabel(_) => "Notes, named by the label beside".into(),
            Target::FieldByLabel(_) => "Custom fields named by the label beside".into(),
        }
    }
}

/// The targets a column may be given by hand, in the order of the menu.
pub fn targets() -> Vec<Target> {
    let mut v = vec![
        Target::FullName,
        Target::Prefix,
        Target::Given,
        Target::Middle,
        Target::Family,
        Target::Suffix,
        Target::Nickname,
        Target::Company,
        Target::Department,
        Target::JobTitle,
    ];
    for l in ["Work", "Personal", "Other"] {
        v.push(Target::Email {
            label: l.into(),
            group: None,
        });
    }
    for l in ["Mobile", "Work", "Home", "Fax", "Other"] {
        v.push(Target::Phone {
            label: l.into(),
            group: None,
        });
    }
    for slot in ["Work", "Home", "Other"] {
        for part in [
            Part::Street(1),
            Part::Street(2),
            Part::City,
            Part::Region,
            Part::Postal,
            Part::Country,
        ] {
            v.push(Target::Address {
                slot: slot.into(),
                part,
            });
        }
    }
    for l in ["Work", "Personal"] {
        v.push(Target::Website {
            label: l.into(),
            group: None,
        });
    }
    v.extend([
        Target::Birthday,
        Target::Anniversary,
        Target::Notes,
        Target::Labels,
        Target::Trades,
    ]);
    v
}

/// A column of the file and where it goes.
#[derive(Clone, Debug)]
pub struct Mapping {
    pub header: String,
    pub target: Target,
    /// The first value found below the header.
    pub sample: String,
    /// Rows with a value in this column.
    pub filled: usize,
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub source: Source,
    pub headers: Vec<String>,
    /// The rows below the header, as read.
    pub rows: Vec<Vec<String>>,
    /// Row number of the header in the file (LinkedIn writes notes above it).
    pub header_line: usize,
    pub mappings: Vec<Mapping>,
    /// Dates read day first (12/05/1980 is 12 May), else month first.
    pub day_first: bool,
}

impl Preview {
    /// Columns whose values are kept (not skipped, with at least one value).
    pub fn kept(&self) -> usize {
        self.mappings
            .iter()
            .filter(|m| m.target != Target::Skip && m.filled > 0)
            .count()
    }
}

/// Work / Home / Mobile… from the words of a header.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Work,
    Home,
    Mobile,
    Fax,
    Other,
    None,
}

fn kind_in(h: &str) -> Kind {
    let has = |w: &str| h.contains(w);
    if has("fax") || has("telecopie") {
        Kind::Fax
    } else if has("mobile") || has("portable") || has("cell") || has("gsm") {
        Kind::Mobile
    } else if has("pager") || has("radiomessagerie") || has("bipeur") {
        Kind::Other
    } else if has("home") || has("domicile") || has("personal") || has("personnel") || has("perso")
    {
        Kind::Home
    } else if has("business")
        || has("work")
        || has("bureau")
        || has("profession")
        || has("company main")
        || has("travail")
    {
        Kind::Work
    } else if has("other") || has("autre") || has("secondary") || has("car phone") {
        Kind::Other
    } else {
        Kind::None
    }
}

fn email_label(k: Kind) -> &'static str {
    match k {
        Kind::Home => "Personal",
        Kind::Other | Kind::Fax | Kind::Mobile => "Other",
        _ => "Work",
    }
}

fn phone_label(k: Kind) -> &'static str {
    match k {
        Kind::Home => "Home",
        Kind::Mobile => "Mobile",
        Kind::Fax => "Fax",
        Kind::Other => "Other",
        // A phone without a kind: most often the person's own (a spreadsheet, LinkedIn tools).
        Kind::Work | Kind::None => "Work",
    }
}

fn slot_label(k: Kind) -> &'static str {
    match k {
        Kind::Home => "Home",
        Kind::Other | Kind::Fax | Kind::Mobile => "Other",
        _ => "Work",
    }
}

/// The Google slot of a header ("e-mail 1 - value" → "e-mail 1"), and the part after it.
fn google_slot(h: &str) -> Option<(String, String)> {
    let (left, right) = h.split_once(" - ")?;
    let slot = left.trim();
    slot.chars()
        .last()
        .filter(char::is_ascii_digit)
        .map(|_| (slot.to_owned(), right.trim().to_owned()))
}

/// The line number at the end of a header ("business street 2", "rue (bureau) 3").
fn line_no(h: &str) -> u8 {
    match h.trim_end().chars().last() {
        Some(c @ '2'..='3') if h.trim_end().len() > 1 => c as u8 - b'0',
        _ => 1,
    }
}

/// Columns every Outlook export fills with nothing useful (a default, a copy of other fields).
const NOISE: &[&str] = &[
    "priority",
    "priorite",
    "sensitivity",
    "critere de diffusion",
    "private",
    "prive",
    "initials",
    "initiales",
    "e-mail type",
    "e-mail 2 type",
    "e-mail 3 type",
    "type de messagerie",
    "type de messagerie 2",
    "type de messagerie 3",
    // The new Outlook in French (09/12/2026): "courrier" for e-mail.
    "type de courrier",
    "type de courrier 2",
    "type de courrier 3",
    "e-mail display name",
    "e-mail 2 display name",
    "e-mail 3 display name",
    "nom complet de l adresse de messagerie",
    "nom complet de l adresse de messagerie 2",
    "nom complet de l adresse de messagerie 3",
    "nom a afficher de l adresse de messagerie",
    "mileage",
    "kilometrage",
    "billing information",
    "informations de facturation",
    "directory server",
    "serveur d annuaire",
    "internet free busy",
    "disponibilite internet",
    "file as",
    "classer sous",
    "photo",
    "yomi name",
    "given name yomi",
    "additional name yomi",
    "family name yomi",
    "phonetic first name",
    "phonetic middle name",
    "phonetic last name",
    "short name",
    "maiden name",
    "subject",
];

/// The target a header proposes; `None`: a column Cleis has no field for.
fn known(header: &str) -> Option<Target> {
    let h = fold(header);
    let h = h.trim_start_matches('#').trim();
    if h.is_empty() || NOISE.contains(&h) {
        return Some(Target::Skip);
    }
    // Google's numbered slots: "E-mail 1 - Value", "Phone 2 - Label", "Address 1 - City"…
    if let Some((slot, what)) = google_slot(h) {
        let g = Some(slot.clone());
        let base = slot.trim_end_matches(|c: char| c.is_ascii_digit()).trim();
        if what == "label" || what == "type" {
            return Some(match base {
                "e-mail" | "email" | "phone" | "address" | "website" | "custom field" | "event"
                | "relation" => Target::LabelOf(slot),
                _ => Target::Skip,
            });
        }
        match base {
            "e-mail" | "email" if what == "value" => {
                return Some(Target::Email {
                    label: "Work".into(),
                    group: g,
                });
            }
            "phone" if what == "value" => {
                return Some(Target::Phone {
                    label: "Mobile".into(),
                    group: g,
                });
            }
            "website" if what == "value" => {
                return Some(Target::Website {
                    label: "Work".into(),
                    group: g,
                });
            }
            "custom field" | "event" if what == "value" => {
                return Some(Target::NoteByLabel(slot));
            }
            "relation" if what == "value" => return Some(Target::NoteByLabel(slot)),
            "address" => {
                let part = match what.as_str() {
                    "street" => Part::Street(1),
                    "extended address" => Part::Extended,
                    "po box" => Part::PoBox,
                    "city" => Part::City,
                    "region" => Part::Region,
                    "postal code" => Part::Postal,
                    "country" => Part::Country,
                    "formatted" => Part::Formatted,
                    _ => return Some(Target::Skip),
                };
                return Some(Target::Address { slot, part });
            }
            // The older Google format: "Organization 1 - Name".
            "organization" => {
                return Some(match what.as_str() {
                    "name" => Target::Company,
                    "title" => Target::JobTitle,
                    "department" => Target::Department,
                    _ => Target::Skip,
                });
            }
            "im" if what == "value" => return Some(Target::NoteLine("IM".into())),
            _ => return None,
        }
    }
    let exact = match h {
        "name" | "full name" | "display name" | "nom complet" | "nom et prenom"
        | "nom d affichage" | "nom affiche" | "contact name" | "contact" => Target::FullName,
        "name prefix" | "prefix" | "civilite" | "titre de civilite" => Target::Prefix,
        "first name" | "firstname" | "given name" | "first" | "prenom" => Target::Given,
        "middle name" | "additional name" | "deuxieme prenom" | "autre prenom" => Target::Middle,
        "last name" | "lastname" | "family name" | "surname" | "last" | "nom"
        | "nom de famille" => Target::Family,
        "suffix" | "name suffix" | "suffixe" => Target::Suffix,
        "nickname" | "surnom" | "pseudo" | "screen name" => Target::Nickname,
        "company" | "company name" | "organization" | "organization name" | "organisation"
        | "societe" | "entreprise" => Target::Company,
        "department" | "organization department" | "service" | "departement" => Target::Department,
        "job title" | "organization title" | "position" | "fonction" | "poste" | "role"
        | "profession" => Target::JobTitle,
        // "Title": a job title, unless the file has one elsewhere (Outlook: Title = Mr, Ms);
        // decided with the values (`honorifics`).
        "title" | "titre" => Target::JobTitle,
        "birthday" | "anniversaire" | "date de naissance" | "birth date" | "date of birth" => {
            Target::Birthday
        }
        "anniversary" | "date anniversaire" | "anniversaire de mariage" => Target::Anniversary,
        "birth year" => Target::BirthYear,
        "birth month" => Target::BirthMonth,
        "birth day" => Target::BirthDay,
        "notes" | "note" | "remarques" | "commentaires" | "comments" | "comment" | "memo" => {
            Target::Notes
        }
        "categories" | "categorie" | "category" | "labels" | "label" | "group membership"
        | "groups" | "groupes" | "groupe" | "etiquettes" | "tags" => Target::Labels,
        "trade" | "trades" | "metier" | "metiers" | "corps de metier" | "skills" | "skill"
        | "competences" => Target::Trades,
        "url" | "linkedin" | "profile url" | "linkedin url" => Target::Website {
            label: "Work".into(),
            group: None,
        },
        _ => {
            return heuristic(h);
        }
    };
    Some(exact)
}

/// Headers read by their words: emails, phones, addresses, web pages.
fn heuristic(h: &str) -> Option<Target> {
    let has = |w: &str| h.contains(w);
    let k = kind_in(h);
    if has("e-mail")
        || has("email")
        || has("courriel")
        || has("messagerie")
        || has("adresse de courrier")
        || h == "mail"
    {
        // "E-mail 2 Address", "Adresse de messagerie 3", "Secondary Email".
        let label = if k != Kind::None {
            email_label(k)
        } else if h.contains('2') || h.contains('3') {
            "Other"
        } else {
            "Work"
        };
        return Some(Target::Email {
            label: label.into(),
            group: None,
        });
    }
    if has("phone")
        || has("telephone")
        || h.starts_with("tel")
        || has("mobile")
        || has("portable")
        || has("fax")
        || has("telecopie")
        || has("pager")
        || has("radiomessagerie")
        || has("callback")
        || has("isdn")
        || has("telex")
        || has("tty/tdd")
    {
        return Some(Target::Phone {
            label: phone_label(k).into(),
            group: None,
        });
    }
    if has("web") || has("site") || has("homepage") || has("page perso") {
        return Some(Target::Website {
            label: if k == Kind::Home { "Personal" } else { "Work" }.into(),
            group: None,
        });
    }
    let part = if has("street") || has("rue") || has("address") || has("adresse") {
        Some(if has("po box") {
            Part::PoBox
        } else {
            Part::Street(line_no(h))
        })
    } else if has("po box") || has("b.p.") || has("boite postale") {
        Some(Part::PoBox)
    } else if has("city") || has("ville") || has("town") || has("localite") {
        Some(Part::City)
    } else if has("postal") || has("zip") || has("code postal") || h == "cp" || h == "npa" {
        Some(Part::Postal)
    } else if has("country") || has("pays") {
        Some(Part::Country)
    } else if has("state") || has("region") || has("province") || has("dep/") || has("departement")
    {
        Some(Part::Region)
    } else {
        None
    };
    // "Address PO Box" and the like name the slot before the part.
    part.map(|part| Target::Address {
        slot: slot_label(k).into(),
        part,
    })
}

/// The e-mail address in a value: itself, or between brackets after a name.
fn email_in(v: &str) -> Option<String> {
    let v = v.trim();
    if !v.contains('@') {
        return None;
    }
    if let (Some(a), Some(b)) = (v.rfind('('), v.rfind(')'))
        && a < b
        && v[a + 1..b].contains('@')
    {
        return Some(v[a + 1..b].trim().to_owned());
    }
    v.split_whitespace().find(|w| w.contains('@')).map(|w| {
        w.trim_matches(|c| matches!(c, '<' | '>' | ',' | ';'))
            .to_owned()
    })
}

/// Short honorifics: a "Title" column made of them is the name prefix (Outlook).
fn honorifics(values: &[&str]) -> bool {
    const H: &[&str] = &[
        "mr", "mrs", "ms", "miss", "dr", "prof", "m", "mme", "mlle", "me", "pr", "sir", "madame",
        "monsieur", "mx",
    ];
    let mut any = false;
    for v in values.iter().filter(|v| !v.trim().is_empty()) {
        let f = fold(v.trim().trim_end_matches('.'));
        if !H.contains(&f.as_str()) {
            return false;
        }
        any = true;
    }
    any
}

/// Values Outlook writes in empty date columns and default fields.
fn empty_value(v: &str) -> bool {
    let v = v.trim();
    v.is_empty()
        || matches!(
            v,
            "0/0/00"
                | "00/00/00"
                | "0/0/0000"
                | "00/00/0000"
                | "0.0.00"
                | "1/1/1601"
                | "01/01/1601"
        )
}

/// Reads the file: finds its header (LinkedIn writes notes above it), recognises the
/// application that wrote it, proposes a target for each column.
pub fn preview(data: &str) -> Result<Preview, csv::Error> {
    let data = data.trim_start_matches('\u{feff}');
    // The header is the first of the first lines with two known columns; the delimiter is the
    // one of that line.
    let lines: Vec<&str> = data.lines().take(20).collect();
    let mut start = 0;
    for (i, l) in lines.iter().enumerate() {
        let d = crate::import_csv::sniff_delimiter(l);
        let n = l
            .split(d as char)
            .map(|h| h.trim().trim_matches('"'))
            .filter(|h| matches!(known(h), Some(t) if t != Target::Skip))
            .count();
        if n >= 2 {
            start = i;
            break;
        }
    }
    let skipped: usize = data.split_inclusive('\n').take(start).map(str::len).sum();
    let body = data.get(skipped.min(data.len())..).unwrap_or(data);
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(crate::import_csv::sniff_delimiter(body))
        .flexible(true)
        .from_reader(body.as_bytes());
    let headers: Vec<String> = rdr.headers()?.iter().map(|h| h.trim().to_owned()).collect();
    let mut rows = vec![];
    for rec in rdr.records() {
        let Ok(rec) = rec else { continue };
        let row: Vec<String> = rec.iter().map(|v| v.trim().to_owned()).collect();
        if row.iter().any(|v| !empty_value(v)) {
            rows.push(row);
        }
    }
    let folded: Vec<String> = headers.iter().map(|h| fold(h)).collect();
    let has = |h: &str| folded.iter().any(|x| x == h);
    let source = if has("connected on") {
        Source::LinkedIn
    } else if has("primary email") || has("birth year") || has("work zipcode") {
        Source::Thunderbird
    } else if folded.iter().any(|h| google_slot(h).is_some()) {
        Source::Google
    } else if has("adresse de messagerie") || has("rue (bureau)") || has("telephone mobile") {
        Source::OutlookFr
    } else if has("e-mail address") || has("business street") || has("mobile phone") {
        Source::Outlook
    } else {
        Source::Other
    };
    let column = |i: usize| -> Vec<&str> {
        rows.iter()
            .filter_map(|r| r.get(i).map(String::as_str))
            .filter(|v| !empty_value(v))
            .collect()
    };
    let mut mappings: Vec<Mapping> = headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let vals = column(i);
            let mut target = known(h).unwrap_or_else(|| Target::NoteLine(h.trim().to_owned()));
            // Outlook's "Title" (Mr, Ms) beside its "Job Title"; the new Outlook in French names
            // both "Titre", the first being the Mr, Ms one (09/12/2026).
            let titles = folded
                .iter()
                .filter(|x| matches!(x.as_str(), "title" | "titre"))
                .count();
            let first_title = folded
                .iter()
                .position(|x| matches!(x.as_str(), "title" | "titre"))
                == Some(i);
            if target == Target::JobTitle
                && matches!(fold(h).as_str(), "title" | "titre")
                && (has("job title")
                    || has("fonction")
                    || honorifics(&vals)
                    || (titles > 1 && first_title))
            {
                target = Target::Prefix;
            }
            if let Target::Website { label, .. } = &mut target
                && source == Source::LinkedIn
                && fold(h) == "url"
            {
                *label = "LinkedIn".into();
            }
            // Outlook fills these whatever the contact: kept only when they say something.
            if matches!(fold(h).as_str(), "gender" | "sexe")
                && vals
                    .iter()
                    .all(|v| matches!(fold(v).as_str(), "unspecified" | "non specifie"))
            {
                target = Target::Skip;
            }
            Mapping {
                header: h.clone(),
                sample: vals.first().map(|v| (*v).to_owned()).unwrap_or_default(),
                filled: vals.len(),
                target,
            }
        })
        .collect();
    // One column per target: a second "Full name" is kept as a custom field.
    let mut seen: Vec<Target> = vec![];
    for m in &mut mappings {
        let single = matches!(
            m.target,
            Target::FullName
                | Target::Prefix
                | Target::Given
                | Target::Middle
                | Target::Family
                | Target::Suffix
                | Target::Nickname
                | Target::Company
                | Target::Department
                | Target::JobTitle
                | Target::Birthday
                | Target::Anniversary
                | Target::Address { .. }
        );
        if single && seen.contains(&m.target) && m.filled > 0 {
            m.target = Target::NoteLine(m.header.trim().to_owned());
        } else if single {
            seen.push(m.target.clone());
        }
    }
    // Dates: day first unless a value says otherwise (13/05 can only be the 13th) or the file
    // comes from an English Outlook (month first, US).
    let mut day_first = source != Source::Outlook;
    let mut votes = (0, 0);
    for (i, m) in mappings.iter().enumerate() {
        if !matches!(
            m.target,
            Target::Birthday | Target::Anniversary | Target::Field(_)
        ) {
            continue;
        }
        for v in column(i) {
            let n: Vec<&str> = v.split(['/', '.', '-']).collect();
            if n.len() == 3 && n[0].len() <= 2 && n[1].len() <= 2 {
                let (a, b) = (
                    n[0].parse::<u32>().unwrap_or(0),
                    n[1].parse::<u32>().unwrap_or(0),
                );
                if a > 12 && b <= 12 {
                    votes.0 += 1;
                } else if b > 12 && a <= 12 {
                    votes.1 += 1;
                }
            }
        }
    }
    if votes.0 != votes.1 {
        day_first = votes.0 > votes.1;
    }
    Ok(Preview {
        source,
        headers,
        rows,
        header_line: start + 1,
        mappings,
        day_first,
    })
}

/// A date of the file: ISO, `--MM-DD`, `12/05/1980` (day or month first), `12 May 1980`.
pub fn read_date(v: &str, day_first: bool) -> Option<PartialDate> {
    let v = v.trim();
    if empty_value(v) {
        return None;
    }
    // ISO first (Google), and Outlook's "1980-05-12 00:00:00".
    if let Some(d) = PartialDate::parse(v.split([' ', 'T']).next().unwrap_or(v)) {
        return Some(d);
    }
    let nums: Vec<&str> = v.split(['/', '.', '-']).map(str::trim).collect();
    if !day_first
        && nums.len() >= 2
        && nums
            .iter()
            .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        && nums[0].len() <= 2
    {
        let mut swapped = vec![nums[1], nums[0]];
        swapped.extend(nums.iter().skip(2));
        return PartialDate::read(&swapped.join("/"));
    }
    // Two-digit years (Outlook's short dates): 19xx or 20xx, whichever is past.
    if nums.len() == 3 && nums[2].len() == 2 && nums[2].chars().all(|c| c.is_ascii_digit()) {
        let y: i32 = nums[2].parse().ok()?;
        let this = (crate::now() / 31_556_952 + 1970) as i32 % 100;
        let full = if y <= this { 2000 + y } else { 1900 + y };
        return PartialDate::read(&format!("{}/{}/{full}", nums[0], nums[1]));
    }
    PartialDate::read(v)
}

/// The kind a custom field gets from its values.
pub(crate) fn kind_of(values: &[&str], day_first: bool) -> ColumnKind {
    let vals: Vec<&str> = values.iter().copied().filter(|v| !v.is_empty()).collect();
    if vals.is_empty() {
        return ColumnKind::Text;
    }
    let all = |f: &dyn Fn(&str) -> bool| vals.iter().all(|v| f(v));
    if all(&|v| v.contains('@') && !v.contains(' ') && v.contains('.')) {
        ColumnKind::Email
    } else if all(&|v| {
        v.starts_with("http://") || v.starts_with("https://") || v.starts_with("www.")
    }) {
        ColumnKind::Url
    } else if all(&|v| {
        v.chars()
            .any(|c| c.is_ascii_alphabetic() || c == '/' || c == '-' || c == '.')
            && read_date(v, day_first).is_some_and(|d| d.year.is_some())
    }) {
        ColumnKind::Date
    } else if all(&|v| v.parse::<f64>().is_ok() && v.len() < 12) {
        ColumnKind::Number { decimals: 0 }
    } else if all(&|v| {
        let digits = v.chars().filter(char::is_ascii_digit).count();
        digits >= 6
            && v.chars()
                .all(|c| c.is_ascii_digit() || " +-().".contains(c))
            && v.starts_with(['+', '0', '('])
    }) {
        ColumnKind::Phone
    } else {
        ColumnKind::Text
    }
}

pub(crate) fn value_of(kind: &ColumnKind, v: &str, day_first: bool) -> Value {
    match kind {
        ColumnKind::Date => match read_date(v, day_first) {
            Some(d) => Value::Date(format!(
                "{:04}-{:02}-{:02}",
                d.year.unwrap_or(0),
                d.month,
                d.day
            )),
            None => Value::Text(v.to_owned()),
        },
        ColumnKind::Number { .. } => v
            .parse::<f64>()
            .map(Value::Number)
            .unwrap_or_else(|_| Value::Text(v.to_owned())),
        _ => Value::Text(v.to_owned()),
    }
}

/// The column named `name` (folded), made if missing; `None` for a name taken by another table
/// or empty.
pub(crate) fn field_column(
    cols: &mut Vec<ColumnDef>,
    made: &mut Vec<String>,
    name: &str,
    kind: ColumnKind,
) -> Option<crate::ids::ColumnId> {
    let f = fold(name.trim());
    if f.is_empty() {
        return None;
    }
    if let Some(c) = cols
        .iter()
        .find(|c| c.table == Table::Contacts && fold(&c.name) == f)
    {
        return Some(c.id.clone());
    }
    let id = crate::column::add_custom(cols, Table::Contacts, name, kind, ColumnScope::AllSpaces)
        .ok()?;
    // Shown on the contact's card; in the list once chosen in Columns.
    if let Some(c) = cols.iter_mut().find(|c| c.id == id) {
        c.visible = false;
    }
    made.push(name.trim().to_owned());
    Some(id)
}

/// Google's labels are "* Work", "Home", "Mobile" (the star: the primary one).
fn google_label(v: &str, phone: bool) -> String {
    let l = v.trim().trim_start_matches('*').trim();
    let f = fold(l);
    match f.as_str() {
        "" => String::new(),
        "work" | "travail" | "bureau" => "Work".into(),
        "home" | "domicile" | "maison" => if phone { "Home" } else { "Personal" }.into(),
        "mobile" | "cell" | "portable" => "Mobile".into(),
        "other" | "autre" => "Other".into(),
        "work fax" | "home fax" | "fax" => "Fax".into(),
        _ => l.to_owned(),
    }
}

/// Makes the contacts of a preview with its (possibly changed) mappings; custom fields are
/// made in `cols` (the contacts columns) or reused by name.
pub fn build(p: &Preview, space: SpaceId, cols: &mut Vec<ColumnDef>) -> ContactImport {
    let mut out = ContactImport::default();
    // The kind of each custom field, from all its values.
    let mut field_ids: Vec<Option<(crate::ids::ColumnId, ColumnKind)>> =
        vec![None; p.mappings.len()];
    for (i, m) in p.mappings.iter().enumerate() {
        // A column named as an existing field fills it (nothing made); otherwise it goes to
        // the notes (10/12/2026).
        if let Target::NoteLine(name) = &m.target {
            let f = fold(name.trim());
            if let Some(c) = cols
                .iter()
                .find(|c| c.table == Table::Contacts && !f.is_empty() && fold(&c.name) == f)
            {
                field_ids[i] = Some((c.id.clone(), c.kind.clone()));
            }
            continue;
        }
        if let Target::Field(name) = &m.target {
            if m.filled == 0 {
                continue;
            }
            let vals: Vec<&str> = p
                .rows
                .iter()
                .filter_map(|r| r.get(i).map(String::as_str))
                .filter(|v| !empty_value(v))
                .collect();
            let kind = kind_of(&vals, p.day_first);
            if let Some(id) = field_column(cols, &mut out.new_fields, name, kind.clone()) {
                let kind = cols
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.kind.clone())
                    .unwrap_or(kind);
                field_ids[i] = Some((id, kind));
            }
        }
    }
    // Label columns by slot.
    let label_col = |slot: &str| {
        p.mappings
            .iter()
            .position(|m| matches!(&m.target, Target::LabelOf(s) if s == slot))
    };
    for (ri, row) in p.rows.iter().enumerate() {
        let line = p.header_line + ri + 1;
        let mut c = Contact::new(space);
        let mut full = String::new();
        let mut slots: Vec<(String, Address, Vec<String>, String)> = vec![];
        let mut birth = (None::<i32>, None::<u32>, None::<u32>);
        let cell = |i: usize| row.get(i).map(String::as_str).unwrap_or("").trim();
        let label_for = |group: &Option<String>, phone: bool| -> Option<String> {
            let slot = group.as_deref()?;
            let l = google_label(cell(label_col(slot)?), phone);
            (!l.is_empty()).then_some(l)
        };
        for (i, m) in p.mappings.iter().enumerate() {
            let v = cell(i);
            if empty_value(v) {
                continue;
            }
            let many = || {
                v.split(":::")
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            match &m.target {
                Target::Skip | Target::LabelOf(_) => {}
                Target::FullName => full = v.to_owned(),
                Target::Prefix => c.prefix = v.to_owned(),
                Target::Given => c.given = v.to_owned(),
                Target::Middle => c.additional = v.to_owned(),
                Target::Family => c.family = v.to_owned(),
                Target::Suffix => c.suffix = v.to_owned(),
                Target::Nickname => c.nickname = v.to_owned(),
                Target::Company => c.company = v.to_owned(),
                Target::Department => c.department = v.to_owned(),
                Target::JobTitle => c.job_title = v.to_owned(),
                Target::Email { label, group } => {
                    let l = label_for(group, false).unwrap_or_else(|| label.clone());
                    // An address, or a name with it ("Ann Lee (ann@x.com)"); an Exchange path
                    // (Outlook's "EX" addresses) is no address.
                    for e in many().iter().filter_map(|e| email_in(e)) {
                        if !c.emails.iter().any(|x| x.value.eq_ignore_ascii_case(&e)) {
                            c.emails.push(Labeled::new(&l, e));
                        }
                    }
                }
                Target::Phone { label, group } => {
                    let l = label_for(group, true).unwrap_or_else(|| label.clone());
                    for e in many() {
                        if !c.phones.iter().any(|x| x.value == e) {
                            c.phones.push(Labeled::new(&l, e));
                        }
                    }
                }
                Target::Website { label, group } => {
                    let l = label_for(group, false).unwrap_or_else(|| label.clone());
                    for e in many() {
                        c.urls.push(Labeled::new(&l, e));
                    }
                }
                Target::Address { slot, part } => {
                    let at = match slots.iter().position(|(s, ..)| s == slot) {
                        Some(a) => a,
                        None => {
                            let label = label_for(&Some(slot.clone()), false)
                                .map(|l| if l == "Personal" { "Home".into() } else { l })
                                .unwrap_or_else(|| {
                                    if slot.starts_with("address") {
                                        "Home".into()
                                    } else {
                                        slot.clone()
                                    }
                                });
                            slots.push((slot.clone(), Address::default(), vec![], label));
                            slots.len() - 1
                        }
                    };
                    let (_, a, lines, _) = &mut slots[at];
                    match part {
                        Part::Street(_) => lines.push(v.to_owned()),
                        Part::Extended => a.extended = v.to_owned(),
                        Part::PoBox => a.po_box = v.to_owned(),
                        Part::City => a.city = v.to_owned(),
                        Part::Region => a.region = v.to_owned(),
                        Part::Postal => a.postal_code = v.to_owned(),
                        Part::Country => a.country = v.to_owned(),
                        // Kept only when the parts are missing (see below).
                        Part::Formatted => a.street = format!("\u{0}{v}"),
                    }
                }
                Target::Birthday => match read_date(v, p.day_first) {
                    Some(d) => c.birthday = Some(d),
                    None => out
                        .warnings
                        .push((line, format!("birthday “{v}” not understood"))),
                },
                Target::Anniversary => match read_date(v, p.day_first) {
                    Some(d) => c.anniversary = Some(d),
                    None => out
                        .warnings
                        .push((line, format!("anniversary “{v}” not understood"))),
                },
                Target::BirthYear => birth.0 = v.parse().ok(),
                Target::BirthMonth => birth.1 = v.parse().ok(),
                Target::BirthDay => birth.2 = v.parse().ok(),
                Target::Notes => {
                    if !c.notes.is_empty() {
                        c.notes.push_str("\n\n");
                    }
                    c.notes.push_str(v);
                }
                Target::Labels => {
                    for l in v.split([';', ',']).flat_map(|x| x.split(":::")) {
                        let l = l.trim().trim_start_matches('*').trim();
                        // Google adds its own system groups.
                        let f = fold(l);
                        if !l.is_empty() && f != "mycontacts" && f != "starred" {
                            c.labels.insert(l.to_owned());
                        }
                        if f == "starred" {
                            c.favorite = true;
                        }
                    }
                }
                Target::Trades => {
                    for l in v.split([';', ',']) {
                        let l = l.trim();
                        if !l.is_empty() {
                            c.trades.insert(l.to_owned());
                        }
                    }
                }
                Target::Field(_) => {
                    if let Some((id, kind)) = &field_ids[i] {
                        c.fields.insert(id.clone(), value_of(kind, v, p.day_first));
                    }
                }
                Target::NoteLine(name) => {
                    if let Some((id, kind)) = &field_ids[i] {
                        c.fields.insert(id.clone(), value_of(kind, v, p.day_first));
                        continue;
                    }
                    if !c.notes.is_empty() {
                        c.notes.push('\n');
                    }
                    c.notes.push_str(&format!("{}: {v}", name.trim()));
                }
                Target::NoteByLabel(slot) => {
                    let name = label_col(slot)
                        .map(|li| cell(li).trim_start_matches('*').trim().to_owned())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| m.header.clone());
                    if matches!(fold(&name).as_str(), "anniversary" | "anniversaire")
                        && let Some(d) = read_date(v, p.day_first)
                    {
                        c.anniversary = Some(d);
                        continue;
                    }
                    if !c.notes.is_empty() {
                        c.notes.push('\n');
                    }
                    c.notes.push_str(&format!("{name}: {v}"));
                }
                Target::FieldByLabel(slot) => {
                    let name = label_col(slot)
                        .map(|li| cell(li).trim_start_matches('*').trim().to_owned())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| m.header.clone());
                    if matches!(fold(&name).as_str(), "anniversary" | "anniversaire")
                        && let Some(d) = read_date(v, p.day_first)
                    {
                        c.anniversary = Some(d);
                        continue;
                    }
                    let kind = kind_of(&[v], p.day_first);
                    if let Some(id) = field_column(cols, &mut out.new_fields, &name, kind) {
                        let kind = cols
                            .iter()
                            .find(|c| c.id == id)
                            .map(|c| c.kind.clone())
                            .unwrap_or(ColumnKind::Text);
                        c.fields.insert(id, value_of(&kind, v, p.day_first));
                    }
                }
            }
        }
        if let (y, Some(m), Some(d)) = birth
            && (1..=12).contains(&m)
            && (1..=31).contains(&d)
        {
            c.birthday = Some(PartialDate {
                year: y.filter(|y| *y > 0),
                month: m as u8,
                day: d as u8,
            });
        }
        for (_, mut a, lines, label) in slots {
            let formatted = a.street.strip_prefix('\u{0}').map(str::to_owned);
            a.street = lines.join("\n");
            if a.street.is_empty()
                && a.city.is_empty()
                && a.postal_code.is_empty()
                && let Some(f) = formatted
            {
                a.street = f;
            }
            if [
                &a.street,
                &a.city,
                &a.postal_code,
                &a.country,
                &a.region,
                &a.po_box,
            ]
            .iter()
            .any(|x| !x.is_empty())
            {
                c.addresses.push(Labeled::new(&label, a));
            }
        }
        if c.given.is_empty() && c.family.is_empty() && !full.is_empty() {
            c.set_full_name(&full);
        }
        if c.given.is_empty() && c.family.is_empty() && full.is_empty() && !c.company.is_empty() {
            c.kind = ContactKind::Organization;
        }
        if c.display_name().trim().is_empty() {
            out.warnings
                .push((line, "row without a name skipped".into()));
            continue;
        }
        out.contacts.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target_of(p: &Preview, header: &str) -> Target {
        p.mappings
            .iter()
            .find(|m| m.header == header)
            .map(|m| m.target.clone())
            .unwrap()
    }

    #[test]
    fn new_outlook_in_french() {
        // Two "Titre" columns (Mr, Ms first, then the job), e-mail as "Adresse de courrier",
        // Exchange paths with the address only in the full name (09/12/2026).
        let csv = "Titre,Prénom,Nom,Société,Titre,Adresse de courrier,Type de courrier,Nom complet de l'adresse de courrier,Tél. mobile\n\
,Camille,Dubois,Example Print,Account manager,camille@example-print.com,SMTP,Camille Dubois (camille@example-print.com),+33 6 99 00 12 35\n\
,Ann,Lee,Example Studio,Producer,/o=Org/ou=Exchange/cn=Recipients/cn=abc,EX,Ann Lee (ann@example-studio.com),\n";
        let p = preview(csv).unwrap();
        assert_eq!(p.mappings[0].target, Target::Prefix);
        assert_eq!(p.mappings[4].target, Target::JobTitle);
        assert_eq!(target_of(&p, "Type de courrier"), Target::Skip);
        let mut cols = vec![];
        let r = build(&p, SpaceId::new(), &mut cols);
        assert!(r.new_fields.is_empty());
        let c = &r.contacts[0];
        assert_eq!(c.job_title, "Account manager");
        assert_eq!(c.emails.len(), 1);
        assert_eq!(c.emails[0].value, "camille@example-print.com");
        let a = &r.contacts[1];
        assert_eq!(a.emails.len(), 1);
        assert_eq!(a.emails[0].value, "ann@example-studio.com");
    }

    #[test]
    fn google_contacts_export() {
        let csv = "First Name,Middle Name,Last Name,Birthday,Notes,Labels,E-mail 1 - Label,E-mail 1 - Value,E-mail 2 - Label,E-mail 2 - Value,Phone 1 - Label,Phone 1 - Value,Address 1 - Label,Address 1 - Formatted,Address 1 - Street,Address 1 - City,Address 1 - Postal Code,Address 1 - Country,Organization Name,Organization Title,Custom Field 1 - Label,Custom Field 1 - Value,Event 1 - Label,Event 1 - Value\n\
Camille,,Dubois,1990-03-12,Quotes within 48 h,* myContacts ::: Supplier ::: * starred,* Work,camille@example-print.com,Home,camille.d@example.com,Mobile,+33 6 99 00 12 35 ::: +33 6 99 00 12 36,Work,\"12 rue de l'Exemple, Lyon\",12 rue de l'Exemple,Lyon,69002,France,Example Print,Account manager,Agent,Example Agency,Anniversary,2015-06-20\n\
,,,,,,,,,,,,,,,,,,,,,,,\n";
        let p = preview(csv).unwrap();
        assert_eq!(p.source, Source::Google);
        let mut cols = vec![];
        let r = build(&p, SpaceId::new(), &mut cols);
        assert_eq!(r.contacts.len(), 1);
        let c = &r.contacts[0];
        assert_eq!(c.display_name(), "Camille Dubois");
        assert_eq!(c.company, "Example Print");
        assert_eq!(c.job_title, "Account manager");
        assert_eq!(c.emails[0].label, "Work");
        assert_eq!(c.emails[1].label, "Personal");
        assert_eq!(c.phones.len(), 2);
        assert_eq!(c.phones[0].label, "Mobile");
        assert_eq!(c.city().as_deref(), Some("Lyon"));
        assert_eq!(c.addresses[0].label, "Work");
        assert_eq!(c.addresses[0].value.street, "12 rue de l'Exemple");
        assert_eq!(c.birthday.unwrap().month, 3);
        assert_eq!(c.anniversary.unwrap().year, Some(2015));
        assert!(c.labels.contains("Supplier") && c.labels.len() == 1);
        assert!(c.favorite);
        // 10/12/2026: no field made; the custom value goes to the notes, named by its label.
        assert!(r.new_fields.is_empty());
        assert!(c.fields.is_empty());
        assert!(c.notes.contains("Agent: "), "{}", c.notes);
    }

    #[test]
    fn outlook_english_export() {
        // Classic Outlook: 90 columns, most empty, some filled with defaults.
        let csv = "\"Title\",\"First Name\",\"Middle Name\",\"Last Name\",\"Suffix\",\"Company\",\"Department\",\"Job Title\",\"Business Street\",\"Business Street 2\",\"Business City\",\"Business State\",\"Business Postal Code\",\"Business Country/Region\",\"Home Street\",\"Home City\",\"Business Fax\",\"Business Phone\",\"Home Phone\",\"Mobile Phone\",\"Anniversary\",\"Birthday\",\"Categories\",\"E-mail Address\",\"E-mail Type\",\"E-mail Display Name\",\"E-mail 2 Address\",\"Gender\",\"Initials\",\"Notes\",\"Priority\",\"Private\",\"Sensitivity\",\"Spouse\",\"User 1\",\"Web Page\"\r\n\
\"Ms.\",\"Emma\",\"\",\"Laurent\",\"\",\"Example Retail\",\"Purchasing\",\"Buyer\",\"4 Example Street\",\"Suite 2\",\"Boston\",\"MA\",\"02101\",\"United States\",\"\",\"\",\"+1 617 990 0001\",\"+1 617 990 0002\",\"\",\"+1 617 990 0003\",\"0/0/00\",\"5/23/1985\",\"Client;VIP\",\"emma.laurent@example-retail.com\",\"SMTP\",\"Emma Laurent (emma.laurent@example-retail.com)\",\"emma@example.com\",\"Unspecified\",\"E.L.\",\"Met at the fair\",\"Normal\",\"False\",\"Normal\",\"Alex\",\"\",\"www.example-retail.com\"\r\n";
        let p = preview(csv).unwrap();
        assert_eq!(p.source, Source::Outlook);
        assert!(!p.day_first);
        assert_eq!(target_of(&p, "Title"), Target::Prefix);
        assert_eq!(target_of(&p, "Gender"), Target::Skip);
        assert_eq!(target_of(&p, "E-mail Display Name"), Target::Skip);
        assert_eq!(target_of(&p, "Spouse"), Target::NoteLine("Spouse".into()));
        let mut cols = crate::column::default_contact_columns();
        let r = build(&p, SpaceId::new(), &mut cols);
        let c = &r.contacts[0];
        assert_eq!(c.prefix, "Ms.");
        assert_eq!(c.display_name(), "Ms. Emma Laurent");
        assert_eq!(c.department, "Purchasing");
        assert_eq!(c.job_title, "Buyer");
        assert_eq!(c.addresses.len(), 1);
        assert_eq!(c.addresses[0].value.street, "4 Example Street\nSuite 2");
        assert_eq!(c.addresses[0].value.region, "MA");
        let b = c.birthday.unwrap();
        assert_eq!((b.day, b.month, b.year), (23, 5, Some(1985)));
        assert!(c.anniversary.is_none());
        assert_eq!(c.phones.len(), 3);
        assert!(c.phones.iter().any(|p| p.label == "Fax"));
        assert_eq!(c.emails.len(), 2);
        assert_eq!(c.emails[1].label, "Other");
        assert_eq!(c.urls[0].value, "www.example-retail.com");
        assert!(c.labels.contains("VIP"));
        // No field made (10/12/2026): the filled unknown column is a line of the notes, empty
        // "User 1" adds nothing.
        assert!(r.new_fields.is_empty());
        assert!(
            c.notes.contains("Spouse: ") && !c.notes.contains("User 1"),
            "{}",
            c.notes
        );
    }

    #[test]
    fn outlook_french_export() {
        let csv = "Titre;Prénom;Nom;Société;Fonction;Adresse de messagerie;Téléphone mobile;Téléphone (bureau);Télécopie (bureau);Rue (bureau);Ville (bureau);Dép/Région (bureau);Code postal (bureau);Pays/Région (bureau);Anniversaire;Catégories;Enfants\n\
M.;Paul;Lefèvre;Example Bakery;Gérant;paul@example-bakery.com;+33 6 99 00 21 88;+33 4 99 00 21 80;+33 4 99 00 21 81;3 place de l'Exemple;Annecy;Haute-Savoie;74000;France;12/05/1980;Client;Léa, Hugo\n";
        let p = preview(csv).unwrap();
        assert_eq!(p.source, Source::OutlookFr);
        assert!(p.day_first);
        assert_eq!(target_of(&p, "Titre"), Target::Prefix);
        let mut cols = vec![];
        let r = build(&p, SpaceId::new(), &mut cols);
        let c = &r.contacts[0];
        assert_eq!(c.display_name(), "M. Paul Lefèvre");
        assert_eq!(c.job_title, "Gérant");
        assert_eq!(c.phones.len(), 3);
        assert_eq!(c.phones[0].label, "Mobile");
        assert_eq!(c.phones[2].label, "Fax");
        assert_eq!(c.city().as_deref(), Some("Annecy"));
        assert_eq!(c.addresses[0].value.region, "Haute-Savoie");
        let b = c.birthday.unwrap();
        assert_eq!((b.day, b.month), (12, 5));
        assert!(c.labels.contains("Client"));
        assert!(r.new_fields.is_empty());
        assert!(c.notes.contains("Enfants: Léa, Hugo"), "{}", c.notes);
    }

    #[test]
    fn older_french_title_is_a_job() {
        // "Titre" holding job titles (no "Fonction" column) stays the job title.
        let csv =
            "Prénom;Nom;Titre;Adresse de messagerie\nPaul;Lefèvre;Owner;paul@example-bakery.com\n";
        let p = preview(csv).unwrap();
        assert_eq!(target_of(&p, "Titre"), Target::JobTitle);
    }

    #[test]
    fn thunderbird_export() {
        let csv = "First Name,Last Name,Display Name,Nickname,Primary Email,Secondary Email,Screen Name,Work Phone,Home Phone,Fax Number,Pager Number,Mobile Number,Home Address,Home Address 2,Home City,Home State,Home ZipCode,Home Country,Work Address,Work Address 2,Work City,Work State,Work ZipCode,Work Country,Job Title,Department,Organization,Web Page 1,Web Page 2,Birth Year,Birth Month,Birth Day,Custom 1,Custom 2,Custom 3,Custom 4,Notes,\n\
Julien,Moreau,Julien Moreau,Jules,j.moreau@example-legal.com,jules@example.com,,+33 1 99 00 45 10,,,,+33 6 99 00 45 11,,,,,,,8 avenue de l'Exemple,,Paris,,75008,France,Lawyer,,Example Legal,https://example-legal.com,,1979,11,4,Bar no. 1234,,,,,\n";
        let p = preview(csv).unwrap();
        assert_eq!(p.source, Source::Thunderbird);
        let mut cols = vec![];
        let r = build(&p, SpaceId::new(), &mut cols);
        let c = &r.contacts[0];
        assert_eq!(c.display_name(), "Julien Moreau");
        assert_eq!(c.nickname, "Jules");
        assert_eq!(c.emails.len(), 2);
        assert_eq!(c.emails[1].label, "Other");
        assert_eq!(c.company, "Example Legal");
        assert_eq!(c.city().as_deref(), Some("Paris"));
        let b = c.birthday.unwrap();
        assert_eq!((b.day, b.month, b.year), (4, 11, Some(1979)));
        assert!(r.new_fields.is_empty());
        assert!(c.notes.contains("Custom 1: Bar no. 1234"), "{}", c.notes);
    }

    #[test]
    fn linkedin_connections() {
        let csv = "Notes:\n\"When exporting your connection data, you may notice that some of the email addresses are missing.\"\n\nFirst Name,Last Name,URL,Email Address,Company,Position,Connected On\nSofia,Rossi,https://www.linkedin.com/in/example-sofia,,Example Films,Producer,12 Mar 2024\n";
        let p = preview(csv).unwrap();
        assert_eq!(p.source, Source::LinkedIn);
        let mut cols = vec![];
        let r = build(&p, SpaceId::new(), &mut cols);
        assert_eq!(r.contacts.len(), 1);
        let c = &r.contacts[0];
        assert_eq!(c.display_name(), "Sofia Rossi");
        assert_eq!(c.job_title, "Producer");
        assert_eq!(c.urls[0].label, "LinkedIn");
        assert!(r.new_fields.is_empty());
        assert!(cols.is_empty(), "no field made");
        assert!(c.notes.contains("Connected On: 12 Mar 2024"), "{}", c.notes);
    }

    #[test]
    fn existing_field_reused_and_company_only_rows() {
        let csv =
            "Company,Email,Tax number\nExample Hosting,support@example-hosting.com,FR99000000001\n";
        let p = preview(csv).unwrap();
        let mut cols = crate::column::default_contact_columns();
        let id =
            crate::column::contact_field_named(&mut cols, "Tax number", ColumnKind::Text).unwrap();
        let r = build(&p, SpaceId::new(), &mut cols);
        assert!(r.new_fields.is_empty());
        let c = &r.contacts[0];
        assert_eq!(c.kind, ContactKind::Organization);
        assert_eq!(c.display_name(), "Example Hosting");
        assert!(c.fields.contains_key(&id));
    }

    #[test]
    fn dates_month_first_when_a_value_says_so() {
        let csv = "Name,Birthday\nA Example,3/15/1985\nB Example,4/2/1990\n";
        let p = preview(csv).unwrap();
        assert!(!p.day_first);
        let r = build(&p, SpaceId::new(), &mut vec![]);
        let b = r.contacts[1].birthday.unwrap();
        assert_eq!((b.day, b.month), (2, 4));
    }
}
