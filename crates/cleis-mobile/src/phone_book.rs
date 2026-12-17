//! Import from the phone's address book (78l, D-295): Contacts › Show › Import from the phone.
//! Android's leave to read the contacts is asked; the people read (`phoneContacts`: name,
//! numbers, e-mails, company, job title) become Cleis contacts in the person's own space, except
//! those Cleis has already (the same name, or a number or an e-mail in common).

use crate::app::{MobileApp, Phase};
use crate::i18n::tr;
use cleis_core::SpaceId;
use cleis_core::contact::{Contact, Labeled};
use cleis_core::text::fold;
use gpui_kit::Context;
use std::time::Duration;

fn labeled(v: &str, label: &str) -> Labeled<String> {
    Labeled {
        label: label.into(),
        value: v.into(),
        preferred: false,
    }
}

/// The contacts to add (none Cleis has already).
pub fn new_contacts(json: &str, have: &[Contact], space: SpaceId) -> Vec<Contact> {
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(json) else {
        return vec![];
    };
    let mut names: Vec<String> = have.iter().map(|c| fold(&c.display_name())).collect();
    let mut numbers: Vec<String> = have
        .iter()
        .flat_map(|c| c.phones.iter().map(|p| crate::kept::digits(&p.value)))
        .filter(|d| d.len() >= 6)
        .collect();
    let mut mails: Vec<String> = have
        .iter()
        .flat_map(|c| c.emails.iter().map(|e| fold(&e.value)))
        .collect();
    let mut out = vec![];
    for o in list {
        let name = o["name"].as_str().unwrap_or_default().trim().to_owned();
        if name.is_empty() {
            continue;
        }
        let strs = |k: &str| -> Vec<String> {
            o[k].as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        };
        let (phones, emails) = (strs("phones"), strs("emails"));
        let known = names.contains(&fold(&name))
            || phones.iter().any(|p| {
                let d = crate::kept::digits(p);
                d.len() >= 6 && numbers.contains(&d)
            })
            || emails.iter().any(|e| mails.contains(&fold(e)));
        if known {
            continue;
        }
        let mut c = Contact::new(space);
        match name.rsplit_once(' ') {
            Some((given, family)) => {
                c.given = given.into();
                c.family = family.into();
            }
            None => c.given = name.clone(),
        }
        c.company = o["company"].as_str().unwrap_or_default().into();
        c.job_title = o["title"].as_str().unwrap_or_default().into();
        let mut seen = vec![];
        for p in &phones {
            let d = crate::kept::digits(p);
            if !seen.contains(&d) {
                seen.push(d.clone());
                numbers.push(d);
                c.phones.push(labeled(p, "mobile"));
            }
        }
        for e in &emails {
            mails.push(fold(e));
            c.emails.push(labeled(e, "home"));
        }
        names.push(fold(&name));
        out.push(c);
    }
    out
}

impl MobileApp {
    /// Contacts › Show › Import from the phone.
    pub fn import_phone_book(&mut self, cx: &mut Context<Self>) {
        const LEAVE: &str = "android.permission.READ_CONTACTS";
        let Some(answer) = self.java.call("permission", &[LEAVE]) else {
            return;
        };
        if let Some(s) = self.session() {
            s.sheet = None;
        }
        cx.notify();
        let java = self.java.clone();
        cx.spawn(async move |this, cx| {
            // The system's question is answered first (a minute at most).
            if answer != "yes" {
                let mut allowed = false;
                for _ in 0..120 {
                    cx.background_executor()
                        .timer(Duration::from_millis(500))
                        .await;
                    if java.call("permitted", &[LEAVE]).as_deref() == Some("yes") {
                        allowed = true;
                        break;
                    }
                }
                if !allowed {
                    return;
                }
            }
            let json = cx
                .background_executor()
                .spawn(async move { java.call("phoneContacts", &[]) })
                .await;
            this.update(cx, |this, cx| {
                this.phone_book_read(json.unwrap_or_default(), cx)
            })
            .ok();
        })
        .detach();
    }

    pub fn phone_book_read(&mut self, json: String, cx: &mut Context<Self>) {
        let Phase::Main(s) = &mut self.phase else {
            return;
        };
        let space = s
            .contact_spaces
            .iter()
            .find(|(sp, _)| crate::item::org_of(s, *sp).is_none())
            .map_or_else(|| s.vault.home_space(), |(sp, _)| *sp);
        let add = new_contacts(&json, &s.contacts, space);
        let mut n = 0;
        for c in add {
            if s.vault.put_contact(&c).is_ok() {
                s.contacts.push(c);
                n += 1;
            }
        }
        s.contacts
            .sort_by_key(|c| cleis_core::text::fold(&c.display_name()));
        s.dirty |= n > 0;
        s.toast = Some(if n == 0 {
            tr("Nothing new in the phone's contacts").into()
        } else {
            crate::i18n::plural(n, "contact imported", "contacts imported").into()
        });
        self.keep_lists();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_people_are_left_out() {
        let space = SpaceId::new();
        let mut have = Contact::new(space);
        have.given = "Hugo".into();
        have.family = "Example".into();
        have.phones.push(labeled("+33 6 99 00 11 22", "mobile"));
        let json = r#"[
            {"name":"Hugo Example","phones":[],"emails":[]},
            {"name":"H. Example","phones":["06 99 00 11 22"],"emails":[]},
            {"name":"Ines Example","phones":["06 99 00 33 44","+33 6 99 00 33 44"],"emails":["ines@example-studio.com"],"company":"Example Studio","title":"Editor"},
            {"name":"","phones":["06 99 00 55 66"],"emails":[]}
        ]"#;
        let add = new_contacts(json, &[have], space);
        assert_eq!(add.len(), 1);
        let c = &add[0];
        assert_eq!((c.given.as_str(), c.family.as_str()), ("Ines", "Example"));
        assert_eq!(c.phones.len(), 1, "the same number twice kept once");
        assert_eq!(c.company, "Example Studio");
        assert_eq!(c.job_title, "Editor");
    }
}
