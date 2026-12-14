//! Cleis domain model. Pure logic, no I/O: everything here is unit-tested and shared by
//! the desktop app, the server and the command-line tools.

#![forbid(unsafe_code)]

pub mod account_contacts;
pub mod autofill;
pub mod billing;
pub mod code;
pub mod column;
pub mod contact;
pub mod contact_edit;
pub mod dedupe;
pub mod device;
pub mod edit;
pub mod email_check;
pub mod entry;
pub mod formula;
pub mod generator;
pub mod health;
pub mod ics;
pub mod ids;
pub mod import_contacts;
pub mod import_csv;
pub mod import_html;
pub mod import_json;
pub mod import_notion;
pub mod import_xml;
pub mod inline;
pub mod journal;
pub mod library;
pub mod mailbox;
pub mod money;
pub mod office;
pub mod open_code;
pub mod org;
pub mod outside;
pub mod phone;
pub mod pwned;
pub mod settings;
pub mod templates;
pub mod text;
pub mod totp;
pub mod vcard;
pub mod web;
pub mod work;

/// The kinds of sealed records an organization's server keeps and its members exchange (D-148:
/// events, tasks, the answers, groups and published calendars since 0.3.0).
pub const RECORD_KINDS: &[&str] = &[
    "entry",
    "contact",
    "event",
    "task",
    "reply",
    "group",
    "mirror",
    "page",
    "blob",
    // An organization's contact type and its fields (D-161; retired 14/12/2026: still
    // accepted, so an older app's sync is not refused, and read once to keep its fields).
    "ctype", // A calendar link for everyone of an organization (mockup 59h).
    "osub",
    // An organization's mailbox of contacts (mockup 69d), in its admins' space.
    "mbox", // The colours of an organization's contact labels (10/12/2026).
    "clabel",
    // Billing (lot 70, D-245): settings, catalog, costs, quotes, invoices, purchases, projects,
    // the figures shared by an admin.
    "bset",
    "brates",
    "bcosts",
    "bquote",
    "binvoice",
    "bpurchase",
    "bproj",
    "bshared",
    "bspace",
];

/// D-251: Reelin, an app of the same organization, keeps its own kinds, all named `r.` then
/// 1 to 32 lower-case letters or `_`; the server and the vault carry them sealed like the
/// others, and Cleis shows none of them.
pub fn is_record_kind(kind: &str) -> bool {
    RECORD_KINDS.contains(&kind)
        || kind.strip_prefix("r.").is_some_and(|k| {
            !k.is_empty() && k.len() <= 32 && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        })
}

pub use column::{ColumnDef, ColumnKind, ColumnScope, Value};
pub use contact::{Address, Contact, Labeled, PartialDate};
pub use entry::{Entry, LinkedApp, SignIn, Subscription};
pub use ids::{
    ColumnId, ContactId, EntryId, EventId, GroupId, MemberId, PageId, SpaceId, TaskId, now,
};
pub use money::{Money, Period};
pub use work::{Event, Task};

#[cfg(test)]
mod kind_tests {
    #[test]
    fn reelin_kinds() {
        assert!(super::is_record_kind("entry"));
        assert!(super::is_record_kind("r.lead"));
        assert!(super::is_record_kind("r.mail_link"));
        assert!(!super::is_record_kind("r."));
        assert!(!super::is_record_kind("r.Lead"));
        assert!(!super::is_record_kind("r.lead-1"));
        assert!(!super::is_record_kind(&format!("r.{}", "a".repeat(33))));
        assert!(!super::is_record_kind("x.lead"));
    }
}
