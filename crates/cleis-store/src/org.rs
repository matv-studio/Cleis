//! Organization spaces in the vault file (D-59). They sit beside the personal spaces, sealed the
//! same way; their rows go to and come from the organization server as they are (sealed), never
//! to the personal sync place or backups. The server's copy is the reference: a row changed here
//! and not yet sent (`changed > pushed`) is kept until the server takes or refuses it.

use crate::DBS;
use crate::{Result, SpaceInfo, StoreError, Vault, aad, now_ms};
use cleis_core::SpaceId;
use cleis_core::org::Row;
use rusqlite::{OptionalExtension, params};
use seamline_crypto::{KeyPair, PublicKey, SymmetricKey, open, seal, unwrap_key, wrap_key};
use std::collections::BTreeSet;

/// Seals a space's name and settings (the `sealed` field of a space, here and on the server).
pub fn seal_space_info(key: &SymmetricKey, info: &SpaceInfo) -> Result<Vec<u8>> {
    let id = info.id.to_string();
    Ok(seal(
        key,
        &aad("space", &id, &info.id),
        &serde_json::to_vec(info)?,
    )?)
}

pub fn open_space_info(key: &SymmetricKey, id: SpaceId, sealed: &[u8]) -> Result<SpaceInfo> {
    let plain = open(key, &aad("space", &id.to_string(), &id), sealed)?;
    Ok(serde_json::from_slice(&plain)?)
}

/// A space key, wrapped for a member (context: the space id, as for the vault's own spaces).
pub fn wrap_for(key: &SymmetricKey, space: SpaceId, to: &PublicKey) -> Result<Vec<u8>> {
    Ok(wrap_key(to, key, space.0.as_bytes())?)
}

const ROW_COLS: &str =
    "r.kind, r.id, r.space, r.sealed, r.rev, r.updated, r.deleted, r.changed, s.key_gen";

fn row_from(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok(Row {
        kind: r.get(0)?,
        id: r.get(1)?,
        space: SpaceId(r.get::<_, String>(2)?.parse().unwrap_or_default()),
        sealed: r.get(3)?,
        rev: r.get(4)?,
        updated: r.get(5)?,
        deleted: r.get(6)?,
        changed: r.get(7)?,
        key_gen: r.get(8)?,
    })
}

/// What a re-encryption prepared: applied here once the server took it.
pub struct Rekeyed {
    pub space: SpaceId,
    pub key: SymmetricKey,
    pub key_gen: u32,
    pub sealed: Vec<u8>,
    pub rows: Vec<Row>,
    /// The ids of the files' pieces left to read on the server.
    pub blobs: Vec<String>,
    old: SymmetricKey,
}

impl Rekeyed {
    /// A piece as the server holds it, under the new key.
    pub fn piece(&self, mut r: Row) -> Result<Row> {
        let a = aad(&r.kind, &r.id, &self.space);
        let plain = zeroize::Zeroizing::new(open(&self.old, &a, &r.sealed)?);
        r.sealed = seal(&self.key, &a, &plain)?;
        r.key_gen = self.key_gen;
        Ok(r)
    }
}

impl Vault {
    /// The organization spaces of `org` held here, with their key generation.
    pub fn org_spaces(&self, org: &str) -> Result<Vec<(SpaceId, u32)>> {
        let mut st = self
            .conn
            .prepare("SELECT id, key_gen FROM spaces WHERE org = ?1 ORDER BY ord")?;
        let rows = st.query_map([org], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?;
        let mut out = vec![];
        for r in rows {
            let (id, g) = r?;
            out.push((
                SpaceId(id.parse().map_err(|_| StoreError::Corrupt("space id"))?),
                g,
            ));
        }
        Ok(out)
    }

    /// Whether `space` belongs to an organization (not this vault's own).
    pub fn is_org_space(&self, space: SpaceId) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT org IS NOT NULL FROM spaces WHERE id = ?1",
                [space.to_string()],
                |r| r.get::<_, bool>(0),
            )
            .optional()?
            .unwrap_or(false))
    }

    /// Adds or updates an organization space from the server: its sealed info and the key
    /// wrapped to this account. Refuses a key that does not open the info.
    pub fn put_org_space(
        &mut self,
        org: &str,
        id: SpaceId,
        sealed: &[u8],
        wrapped: &[u8],
        key_gen: u32,
    ) -> Result<()> {
        let key = unwrap_key(&self.account, wrapped, id.0.as_bytes())?;
        open_space_info(&key, id, sealed)?;
        // Re-encrypted by an admin meanwhile.
        if let Some(old) = self.space_keys.get(&id)
            && old.as_bytes() != key.as_bytes()
        {
            self.reseal(id, old, &key)?;
        }
        // S-13: an organization reached on a server lives in memory only.
        let db = if self.volatile.contains(org) {
            "vol"
        } else {
            "main"
        };
        self.conn.execute(
            &format!("INSERT INTO {db}.spaces(id, wrapped_key, sealed, changed, org, key_gen) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET wrapped_key = excluded.wrapped_key, sealed = excluded.sealed,
               org = excluded.org, key_gen = excluded.key_gen"),
            params![id.to_string(), wrapped, sealed, now_ms(), org, key_gen],
        )?;
        self.space_keys.insert(id, key);
        Ok(())
    }

    /// 22/12/2026 (audit): what is kept here of `space`, sealed with `old`, sealed again with
    /// `new`, the space being re-encrypted: the changes waiting to be sent (no one could have
    /// read them any more), and the rest so that the lists stay readable until the server's
    /// rows come. A file's pieces already sent are read again on the server.
    fn reseal(&self, space: SpaceId, old: &SymmetricKey, new: &SymmetricKey) -> Result<()> {
        let rows: Vec<(String, String, Vec<u8>)> = self
            .conn
            .prepare(
                "SELECT kind, id, sealed FROM records WHERE space = ?1 AND (kind != 'blob' OR changed > pushed)",
            )?
            .query_map([space.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let db = self.sch(space)?;
        for (kind, id, sealed) in rows {
            let a = aad(&kind, &id, &space);
            // A piece kept in the Stack folder: its row holds no bytes.
            let outside = kind == "blob" && sealed.is_empty();
            let sealed = if outside {
                self.blob_bytes(&id, sealed)?
            } else {
                sealed
            };
            // Already under the new key (or not ours to read): left as it is.
            let Ok(plain) = open(old, &a, &sealed) else {
                continue;
            };
            let plain = zeroize::Zeroizing::new(plain);
            let again = seal(new, &a, &plain)?;
            match (&self.blob_dir, outside) {
                (Some(dir), true) => Self::write_piece(dir, &id, &again)?,
                _ => {
                    self.conn.execute(
                        &format!("UPDATE {db}.records SET sealed = ?3 WHERE kind = ?1 AND id = ?2"),
                        params![kind, id, again],
                    )?;
                }
            }
        }
        self.conn.execute(
            "UPDATE vol.records SET sealed = x'' WHERE kind = 'blob' AND space = ?1 AND changed <= pushed",
            [space.to_string()],
        )?;
        Ok(())
    }

    /// 22/12/2026 (audit): rows the server did not take because this computer's key is not the
    /// space's any more: still to send, once the new key has come ([`Vault::put_org_space`]).
    pub fn org_keep_unsent(&self, rows: &[(String, String)]) -> Result<()> {
        for db in DBS {
            for (k, i) in rows {
                self.conn.execute(
                    &format!(
                        "UPDATE {db}.records SET pushed = 0 WHERE kind = ?1 AND id = ?2 AND space IN (SELECT id FROM {db}.spaces WHERE org IS NOT NULL)"
                    ),
                    params![k, i],
                )?;
            }
        }
        Ok(())
    }

    /// Whether changes of `space` wait to be sent.
    pub fn space_unsent(&self, space: SpaceId) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM records WHERE space = ?1 AND changed > pushed)
                 OR EXISTS(SELECT 1 FROM purged WHERE space = ?1 AND sent = 0)",
            [space.to_string()],
            |r| r.get(0),
        )?)
    }

    /// Forgets an organization space and everything in it (access removed, organization left).
    pub fn remove_org_space(&mut self, id: SpaceId) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for db in DBS {
            self.conn.execute(
                &format!("DELETE FROM {db}.again WHERE id IN (SELECT id FROM {db}.records WHERE space = ?1)"),
                [id.to_string()],
            )?;
            self.conn.execute(
                &format!("DELETE FROM {db}.records WHERE space = ?1"),
                [id.to_string()],
            )?;
            self.conn.execute(
                &format!("DELETE FROM {db}.purged WHERE space = ?1"),
                [id.to_string()],
            )?;
            self.conn.execute(
                &format!("DELETE FROM {db}.merges WHERE space = ?1"),
                [id.to_string()],
            )?;
            self.conn.execute(
                &format!("DELETE FROM {db}.spaces WHERE id = ?1 AND org IS NOT NULL"),
                [id.to_string()],
            )?;
        }
        tx.commit()?;
        self.space_keys.remove(&id);
        Ok(())
    }

    /// Records (kept, in the trash) of a space.
    pub fn space_len(&self, id: SpaceId) -> usize {
        self.conn
            .query_row(
                "SELECT count(*) FROM records WHERE space = ?1",
                [id.to_string()],
                |r| r.get::<_, i64>(0),
            )
            .map_or(0, |n| usize::try_from(n).unwrap_or(0))
    }

    /// D-310: `from`, made here at the same time as `to` elsewhere and refused by the server
    /// (the organization has one of them), leaves its records to `to`; it is then gone. The
    /// server never had these records: they are sent as new ones.
    pub fn fold_space(&mut self, from: SpaceId, to: SpaceId) -> Result<()> {
        let (a, b) = (from.to_string(), to.to_string());
        let rows: Vec<(String, String, Vec<u8>, i64)> = {
            let mut st = self.conn.prepare(
                "SELECT kind, id, sealed, updated FROM records WHERE space = ?1 AND deleted IS NULL",
            )?;
            st.query_map([&a], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        for (kind, id, sealed, updated) in rows {
            let plain =
                zeroize::Zeroizing::new(open(self.key(from)?, &aad(&kind, &id, &from), &sealed)?);
            // The space is named in most records, and in the id of those made once per space.
            let plain = match std::str::from_utf8(&plain) {
                Ok(t) if t.contains(&a) => zeroize::Zeroizing::new(t.replace(&a, &b).into_bytes()),
                _ => plain,
            };
            let new = id.replace(&a, &b);
            let there = self
                .conn
                .prepare("SELECT 1 FROM records WHERE kind = ?1 AND id = ?2 AND space = ?3")?
                .exists(params![kind, new, b])?;
            if there {
                continue;
            }
            self.put_raw(&kind, &new, to, updated, &plain)?;
        }
        self.remove_org_space(from)
    }

    /// A new organization space: its key, wrapped to this account, kept here at once. Returns
    /// the sealed info and the key (to wrap for the organization key and the recovery key).
    pub fn create_org_space(
        &mut self,
        org: &str,
        info: SpaceInfo,
    ) -> Result<(Vec<u8>, Vec<u8>, SymmetricKey)> {
        let key = SymmetricKey::generate()?;
        let sealed = seal_space_info(&key, &info)?;
        let wrapped = wrap_for(&key, info.id, &self.account.public())?;
        self.put_org_space(org, info.id, &sealed, &wrapped, 1)?;
        Ok((sealed, wrapped, key))
    }

    /// A space's key, for wrapping it to another member.
    pub fn space_key(&self, space: SpaceId) -> Option<&SymmetricKey> {
        self.space_keys.get(&space)
    }

    /// Opens something wrapped to this account (the organization key given to an admin).
    pub fn unwrap_own(&self, wrapped: &[u8], context: &[u8]) -> Result<KeyPair> {
        let k = unwrap_key(&self.account, wrapped, context)?;
        Ok(KeyPair::from_secret_bytes(*k.as_bytes()))
    }

    /// Rows of `org`'s spaces changed here since they were last agreed with the server.
    pub fn org_dirty(&self, org: &str) -> Result<Vec<Row>> {
        // One push stays well under the server's 32 MiB (D-157: a file's pieces are 4 MiB
        // each, sent as base64): the rest goes with the next sync, smallest changes first.
        const PUSH_BUDGET: usize = 16 << 20;
        // The smallest first, their sizes only: the bytes read one row at a time, up to the
        // budget (22/12/2026: gigabytes of files waiting were all read, every second).
        let mut waiting: Vec<(&str, String, String, i64)> = vec![];
        for db in DBS {
            let mut st = self.conn.prepare(&format!(
                "SELECT r.kind, r.id, length(r.sealed) FROM {db}.spaces s JOIN {db}.records r ON r.space = s.id
                 WHERE s.org = ?1 AND r.changed > r.pushed ORDER BY length(r.sealed), r.changed"
            ))?;
            for r in st.query_map([org], |r| Ok((db, r.get(0)?, r.get(1)?, r.get(2)?)))? {
                waiting.push(r?);
            }
        }
        waiting.sort_by_key(|w| w.3);
        let mut used = 0usize;
        let mut rows = vec![];
        for (db, kind, id, _) in waiting {
            let mut r: Row = self.conn.query_row(
                &format!(
                    "SELECT {ROW_COLS} FROM {db}.records r JOIN {db}.spaces s ON s.id = r.space WHERE r.kind = ?1 AND r.id = ?2"
                ),
                [&kind, &id],
                row_from,
            )?;
            // D-296: a piece kept in the Stack folder sent with its bytes.
            if r.kind == "blob" && r.sealed.is_empty() {
                r.sealed = self.blob_bytes(&r.id, std::mem::take(&mut r.sealed))?;
            }
            if !rows.is_empty() && used + r.sealed.len() > PUSH_BUDGET {
                break;
            }
            used += r.sealed.len();
            rows.push(r);
        }
        Ok(rows)
    }

    /// Whether changes of `org` are still waiting to be sent (a push left some for later).
    pub fn org_has_dirty(&self, org: &str) -> Result<bool> {
        for db in DBS {
            let some: bool = self.conn.query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 FROM {db}.spaces s JOIN {db}.records r ON r.space = s.id
                     WHERE s.org = ?1 AND r.changed > r.pushed)"
                ),
                [org],
                |r| r.get(0),
            )?;
            if some {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Erasures in `org`'s spaces not yet sent.
    pub fn org_unsent_purges(&self, org: &str) -> Result<Vec<(String, String)>> {
        let mut st = self.conn.prepare(
            "SELECT p.kind, p.id FROM purged p JOIN spaces s ON s.id = p.space WHERE s.org = ?1 AND p.sent = 0",
        )?;
        let rows = st
            .query_map([org], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Among `rows` about to be sent, those written again after being erased (D-310): the
    /// server takes back only these.
    pub fn org_again(&self, rows: &[Row]) -> Result<Vec<(String, String)>> {
        let mut st = self.conn.prepare(
            "SELECT 1 FROM (SELECT kind, id FROM main.again UNION ALL SELECT kind, id FROM vol.again)
             WHERE kind = ?1 AND id = ?2",
        )?;
        let mut out = vec![];
        for r in rows {
            if st.exists([&r.kind, &r.id])? {
                out.push((r.kind.clone(), r.id.clone()));
            }
        }
        Ok(out)
    }

    /// The server answered a push: rows it took are agreed; rows it refused are agreed too (its
    /// own copy comes back with the next pull), erasures are sent.
    pub fn org_pushed(&self, rows: &[Row], purges: &[(String, String)]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for db in DBS {
            for r in rows {
                self.conn.execute(
                    &format!("UPDATE {db}.records SET pushed = ?3 WHERE kind = ?1 AND id = ?2 AND changed = ?3"),
                    params![r.kind, r.id, r.changed],
                )?;
                self.conn.execute(
                    &format!("DELETE FROM {db}.again WHERE kind = ?1 AND id = ?2"),
                    params![r.kind, r.id],
                )?;
            }
            for (k, i) in purges {
                self.conn.execute(
                    &format!("UPDATE {db}.purged SET sent = 1 WHERE kind = ?1 AND id = ?2"),
                    params![k, i],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Changes the server refused (the member's role, audit L-1): erasures made here are
    /// forgotten so the server's rows come back; returns the spaces to pull whole again.
    pub fn org_refused(&self, refused: &[(String, String)]) -> Result<Vec<SpaceId>> {
        let mut spaces = BTreeSet::new();
        for (k, i) in refused {
            let space: Option<String> = self
                .conn
                .query_row(
                    "SELECT space FROM records WHERE kind = ?1 AND id = ?2
                     UNION SELECT space FROM purged WHERE kind = ?1 AND id = ?2 AND space IS NOT NULL",
                    params![k, i],
                    |r| r.get(0),
                )
                .optional()?;
            for db in DBS {
                self.conn.execute(
                    &format!("DELETE FROM {db}.purged WHERE kind = ?1 AND id = ?2"),
                    params![k, i],
                )?;
                // 21/12/2026: no longer waiting to be sent, so the server's copy (pulled whole
                // again) replaces it; sent again at each sync before, refused each time.
                self.conn.execute(
                    &format!(
                        "UPDATE {db}.records SET pushed = changed WHERE kind = ?1 AND id = ?2"
                    ),
                    params![k, i],
                )?;
            }
            if let Some(s) = space.and_then(|s| s.parse().ok()) {
                spaces.insert(SpaceId(s));
            }
        }
        Ok(spaces.into_iter().collect())
    }

    /// Takes rows and erasures from the server. A row changed here after the server's copy, not
    /// yet sent, is kept; rows of a space whose key here is of another generation wait for the
    /// keys to be refreshed. Returns how many rows changed.
    pub fn org_apply(&mut self, rows: &[Row], purged: &[(String, String)]) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        let mut n = 0;
        for r in rows {
            let gen_here: Option<u32> = self
                .conn
                .query_row(
                    "SELECT key_gen FROM spaces WHERE id = ?1 AND org IS NOT NULL",
                    [r.space.to_string()],
                    |x| x.get(0),
                )
                .optional()?;
            if gen_here != Some(r.key_gen) || !cleis_core::is_record_kind(&r.kind) {
                continue;
            }
            let db = self.sch(r.space)?;
            let local: Option<(i64, i64)> = self
                .conn
                .query_row(
                    "SELECT changed, pushed FROM records WHERE kind = ?1 AND id = ?2",
                    params![r.kind, r.id],
                    |x| Ok((x.get(0)?, x.get(1)?)),
                )
                .optional()?;
            // A page edited on both sides (D-151), an organization's label colours (16/12/2026):
            // the copy not kept is merged by the app.
            let merged = r.kind == "page" || r.kind == "clabel";
            let local_sealed: Option<Vec<u8>> = if merged && local.is_some() {
                self.conn
                    .query_row(
                        "SELECT sealed FROM records WHERE kind = ?1 AND id = ?2",
                        params![r.kind, r.id],
                        |x| x.get(0),
                    )
                    .optional()?
            } else {
                None
            };
            let differs = local_sealed.as_ref().is_some_and(|l| l != &r.sealed);
            if let Some((changed, pushed)) = local
                && changed > pushed
                && changed > r.changed
            {
                if differs {
                    self.conn.execute(
                        &format!("INSERT INTO {db}.merges(kind, id, space, sealed, at) VALUES (?1, ?2, ?3, ?4, ?5)"),
                        params![r.kind, r.id, r.space.to_string(), r.sealed, r.changed],
                    )?;
                }
                continue;
            }
            if differs && let (Some(l), Some((changed, _))) = (&local_sealed, local) {
                self.conn.execute(
                    &format!("INSERT INTO {db}.merges(kind, id, space, sealed, at) SELECT kind, id, space, ?3, ?4 FROM records WHERE kind = ?1 AND id = ?2"),
                    params![r.kind, r.id, l, changed],
                )?;
            }
            self.leave_other(db, &r.kind, &r.id)?;
            // S-13: a piece already opened here keeps its bytes when the server sends it
            // without them (`lazy_blobs`).
            let keep = if r.kind == "blob" && r.sealed.is_empty() {
                ", sealed = CASE WHEN length(excluded.sealed) = 0 THEN records.sealed ELSE excluded.sealed END"
            } else {
                ", sealed = excluded.sealed"
            };
            n += self.conn.execute(
                &format!("INSERT INTO {db}.records(kind, id, space, sealed, rev, updated, deleted, changed, pushed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
                 ON CONFLICT(kind, id) DO UPDATE SET space = excluded.space{keep},
                   rev = excluded.rev, updated = excluded.updated, deleted = excluded.deleted,
                   changed = excluded.changed, pushed = excluded.changed"),
                params![r.kind, r.id, r.space.to_string(), r.sealed, r.rev, r.updated, r.deleted, r.changed],
            )?;
            // D-310: put back by another member: no longer erased here either (an erasure of
            // this computer not sent yet still goes).
            for db in DBS {
                self.conn.execute(
                    &format!("DELETE FROM {db}.purged WHERE kind = ?1 AND id = ?2 AND sent = 1"),
                    params![r.kind, r.id],
                )?;
            }
        }
        for (k, i) in purged {
            // D-310: remembered, so that writing it again here tells the server it is on purpose.
            let space: Option<String> = self
                .conn
                .query_row(
                    "SELECT space FROM records WHERE kind = ?1 AND id = ?2",
                    params![k, i],
                    |x| x.get(0),
                )
                .optional()?;
            let db = match space.as_deref().and_then(|s| s.parse().ok()) {
                Some(s) => self.sch(SpaceId(s))?,
                None => "vol",
            };
            self.conn.execute(
                &format!(
                    "INSERT INTO {db}.purged(kind, id, at, space, sent) VALUES (?1, ?2, ?3, ?4, 1)
                 ON CONFLICT(kind, id) DO UPDATE SET sent = 1"
                ),
                params![k, i, crate::now_ms(), space],
            )?;
            for db in DBS {
                n += self.conn.execute(
                    &format!("DELETE FROM {db}.records WHERE kind = ?1 AND id = ?2"),
                    params![k, i],
                )?;
            }
        }
        tx.commit()?;
        // D-296: pieces that came from the server go to the Stack folder.
        self.externalize_blobs()?;
        Ok(n)
    }

    /// Prepares the re-encryption of an organization space: a new key and every row of the space
    /// opened with the old key and sealed with the new one. Nothing changes here until
    /// [`Vault::org_rekeyed`].
    /// 22/12/2026 (audit): with `pieces`, a file's pieces kept here (vault file or Stack folder)
    /// are in; without, they are left out: the app reads them on the server and sends them back
    /// ([`Rekeyed::piece`]).
    pub fn org_prepare_rekey(
        &self,
        space: SpaceId,
        info: &SpaceInfo,
        pieces: bool,
    ) -> Result<Rekeyed> {
        let old = self.key(space)?;
        let key_gen: u32 = self.conn.query_row(
            "SELECT key_gen FROM spaces WHERE id = ?1",
            [space.to_string()],
            |r| r.get(0),
        )?;
        let key = SymmetricKey::generate()?;
        let mut st = self.conn.prepare(&format!(
            "SELECT {ROW_COLS} FROM records r JOIN spaces s ON s.id = r.space WHERE r.space = ?1"
        ))?;
        let rows: Vec<Row> = st
            .query_map([space.to_string()], row_from)?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::with_capacity(rows.len());
        let mut blobs = vec![];
        for mut r in rows {
            if r.kind == "blob" {
                if !pieces {
                    blobs.push(r.id);
                    continue;
                }
                r.sealed = self.blob_bytes(&r.id, std::mem::take(&mut r.sealed))?;
            }
            let a = aad(&r.kind, &r.id, &space);
            let plain = zeroize::Zeroizing::new(open(old, &a, &r.sealed)?);
            r.sealed = seal(&key, &a, &plain)?;
            r.key_gen = key_gen + 1;
            out.push(r);
        }
        Ok(Rekeyed {
            space,
            sealed: seal_space_info(&key, info)?,
            old: old.clone(),
            key,
            key_gen: key_gen + 1,
            rows: out,
            blobs,
        })
    }

    /// The server took a re-encryption: keep the new key and rows.
    pub fn org_rekeyed(&mut self, org: &str, r: &Rekeyed) -> Result<()> {
        let wrapped = wrap_for(&r.key, r.space, &self.account.public())?;
        let tx = self.conn.unchecked_transaction()?;
        // Everything kept here, what changed while the server worked included (still to send).
        self.reseal(r.space, &r.old, &r.key)?;
        for db in DBS {
            self.conn.execute(
                &format!("UPDATE {db}.spaces SET wrapped_key = ?2, sealed = ?3, key_gen = ?4, org = ?5 WHERE id = ?1"),
                params![r.space.to_string(), wrapped, r.sealed, r.key_gen, org],
            )?;
            for row in &r.rows {
                self.conn.execute(
                    &format!("UPDATE {db}.records SET sealed = ?3, pushed = ?4 WHERE kind = ?1 AND id = ?2 AND changed = ?4"),
                    params![row.kind, row.id, row.sealed, row.changed],
                )?;
            }
        }
        tx.commit()?;
        self.space_keys.insert(r.space, r.key.clone());
        self.externalize_blobs()?;
        Ok(())
    }

    /// Sync cursor for an organization (this device only).
    pub fn org_cursor(&self, org: &str) -> Result<u64> {
        if self.volatile.contains(org) {
            return Ok(self
                .conn
                .query_row("SELECT seq FROM vol.cursors WHERE org = ?1", [org], |r| {
                    r.get::<_, i64>(0)
                })
                .optional()?
                .unwrap_or(0) as u64);
        }
        Ok(crate::meta_get(&self.conn, &format!("org_seq:{org}"))?
            .and_then(|b| b.try_into().ok())
            .map(u64::from_be_bytes)
            .unwrap_or(0))
    }

    pub fn set_org_cursor(&self, org: &str, seq: u64) -> Result<()> {
        if self.volatile.contains(org) {
            self.conn.execute(
                "INSERT INTO vol.cursors(org, seq) VALUES (?1, ?2) ON CONFLICT(org) DO UPDATE SET seq = excluded.seq",
                params![org, seq as i64],
            )?;
            return Ok(());
        }
        crate::meta_set(&self.conn, &format!("org_seq:{org}"), &seq.to_be_bytes())
    }

    /// S-13: `org` (reached on a server) is kept in memory only from now on. Its spaces still in
    /// the vault file stay there until [`Vault::forget_org_here`].
    pub fn set_volatile(&mut self, org: &str) {
        self.volatile.insert(org.to_owned());
    }

    pub fn is_volatile_org(&self, org: &str) -> bool {
        self.volatile.contains(org)
    }

    /// How many of `org`'s spaces the vault file still holds (0: nothing of it on disk).
    pub fn org_spaces_on_disk(&self, org: &str) -> Result<u64> {
        Ok(self.conn.query_row(
            "SELECT count(*) FROM main.spaces WHERE org = ?1",
            [org],
            |r| r.get::<_, i64>(0),
        )? as u64)
    }

    /// What of `org` the vault file still holds: (rows, of which not sent to its server yet).
    pub fn org_on_disk(&self, org: &str) -> Result<(u64, u64)> {
        Ok(self.conn.query_row(
            "SELECT count(*), coalesce(sum(r.changed > r.pushed), 0) FROM main.records r
               JOIN main.spaces s ON s.id = r.space WHERE s.org = ?1",
            [org],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
        )?)
    }

    /// S-13, 0.5.3: everything of `org` erased from the vault file (and its pieces from the
    /// Stack folder), once its server holds it; the next pull brings it back, in memory. Refused
    /// while changes are still waiting to be sent. Gives how many rows went.
    pub fn forget_org_here(&mut self, org: &str) -> Result<u64> {
        let (rows, unsent) = self.org_on_disk(org)?;
        let unsent_purges: i64 = self.conn.query_row(
            "SELECT count(*) FROM main.purged p JOIN main.spaces s ON s.id = p.space WHERE s.org = ?1 AND p.sent = 0",
            [org],
            |r| r.get(0),
        )?;
        if unsent > 0 || unsent_purges > 0 {
            return Err(StoreError::Corrupt("changes not sent to the server yet"));
        }
        let pieces: Vec<String> = {
            let mut st = self.conn.prepare(
                "SELECT r.id FROM main.records r JOIN main.spaces s ON s.id = r.space
                   WHERE s.org = ?1 AND r.kind = 'blob'",
            )?;
            st.query_map([org], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        let tx = self.conn.unchecked_transaction()?;
        for t in ["records", "purged", "merges"] {
            self.conn.execute(
                &format!("DELETE FROM main.{t} WHERE space IN (SELECT id FROM main.spaces WHERE org = ?1)"),
                [org],
            )?;
        }
        self.conn
            .execute("DELETE FROM main.spaces WHERE org = ?1", [org])?;
        self.conn.execute(
            "DELETE FROM meta WHERE key = ?1",
            [format!("org_seq:{org}")],
        )?;
        tx.commit()?;
        for id in &pieces {
            self.remove_piece(id);
        }
        // The freed pages hold nothing any more (secure_delete); the file shrinks.
        let _ = self.without_views(|c| Ok(c.execute_batch("VACUUM main")?));
        Ok(rows)
    }

    /// S-13: the pieces of `file` kept in memory without their bytes (to ask the server for).
    pub fn pieces_missing(&self, file: cleis_core::PageId, chunks: u32) -> Result<Vec<String>> {
        let mut out = vec![];
        let mut st = self.conn.prepare_cached(
            "SELECT length(sealed) FROM vol.records WHERE kind = 'blob' AND id = ?1",
        )?;
        for n in 0..chunks.max(1) {
            let id = format!("{file}.{n}");
            let len: Option<i64> = st.query_row([&id], |r| r.get(0)).optional()?;
            if len == Some(0) {
                out.push(id);
            }
        }
        Ok(out)
    }

    /// S-13: a piece's bytes, read from the server when the file is opened (a pull leaves them
    /// out), kept in memory with its row.
    pub fn fill_piece(&self, id: &str, sealed: &[u8]) -> Result<()> {
        self.conn.execute(
            "UPDATE vol.records SET sealed = ?2 WHERE kind = 'blob' AND id = ?1 AND length(sealed) = 0",
            params![id, sealed],
        )?;
        Ok(())
    }

    /// Forgets an organization entirely (left, or removed by its admins).
    pub fn leave_org(&mut self, org: &str) -> Result<()> {
        for (s, _) in self.org_spaces(org)? {
            self.remove_org_space(s)?;
        }
        self.conn.execute(
            "DELETE FROM meta WHERE key = ?1",
            [format!("org_seq:{org}")],
        )?;
        self.conn
            .execute("DELETE FROM vol.cursors WHERE org = ?1", [org])?;
        Ok(())
    }

    /// Settings sealed with the personal key (organization membership, kept across devices).
    pub fn org_setting<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        self.setting(key)
    }

    pub fn set_org_setting<T: serde::Serialize>(&self, key: &str, v: &T) -> Result<()> {
        self.set_setting(key, v)
    }

    /// The names of the settings starting with `prefix` (their values stay sealed).
    pub fn setting_names(&self, prefix: &str) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT key FROM settings WHERE substr(key, 1, length(?1)) = ?1")?;
        let rows = st.query_map([prefix], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|r| r.ok()).collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::{EncryptionMode, LockedVault, SpaceInfo, SpaceKind, Vault};
    use cleis_core::{Entry, SpaceId};
    use seamline_crypto::KdfParams;

    /// D-310: an item erased for good then written again (Ctrl+Z) is sent as put back on
    /// purpose, here and on a computer that learnt the erasure from the server; one that did
    /// not know says nothing.
    #[test]
    fn erased_then_written_again_is_said() {
        let d = tempfile::tempdir().unwrap();
        let new = |n: &str| {
            Vault::create(&d.path().join(n), "pw", KdfParams::insecure_for_tests()).unwrap()
        };
        let (mut a, mut b) = (new("a"), new("b"));
        let info = SpaceInfo {
            id: SpaceId::new(),
            name: "General".into(),
            kind: SpaceKind::Organization,
            mode: EncryptionMode::Standard,
            for_contacts: false,
            unfiled: false,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        };
        let (sealed, _, key) = a.create_org_space("org1", info.clone()).unwrap();
        let w = super::wrap_for(&key, info.id, &b.account_public()).unwrap();
        b.put_org_space("org1", info.id, &sealed, &w, 1).unwrap();
        let e = Entry::new(info.id, "Figma");
        let id = vec![("entry".to_owned(), e.id.to_string())];
        a.put_entry(&e).unwrap();
        let rows = a.org_dirty("org1").unwrap();
        assert!(a.org_again(&rows).unwrap().is_empty());
        a.org_pushed(&rows, &[]).unwrap();
        b.org_apply(&rows, &[]).unwrap();
        b.put_entry(&e).unwrap();
        assert!(
            b.org_again(&b.org_dirty("org1").unwrap())
                .unwrap()
                .is_empty()
        );

        a.purge_entry(e.id).unwrap();
        a.org_pushed(&[], &id).unwrap();
        a.put_entry(&e).unwrap();
        let rows = a.org_dirty("org1").unwrap();
        assert_eq!(a.org_again(&rows).unwrap(), id);
        a.org_pushed(&rows, &[]).unwrap();
        assert!(a.org_again(&rows).unwrap().is_empty(), "said once");

        // Learnt from the server, then written again here.
        b.org_apply(&[], &id).unwrap();
        assert!(b.entries().unwrap().is_empty());
        b.put_entry(&e).unwrap();
        assert_eq!(b.org_again(&b.org_dirty("org1").unwrap()).unwrap(), id);
        // Erased again: nothing to put back.
        b.purge_entry(e.id).unwrap();
        assert!(b.org_again(&rows).unwrap().is_empty());
        // Put back by the other one: here again, not erased any more.
        b.org_pushed(&[], &id).unwrap();
        b.org_apply(&rows, &[]).unwrap();
        assert_eq!(b.entries().unwrap().len(), 1);
    }

    /// 16/12/2026: two members' label colours set apart by the sync, not lost.
    #[test]
    fn label_colours_set_apart_for_a_merge() {
        let d = tempfile::tempdir().unwrap();
        let mut a =
            Vault::create(&d.path().join("a"), "pw", KdfParams::insecure_for_tests()).unwrap();
        let mut b =
            Vault::create(&d.path().join("b"), "pw", KdfParams::insecure_for_tests()).unwrap();
        let info = SpaceInfo {
            id: SpaceId::new(),
            name: "Contacts".into(),
            kind: SpaceKind::Organization,
            mode: EncryptionMode::Standard,
            for_contacts: true,
            unfiled: true,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        };
        let (sealed, _, key) = a.create_org_space("org1", info.clone()).unwrap();
        let w = super::wrap_for(&key, info.id, &b.account_public()).unwrap();
        b.put_org_space("org1", info.id, &sealed, &w, 1).unwrap();
        let mut la = cleis_core::contact::SharedLabels {
            space: info.id,
            ..Default::default()
        };
        la.set("Client", "teal", 10);
        a.put_shared_labels(&la).unwrap();
        let from_a = a.org_dirty("org1").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        let mut lb = cleis_core::contact::SharedLabels {
            space: info.id,
            ..Default::default()
        };
        lb.set("trade:Gaffer", "orange", 20);
        b.put_shared_labels(&lb).unwrap();
        // B's own, newer and not sent, stays; A's waits for the app's merge.
        b.org_apply(&from_a, &[]).unwrap();
        let kept = b.shared_labels().unwrap();
        assert_eq!(kept[0].color("trade:Gaffer"), Some("orange"));
        let set_apart = b.take_label_merges().unwrap();
        assert_eq!(set_apart.len(), 1);
        let merged = kept[0].merged(&set_apart[0]);
        assert_eq!(merged.color("Client"), Some("teal"));
        assert_eq!(merged.color("trade:Gaffer"), Some("orange"));
        assert!(b.take_label_merges().unwrap().is_empty());
        // 21/12/2026: the same colours from the server, sealed again (another nonce): set
        // apart, and nothing to write back (every computer sent it again at each sync).
        let mut both = merged.clone();
        both.updated = 30;
        b.put_shared_labels(&both).unwrap();
        let mine = b.org_dirty("org1").unwrap();
        b.org_pushed(&mine, &[]).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(3));
        a.put_shared_labels(&both).unwrap();
        let theirs = a.org_dirty("org1").unwrap();
        b.org_apply(&theirs, &[]).unwrap();
        let kept = b.shared_labels().unwrap();
        let set_apart = b.take_label_merges().unwrap();
        assert_eq!(
            set_apart.len(),
            1,
            "its copy differs by its encryption alone"
        );
        assert!(
            kept[0].to_write(&set_apart[0]).is_none(),
            "nothing sent again"
        );
    }

    fn general() -> SpaceInfo {
        SpaceInfo {
            id: SpaceId::new(),
            name: "General".into(),
            kind: SpaceKind::Organization,
            mode: EncryptionMode::Standard,
            for_contacts: false,
            unfiled: false,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        }
    }

    fn on_disk(path: &std::path::Path) -> (i64, i64) {
        let c = rusqlite::Connection::open(path).unwrap();
        let n = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
        (
            n("SELECT count(*) FROM spaces WHERE org IS NOT NULL"),
            n(
                "SELECT count(*) FROM records r JOIN spaces s ON s.id = r.space WHERE s.org IS NOT NULL",
            ),
        )
    }

    /// S-13: an organization reached on a server is never written to the vault file; it is
    /// read, changed, pushed and erased as before, and gone when the vault is opened again.
    #[test]
    fn an_organization_kept_in_memory_only() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("a");
        let mut a = Vault::create(&path, "pw", KdfParams::insecure_for_tests()).unwrap();
        a.set_volatile("org1");
        let info = general();
        a.create_org_space("org1", info.clone()).unwrap();
        assert!(a.is_volatile(info.id).unwrap());
        let mine = Entry::new(a.home_space(), "Bank");
        a.put_entry(&mine).unwrap();
        let e = Entry::new(info.id, "Figma");
        a.put_entry(&e).unwrap();
        assert_eq!(a.entries().unwrap().len(), 2);
        assert_eq!(on_disk(&path), (0, 0));
        let dirty = a.org_dirty("org1").unwrap();
        assert_eq!(dirty.len(), 1);
        a.org_pushed(&dirty, &[]).unwrap();
        assert!(!a.org_has_dirty("org1").unwrap());
        // Moved to the personal vault and back: one row, in the right place.
        let mut moved = e.clone();
        moved.space = a.home_space();
        a.put_entry(&moved).unwrap();
        assert_eq!(a.entries().unwrap().len(), 2);
        assert_eq!(on_disk(&path).1, 0);
        a.put_entry(&e).unwrap();
        assert_eq!(a.entries().unwrap().len(), 2);
        // The cursor lives in memory too.
        a.set_org_cursor("org1", 42).unwrap();
        assert_eq!(a.org_cursor("org1").unwrap(), 42);
        // A piece pulled without its bytes keeps those read since.
        let mut blob = dirty[0].clone();
        blob.kind = "blob".into();
        blob.id = "f.0".into();
        blob.sealed = vec![];
        a.org_apply(std::slice::from_ref(&blob), &[]).unwrap();
        a.fill_piece("f.0", b"bytes").unwrap();
        a.org_apply(std::slice::from_ref(&blob), &[]).unwrap();
        let held: Vec<u8> = a
            .conn
            .query_row("SELECT sealed FROM records WHERE kind = 'blob'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(held, b"bytes");
        // A copy of the vault file has nothing of it either.
        let copy = d.path().join("copy");
        a.copy_to(&copy).unwrap();
        assert_eq!(on_disk(&copy), (0, 0));
        let v = LockedVault::open(&path).unwrap();
        drop(a);
        let a = v.unlock("pw").unwrap();
        assert_eq!(a.entries().unwrap().len(), 1);
    }

    /// 0.5.3: what an organization left in the vault file is erased once its server holds
    /// everything, never before.
    #[test]
    fn an_organization_leaves_the_file() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("a");
        let mut a = Vault::create(&path, "pw", KdfParams::insecure_for_tests()).unwrap();
        let info = general();
        a.create_org_space("org1", info.clone()).unwrap();
        a.put_entry(&Entry::new(info.id, "Figma")).unwrap();
        a.set_org_cursor("org1", 9).unwrap();
        assert_eq!(on_disk(&path), (1, 1));
        assert_eq!(a.org_on_disk("org1").unwrap(), (1, 1));
        assert!(a.forget_org_here("org1").is_err());
        let dirty = a.org_dirty("org1").unwrap();
        a.org_pushed(&dirty, &[]).unwrap();
        assert_eq!(a.forget_org_here("org1").unwrap(), 1);
        assert_eq!(on_disk(&path), (0, 0));
        a.set_volatile("org1");
        assert_eq!(a.org_cursor("org1").unwrap(), 0);
        assert!(a.entries().unwrap().is_empty());
    }

    /// 22/12/2026 (a mailbox's record refused again and again): a record received from another
    /// computer whose clock is ahead is changed here after it, never "older than the server's
    /// copy" because of this computer's clock.
    #[test]
    fn a_change_is_dated_after_the_copy_it_changes() {
        let d = tempfile::tempdir().unwrap();
        let mut a =
            Vault::create(&d.path().join("a"), "pw", KdfParams::insecure_for_tests()).unwrap();
        let info = SpaceInfo {
            id: SpaceId::new(),
            name: "General".into(),
            kind: SpaceKind::Organization,
            mode: EncryptionMode::Standard,
            for_contacts: false,
            unfiled: false,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        };
        a.create_org_space("org1", info.clone()).unwrap();
        let e = Entry::new(info.id, "Mail");
        a.put_entry(&e).unwrap();
        // The server's copy, from a computer ten minutes ahead.
        let mut rows = a.org_dirty("org1").unwrap();
        let ahead = rows[0].changed + 600_000;
        rows.iter_mut().for_each(|r| r.changed = ahead);
        a.org_apply(&rows, &[]).unwrap();
        assert!(a.org_dirty("org1").unwrap().is_empty());
        a.put_entry(&e).unwrap();
        let mine = a.org_dirty("org1").unwrap();
        assert_eq!(mine.len(), 1);
        assert!(mine[0].changed > ahead, "dated after the copy it changes");
    }

    /// 21/12/2026: a change the server refused is not sent again at each sync.
    #[test]
    fn refused_row_not_sent_again() {
        let d = tempfile::tempdir().unwrap();
        let mut a =
            Vault::create(&d.path().join("a"), "pw", KdfParams::insecure_for_tests()).unwrap();
        let info = SpaceInfo {
            id: SpaceId::new(),
            name: "General".into(),
            kind: SpaceKind::Organization,
            mode: EncryptionMode::Standard,
            for_contacts: false,
            unfiled: false,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        };
        a.create_org_space("org1", info.clone()).unwrap();
        let e = Entry::new(info.id, "Figma");
        a.put_entry(&e).unwrap();
        let dirty = a.org_dirty("org1").unwrap();
        assert_eq!(dirty.len(), 1);
        let refused: Vec<(String, String)> = dirty
            .iter()
            .map(|r| (r.kind.clone(), r.id.clone()))
            .collect();
        assert_eq!(a.org_refused(&refused).unwrap(), vec![info.id]);
        assert!(a.org_dirty("org1").unwrap().is_empty());
    }

    #[test]
    fn org_rows_round_trip_and_rekey() {
        let d = tempfile::tempdir().unwrap();
        let mut a =
            Vault::create(&d.path().join("a"), "pw", KdfParams::insecure_for_tests()).unwrap();
        let mut b =
            Vault::create(&d.path().join("b"), "pw", KdfParams::insecure_for_tests()).unwrap();
        let info = SpaceInfo {
            id: SpaceId::new(),
            name: "General".into(),
            kind: SpaceKind::Organization,
            mode: EncryptionMode::Standard,
            for_contacts: false,
            unfiled: false,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        };
        let (sealed, _, key) = a.create_org_space("org1", info.clone()).unwrap();
        assert!(a.is_org_space(info.id).unwrap());
        let e = Entry::new(info.id, "Figma");
        a.put_entry(&e).unwrap();
        let dirty = a.org_dirty("org1").unwrap();
        assert_eq!(dirty.len(), 1);
        // Personal sync copies leave organization spaces out.
        let place = d.path().join("place.cleis");
        a.sync_with(&place).unwrap();
        let c = rusqlite::Connection::open(&place).unwrap();
        let n: i64 = c
            .query_row(
                "SELECT count(*) FROM spaces WHERE org IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let m: i64 = c
            .query_row("SELECT count(*) FROM records", [], |r| r.get(0))
            .unwrap();
        assert_eq!((n, m), (0, 0));
        drop(c);
        a.sync_with(&place).unwrap();
        assert_eq!(
            a.entries().unwrap().len(),
            1,
            "the sync keeps the org row here"
        );
        a.org_pushed(&dirty, &[]).unwrap();
        assert!(a.org_dirty("org1").unwrap().is_empty());

        // B is given the space: the key wrapped to B's account, the rows as they are.
        let w = super::wrap_for(&key, info.id, &b.account_public()).unwrap();
        b.put_org_space("org1", info.id, &sealed, &w, 1).unwrap();
        assert_eq!(b.org_apply(&dirty, &[]).unwrap(), 1);
        assert_eq!(b.entries().unwrap()[0].name, "Figma");
        assert!(b.spaces().unwrap().iter().any(|s| s.name == "General"));
        // A wrong key is refused.
        let w2 = super::wrap_for(
            &seamline_crypto::SymmetricKey::generate().unwrap(),
            info.id,
            &b.account_public(),
        )
        .unwrap();
        assert!(b.put_org_space("org1", info.id, &sealed, &w2, 1).is_err());

        // A local edit not yet sent beats an older server row; a newer one replaces it.
        let mut e2 = e.clone();
        e2.username = "local".into();
        std::thread::sleep(std::time::Duration::from_millis(3));
        b.put_entry(&e2).unwrap();
        b.org_apply(&dirty, &[]).unwrap();
        assert_eq!(b.entries().unwrap()[0].username, "local");

        // Re-encryption: same content under a new key and generation.
        let r = a.org_prepare_rekey(info.id, &info, true).unwrap();
        assert_eq!(r.key_gen, 2);
        a.org_rekeyed("org1", &r).unwrap();
        assert_eq!(a.org_spaces("org1").unwrap(), vec![(info.id, 2)]);
        assert_eq!(a.entries().unwrap()[0].name, "Figma");
        // B still on generation 1: rows of generation 2 wait.
        assert_eq!(b.org_apply(&r.rows, &[]).unwrap(), 0);

        // Erasure in an org space waits to be sent; leaving forgets everything.
        a.purge_entry(e.id).unwrap();
        assert_eq!(a.org_unsent_purges("org1").unwrap().len(), 1);
        a.set_org_cursor("org1", 42).unwrap();
        assert_eq!(a.org_cursor("org1").unwrap(), 42);
        b.leave_org("org1").unwrap();
        assert!(b.entries().unwrap().is_empty());
        assert!(!b.spaces().unwrap().iter().any(|s| s.name == "General"));
        drop(a);
        // Reopens with the org space key.
        let a = LockedVault::open(&d.path().join("a"))
            .unwrap()
            .unlock("pw")
            .unwrap();
        assert!(a.spaces().unwrap().iter().any(|s| s.name == "General"));
    }

    /// 22/12/2026 (audit): asked every second, it must not read the files' pieces.
    #[test]
    fn unsent_changes_are_found_without_reading_the_files() {
        let d = tempfile::tempdir().unwrap();
        let v = Vault::create(&d.path().join("a"), "pw", KdfParams::insecure_for_tests()).unwrap();
        for db in crate::DBS {
            let plan: Vec<String> = v
                .conn
                .prepare(&format!(
                    "EXPLAIN QUERY PLAN SELECT 1 FROM {db}.spaces s JOIN {db}.records r ON r.space = s.id WHERE s.org = 'x' AND r.changed > r.pushed"
                ))
                .unwrap()
                .query_map([], |r| r.get::<_, String>(3))
                .unwrap()
                .map(|r| r.unwrap())
                .collect();
            assert!(
                plan.iter().any(|l| l.contains("records_unsent")),
                "{plan:?}"
            );
        }
    }

    /// A change not sent yet when an admin re-encrypts the space goes under the new key.
    #[test]
    fn unsent_change_follows_a_new_key() {
        let d = tempfile::tempdir().unwrap();
        let new = |n: &str| {
            Vault::create(&d.path().join(n), "pw", KdfParams::insecure_for_tests()).unwrap()
        };
        let (mut a, mut b) = (new("a"), new("b"));
        let info = SpaceInfo {
            id: SpaceId::new(),
            name: "General".into(),
            kind: SpaceKind::Organization,
            mode: EncryptionMode::Standard,
            for_contacts: false,
            unfiled: false,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        };
        let (sealed, _, key) = a.create_org_space("o", info.clone()).unwrap();
        a.put_entry(&Entry::new(info.id, "Sent")).unwrap();
        let rows = a.org_dirty("o").unwrap();
        a.org_pushed(&rows, &[]).unwrap();
        let w = super::wrap_for(&key, info.id, &b.account_public()).unwrap();
        b.put_org_space("o", info.id, &sealed, &w, 1).unwrap();
        b.org_apply(&rows, &[]).unwrap();
        b.put_entry(&Entry::new(info.id, "Not sent")).unwrap();
        let r = a.org_prepare_rekey(info.id, &info, true).unwrap();
        a.org_rekeyed("o", &r).unwrap();
        let w = super::wrap_for(&r.key, info.id, &b.account_public()).unwrap();
        b.put_org_space("o", info.id, &r.sealed, &w, 2).unwrap();
        assert_eq!(b.entries().unwrap().len(), 2, "both readable at once");
        let dirty = b.org_dirty("o").unwrap();
        assert_eq!((dirty.len(), dirty[0].key_gen), (1, 2));
        assert_eq!(a.org_apply(&dirty, &[]).unwrap(), 1);
        assert_eq!(a.entries().unwrap().len(), 2, "opens for the others");
    }
}
