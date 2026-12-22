//! An organization's contacts kept in a mailbox (mockup 69d, D-237): Outlook's (Microsoft
//! Graph, contact folders) or Google's (People API, contact groups). A Cleis contacts folder is
//! linked to a folder of the mailbox; each sync compares both sides with what was linked
//! before and says what to do (`plan`). Same fields both ways; Cleis' own (custom fields,
//! labels, photo, linked items, type) stay in Cleis.

use crate::contact::{Address, Contact, Labeled, PartialDate};
use crate::{ContactId, SpaceId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Which mailbox.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    #[default]
    Outlook,
    Google,
}

/// A Cleis folder linked to a folder of the mailbox, and what was linked at the last sync.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderLink {
    pub space: SpaceId,
    /// The mailbox's folder: Graph's id (empty: the default Contacts folder), or Google's
    /// group (`contactGroups/myContacts` for the default one).
    pub remote: String,
    pub remote_name: String,
    pub links: BTreeMap<ContactId, Linked>,
    /// Mockup 88c: the shared mailbox the folder is in (`Mailbox::shared_more`); empty: the
    /// mailbox's first (`Mailbox::base`).
    pub from: String,
}

/// A contact and its copy in the mailbox, as they were when last brought into line.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Linked {
    pub remote: String,
    /// Graph's `changeKey` or Google's `etag`.
    pub stamp: String,
    /// The Cleis contact's `updated` then.
    pub local: i64,
}

/// The mailbox of an organization (record `mbox`, kept in its admins' space).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mailbox {
    pub id: String,
    /// The admins' space it is kept in.
    pub space: SpaceId,
    pub service: Service,
    pub account: String,
    /// The provider's API (a stand-in in the tests).
    pub api: String,
    pub token: String,
    pub refresh: String,
    pub expires: i64,
    /// "Read and write": Cleis' changes go to the mailbox too; "Read only" otherwise.
    pub write: bool,
    pub folders: Vec<FolderLink>,
    /// Who synced last (a member's name and computer), and when.
    pub last_by: String,
    pub last_at: i64,
    pub last_error: Option<String>,
    pub updated: i64,
    /// Mockup 73d: a shared mailbox the signed-in account opens (`equipe@…`); empty: the
    /// account's own.
    pub shared: String,
    /// The account's organization (Microsoft's tenant id, Google's domain), read at sign-in.
    pub tenant: String,
    /// Contacts → Organization contacts (69d's folders); on for a mailbox set before 73d.
    /// (Its calendars, read from 73d to 15/12/2026, are no longer: their fields are dropped.)
    #[serde(default = "yes")]
    pub contacts_on: bool,
    /// Mockup 88c: shared mailboxes after the first (`shared`), each folder linked to one.
    pub shared_more: Vec<String>,
    /// Mockup 88c: invitations sent from this mailbox by an admin's Cleis (Microsoft).
    pub invites: bool,
}

fn yes() -> bool {
    true
}

impl Mailbox {
    /// The mailbox's path in Graph: `/me`, or `/users/<shared>`.
    pub fn base(&self) -> String {
        if self.shared.trim().is_empty() {
            "/me".into()
        } else {
            format!("/users/{}", self.shared.trim())
        }
    }

    /// The same sign-in opening the shared mailbox `from` (empty: this one's first).
    pub fn at(&self, from: &str) -> Mailbox {
        let mut m = self.clone();
        if !from.trim().is_empty() {
            m.shared = from.trim().to_owned();
        }
        m
    }

    /// Mockup 88c: every shared mailbox opened, the first one first (empty: none).
    pub fn all_shared(&self) -> Vec<String> {
        std::iter::once(&self.shared)
            .chain(&self.shared_more)
            .map(|a| a.trim().to_owned())
            .filter(|a| !a.is_empty())
            .collect()
    }

    /// The address shown: the shared mailbox, else the account.
    pub fn shared_or_account(&self) -> &str {
        if self.shared.trim().is_empty() {
            &self.account
        } else {
            self.shared.trim()
        }
    }
}

/// Whether an event's calendar key is a mailbox's (`mbox:…`): read before 15/12/2026, left out
/// and erased since.
pub fn is_mailbox_calendar(key: &str) -> bool {
    key.starts_with("mbox:")
}

pub const MAILBOX_ID: &str = "mailbox";

/// 22/12/2026: the id of a mailbox just connected, a new one each time. A server never takes an
/// erased id again: with the same one after Disconnect, the sign-in was refused at every sync
/// ("erased on the server") and lost when Cleis closed.
pub fn new_mailbox_id() -> String {
    format!("{MAILBOX_ID}-{}", uuid::Uuid::now_v7().simple())
}
/// Every few minutes.
pub const EVERY_SECS: i64 = 180;

/// A contact of the mailbox.
#[derive(Clone, Debug, PartialEq)]
pub struct Remote {
    pub id: String,
    pub stamp: String,
    /// Its last change (Unix seconds), to tell which side changed last.
    pub modified: i64,
    /// Its fields, on a contact of no folder.
    pub contact: Contact,
    /// Google: the groups it is in.
    pub groups: Vec<String>,
    /// Outlook (10/12/2026, D-242): its categories are the contact's labels, compared and
    /// carried both ways; Google keeps the labels in Cleis.
    pub labels: bool,
}

/// What one sync does.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// A contact of the mailbox new to Cleis.
    Add {
        remote: String,
        stamp: String,
        contact: Box<Contact>,
    },
    /// A Cleis contact takes the mailbox's fields (`both`: changed on both sides, the Cleis
    /// version set aside in its history).
    Take {
        id: ContactId,
        remote: String,
        stamp: String,
        both: bool,
    },
    /// Deleted in the mailbox: to the trash in Cleis.
    Trash { id: ContactId },
    /// A Cleis contact new to the mailbox.
    Create { id: ContactId },
    /// A Cleis contact changed: its fields sent (`both`: the mailbox's version set aside).
    Send {
        id: ContactId,
        remote: String,
        stamp: String,
        both: bool,
    },
    /// Deleted in Cleis: deleted in the mailbox.
    Delete { remote: String },
    /// Linked, nothing to carry (the link forgotten when `None`).
    Keep {
        id: ContactId,
        linked: Option<Linked>,
    },
}

/// At most this many contacts made on one side or the other per folder and per sync (D-306):
/// a first sync of thousands goes in rounds, and a mistake cannot flood either side at once.
pub const MAX_MADE_PER_SYNC: usize = 200;

/// Who a contact is, to recognise the same person on both sides without a link (D-306): the
/// folded name with the first e-mail, else the first phone's digits, else the company. `None`
/// for a contact with no name.
pub fn identity(c: &Contact) -> Option<String> {
    let name = crate::text::fold(c.display_name().trim());
    if name.is_empty() {
        return None;
    }
    let tie = if let Some(e) = c
        .emails
        .iter()
        .map(|e| e.value.trim())
        .find(|e| !e.is_empty())
    {
        e.to_lowercase()
    } else if let Some(p) = c
        .phones
        .iter()
        .map(|p| {
            p.value
                .chars()
                .filter(char::is_ascii_digit)
                .collect::<String>()
        })
        .find(|p| !p.is_empty())
    {
        // The last nine digits: "+33 6…" and "06…" are the same number.
        p.chars()
            .rev()
            .take(9)
            .collect::<String>()
            .chars()
            .rev()
            .collect()
    } else {
        crate::text::fold(c.company.trim())
    };
    Some(format!("{name}|{tie}"))
}

/// Compares both sides of a link. `locals`: the folder's contacts; `remotes`: the mailbox
/// folder's. A change on both sides since the last sync: the last one wins.
///
/// D-306 (21/12/2026, contacts written twice both ways): a link can be lost (a record put back
/// by the server, a sync cut short, two Cleis folders on one mailbox folder). Without its
/// link a contact was made again on the other side, and its copy came back: every lost link
/// doubled the folder. Now, before making anything, an unlinked contact is matched by who it
/// is (`identity`) with an unlinked one of the other side and linked to it; one that matches
/// a contact already linked is a copy and is left alone (neither made again nor brought
/// back); at most `MAX_MADE_PER_SYNC` made per side and sync.
pub fn plan(link: &FolderLink, locals: &[Contact], remotes: &[Remote], write: bool) -> Vec<Step> {
    let mut out = vec![];
    let by_id: BTreeMap<&str, &Remote> = remotes.iter().map(|r| (r.id.as_str(), r)).collect();
    let linked_remote: BTreeMap<&str, ContactId> = link
        .links
        .iter()
        .map(|(id, l)| (l.remote.as_str(), *id))
        .collect();
    let here: std::collections::BTreeSet<ContactId> = locals.iter().map(|c| c.id).collect();
    // Who is already linked, on each side (links whose two ends are still there).
    let mut linked_ids: std::collections::BTreeSet<String> = Default::default();
    for c in locals {
        if let Some(l) = link.links.get(&c.id)
            && let Some(r) = by_id.get(l.remote.as_str())
        {
            linked_ids.extend(identity(c));
            linked_ids.extend(identity(&r.contact));
        }
    }
    // Unlinked contacts of the mailbox, by who they are (in their order).
    let mut free_remotes: BTreeMap<String, std::collections::VecDeque<&Remote>> = BTreeMap::new();
    for r in remotes {
        if !linked_remote.contains_key(r.id.as_str())
            && let Some(k) = identity(&r.contact)
        {
            free_remotes.entry(k).or_default().push_back(r);
        }
    }
    let mut paired: std::collections::BTreeSet<&str> = Default::default();
    let mut created = 0usize;
    for c in locals {
        match link.links.get(&c.id) {
            Some(l) => match by_id.get(l.remote.as_str()) {
                Some(r) => {
                    let here = c.updated > l.local;
                    let there = r.stamp != l.stamp;
                    let same =
                        same_fields(c, &r.contact) && (!r.labels || c.labels == r.contact.labels);
                    if same || (!here && !there) {
                        out.push(Step::Keep {
                            id: c.id,
                            linked: Some(Linked {
                                remote: r.id.clone(),
                                stamp: r.stamp.clone(),
                                local: c.updated,
                            }),
                        });
                    } else if there && (!here || r.modified >= c.updated || !write) {
                        out.push(Step::Take {
                            id: c.id,
                            remote: r.id.clone(),
                            stamp: r.stamp.clone(),
                            both: here,
                        });
                    } else if write {
                        out.push(Step::Send {
                            id: c.id,
                            remote: r.id.clone(),
                            stamp: r.stamp.clone(),
                            both: there,
                        });
                    } else {
                        // Read only: the mailbox's version stands.
                        out.push(Step::Take {
                            id: c.id,
                            remote: r.id.clone(),
                            stamp: r.stamp.clone(),
                            both: here,
                        });
                    }
                }
                // Deleted in the mailbox.
                None => out.push(Step::Trash { id: c.id }),
            },
            None => {
                let key = identity(c);
                // The same person, unlinked, in the mailbox: linked, never made twice.
                if let Some(r) = key
                    .as_ref()
                    .and_then(|k| free_remotes.get_mut(k))
                    .and_then(|q| q.pop_front())
                {
                    paired.insert(r.id.as_str());
                    if same_fields(c, &r.contact) && (!r.labels || c.labels == r.contact.labels) {
                        out.push(Step::Keep {
                            id: c.id,
                            linked: Some(Linked {
                                remote: r.id.clone(),
                                stamp: r.stamp.clone(),
                                local: c.updated,
                            }),
                        });
                    } else {
                        // Its fields from the mailbox, the Cleis version set aside.
                        out.push(Step::Take {
                            id: c.id,
                            remote: r.id.clone(),
                            stamp: r.stamp.clone(),
                            both: true,
                        });
                    }
                } else if key.as_ref().is_some_and(|k| linked_ids.contains(k)) {
                    // A copy of a contact already linked: not sent again.
                } else if write && created < MAX_MADE_PER_SYNC {
                    created += 1;
                    out.push(Step::Create { id: c.id });
                }
                // Read only: a contact made in Cleis stays in Cleis.
            }
        }
    }
    for (id, l) in &link.links {
        if !here.contains(id) && by_id.contains_key(l.remote.as_str()) {
            if write {
                out.push(Step::Delete {
                    remote: l.remote.clone(),
                });
            } else {
                // Read only: deleted in Cleis, it comes back from the mailbox.
                out.push(Step::Keep {
                    id: *id,
                    linked: None,
                });
            }
        }
    }
    let mut added = 0usize;
    for r in remotes {
        if paired.contains(r.id.as_str()) {
            continue;
        }
        let gone_here = linked_remote
            .get(r.id.as_str())
            .is_some_and(|id| !here.contains(id));
        if !linked_remote.contains_key(r.id.as_str()) || (gone_here && !write) {
            // A copy of a contact already linked: not brought into Cleis again.
            if !linked_remote.contains_key(r.id.as_str())
                && identity(&r.contact).is_some_and(|k| linked_ids.contains(&k))
            {
                continue;
            }
            if added >= MAX_MADE_PER_SYNC {
                continue;
            }
            added += 1;
            out.push(Step::Add {
                remote: r.id.clone(),
                stamp: r.stamp.clone(),
                contact: Box::new(r.contact.clone()),
            });
        }
    }
    // Unlinked remotes with the same identity among themselves (copies already in the
    // mailbox) are each brought once at most: the first per identity.
    let mut seen: std::collections::BTreeSet<String> = Default::default();
    out.retain(|st| match st {
        Step::Add { contact, .. } => match identity(contact) {
            Some(k) => seen.insert(k),
            None => true,
        },
        _ => true,
    });
    out
}

/// Whether a plan would take out many contacts at once (D-306): more than ten and more than
/// half of what was linked. Then the sync of that folder stops and says so, rather than
/// erasing on one side what may only be missing from what was read of the other.
pub fn erases_too_many(link: &FolderLink, steps: &[Step]) -> bool {
    let gone = steps
        .iter()
        .filter(|s| matches!(s, Step::Trash { .. } | Step::Delete { .. }))
        .count();
    gone > 10 && gone * 2 > link.links.len()
}

/// Whether the fields both sides keep are the same.
pub fn same_fields(a: &Contact, b: &Contact) -> bool {
    let mut x = Contact::new(a.space);
    take_fields(&mut x, a);
    let mut y = Contact::new(a.space);
    take_fields(&mut y, b);
    x.id = y.id;
    x.created = y.created;
    x.updated = y.updated;
    let norm = |c: &Contact| to_graph(c);
    norm(&x) == norm(&y)
}

/// The fields both sides keep, from `from` into `c` (Cleis' own fields left as they are).
pub fn take_fields(c: &mut Contact, from: &Contact) {
    c.prefix.clone_from(&from.prefix);
    c.given.clone_from(&from.given);
    c.additional.clone_from(&from.additional);
    c.family.clone_from(&from.family);
    c.suffix.clone_from(&from.suffix);
    c.nickname.clone_from(&from.nickname);
    c.company.clone_from(&from.company);
    c.department.clone_from(&from.department);
    c.job_title.clone_from(&from.job_title);
    c.emails.clone_from(&from.emails);
    c.phones.clone_from(&from.phones);
    c.addresses.clone_from(&from.addresses);
    c.birthday = from.birthday;
    c.notes.clone_from(&from.notes);
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_owned()
}

/// `2026-12-09T16:05:12Z` (or with a fraction) as Unix seconds; 0 when unreadable.
fn time_of(v: &Value) -> i64 {
    let t = v.as_str().unwrap_or_default();
    let n = |a: usize, b: usize| t.get(a..b).and_then(|x| x.parse::<i64>().ok());
    match (n(0, 4), n(5, 7), n(8, 10), n(11, 13), n(14, 16), n(17, 19)) {
        (Some(y), Some(m), Some(d), Some(h), Some(mi), Some(se)) => {
            crate::work::days(y, m as u32, d as u32) * 86_400 + h * 3600 + mi * 60 + se
        }
        _ => 0,
    }
}

// ---------- Outlook (Microsoft Graph) ----------

/// The fields asked of Graph.
pub const GRAPH_SELECT: &str = "categories,givenName,surname,middleName,title,generation,nickName,companyName,department,jobTitle,emailAddresses,mobilePhone,businessPhones,homePhones,businessAddress,homeAddress,otherAddress,birthday,personalNotes,changeKey,lastModifiedDateTime,displayName";

fn graph_address(a: &Address) -> Value {
    let street = if a.extended.is_empty() {
        a.street.clone()
    } else {
        format!("{}\n{}", a.street, a.extended)
    };
    json!({
        "street": street,
        "city": a.city,
        "state": a.region,
        "postalCode": a.postal_code,
        "countryOrRegion": a.country,
    })
}

fn address_of_graph(v: &Value) -> Option<Address> {
    let mut lines = s(&v["street"])
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let a = Address {
        street: if lines.is_empty() {
            String::new()
        } else {
            lines.remove(0)
        },
        extended: lines.join(", "),
        po_box: String::new(),
        city: s(&v["city"]),
        region: s(&v["state"]),
        postal_code: s(&v["postalCode"]),
        country: s(&v["countryOrRegion"]),
    };
    (a != Address::default()).then_some(a)
}

/// A Cleis contact as Graph's contact.
pub fn to_graph(c: &Contact) -> Value {
    let display = c.display_name();
    let mut v = json!({
        "givenName": c.given,
        "surname": c.family,
        "middleName": c.additional,
        "title": c.prefix,
        "generation": c.suffix,
        "nickName": c.nickname,
        "displayName": display,
        "companyName": c.company,
        "department": c.department,
        "jobTitle": c.job_title,
        "personalNotes": c.notes,
        // D-242: the labels as Outlook's categories.
        "categories": c.labels.iter().collect::<Vec<_>>(),
        "emailAddresses": c.emails.iter().take(3).map(|e| json!({"address": e.value, "name": display})).collect::<Vec<_>>(),
        "mobilePhone": Value::Null,
        "businessPhones": [],
        "homePhones": [],
        "birthday": Value::Null,
        "businessAddress": {},
        "homeAddress": {},
        "otherAddress": {},
    });
    let (mut work, mut home) = (vec![], vec![]);
    for p in &c.phones {
        match p.label.to_ascii_lowercase().as_str() {
            "mobile" | "cell" if v["mobilePhone"].is_null() => {
                v["mobilePhone"] = json!(p.value);
            }
            "home" | "personal" => home.push(p.value.clone()),
            _ => work.push(p.value.clone()),
        }
    }
    v["businessPhones"] = json!(work);
    v["homePhones"] = json!(home);
    for a in &c.addresses {
        let slot = match a.label.to_ascii_lowercase().as_str() {
            "home" | "personal" => "homeAddress",
            "other" => "otherAddress",
            _ => "businessAddress",
        };
        if v[slot].as_object().is_some_and(|o| o.is_empty()) {
            v[slot] = graph_address(&a.value);
        }
    }
    if let Some(b) = c.birthday {
        v["birthday"] = json!(format!(
            "{:04}-{:02}-{:02}T11:59:00Z",
            b.year.unwrap_or(1604),
            b.month,
            b.day
        ));
    }
    v
}

/// One of Graph's contacts.
pub fn from_graph(v: &Value) -> Remote {
    let mut c = Contact::new(SpaceId::new());
    c.given = s(&v["givenName"]);
    c.family = s(&v["surname"]);
    c.additional = s(&v["middleName"]);
    c.prefix = s(&v["title"]);
    c.suffix = s(&v["generation"]);
    c.nickname = s(&v["nickName"]);
    c.company = s(&v["companyName"]);
    c.department = s(&v["department"]);
    c.job_title = s(&v["jobTitle"]);
    c.notes = s(&v["personalNotes"]);
    if c.given.is_empty() && c.family.is_empty() && c.company.is_empty() {
        c.given = s(&v["displayName"]);
    }
    c.labels = v["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .map(s)
        .filter(|x| !x.is_empty())
        .collect();
    for e in v["emailAddresses"].as_array().into_iter().flatten() {
        let m = s(&e["address"]);
        if !m.is_empty() {
            c.emails.push(Labeled::new("Work", m));
        }
    }
    let m = s(&v["mobilePhone"]);
    if !m.is_empty() {
        c.phones.push(Labeled::new("Mobile", m));
    }
    for (field, label) in [("businessPhones", "Work"), ("homePhones", "Home")] {
        for p in v[field].as_array().into_iter().flatten() {
            let n = s(p);
            if !n.is_empty() {
                c.phones.push(Labeled::new(label, n));
            }
        }
    }
    for (field, label) in [
        ("businessAddress", "Work"),
        ("homeAddress", "Home"),
        ("otherAddress", "Other"),
    ] {
        if let Some(a) = address_of_graph(&v[field]) {
            c.addresses.push(Labeled::new(label, a));
        }
    }
    let b = s(&v["birthday"]);
    if b.len() >= 10 {
        c.birthday = PartialDate::parse(&b[..10]).map(|mut d| {
            // Graph's "no year".
            if d.year == Some(1604) {
                d.year = None;
            }
            d
        });
    }
    Remote {
        id: s(&v["id"]),
        stamp: s(&v["changeKey"]),
        modified: time_of(&v["lastModifiedDateTime"]),
        contact: c,
        groups: vec![],
        labels: true,
    }
}

// ---------- Google (People API) ----------

/// The fields asked of People.
pub const PEOPLE_FIELDS: &str = "names,nicknames,organizations,emailAddresses,phoneNumbers,addresses,birthdays,biographies,memberships,metadata";
/// The fields a change sends.
pub const PEOPLE_UPDATE: &str =
    "names,nicknames,organizations,emailAddresses,phoneNumbers,addresses,birthdays,biographies";
/// Google's own group of every contact.
pub const MY_CONTACTS: &str = "contactGroups/myContacts";

fn people_kind(label: &str) -> &'static str {
    match label.to_ascii_lowercase().as_str() {
        "mobile" | "cell" => "mobile",
        "home" | "personal" => "home",
        "other" => "other",
        _ => "work",
    }
}

fn label_of(kind: &str) -> &'static str {
    match kind {
        "mobile" => "Mobile",
        "home" => "Home",
        "other" => "Other",
        _ => "Work",
    }
}

/// A Cleis contact as a People `Person` (in `group` when it is not Google's own).
pub fn to_people(c: &Contact, group: &str) -> Value {
    let mut v = json!({
        "names": [{
            "givenName": c.given,
            "familyName": c.family,
            "middleName": c.additional,
            "honorificPrefix": c.prefix,
            "honorificSuffix": c.suffix,
        }],
        "nicknames": if c.nickname.is_empty() { json!([]) } else { json!([{"value": c.nickname}]) },
        "organizations": if c.company.is_empty() && c.job_title.is_empty() && c.department.is_empty() {
            json!([])
        } else {
            json!([{"name": c.company, "department": c.department, "title": c.job_title}])
        },
        "emailAddresses": c.emails.iter().map(|e| json!({"value": e.value, "type": people_kind(&e.label)})).collect::<Vec<_>>(),
        "phoneNumbers": c.phones.iter().map(|p| json!({"value": p.value, "type": people_kind(&p.label)})).collect::<Vec<_>>(),
        "addresses": c.addresses.iter().map(|a| json!({
            "streetAddress": a.value.street,
            "extendedAddress": a.value.extended,
            "poBox": a.value.po_box,
            "city": a.value.city,
            "region": a.value.region,
            "postalCode": a.value.postal_code,
            "country": a.value.country,
            "type": people_kind(&a.label),
        })).collect::<Vec<_>>(),
        "birthdays": c.birthday.map(|b| {
            let mut d = json!({"month": b.month, "day": b.day});
            if let Some(y) = b.year {
                d["year"] = json!(y);
            }
            json!([{"date": d}])
        }).unwrap_or(json!([])),
        "biographies": if c.notes.is_empty() { json!([]) } else { json!([{"value": c.notes, "contentType": "TEXT_PLAIN"}]) },
    });
    if !group.is_empty() && group != MY_CONTACTS {
        v["memberships"] = json!([{"contactGroupMembership": {"contactGroupResourceName": group}}]);
    }
    v
}

/// One of People's `Person`s.
pub fn from_people(v: &Value) -> Remote {
    let mut c = Contact::new(SpaceId::new());
    if let Some(n) = v["names"].as_array().and_then(|a| a.first()) {
        c.given = s(&n["givenName"]);
        c.family = s(&n["familyName"]);
        c.additional = s(&n["middleName"]);
        c.prefix = s(&n["honorificPrefix"]);
        c.suffix = s(&n["honorificSuffix"]);
    }
    if let Some(n) = v["nicknames"].as_array().and_then(|a| a.first()) {
        c.nickname = s(&n["value"]);
    }
    if let Some(o) = v["organizations"].as_array().and_then(|a| a.first()) {
        c.company = s(&o["name"]);
        c.department = s(&o["department"]);
        c.job_title = s(&o["title"]);
    }
    for e in v["emailAddresses"].as_array().into_iter().flatten() {
        let m = s(&e["value"]);
        if !m.is_empty() {
            c.emails.push(Labeled::new(label_of(&s(&e["type"])), m));
        }
    }
    for p in v["phoneNumbers"].as_array().into_iter().flatten() {
        let n = s(&p["value"]);
        if !n.is_empty() {
            c.phones.push(Labeled::new(label_of(&s(&p["type"])), n));
        }
    }
    for a in v["addresses"].as_array().into_iter().flatten() {
        let ad = Address {
            street: s(&a["streetAddress"]),
            extended: s(&a["extendedAddress"]),
            po_box: s(&a["poBox"]),
            city: s(&a["city"]),
            region: s(&a["region"]),
            postal_code: s(&a["postalCode"]),
            country: s(&a["country"]),
        };
        if ad != Address::default() {
            c.addresses.push(Labeled::new(label_of(&s(&a["type"])), ad));
        }
    }
    if let Some(d) = v["birthdays"]
        .as_array()
        .and_then(|a| a.first())
        .map(|b| &b["date"])
        && let (Some(m), Some(day)) = (d["month"].as_u64(), d["day"].as_u64())
    {
        c.birthday = Some(PartialDate {
            year: d["year"].as_i64().map(|y| y as i32),
            month: m as u8,
            day: day as u8,
        });
    }
    if let Some(b) = v["biographies"].as_array().and_then(|a| a.first()) {
        c.notes = s(&b["value"]);
    }
    let groups = v["memberships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["contactGroupMembership"]["contactGroupResourceName"].as_str())
        .map(str::to_owned)
        .collect();
    let modified = v["metadata"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|src| time_of(&src["updateTime"]))
        .max()
        .unwrap_or(0);
    Remote {
        id: s(&v["resourceName"]),
        stamp: s(&v["etag"]),
        modified,
        contact: c,
        groups,
        labels: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lea(space: SpaceId) -> Contact {
        let mut c = Contact::new(space);
        c.given = "Lea".into();
        c.family = "Martin".into();
        c.company = "Example Studio".into();
        c.emails
            .push(Labeled::new("Work", "lea@example-studio.com".into()));
        c.phones
            .push(Labeled::new("Mobile", "+33 6 99 00 00 12".into()));
        c.phones
            .push(Labeled::new("Work", "+33 1 99 00 00 34".into()));
        c.addresses.push(Labeled::new(
            "Work",
            Address {
                street: "12 rue de l'Exemple".into(),
                city: "Lyon".into(),
                postal_code: "69002".into(),
                country: "France".into(),
                ..Default::default()
            },
        ));
        c.birthday = Some(PartialDate {
            year: None,
            month: 3,
            day: 12,
        });
        c.notes = "Met at the fair".into();
        c
    }

    #[test]
    fn labels_are_outlook_categories() {
        let sp = SpaceId::new();
        let mut c = lea(sp);
        c.labels = ["Prestataire".to_owned(), "VIP".to_owned()].into();
        let mut g = to_graph(&c);
        assert_eq!(g["categories"], json!(["Prestataire", "VIP"]));
        g["id"] = json!("x");
        let back = from_graph(&g);
        assert!(back.labels);
        assert_eq!(back.contact.labels, c.labels);
        // A category changed in Outlook is a change to take.
        let mut link = FolderLink {
            space: sp,
            ..Default::default()
        };
        link.links.insert(
            c.id,
            Linked {
                remote: "x".into(),
                stamp: "1".into(),
                local: c.updated,
            },
        );
        let mut r = back.clone();
        r.stamp = "2".into();
        r.contact.labels = ["Prestataire".to_owned()].into();
        let steps = plan(&link, std::slice::from_ref(&c), &[r], true);
        assert!(matches!(steps[0], Step::Take { .. }), "{steps:?}");
    }

    #[test]
    fn both_ways_the_same_fields() {
        let sp = SpaceId::new();
        let c = lea(sp);
        let mut g = to_graph(&c);
        g["id"] = json!("AAA");
        g["changeKey"] = json!("k1");
        let back = from_graph(&g);
        assert!(same_fields(&c, &back.contact), "{:?}", back.contact);
        assert_eq!(back.contact.birthday.unwrap().year, None);
        let mut p = to_people(&c, "contactGroups/abc");
        p["resourceName"] = json!("people/c1");
        p["etag"] = json!("%E1");
        p["memberships"] =
            json!([{"contactGroupMembership": {"contactGroupResourceName": "contactGroups/abc"}}]);
        let back = from_people(&p);
        assert!(same_fields(&c, &back.contact), "{:?}", back.contact);
        assert_eq!(back.groups, vec!["contactGroups/abc".to_owned()]);
    }

    #[test]
    fn plans() {
        let sp = SpaceId::new();
        let mut a = lea(sp);
        a.updated = 100;
        let mut b = Contact::new(sp);
        b.given = "Hugo".into();
        b.updated = 100;
        let remote = |c: &Contact, id: &str, stamp: &str, at: i64| Remote {
            id: id.into(),
            stamp: stamp.into(),
            modified: at,
            contact: c.clone(),
            groups: vec![],
            labels: false,
        };
        let mut link = FolderLink {
            space: sp,
            ..Default::default()
        };
        // First sync, read and write: both sides meet.
        let mut z = Contact::new(SpaceId::new());
        z.given = "Zoe".into();
        let steps = plan(&link, &[a.clone()], &[remote(&z, "r-z", "1", 50)], true);
        assert!(steps.contains(&Step::Create { id: a.id }));
        assert!(
            steps
                .iter()
                .any(|s| matches!(s, Step::Add { remote, .. } if remote == "r-z"))
        );
        // Read only: nothing goes out.
        let steps = plan(&link, &[a.clone()], &[], false);
        assert!(steps.is_empty());
        link.links.insert(
            a.id,
            Linked {
                remote: "r-a".into(),
                stamp: "1".into(),
                local: 100,
            },
        );
        link.links.insert(
            b.id,
            Linked {
                remote: "r-b".into(),
                stamp: "1".into(),
                local: 100,
            },
        );
        let ra = remote(&a, "r-a", "1", 90);
        let rb = remote(&b, "r-b", "1", 90);
        // Nothing changed.
        let steps = plan(
            &link,
            &[a.clone(), b.clone()],
            &[ra.clone(), rb.clone()],
            true,
        );
        assert!(
            steps.iter().all(|s| matches!(s, Step::Keep { .. })),
            "{steps:?}"
        );
        // Changed in the mailbox: taken.
        let mut a2 = a.clone();
        a2.job_title = "Producer".into();
        let ra2 = remote(&a2, "r-a", "2", 150);
        let steps = plan(
            &link,
            &[a.clone(), b.clone()],
            &[ra2.clone(), rb.clone()],
            true,
        );
        assert!(steps.contains(&Step::Take {
            id: a.id,
            remote: "r-a".into(),
            stamp: "2".into(),
            both: false,
        }));
        // Changed in Cleis: sent (read and write).
        let mut a3 = a.clone();
        a3.job_title = "Director".into();
        a3.updated = 200;
        let steps = plan(
            &link,
            &[a3.clone(), b.clone()],
            &[ra.clone(), rb.clone()],
            true,
        );
        assert!(steps.contains(&Step::Send {
            id: a.id,
            remote: "r-a".into(),
            stamp: "1".into(),
            both: false,
        }));
        // On both sides: the last one wins.
        let steps = plan(
            &link,
            &[a3.clone(), b.clone()],
            &[ra2.clone(), rb.clone()],
            true,
        );
        assert!(
            steps.iter().any(|s| matches!(s, Step::Send { .. })),
            "{steps:?}"
        );
        let ra4 = remote(&a2, "r-a", "2", 300);
        let steps = plan(&link, &[a3.clone(), b.clone()], &[ra4, rb.clone()], true);
        assert!(
            steps.iter().any(|s| matches!(s, Step::Take { .. })),
            "{steps:?}"
        );
        // Deleted in the mailbox: trashed here; deleted in Cleis: deleted there.
        let steps = plan(
            &link,
            &[a.clone(), b.clone()],
            std::slice::from_ref(&ra),
            true,
        );
        assert!(steps.contains(&Step::Trash { id: b.id }));
        let steps = plan(&link, &[a.clone()], &[ra.clone(), rb.clone()], true);
        assert!(steps.contains(&Step::Delete {
            remote: "r-b".into()
        }));
        // Read only: deleted in Cleis, it comes back.
        let steps = plan(&link, &[a.clone()], &[ra.clone(), rb.clone()], false);
        assert!(
            steps
                .iter()
                .any(|s| matches!(s, Step::Add { remote, .. } if remote == "r-b"))
        );
    }

    fn remote_of(id: &str, c: &Contact) -> Remote {
        Remote {
            id: id.into(),
            stamp: "1".into(),
            modified: 0,
            contact: c.clone(),
            groups: vec![],
            labels: false,
        }
    }

    fn person(space: SpaceId, given: &str, email: &str) -> Contact {
        let mut c = Contact::new(space);
        c.given = given.into();
        c.family = "Example".into();
        c.emails.push(Labeled::new("Work", email.into()));
        c
    }

    /// D-306: links lost (record put back, sync cut short): the same people on both sides are
    /// linked again, nothing is made twice.
    #[test]
    fn lost_links_never_make_copies() {
        let sp = SpaceId::new();
        let a = person(sp, "Ana", "ana@example-studio.com");
        let b = person(sp, "Ben", "ben@example-studio.com");
        let remotes = vec![remote_of("ra", &a), remote_of("rb", &b)];
        let link = FolderLink {
            space: sp,
            ..Default::default()
        };
        let steps = plan(&link, &[a.clone(), b.clone()], &remotes, true);
        assert!(
            steps
                .iter()
                .all(|s| !matches!(s, Step::Create { .. } | Step::Add { .. })),
            "{steps:?}"
        );
        let kept: Vec<_> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Keep {
                    id,
                    linked: Some(l),
                } => Some((*id, l.remote.clone())),
                _ => None,
            })
            .collect();
        assert!(kept.contains(&(a.id, "ra".into())) && kept.contains(&(b.id, "rb".into())));
    }

    /// D-306: a copy of a contact already linked, on either side, is neither sent nor brought
    /// back; copies already in the mailbox come in once.
    #[test]
    fn copies_stay_where_they_are() {
        let sp = SpaceId::new();
        let a = person(sp, "Ana", "ana@example-studio.com");
        let mut copy = a.clone();
        copy.id = ContactId::new();
        let mut link = FolderLink {
            space: sp,
            ..Default::default()
        };
        link.links.insert(
            a.id,
            Linked {
                remote: "ra".into(),
                stamp: "1".into(),
                local: a.updated,
            },
        );
        let remotes = vec![
            remote_of("ra", &a),
            remote_of("ra2", &a),
            remote_of("ra3", &a),
        ];
        let steps = plan(&link, &[a.clone(), copy.clone()], &remotes, true);
        // The local copy pairs with one remote copy; the other remote copy is left alone.
        assert!(!steps.iter().any(|s| matches!(s, Step::Create { .. })));
        assert!(
            !steps.iter().any(|s| matches!(s, Step::Add { .. })),
            "{steps:?}"
        );
        // Unlinked copies in the mailbox, nobody in Cleis: one brought in.
        let empty = FolderLink {
            space: sp,
            ..Default::default()
        };
        let b = person(sp, "Ben", "ben@example-studio.com");
        let steps = plan(
            &empty,
            &[],
            &[remote_of("b1", &b), remote_of("b2", &b)],
            true,
        );
        assert_eq!(
            steps
                .iter()
                .filter(|s| matches!(s, Step::Add { .. }))
                .count(),
            1
        );
    }

    /// D-306: at most MAX_MADE_PER_SYNC made per side and sync; many erased at once stops.
    #[test]
    fn rounds_and_mass_erasing() {
        let sp = SpaceId::new();
        let locals: Vec<Contact> = (0..MAX_MADE_PER_SYNC + 50)
            .map(|i| person(sp, &format!("P{i}"), &format!("p{i}@example-studio.com")))
            .collect();
        let empty = FolderLink {
            space: sp,
            ..Default::default()
        };
        let steps = plan(&empty, &locals, &[], true);
        assert_eq!(
            steps
                .iter()
                .filter(|s| matches!(s, Step::Create { .. }))
                .count(),
            MAX_MADE_PER_SYNC
        );
        let mut link = empty.clone();
        let remotes: Vec<Remote> = locals
            .iter()
            .take(20)
            .enumerate()
            .map(|(i, c)| {
                link.links.insert(
                    c.id,
                    Linked {
                        remote: format!("r{i}"),
                        stamp: "1".into(),
                        local: c.updated,
                    },
                );
                remote_of(&format!("r{i}"), c)
            })
            .collect();
        // The 20 contacts missing from what was read of Cleis: 20 deletions, refused.
        let steps = plan(&link, &[], &remotes, true);
        assert!(erases_too_many(&link, &steps));
        let steps = plan(&link, &locals[..20], &remotes, true);
        assert!(!erases_too_many(&link, &steps));
    }

    #[test]
    fn identity_ties_name_and_mail_or_phone() {
        let sp = SpaceId::new();
        let a = person(sp, "Ana", "ANA@example-studio.com");
        let b = person(sp, "Ana", "ana@example-studio.com");
        assert_eq!(identity(&a), identity(&b));
        let mut p = Contact::new(sp);
        p.given = "Joe".into();
        p.phones
            .push(Labeled::new("Mobile", "+33 6 99 00 00 12".into()));
        let mut q = p.clone();
        q.phones[0].value = "06 99 00 00 12".into();
        assert_eq!(identity(&p), identity(&q));
        assert_eq!(identity(&Contact::new(sp)), None);
    }
}
