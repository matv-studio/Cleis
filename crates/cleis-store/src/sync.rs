//! Keeping two copies of the same vault in step (D-50): this device's file and a copy in a sync
//! place (a folder kept by OneDrive, Google Drive, Dropbox or a NAS; later GitHub, SFTP).
//!
//! The merge works on sealed rows and never decrypts them: each record, space and setting keeps
//! the copy changed last (`changed`, milliseconds), and records erased for good on either side
//! stay erased (`purged`). Both copies hold the same account keys, so every row opens on both.
//! The merged file then replaces the other copy in one step (written beside it, then renamed).

use crate::{Result, StoreError, Vault, meta_get, meta_set};
use rusqlite::OptionalExtension;
use rusqlite::{Connection, params};
use std::path::Path;

/// What a sync did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Rows taken from the other copy.
    pub received: usize,
    /// Rows the other copy did not have, or had older.
    pub sent: usize,
    /// The other copy did not exist yet: it was created.
    pub created: bool,
}

/// What a sync place leaves out (01/12/2026): kinds of records not kept there (the Library's
/// files, say), and when that was chosen (milliseconds). The choice is written in the place's
/// file too, so every computer syncing with it keeps the same: the newer choice wins.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub kinds: Vec<String>,
    pub at: i64,
}

impl LeftOut {
    fn read(conn: &Connection) -> Result<Self> {
        let kinds = meta_get(conn, "left_out")?
            .map(|v| String::from_utf8_lossy(&v).into_owned())
            .unwrap_or_default();
        let at = meta_get(conn, "left_out_at")?
            .and_then(|b| b.try_into().ok())
            .map(i64::from_be_bytes)
            .unwrap_or(0);
        Ok(LeftOut {
            kinds: kinds
                .split(',')
                .filter(|k| !k.is_empty())
                .map(str::to_owned)
                .collect(),
            at,
        })
    }

    /// The same kinds, whatever their order.
    fn same(&self, other: &LeftOut) -> bool {
        let mut a = self.kinds.clone();
        let mut b = other.kinds.clone();
        a.sort();
        b.sort();
        a == b
    }
}

/// `?, ?, ?` for an `IN (…)` of `n` values (never empty: `NULL` matches nothing).
fn marks(n: usize) -> String {
    if n == 0 {
        "NULL".into()
    } else {
        vec!["?"; n].join(", ")
    }
}

fn count(conn: &Connection, sql: &str) -> Result<usize> {
    Ok(conn.query_row(sql, [], |r| r.get::<_, i64>(0))? as usize)
}

/// Rows of these kinds in a copy (organization spaces aside: never in a personal copy).
fn count_kinds(conn: &Connection, kinds: &[String]) -> Result<usize> {
    if kinds.is_empty() {
        return Ok(0);
    }
    Ok(conn.query_row(
        &format!(
            "SELECT count(*) FROM records WHERE kind IN ({})",
            marks(kinds.len())
        ),
        rusqlite::params_from_iter(kinds.iter()),
        |r| r.get::<_, i64>(0),
    )? as usize)
}

impl Vault {
    /// Path of this vault's file.
    pub fn path(&self) -> Option<std::path::PathBuf> {
        self.conn.path().map(std::path::PathBuf::from)
    }

    /// Writes a consistent copy of the vault to `dest` (backups, first copy in a sync place). The
    /// copy is made beside `dest` and renamed, so `dest` is never half written.
    pub fn copy_to(&self, dest: &Path) -> Result<()> {
        self.copy_to_leaving(dest, None)
    }

    /// [`Vault::copy_to`] for a sync place that leaves some kinds out: they are taken out of the
    /// copy, and the choice written in it.
    pub fn copy_to_leaving(&self, dest: &Path, left: Option<&LeftOut>) -> Result<()> {
        let tmp = dest.with_extension(format!("part-{}", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        self.conn
            .execute("VACUUM INTO ?1", [tmp.to_string_lossy().as_ref()])?;
        // Organization spaces live on their server, not in personal copies (D-59).
        let stripped = (|| -> Result<()> {
            let c = Connection::open(&tmp)?;
            c.pragma_update(None, "secure_delete", "ON")?;
            c.execute_batch(
                "DELETE FROM records WHERE space IN (SELECT id FROM spaces WHERE org IS NOT NULL);
                 DELETE FROM purged WHERE space IN (SELECT id FROM spaces WHERE org IS NOT NULL);
                 DELETE FROM spaces WHERE org IS NOT NULL;
                 DELETE FROM meta WHERE key LIKE 'org_seq:%';
                 DELETE FROM merges;",
            )?;
            if let Some(l) = left {
                c.execute(
                    &format!(
                        "DELETE FROM records WHERE kind IN ({})",
                        marks(l.kinds.len())
                    ),
                    rusqlite::params_from_iter(l.kinds.iter()),
                )?;
                meta_set(&c, "left_out", l.kinds.join(",").as_bytes())?;
                meta_set(&c, "left_out_at", &l.at.to_be_bytes())?;
            }
            c.execute_batch("VACUUM;")?;
            Ok(())
        })();
        if let Err(e) = stripped {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        std::fs::rename(&tmp, dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            StoreError::Io(e.to_string())
        })
    }

    /// Merges this vault with the copy at `other`, then writes the result to both.
    pub fn sync_with(&mut self, other: &Path) -> Result<SyncReport> {
        Ok(self.sync_with_leaving(other, &LeftOut::default())?.0)
    }

    /// [`Vault::sync_with`] with a place that leaves some kinds out (`mine`: this computer's
    /// choice for it). The newer of this choice and the one written in the place is kept, given
    /// back; the kinds left out are neither taken from the place nor written to it. Rows the
    /// place held of a kind now left out count as sent (the place must be written again).
    pub fn sync_with_leaving(
        &mut self,
        other: &Path,
        mine: &LeftOut,
    ) -> Result<(SyncReport, LeftOut)> {
        if !other.exists() {
            if let Some(dir) = other.parent() {
                std::fs::create_dir_all(dir).map_err(|e| StoreError::Io(e.to_string()))?;
            }
            self.copy_to_leaving(other, Some(mine))?;
            return Ok((
                SyncReport {
                    created: true,
                    ..Default::default()
                },
                mine.clone(),
            ));
        }
        // Work on a private copy of the other file: the sync tool may rewrite it meanwhile.
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let snapshot = std::env::temp_dir().join(format!(
            "cleis-sync-{}-{}-{}.db",
            std::process::id(),
            crate::now_ms(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::copy(other, &snapshot).map_err(|e| StoreError::Io(e.to_string()))?;
        let result = (|| -> Result<(SyncReport, LeftOut)> {
            let (theirs, held) = {
                let o = Connection::open(&snapshot)?;
                let theirs = LeftOut::read(&o)?;
                let chosen = if theirs.at > mine.at { &theirs } else { mine };
                let held = count_kinds(&o, &chosen.kinds)?;
                (theirs, held)
            };
            let chosen = if theirs.at > mine.at {
                theirs.clone()
            } else {
                mine.clone()
            };
            let mut report = self.merge_from(&snapshot, &chosen.kinds)?;
            report.sent += held;
            if !theirs.same(&chosen) && report.sent == 0 {
                report.sent = 1;
            }
            Ok((report, chosen))
        })();
        let _ = std::fs::remove_file(&snapshot);
        let (report, chosen) = result?;
        self.copy_to_leaving(other, Some(&chosen))?;
        Ok((report, chosen))
    }

    fn merge_from(&mut self, snapshot: &Path, left: &[String]) -> Result<SyncReport> {
        {
            let o = crate::LockedVault::open(snapshot)?;
            let theirs = meta_get(&o.conn, "account_public")?;
            if theirs.is_none() || theirs != meta_get(&self.conn, "account_public")? {
                return Err(StoreError::OtherVault);
            }
        }
        let c = &self.conn;
        c.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS left_out (kind TEXT PRIMARY KEY);
             DELETE FROM temp.left_out;",
        )?;
        for k in left {
            c.execute("INSERT OR IGNORE INTO temp.left_out(kind) VALUES (?1)", [k])?;
        }
        c.execute(
            "ATTACH DATABASE ?1 AS o",
            [snapshot.to_string_lossy().as_ref()],
        )?;
        let r = (|| -> Result<SyncReport> {
            let tx = c.unchecked_transaction()?;
            let sent = count(
                c,
                "SELECT
                   (SELECT count(*) FROM main.records m LEFT JOIN o.records t USING (kind, id)
                      WHERE (t.id IS NULL OR m.changed > t.changed)
                        AND m.kind NOT IN (SELECT kind FROM temp.left_out)
                        AND m.space NOT IN (SELECT id FROM main.spaces WHERE org IS NOT NULL))
                 + (SELECT count(*) FROM main.spaces m LEFT JOIN o.spaces t USING (id)
                      WHERE m.org IS NULL AND (t.id IS NULL OR m.changed > t.changed))
                 + (SELECT count(*) FROM main.settings m LEFT JOIN o.settings t USING (key)
                      WHERE t.key IS NULL OR m.changed > t.changed)",
            )?;
            let received = count(
                c,
                "SELECT
                   (SELECT count(*) FROM o.records t LEFT JOIN main.records m USING (kind, id)
                      LEFT JOIN main.purged p USING (kind, id)
                      WHERE (m.id IS NULL OR t.changed > m.changed) AND (p.id IS NULL OR t.changed > p.at)
                        AND t.kind NOT IN (SELECT kind FROM temp.left_out))
                 + (SELECT count(*) FROM o.spaces t LEFT JOIN main.spaces m USING (id)
                      WHERE t.org IS NULL AND (m.id IS NULL OR t.changed > m.changed)
                        AND t.id NOT IN (SELECT id FROM main.purged WHERE kind = 'space'))
                 + (SELECT count(*) FROM o.settings t LEFT JOIN main.settings m USING (key)
                      WHERE m.key IS NULL OR t.changed > m.changed)",
            )?;
            // Spaces first: records point at them.
            c.execute_batch(
                "INSERT INTO main.spaces(id, wrapped_key, sealed, rev, changed)
                   SELECT id, wrapped_key, sealed, rev, changed FROM o.spaces t WHERE t.org IS NULL
                     AND t.id NOT IN (SELECT id FROM main.purged WHERE kind = 'space')
                   ON CONFLICT(id) DO UPDATE SET wrapped_key = excluded.wrapped_key,
                     sealed = excluded.sealed, rev = excluded.rev, changed = excluded.changed
                   WHERE excluded.changed > main.spaces.changed AND main.spaces.org IS NULL;
                 INSERT INTO main.purged(kind, id, at)
                   SELECT kind, id, at FROM o.purged WHERE sent = 1
                   ON CONFLICT(kind, id) DO UPDATE SET at = max(main.purged.at, excluded.at);
                 INSERT INTO main.merges(kind, id, space, sealed, at)
                   SELECT m.kind, m.id, m.space, m.sealed, m.changed FROM main.records m
                     JOIN o.records t USING (kind, id)
                   WHERE m.kind = 'page' AND t.changed > m.changed AND t.sealed != m.sealed
                     AND 'page' NOT IN (SELECT kind FROM temp.left_out)
                     AND m.space NOT IN (SELECT id FROM main.spaces WHERE org IS NOT NULL)
                   UNION ALL
                   SELECT t.kind, t.id, t.space, t.sealed, t.changed FROM o.records t
                     JOIN main.records m USING (kind, id)
                   WHERE t.kind = 'page' AND m.changed >= t.changed AND t.sealed != m.sealed
                     AND 'page' NOT IN (SELECT kind FROM temp.left_out)
                     AND m.space NOT IN (SELECT id FROM main.spaces WHERE org IS NOT NULL);
                 INSERT INTO main.records(kind, id, space, sealed, rev, updated, deleted, changed)
                   SELECT kind, id, space, sealed, rev, updated, deleted, changed FROM o.records t
                   WHERE t.space NOT IN (SELECT id FROM o.spaces WHERE org IS NOT NULL)
                     AND t.space NOT IN (SELECT id FROM main.spaces WHERE org IS NOT NULL)
                     AND t.kind NOT IN (SELECT kind FROM temp.left_out)
                   ON CONFLICT(kind, id) DO UPDATE SET space = excluded.space,
                     sealed = excluded.sealed, rev = excluded.rev, updated = excluded.updated,
                     deleted = excluded.deleted, changed = excluded.changed
                   WHERE excluded.changed > main.records.changed;
                 DELETE FROM main.records WHERE EXISTS (
                   SELECT 1 FROM main.purged p WHERE p.kind = records.kind AND p.id = records.id
                     AND p.at >= records.changed);
                 DELETE FROM main.spaces WHERE org IS NULL
                   AND id IN (SELECT id FROM main.purged WHERE kind = 'space')
                   AND NOT EXISTS (SELECT 1 FROM main.records r WHERE r.space = spaces.id);
                 INSERT INTO main.settings(key, sealed, changed)
                   SELECT key, sealed, changed FROM o.settings WHERE true
                   ON CONFLICT(key) DO UPDATE SET sealed = excluded.sealed,
                     changed = excluded.changed
                   WHERE excluded.changed > main.settings.changed;",
            )?;
            // Master password changed on the other device: its sealing of the same account
            // keys is the current one.
            let when = |db: &str, key: &str| -> Result<i64> {
                let v: Option<Vec<u8>> = c
                    .query_row(
                        &format!("SELECT value FROM {db}.meta WHERE key = ?1"),
                        params![key],
                        |r| r.get(0),
                    )
                    .ok();
                Ok(v.and_then(|b| b.try_into().ok())
                    .map(i64::from_be_bytes)
                    .unwrap_or(0))
            };
            // Master password removed there (D-76): removed here too. Same for a newer
            // recovery key.
            let copy = |keys: &[&str]| -> Result<()> {
                for key in keys {
                    let v: Option<Vec<u8>> = c
                        .query_row(
                            "SELECT value FROM o.meta WHERE key = ?1",
                            params![key],
                            |r| r.get(0),
                        )
                        .optional()?;
                    match v {
                        Some(v) => meta_set(c, key, &v)?,
                        None => {
                            c.execute("DELETE FROM main.meta WHERE key = ?1", params![key])?;
                        }
                    }
                }
                Ok(())
            };
            if when("o", "password_changed")? > when("main", "password_changed")? {
                copy(&["kdf", "salt", "account", "password_changed"])?;
            }
            if when("o", "recovery_saved")? > when("main", "recovery_saved")? {
                copy(&["account_recovery", "recovery_saved"])?;
            }
            tx.commit()?;
            Ok(SyncReport {
                received,
                sent,
                created: false,
            })
        })();
        c.execute("DETACH DATABASE o", [])?;
        let report = r?;
        // New spaces came in: load their keys.
        self.reload_space_keys()?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use crate::{LockedVault, Vault};
    use cleis_core::{Contact, Entry};
    use cleis_crypto::KdfParams;

    const PW: &str = "correct horse battery";

    /// 01/12/2026: a place that leaves contacts out holds none; the choice travels with the
    /// place; the newer choice wins; taking them back in sends them again.
    #[test]
    fn place_leaves_kinds_out() {
        use crate::LeftOut;
        let count = |p: &std::path::Path, kind: &str| -> i64 {
            rusqlite::Connection::open(p)
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM records WHERE kind = ?1",
                    [kind],
                    |r| r.get(0),
                )
                .unwrap()
        };
        let d = tempfile::tempdir().unwrap();
        let place = d.path().join("place/vault.cleis");
        let mut a = Vault::create(
            &d.path().join("a.cleis"),
            PW,
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        a.put_entry(&Entry::new(a.home_space(), "GitHub")).unwrap();
        a.put_contact(&Contact::person(a.home_space(), "Camille", "Dubois"))
            .unwrap();
        let no_contacts = LeftOut {
            kinds: vec!["contact".into()],
            at: 10,
        };
        let (r, kept) = a.sync_with_leaving(&place, &no_contacts).unwrap();
        assert!(r.created);
        assert_eq!(kept, no_contacts);
        assert_eq!((count(&place, "entry"), count(&place, "contact")), (1, 0));
        // Nothing new: nothing to send (the contact left out is not "missing" there).
        let (r, _) = a.sync_with_leaving(&place, &no_contacts).unwrap();
        assert_eq!(r.sent, 0, "{r:?}");

        // B, a copy of the place with its own contact, never chose: it takes the place's choice.
        let b_path = d.path().join("b.cleis");
        std::fs::copy(&place, &b_path).unwrap();
        let mut b = LockedVault::open(&b_path).unwrap().unlock(PW).unwrap();
        b.put_contact(&Contact::person(b.home_space(), "Léa", "Fontaine"))
            .unwrap();
        let (r, kept) = b.sync_with_leaving(&place, &LeftOut::default()).unwrap();
        assert_eq!(kept, no_contacts);
        assert_eq!(r.sent, 0, "{r:?}");
        assert_eq!(count(&place, "contact"), 0);
        assert_eq!(b.contacts().unwrap().len(), 1, "B keeps its own");

        // A takes contacts back in later: they go to the place, and B gets A's.
        let all = LeftOut {
            kinds: vec![],
            at: 20,
        };
        let (r, kept) = a.sync_with_leaving(&place, &all).unwrap();
        assert_eq!(kept, all);
        assert!(r.sent >= 1, "{r:?}");
        assert_eq!(count(&place, "contact"), 1);
        let (_, kept) = b.sync_with_leaving(&place, &no_contacts).unwrap();
        assert_eq!(kept, all, "the newer choice wins");
        assert_eq!(b.contacts().unwrap().len(), 2);
        assert_eq!(count(&place, "contact"), 2);
    }

    #[test]
    fn pages_edited_on_two_devices_merge() {
        use cleis_core::library::{Block, BlockKind, NodeKind, PageDoc, Place};
        let d = tempfile::tempdir().unwrap();
        let place = d.path().join("place/vault.cleis");
        let mut a = Vault::create(
            &d.path().join("a.cleis"),
            PW,
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        let space = a.home_space();
        let pa = PageDoc::new(cleis_core::PageId::new(), NodeKind::Page, "Notes", None);
        let block = pa
            .insert(Place::End, &Block::new(BlockKind::Text, "Hello"))
            .unwrap();
        a.put_page(pa.id, space, 1, &pa.to_bytes()).unwrap();
        a.sync_with(&place).unwrap();
        let b_path = d.path().join("b.cleis");
        std::fs::copy(&place, &b_path).unwrap();
        let mut b = LockedVault::open(&b_path).unwrap().unlock(PW).unwrap();
        // Both write apart; B syncs first, then A: A keeps its copy newer, B's goes to merges.
        let (_, _, bytes) = b.pages().unwrap().remove(0);
        let mut pb = PageDoc::from_bytes(pa.id, &bytes).unwrap();
        pb.set_text(&block, "Hello there").unwrap();
        b.put_page(pa.id, space, 2, &pb.to_bytes()).unwrap();
        b.sync_with(&place).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        pa.set_text(&block, "Oh Hello").unwrap();
        a.put_page(pa.id, space, 3, &pa.to_bytes()).unwrap();
        a.sync_with(&place).unwrap();
        let m = a.take_merges().unwrap();
        assert_eq!(m.len(), 1);
        let mut merged = PageDoc::from_bytes(pa.id, &a.pages().unwrap()[0].2).unwrap();
        merged.merge(&m[0].2).unwrap();
        assert_eq!(merged.blocks()[0].text, "Oh Hello there");
        assert!(a.take_merges().unwrap().is_empty());
        // The copy in the place never carries the set-aside rows.
        let _ = &mut pb;
    }

    #[test]
    fn two_devices_merge() {
        let d = tempfile::tempdir().unwrap();
        let a_path = d.path().join("a.cleis");
        let place = d.path().join("place/vault.cleis");
        let mut a = Vault::create(&a_path, PW, KdfParams::insecure_for_tests()).unwrap();
        let mut gh = Entry::new(a.home_space(), "GitHub");
        a.put_entry(&gh).unwrap();
        let old = Entry::new(a.home_space(), "Old");
        a.put_entry(&old).unwrap();
        let r = a.sync_with(&place).unwrap();
        assert!(r.created);

        // Second device: a copy of the place.
        let b_path = d.path().join("b.cleis");
        std::fs::copy(&place, &b_path).unwrap();
        let mut b = LockedVault::open(&b_path).unwrap().unlock(PW).unwrap();
        let mut c = Contact::person(b.home_space(), "Camille", "Dubois");
        b.put_contact(&c).unwrap();
        gh.username = "dev@example-studio.com".into();
        std::thread::sleep(std::time::Duration::from_millis(5));
        b.put_entry(&gh).unwrap();
        b.purge_entry(old.id).unwrap();
        b.sync_with(&place).unwrap();

        // Meanwhile on A: a newer edit of the contact cannot exist yet; A edits something else.
        let gl = Entry::new(a.home_space(), "GitLab");
        a.put_entry(&gl).unwrap();
        let r = a.sync_with(&place).unwrap();
        assert_eq!(r.received, 2, "{r:?}");
        let names: Vec<String> = a
            .entries()
            .unwrap()
            .iter()
            .map(|e| e.name.clone())
            .collect();
        assert!(names.contains(&"GitLab".to_string()));
        assert!(
            !names.contains(&"Old".to_string()),
            "erased on B stays erased"
        );
        let gh_a = a
            .entries()
            .unwrap()
            .into_iter()
            .find(|e| e.id == gh.id)
            .unwrap();
        assert_eq!(gh_a.username, "dev@example-studio.com");
        assert_eq!(a.contacts().unwrap().len(), 1);

        // B gets GitLab; a later edit on B wins over the older one.
        b.sync_with(&place).unwrap();
        assert_eq!(b.entries().unwrap().len(), 2);
        c.company = "Example Print".into();
        b.put_contact(&c).unwrap();
        b.sync_with(&place).unwrap();
        a.sync_with(&place).unwrap();
        assert_eq!(a.contacts().unwrap()[0].company, "Example Print");

        // Password changed on B: A's next sync takes it, the old one stops opening the place.
        b.change_password("a new pass phrase", KdfParams::insecure_for_tests())
            .unwrap();
        b.sync_with(&place).unwrap();
        a.sync_with(&place).unwrap();
        drop(a);
        assert!(
            LockedVault::open(&a_path)
                .unwrap()
                .unlock("a new pass phrase")
                .is_ok()
        );
    }

    /// D-76: a recovery key and the removal of the master password reach the other device.
    #[test]
    fn recovery_key_and_no_password_travel() {
        let d = tempfile::tempdir().unwrap();
        let (a_path, b_path) = (d.path().join("a.cleis"), d.path().join("b.cleis"));
        let place = d.path().join("place/vault.cleis");
        let mut a = Vault::create(&a_path, PW, KdfParams::insecure_for_tests()).unwrap();
        a.sync_with(&place).unwrap();
        std::fs::copy(&place, &b_path).unwrap();
        let mut b = LockedVault::open(&b_path).unwrap().unlock(PW).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let key = a.new_recovery_key().unwrap();
        a.remove_password().unwrap();
        a.sync_with(&place).unwrap();
        b.sync_with(&place).unwrap();
        assert!(!b.has_password().unwrap());
        drop(b);
        assert!(
            LockedVault::open(&b_path)
                .unwrap()
                .unlock_recovery(&key)
                .is_ok()
        );
    }

    #[test]
    fn refuses_another_vault() {
        let d = tempfile::tempdir().unwrap();
        let mut a =
            Vault::create(&d.path().join("a"), PW, KdfParams::insecure_for_tests()).unwrap();
        let b = Vault::create(&d.path().join("b"), PW, KdfParams::insecure_for_tests()).unwrap();
        drop(b);
        assert!(matches!(
            a.sync_with(&d.path().join("b")),
            Err(crate::StoreError::OtherVault)
        ));
    }
}

#[cfg(test)]
mod folder_tests {
    use crate::{EncryptionMode, SpaceKind, Vault};
    use cleis_core::Entry;
    use cleis_crypto::KdfParams;

    #[test]
    fn deleted_folder_moves_items_and_stays_deleted() {
        let d = tempfile::tempdir().unwrap();
        let place = d.path().join("place.cleis");
        let mut a =
            Vault::create(&d.path().join("a"), "pw", KdfParams::insecure_for_tests()).unwrap();
        let bank = a
            .create_space(
                "Banking",
                SpaceKind::Personal,
                EncryptionMode::EndToEnd,
                false,
            )
            .unwrap();
        let e = Entry::new(bank, "Bank");
        a.put_entry(&e).unwrap();
        let old = Entry::new(bank, "Old card");
        a.put_entry(&old).unwrap();
        a.delete_entry(old.id).unwrap();
        a.sync_with(&place).unwrap();
        // The place's copy still has the folder; deleting here wins at the next sync.
        let home = a.home_space();
        assert_eq!(a.delete_space(bank, home).unwrap(), 2);
        assert!(a.delete_space(home, bank).is_err(), "home stays");
        let moved = a.entries().unwrap();
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].space, home);
        assert_eq!(a.trashed_entries().unwrap()[0].space, home);
        a.sync_with(&place).unwrap();
        assert!(a.spaces().unwrap().iter().all(|s| s.id != bank));
        assert_eq!(a.entries().unwrap()[0].space, home);
    }
}
