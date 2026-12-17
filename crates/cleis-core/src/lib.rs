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
pub mod import_contacts;
pub mod import_csv;
pub mod import_html;
pub mod import_json;
pub mod import_notion;
pub mod import_xml;
pub mod inline;
pub mod library;
pub mod mailbox;
pub mod md_merge;
pub mod money;
pub mod office;
pub mod open_code;
pub mod outside;
pub mod phone;
pub mod pwned;
pub mod settings;
pub mod templates;
pub mod text;
pub mod vcard;
pub mod web;
pub mod work;

// D-257: the shared formats (organization API, signed journal, ids, TOTP, record kinds) are
// Seamline's; re-exported so `cleis_core::org::…` and the others keep their paths.
pub use seamline_proto::{RECORD_KINDS, ids, is_record_kind, journal, org, totp};

pub use column::{ColumnDef, ColumnKind, ColumnScope, Value};
pub use contact::{Address, Contact, Labeled, PartialDate};
pub use entry::{Entry, LinkedApp, SignIn, Subscription};
pub use ids::{
    ColumnId, ContactId, EntryId, EventId, GroupId, MemberId, PageId, SpaceId, TaskId, now,
};
pub use money::{Money, Period};
pub use work::{Event, Task};
