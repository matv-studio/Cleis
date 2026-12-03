//! E-mail addresses of the contacts checked (mockup 59f): the form of each address, then
//! whether its domain receives mail. Nothing is sent to anyone: the app asks the DNS once per
//! domain (MX record) and passes the answers here.

use crate::ContactId;
use crate::contact::Contact;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What a domain answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// It receives mail (an MX record, or an address the mail goes to without one).
    Ok,
    /// Not an address (two @, no domain…).
    NotAnAddress,
    /// The domain exists but receives no mail (no MX and no address, or a "null MX").
    NoMail,
    /// The domain does not exist (NXDOMAIN).
    NoDomain,
}

impl Verdict {
    /// The reason shown beside the address (English: the app translates it).
    pub fn reason(self) -> &'static str {
        match self {
            Self::Ok => "",
            Self::NotAnAddress => "Not an address",
            Self::NoMail => "The domain receives no mail",
            Self::NoDomain => "The domain no longer exists",
        }
    }
}

/// The domain of an address in a valid form (lower case), `None` when it is not one.
pub fn domain(address: &str) -> Option<String> {
    let a = address.trim();
    if a.chars().any(char::is_whitespace) || a.matches('@').count() != 1 {
        return None;
    }
    let (local, domain) = a.split_once('@')?;
    if local.is_empty() || local.len() > 64 || local.starts_with('.') || local.ends_with('.') {
        return None;
    }
    let domain = domain.trim_end_matches('.').to_lowercase();
    let labels: Vec<&str> = domain.split('.').collect();
    let label_ok = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    (labels.len() >= 2 && domain.len() <= 253 && labels.iter().all(label_ok)).then_some(domain)
}

/// An address to look at: its contact, its place among the contact's addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub contact: ContactId,
    pub index: usize,
    pub address: String,
    pub verdict: Verdict,
}

/// The domains to ask (each once), in a stable order.
pub fn domains<'a>(contacts: impl IntoIterator<Item = &'a Contact>) -> Vec<String> {
    let set: BTreeSet<String> = contacts
        .into_iter()
        .flat_map(|c| c.emails.iter())
        .filter_map(|e| domain(&e.value))
        .collect();
    set.into_iter().collect()
}

/// The addresses that will not reach anyone: badly formed, or on a domain that answered so.
/// An address ignored (lower case) is left out; a domain not asked yet is not judged.
pub fn issues<'a>(
    contacts: impl IntoIterator<Item = &'a Contact>,
    answers: &BTreeMap<String, Verdict>,
    ignored: &BTreeSet<String>,
) -> Vec<Issue> {
    let mut out = Vec::new();
    for c in contacts {
        for (index, e) in c.emails.iter().enumerate() {
            let address = e.value.trim();
            if address.is_empty() || ignored.contains(&address.to_lowercase()) {
                continue;
            }
            let verdict = match domain(address) {
                None => Verdict::NotAnAddress,
                Some(d) => match answers.get(&d) {
                    Some(v) => *v,
                    None => continue,
                },
            };
            if verdict != Verdict::Ok {
                out.push(Issue {
                    contact: c.id,
                    index,
                    address: address.to_owned(),
                    verdict,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contact::Labeled;

    fn with(mails: &[&str]) -> Contact {
        let mut c = Contact::new(crate::SpaceId::new());
        c.emails = mails
            .iter()
            .map(|m| Labeled::new("Work", (*m).to_owned()))
            .collect();
        c
    }

    #[test]
    fn forms() {
        assert_eq!(
            domain("Ana@Example-Agency.COM").as_deref(),
            Some("example-agency.com")
        );
        assert_eq!(domain(" tom@example.org. ").as_deref(), Some("example.org"));
        for bad in [
            "ana@@example.com",
            "ana",
            "@example.com",
            "ana@example",
            "a b@example.com",
            "ana@-example.com",
            "ana@example..com",
            ".ana@example.com",
        ] {
            assert_eq!(domain(bad), None, "{bad}");
        }
    }

    #[test]
    fn issues_by_domain() {
        let a = with(&["tom@example-agency.old", "tom@example.com"]);
        let b = with(&[
            "ana@@example-agency.com",
            "noa@example-closed.fr",
            "x@unknown.example",
        ]);
        let answers = BTreeMap::from([
            ("example-agency.old".to_owned(), Verdict::NoMail),
            ("example.com".to_owned(), Verdict::Ok),
            ("example-closed.fr".to_owned(), Verdict::NoDomain),
        ]);
        assert_eq!(
            domains([&a, &b]),
            [
                "example-agency.old",
                "example-closed.fr",
                "example.com",
                "unknown.example"
            ]
        );
        let found = issues([&a, &b], &answers, &BTreeSet::new());
        let got: Vec<(&str, Verdict)> = found
            .iter()
            .map(|i| (i.address.as_str(), i.verdict))
            .collect();
        assert_eq!(
            got,
            [
                ("tom@example-agency.old", Verdict::NoMail),
                ("ana@@example-agency.com", Verdict::NotAnAddress),
                ("noa@example-closed.fr", Verdict::NoDomain),
            ]
        );
        assert_eq!(found[2].index, 1);
        let ignored = BTreeSet::from(["tom@example-agency.old".to_owned()]);
        assert_eq!(issues([&a, &b], &answers, &ignored).len(), 2);
    }
}
