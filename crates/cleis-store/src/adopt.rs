//! Two vaults made apart brought together (D-172): a computer that started on its own vault, then
//! signed in to an account holding another one. Their keys differ, so rows cannot be merged as
//! they are (`sync`): each personal record of one is opened with its key and sealed again with
//! the other's.

use crate::{Result, Vault, aad, now_ms};
use cleis_core::SpaceId;
use rusqlite::params;
use seamline_crypto::{open, seal};
use std::collections::HashMap;
use zeroize::Zeroizing;

/// The kinds a person makes in their own vault (what an empty vault has none of).
const OWN_KINDS: &[&str] = &["entry", "contact", "page", "event", "task", "blob"];

/// What an import did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub records: usize,
    /// Records of this vault replaced by an identical one of the other (`replace_identical`).
    pub replaced: usize,
}

/// What makes two records "the same" to the person: an item's name, login and first address;
/// a contact's name, company and first e-mail; an event's title and time; a task's title and day.
fn identity(kind: &str, v: &serde_json::Value) -> Option<String> {
    let s = |k: &str| v[k].as_str().unwrap_or_default().trim().to_lowercase();
    let first = |k: &str| {
        v[k].as_array()
            .and_then(|a| a.first())
            .map(|x| {
                x.as_str()
                    .or_else(|| x["value"].as_str())
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase()
            })
            .unwrap_or_default()
    };
    let key = match kind {
        "entry" => format!("{}|{}|{}", s("name"), s("username"), first("urls")),
        "contact" => format!(
            "{}|{}|{}|{}",
            s("given"),
            s("family"),
            s("company"),
            first("emails")
        ),
        "event" => format!("{}|{}|{}", s("title"), v["day"], v["start"]),
        "task" => format!("{}|{}", s("title"), v["day"]),
        _ => return None,
    };
    (!key.trim_matches('|').is_empty()).then_some(key)
}

impl Vault {
    /// Whether the person has made nothing in this vault yet (items, contacts, pages, events,
    /// tasks, files; the trash counts).
    pub fn holds_nothing(&self) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            &format!(
                "SELECT count(*) FROM records WHERE kind IN ({}) AND space IN
                   (SELECT id FROM spaces WHERE org IS NULL)",
                OWN_KINDS
                    .iter()
                    .map(|k| format!("'{k}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            [],
            |r| r.get(0),
        )?;
        Ok(n == 0)
    }

    /// The personal spaces, records and erasures of `src` added to this vault, sealed again with
    /// its keys (same ids, same dates). Its home space goes to this one's home; its folders are
    /// found here by name and kind, or made. A record both have keeps the newer copy.
    /// `replace_identical`: a record of `src` that is "the same" as one here (an item's name,
    /// login and address…) replaces it rather than being added beside it.
    pub fn import_from(&mut self, src: &Vault, replace_identical: bool) -> Result<Imported> {
        let mut out = Imported::default();
        // Spaces: home to home; the others matched by what they are, or made.
        let personal = |v: &Vault| -> Result<Vec<SpaceId>> {
            let mut st = v
                .conn
                .prepare("SELECT id FROM spaces WHERE org IS NULL ORDER BY ord")?;
            let ids = st
                .query_map([], |r| r.get::<_, String>(0))?
                .filter_map(|x| x.ok())
                .filter_map(|x| x.parse().ok().map(SpaceId))
                .collect();
            Ok(ids)
        };
        let src_spaces = src.spaces()?;
        let mine = self.spaces()?;
        let own = personal(self)?;
        let mut map: HashMap<SpaceId, SpaceId> = HashMap::new();
        map.insert(src.home_space(), self.home_space());
        for id in personal(src)? {
            if map.contains_key(&id) {
                continue;
            }
            let Some(info) = src_spaces.iter().find(|s| s.id == id) else {
                continue;
            };
            let same = mine.iter().find(|m| {
                own.contains(&m.id)
                    && !map.values().any(|v| *v == m.id)
                    && m.name == info.name
                    && m.kind == info.kind
                    && m.for_contacts == info.for_contacts
                    && m.unfiled == info.unfiled
                    && m.calendar == info.calendar
            });
            let to = match same {
                Some(m) => m.id,
                None => {
                    let to =
                        self.create_space(&info.name, info.kind, info.mode, info.for_contacts)?;
                    if info.icon.is_some() {
                        self.set_space_icon(to, info.icon.as_deref())?;
                    }
                    if info.calendar {
                        self.mark_calendar(to)?;
                    }
                    to
                }
            };
            map.insert(id, to);
        }
        // "The same" records already here, by kind.
        let mut here: HashMap<(String, String), String> = HashMap::new();
        if replace_identical {
            for kind in ["entry", "contact", "event", "task"] {
                let mut st = self.conn.prepare(
                    "SELECT id, space, sealed FROM records WHERE kind = ?1 AND deleted IS NULL",
                )?;
                let rows: Vec<(String, String, Vec<u8>)> = st
                    .query_map([kind], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .filter_map(|x| x.ok())
                    .collect();
                for (id, space, sealed) in rows {
                    let Ok(sid) = space.parse().map(SpaceId) else {
                        continue;
                    };
                    let Ok(key) = self.key(sid) else { continue };
                    let Ok(plain) = open(key, &aad(kind, &id, &sid), &sealed) else {
                        continue;
                    };
                    let plain = Zeroizing::new(plain);
                    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&plain)
                        && let Some(k) = identity(kind, &v)
                    {
                        here.insert((kind.to_owned(), k), id);
                    }
                }
            }
        }
        let mut st = src.conn.prepare(
            "SELECT kind, id, space, sealed, updated, deleted, changed FROM records
             WHERE space IN (SELECT id FROM spaces WHERE org IS NULL)",
        )?;
        type Row = (String, String, String, Vec<u8>, i64, Option<i64>, i64);
        let rows: Vec<Row> = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })?
            .filter_map(|x| x.ok())
            .collect();
        let tx = self.conn.unchecked_transaction()?;
        for (kind, id, space, sealed, updated, deleted, changed) in rows {
            let Ok(from) = space.parse().map(SpaceId) else {
                continue;
            };
            let Some(&to) = map.get(&from) else { continue };
            let key = src.key(from)?;
            let mut plain = Zeroizing::new(open(key, &aad(&kind, &id, &from), &sealed)?);
            // Records that name their space carry the new one.
            if from != to
                && let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&plain)
                && v.get("space").and_then(|s| s.as_str()) == Some(from.to_string().as_str())
            {
                v["space"] = serde_json::Value::String(to.to_string());
                plain = Zeroizing::new(serde_json::to_vec(&v)?);
            }
            if replace_identical
                && deleted.is_none()
                && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&plain)
                && let Some(k) = identity(&kind, &v)
                && let Some(old) = here.remove(&(kind.clone(), k))
                && old != id
            {
                self.conn.execute(
                    "DELETE FROM main.records WHERE kind = ?1 AND id = ?2",
                    params![kind, old],
                )?;
                self.conn.execute(
                    "INSERT INTO main.purged(kind, id, at, space, sent) VALUES (?1, ?2, ?3, NULL, 1)
                     ON CONFLICT(kind, id) DO UPDATE SET at = excluded.at",
                    params![kind, old, now_ms()],
                )?;
                out.replaced += 1;
            }
            let resealed = seal(self.key(to)?, &aad(&kind, &id, &to), &plain)?;
            let n = self.conn.execute(
                "INSERT INTO main.records(kind, id, space, sealed, rev, updated, deleted, changed)
                   VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7)
                 ON CONFLICT(kind, id) DO UPDATE SET space = excluded.space,
                   sealed = excluded.sealed, rev = records.rev + 1, updated = excluded.updated,
                   deleted = excluded.deleted, changed = excluded.changed
                 WHERE excluded.changed > records.changed",
                params![
                    kind,
                    id,
                    to.to_string(),
                    resealed,
                    updated,
                    deleted,
                    changed.max(1)
                ],
            )?;
            out.records += n;
        }
        // What was erased there stays erased here.
        let mut st = src.conn.prepare("SELECT kind, id, at FROM purged")?;
        let purged: Vec<(String, String, i64)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .filter_map(|x| x.ok())
            .collect();
        for (kind, id, at) in purged {
            self.conn.execute(
                "INSERT INTO main.purged(kind, id, at, space, sent) VALUES (?1, ?2, ?3, NULL, 1)
                 ON CONFLICT(kind, id) DO NOTHING",
                params![kind, id, at],
            )?;
        }
        tx.commit()?;
        // D-296: the pieces taken in go to the Stack folder.
        self.externalize_blobs()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use crate::Vault;
    use cleis_core::{Contact, Entry};
    use seamline_crypto::KdfParams;

    #[test]
    fn two_vaults_brought_together() {
        let d = tempfile::tempdir().unwrap();
        let mut online = Vault::create(
            &d.path().join("o.cleis"),
            "pw one",
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        let mut local = Vault::create(
            &d.path().join("l.cleis"),
            "pw two",
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        assert!(online.holds_nothing().unwrap());
        let mut gh = Entry::new(online.home_space(), "GitHub");
        gh.username = "lea".into();
        gh.password = "old".into();
        online.put_entry(&gh).unwrap();
        online
            .put_contact(&Contact::person(online.home_space(), "Camille", "Dubois"))
            .unwrap();
        assert!(!online.holds_nothing().unwrap());
        // Made on this computer: the same login (newer password), a new item, a folder.
        let mut gh2 = Entry::new(local.home_space(), "GitHub");
        gh2.username = "lea".into();
        gh2.password = "new".into();
        local.put_entry(&gh2).unwrap();
        let folder = local
            .create_space(
                "Bank",
                crate::SpaceKind::Personal,
                crate::EncryptionMode::EndToEnd,
                false,
            )
            .unwrap();
        local
            .put_entry(&Entry::new(folder, "Example Bank"))
            .unwrap();

        // Merge, both kept.
        let mut both = Vault::create(
            &d.path().join("b.cleis"),
            "pw one",
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        let mut gh_b = gh.clone();
        gh_b.space = both.home_space();
        both.put_entry(&gh_b).unwrap();
        let r = both.import_from(&local, false).unwrap();
        assert_eq!(r.replaced, 0);
        assert_eq!(both.entries().unwrap().len(), 3);
        let bank = both
            .entries()
            .unwrap()
            .into_iter()
            .find(|e| e.name == "Example Bank")
            .unwrap();
        assert_ne!(bank.space, both.home_space());
        assert!(
            both.spaces()
                .unwrap()
                .iter()
                .any(|s| s.name == "Bank" && s.id == bank.space)
        );

        // Merge, the identical one replaced by this computer's.
        let r = online.import_from(&local, true).unwrap();
        assert_eq!(r.replaced, 1);
        let es = online.entries().unwrap();
        assert_eq!(es.len(), 2, "{es:?}");
        assert_eq!(
            es.iter().find(|e| e.name == "GitHub").unwrap().password,
            "new"
        );
        assert_eq!(online.contacts().unwrap().len(), 1);
        // Reopened with its own password: still its keys, everything opens.
        let path = d.path().join("o.cleis");
        drop(online);
        let again = crate::LockedVault::open(&path)
            .unwrap()
            .unlock("pw one")
            .unwrap();
        assert_eq!(again.entries().unwrap().len(), 2);
    }
}
