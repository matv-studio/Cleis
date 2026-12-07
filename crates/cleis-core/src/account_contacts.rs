//! Contacts read from an account (mockup 66f, 07/12/2026): Outlook's (Microsoft Graph
//! `/me/contacts`) or Google's (People API `people/me/connections`), turned into vCards that
//! the usual import reads. Read once and added, never written back.

use serde_json::Value;

/// One contact of an account, as much as Cleis keeps of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountContact {
    pub name: String,
    pub given: String,
    pub family: String,
    pub emails: Vec<String>,
    /// (kind, number): kind `cell`, `work`, `home` or empty.
    pub phones: Vec<(String, String)>,
    pub company: String,
    pub title: String,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_owned()
}

/// One page of Graph's `/me/contacts`.
pub fn from_graph(v: &Value) -> Vec<AccountContact> {
    let mut out = vec![];
    for c in v["value"].as_array().into_iter().flatten() {
        let mut a = AccountContact {
            name: s(&c["displayName"]),
            given: s(&c["givenName"]),
            family: s(&c["surname"]),
            company: s(&c["companyName"]),
            title: s(&c["jobTitle"]),
            ..Default::default()
        };
        for e in c["emailAddresses"].as_array().into_iter().flatten() {
            let m = s(&e["address"]);
            if !m.is_empty() {
                a.emails.push(m);
            }
        }
        let m = s(&c["mobilePhone"]);
        if !m.is_empty() {
            a.phones.push(("cell".into(), m));
        }
        for (field, kind) in [("businessPhones", "work"), ("homePhones", "home")] {
            for p in c[field].as_array().into_iter().flatten() {
                let n = s(p);
                if !n.is_empty() {
                    a.phones.push((kind.into(), n));
                }
            }
        }
        if !a.is_empty() {
            out.push(a);
        }
    }
    out
}

/// One page of the People API's `people/me/connections`.
pub fn from_people(v: &Value) -> Vec<AccountContact> {
    let mut out = vec![];
    for c in v["connections"].as_array().into_iter().flatten() {
        let n = &c["names"][0];
        let o = &c["organizations"][0];
        let mut a = AccountContact {
            name: s(&n["displayName"]),
            given: s(&n["givenName"]),
            family: s(&n["familyName"]),
            company: s(&o["name"]),
            title: s(&o["title"]),
            ..Default::default()
        };
        for e in c["emailAddresses"].as_array().into_iter().flatten() {
            let m = s(&e["value"]);
            if !m.is_empty() {
                a.emails.push(m);
            }
        }
        for p in c["phoneNumbers"].as_array().into_iter().flatten() {
            let num = s(&p["value"]);
            let kind = match s(&p["type"]).as_str() {
                "mobile" => "cell",
                "work" => "work",
                "home" => "home",
                _ => "",
            };
            if !num.is_empty() {
                a.phones.push((kind.into(), num));
            }
        }
        if !a.is_empty() {
            out.push(a);
        }
    }
    out
}

impl AccountContact {
    fn is_empty(&self) -> bool {
        self.name.is_empty()
            && self.given.is_empty()
            && self.family.is_empty()
            && self.emails.is_empty()
            && self.phones.is_empty()
    }
}

/// vCard 3.0 text escaping (RFC 2426 § 4: backslash, comma, semicolon, new line).
fn esc(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace('\n', "\\n")
}

/// The contacts as one vCard file, for `vcard::parse_into`.
pub fn to_vcard(list: &[AccountContact]) -> String {
    let mut out = String::new();
    for c in list {
        let full = if c.name.is_empty() {
            format!("{} {}", c.given, c.family).trim().to_owned()
        } else {
            c.name.clone()
        };
        let full = if full.is_empty() {
            c.emails.first().cloned().unwrap_or_default()
        } else {
            full
        };
        out.push_str("BEGIN:VCARD\r\nVERSION:3.0\r\n");
        out.push_str(&format!("FN:{}\r\n", esc(&full)));
        out.push_str(&format!("N:{};{};;;\r\n", esc(&c.family), esc(&c.given)));
        for e in &c.emails {
            out.push_str(&format!("EMAIL;TYPE=INTERNET:{}\r\n", esc(e)));
        }
        for (k, n) in &c.phones {
            if k.is_empty() {
                out.push_str(&format!("TEL:{}\r\n", esc(n)));
            } else {
                out.push_str(&format!("TEL;TYPE={}:{}\r\n", k.to_uppercase(), esc(n)));
            }
        }
        if !c.company.is_empty() {
            out.push_str(&format!("ORG:{}\r\n", esc(&c.company)));
        }
        if !c.title.is_empty() {
            out.push_str(&format!("TITLE:{}\r\n", esc(&c.title)));
        }
        out.push_str("END:VCARD\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_and_people_read_and_written_as_vcards() {
        let g = serde_json::json!({ "value": [{
            "displayName": "Ines Moreau", "givenName": "Ines", "surname": "Moreau",
            "emailAddresses": [{"address": "ines@example-client.com"}],
            "mobilePhone": "+33 6 99 00 00 01", "businessPhones": ["+33 1 99 00 00 02"],
            "homePhones": [], "companyName": "Example Client", "jobTitle": "Producer"
        }, { "displayName": "" }]});
        let a = from_graph(&g);
        assert_eq!(a.len(), 1, "an empty contact is left out");
        assert_eq!(a[0].phones.len(), 2);
        let p = serde_json::json!({ "connections": [{
            "names": [{"displayName": "Hugo Bernard", "givenName": "Hugo", "familyName": "Bernard"}],
            "emailAddresses": [{"value": "hugo@example-studio.com"}],
            "phoneNumbers": [{"value": "+33 6 99 00 00 03", "type": "mobile"}],
            "organizations": [{"name": "Example Studio, Paris", "title": "Editor"}]
        }]});
        let b = from_people(&p);
        assert_eq!(
            b[0].phones,
            vec![("cell".into(), "+33 6 99 00 00 03".into())]
        );
        let v = to_vcard(&[a[0].clone(), b[0].clone()]);
        assert!(v.contains("FN:Ines Moreau\r\n"));
        assert!(v.contains("TEL;TYPE=CELL:+33 6 99 00 00 01\r\n"));
        assert!(v.contains("ORG:Example Studio\\, Paris\r\n"));
        let mut cols = vec![];
        let r = crate::vcard::parse_into(&v, crate::SpaceId::new(), &mut cols, &|s| s.to_owned());
        assert_eq!(r.contacts.len(), 2);
    }
}
