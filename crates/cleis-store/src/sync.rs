//! Keeping two copies of the same vault in step (D-50): this device's file and a copy in a sync
//! place (a folder kept by OneDrive, Google Drive, Dropbox or a NAS; later GitHub, SFTP).
//!
//! The merge works on sealed rows and never decrypts them: each record, space and setting keeps
//! the copy changed last (`changed`, milliseconds), and records erased for good on either side
//! stay erased (`purged`). Both copies hold the same account keys, so every row opens on both.
//! The merged file then replaces the other copy in one step (written beside it, then renamed).

use crate::{Result, StoreError, Vault, meta_get, meta_set};
use cleis_core::SpaceId;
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
    /// Files left for the next round: a round moves [`FILES_PART`] at most.
    pub more: bool,
}

/// What [`Vault::restore_from`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Restored {
    /// Rows changed, erased or brought back.
    pub changed: usize,
    /// The pages changed since the backup, as it holds them (opened).
    pub pages: Vec<(cleis_core::PageId, SpaceId, Vec<u8>)>,
}

/// What a round reads of the Library's files at most (22/12/2026: they were all read in
/// memory at every sync).
const FILES_PART: usize = 32 << 20;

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

/// D-173: the Library's files kept beside the vault at a place, a file per piece (named by
/// its id and the hash of its sealed bytes), listed in the copy's `files_apart` table. What a
/// sync has to move once the vault is merged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilesPlan {
    /// To write at the place: (name, the space, the sealed piece).
    pub put: Vec<(String, String, Vec<u8>)>,
    /// To read from the place and keep here.
    pub get: Vec<Listed>,
    /// Names to take away from the place (erased here, or an older content).
    pub drop: Vec<String>,
}

/// A piece kept beside a place's vault, as its list names it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub space: String,
    pub name: String,
    /// When its content was written (its row's `changed`): the newer content wins. 0 in a
    /// list written before 0.5.8.
    pub changed: i64,
}

impl FilesPlan {
    pub fn is_empty(&self) -> bool {
        self.put.is_empty() && self.get.is_empty() && self.drop.is_empty()
    }
}

/// The name of a piece kept beside the vault.
pub fn piece_name(id: &str, sealed: &[u8]) -> String {
    format!(
        "{id}.{}",
        &seamline_crypto::hex(&seamline_crypto::sha256(sealed))[..16]
    )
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

/// The list of the pieces kept beside a place's vault (none in a copy without it).
fn read_index(c: &Connection) -> Result<Vec<Listed>> {
    let columns: Vec<String> = {
        let mut st = c.prepare("SELECT name FROM pragma_table_info('files_apart')")?;
        st.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    if columns.is_empty() {
        return Ok(vec![]);
    }
    let changed = if columns.iter().any(|c| c == "changed") {
        "changed"
    } else {
        "0"
    };
    let mut st = c.prepare(&format!(
        "SELECT id, space, name, {changed} FROM files_apart"
    ))?;
    let out = st
        .query_map([], |r| {
            Ok(Listed {
                id: r.get(0)?,
                space: r.get(1)?,
                name: r.get(2)?,
                changed: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(out)
}

/// SQLite's own check of a vault file, read only (its pages, never the sealed contents): D-209,
/// before and after Cleis moves its folder.
pub fn quick_check(file: &Path) -> std::result::Result<(), String> {
    let c = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let r: String = c
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if r == "ok" {
        Ok(())
    } else {
        Err(format!("the vault file is damaged ({r})"))
    }
}

/// Everything of a vault that nothing has open brought into its one file: what a run that did not
/// quit left in `-wal` is written in it, and nothing is needed beside it any more (D-314).
pub fn settle(file: &Path) -> std::result::Result<(), String> {
    let c = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| e.to_string())?;
    let mode: String = c
        .query_row("PRAGMA journal_mode = DELETE", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if mode == "delete" {
        Ok(())
    } else {
        Err("the vault is open in another program".into())
    }
}

/// The names of the Library's pieces a place's copy lists beside it (D-208: erasing a place);
/// none when the file is not a vault or lists nothing.
pub fn pieces_listed(file: &Path) -> Vec<String> {
    Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .ok()
        .and_then(|c| read_index(&c).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|x| x.name)
        .collect()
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
        self.copy_to_place(dest, left, None)
    }

    /// The copy of a place: `apart` (D-173): the files' pieces are not in it, their list is.
    pub fn copy_to_place(
        &self,
        dest: &Path,
        left: Option<&LeftOut>,
        apart: Option<&[Listed]>,
    ) -> Result<()> {
        write_copy(
            |tmp| self.vacuum_into(tmp),
            self.blob_dir.as_deref(),
            dest,
            left,
            apart,
        )
    }

    /// What makes this vault's backup on a thread of its own ([`Copier::copy_to`]).
    pub fn copier(&self) -> Option<Copier> {
        Some(Copier {
            vault: self.path()?,
            blob_dir: self.blob_dir.clone(),
        })
    }
}

/// Copies a vault away from the interface (22/12/2026: a backup with the Library's files held
/// Cleis still while it was written). Only sealed rows are read, no key is needed.
pub struct Copier {
    vault: std::path::PathBuf,
    blob_dir: Option<std::path::PathBuf>,
}

impl Copier {
    /// [`Vault::copy_to`].
    pub fn copy_to(&self, dest: &Path) -> Result<()> {
        write_copy(
            |tmp| {
                let c = Connection::open(&self.vault)?;
                c.execute("VACUUM INTO ?1", [tmp.to_string_lossy().as_ref()])?;
                Ok(())
            },
            self.blob_dir.as_deref(),
            dest,
            None,
            None,
        )
    }
}

fn write_copy(
    vacuum: impl FnOnce(&Path) -> Result<()>,
    blob_dir: Option<&Path>,
    dest: &Path,
    left: Option<&LeftOut>,
    apart: Option<&[Listed]>,
) -> Result<()> {
    {
        let tmp = dest.with_extension(format!("part-{}", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        vacuum(&tmp).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })?;
        // Organization spaces live on their server, not in personal copies (D-59).
        let stripped = (|| -> Result<()> {
            let c = Connection::open(&tmp)?;
            c.pragma_update(None, "secure_delete", "ON")?;
            c.execute_batch(
                "DELETE FROM records WHERE space IN (SELECT id FROM spaces WHERE org IS NOT NULL);
                 DELETE FROM purged WHERE space IN (SELECT id FROM spaces WHERE org IS NOT NULL);
                 DELETE FROM spaces WHERE org IS NOT NULL;
                 DELETE FROM meta WHERE key LIKE 'org_seq:%';
                 DELETE FROM merges;
                 DELETE FROM again;",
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
            // D-296: a copy that keeps the files holds their pieces (a backup, a first copy),
            // read from the Stack folder.
            if apart.is_none()
                && let Some(dir) = blob_dir
            {
                crate::pieces::inline_blobs_in(dir, &c)?;
            }
            if let Some(list) = apart {
                c.execute_batch(
                    "DELETE FROM records WHERE kind = 'blob';
                     CREATE TABLE IF NOT EXISTS files_apart (id TEXT PRIMARY KEY, space TEXT NOT NULL, name TEXT NOT NULL, changed INTEGER NOT NULL DEFAULT 0) STRICT;
                     DELETE FROM files_apart;",
                )?;
                for x in list {
                    c.execute(
                        "INSERT OR REPLACE INTO files_apart(id, space, name, changed) VALUES (?1, ?2, ?3, ?4)",
                        params![x.id, x.space, x.name, x.changed],
                    )?;
                }
                meta_set(&c, "files_apart", b"1")?;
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
}

impl Vault {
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
        let (r, l, _) = self.sync_with_place(other, mine, false)?;
        Ok((r, l))
    }

    /// [`Vault::sync_with_leaving`], the Library's files kept beside the vault when `apart`
    /// (D-173): the pieces the copy of an older Cleis still holds are taken in, then none is
    /// written in the copy; what to move is given back (write the pieces, then the copy).
    pub fn sync_with_place(
        &mut self,
        other: &Path,
        mine: &LeftOut,
        apart: bool,
    ) -> Result<(SyncReport, LeftOut, FilesPlan)> {
        if !other.exists() {
            if let Some(dir) = other.parent() {
                std::fs::create_dir_all(dir).map_err(|e| StoreError::Io(e.to_string()))?;
            }
            let (plan, index, more) = if apart {
                self.files_plan(&[], mine)?
            } else {
                Default::default()
            };
            self.copy_to_place(other, Some(mine), apart.then_some(index.as_slice()))?;
            return Ok((
                SyncReport {
                    created: true,
                    more,
                    ..Default::default()
                },
                mine.clone(),
                plan,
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
        type Done = (SyncReport, LeftOut, FilesPlan, Vec<Listed>);
        let result = (|| -> Result<Done> {
            let (theirs, held, index, legacy) = {
                let o = Connection::open(&snapshot)?;
                let theirs = LeftOut::read(&o)?;
                let chosen = if theirs.at > mine.at { &theirs } else { mine };
                let held = count_kinds(&o, &chosen.kinds)?;
                let index = read_index(&o)?;
                let legacy = if apart {
                    count_kinds(&o, &["blob".to_owned()])?
                } else {
                    0
                };
                (theirs, held, index, legacy)
            };
            let chosen = if theirs.at > mine.at {
                theirs.clone()
            } else {
                mine.clone()
            };
            let mut quiet = chosen.kinds.clone();
            if apart {
                // Pieces an older Cleis wrote in the copy: taken in here, then moved apart.
                if legacy > 0 {
                    self.take_legacy_pieces(&snapshot)?;
                }
                quiet.push("blob".into());
            }
            let mut report = self.merge_from(&snapshot, &quiet)?;
            report.sent += held + legacy;
            if !theirs.same(&chosen) && report.sent == 0 {
                report.sent = 1;
            }
            let (plan, index, more) = if apart {
                self.files_plan(&index, &chosen)?
            } else {
                Default::default()
            };
            report.more = more;
            // Pieces written or taken away change the list: the copy is written again.
            report.sent += plan.put.len() + plan.drop.len();
            Ok((report, chosen, plan, index))
        })();
        let _ = std::fs::remove_file(&snapshot);
        let (report, chosen, plan, index) = result?;
        self.copy_to_place(other, Some(&chosen), apart.then_some(index.as_slice()))?;
        Ok((report, chosen, plan))
    }

    /// Pieces in a copy written by an older Cleis: kept here (the copy is checked as any
    /// merge's: the same vault).
    fn take_legacy_pieces(&mut self, snapshot: &Path) -> Result<()> {
        let c = &self.conn;
        c.execute(
            "ATTACH DATABASE ?1 AS legacy",
            [snapshot.to_string_lossy().as_ref()],
        )?;
        let same: bool = c.query_row(
            "SELECT (SELECT value FROM legacy.meta WHERE key = 'account_public')
                 IS (SELECT value FROM main.meta WHERE key = 'account_public')",
            [],
            |r| r.get(0),
        )?;
        let r = if same {
            c.execute_batch(
                "INSERT OR IGNORE INTO main.records(kind, id, space, sealed, rev, updated, deleted, changed)
                   SELECT kind, id, space, sealed, rev, updated, deleted, changed FROM legacy.records t
                   WHERE t.kind = 'blob' AND t.deleted IS NULL
                     AND t.space IN (SELECT id FROM main.spaces WHERE org IS NULL)
                     AND t.id NOT IN (SELECT id FROM main.purged WHERE kind = 'blob');",
            )
        } else {
            Ok(())
        };
        c.execute("DETACH DATABASE legacy", [])?;
        r?;
        Ok(())
    }

    /// What to move between this vault's pieces and the list of the place's, the list once it
    /// is done, and whether some are left for a next round. A piece whose content was written
    /// again (a document edited in Cleis keeps its pieces' ids) is told by `changed`: the
    /// newer content is kept, on both sides. A piece whose bytes cannot be read here is never
    /// written at the place.
    fn files_plan(
        &self,
        index: &[Listed],
        left: &LeftOut,
    ) -> Result<(FilesPlan, Vec<Listed>, bool)> {
        let mut plan = FilesPlan::default();
        let mut list: std::collections::BTreeMap<String, Listed> =
            index.iter().map(|x| (x.id.clone(), x.clone())).collect();
        if left.kinds.iter().any(|k| k == "blob") {
            plan.drop = index.iter().map(|x| x.name.clone()).collect();
            return Ok((plan, vec![], false));
        }
        let mine: Vec<(Listed, i64)> = {
            let mut st = self.conn.prepare(
                "SELECT id, space, changed, rev FROM main.records
                   WHERE kind = 'blob' AND deleted IS NULL
                     AND space IN (SELECT id FROM main.spaces WHERE org IS NULL)",
            )?;
            st.query_map([], |r| {
                Ok((
                    Listed {
                        id: r.get(0)?,
                        space: r.get(1)?,
                        name: String::new(),
                        changed: r.get(2)?,
                    },
                    r.get(3)?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?
        };
        let (mut read, mut more) = (0usize, false);
        let mut here = std::collections::HashSet::new();
        for (mut m, rev) in mine {
            here.insert(m.id.clone());
            let there = list.get_mut(&m.id);
            if let Some(x) = &there
                && (x.changed == m.changed || (x.changed == 0 && rev <= 1))
            {
                if let Some(x) = there {
                    x.changed = m.changed;
                }
                continue;
            }
            if read >= FILES_PART {
                more = true;
                continue;
            }
            let Some(sealed) = self.piece_here(&m.id)? else {
                // Its file is gone from the Stack folder: read back from the place.
                if let Some(x) = there
                    && self.blob_dir.as_ref().is_some_and(|d| d.is_dir())
                {
                    plan.get.push(x.clone());
                }
                continue;
            };
            read += sealed.len();
            m.name = piece_name(&m.id, &sealed);
            match there {
                Some(x) if x.name == m.name => {
                    // The same content, dated otherwise: the later date on both sides.
                    if x.changed > m.changed {
                        self.conn.execute(
                            "UPDATE main.records SET changed = ?2 WHERE kind = 'blob' AND id = ?1",
                            params![m.id, x.changed],
                        )?;
                    }
                    x.changed = x.changed.max(m.changed);
                }
                Some(x) if x.changed > m.changed => plan.get.push(x.clone()),
                other => {
                    if let Some(x) = other {
                        plan.drop.push(x.name.clone());
                    }
                    plan.put.push((m.name.clone(), m.space.clone(), sealed));
                    list.insert(m.id.clone(), m);
                }
            }
        }
        let mut purged = self
            .conn
            .prepare("SELECT 1 FROM main.purged WHERE kind = 'blob' AND id = ?1")?;
        for x in index {
            if here.contains(&x.id) {
                continue;
            }
            if purged.exists([&x.id])? {
                plan.drop.push(x.name.clone());
                list.remove(&x.id);
            } else {
                plan.get.push(x.clone());
            }
        }
        Ok((plan, list.into_values().collect(), more))
    }

    /// A piece's sealed bytes, `None` when they cannot be read here (the Stack folder not
    /// known yet, its file gone).
    fn piece_here(&self, id: &str) -> Result<Option<Vec<u8>>> {
        let sealed: Vec<u8> = self.conn.query_row(
            "SELECT sealed FROM main.records WHERE kind = 'blob' AND id = ?1",
            [id],
            |r| r.get(0),
        )?;
        Ok(self
            .blob_bytes(id, sealed)
            .ok()
            .filter(|b: &Vec<u8>| !b.is_empty()))
    }

    /// A piece read from the place, kept as it was sealed (same vault, same keys): a new one,
    /// a newer content, or one whose file was gone here.
    pub fn put_piece(&self, x: &Listed, sealed: &[u8]) -> Result<()> {
        // Another content under this name: never kept (a piece half written at the place).
        if piece_name(&x.id, sealed) != x.name {
            return Ok(());
        }
        let sid = SpaceId(
            x.space
                .parse()
                .map_err(|_| StoreError::Corrupt("piece space"))?,
        );
        let changed = if x.changed > 0 {
            x.changed
        } else {
            crate::now_ms()
        };
        let gone = matches!(self.piece_here(&x.id), Ok(None));
        self.conn.execute(
            "INSERT INTO main.records(kind, id, space, sealed, rev, updated, deleted, changed)
               VALUES ('blob', ?1, ?2, ?3, 1, ?4, NULL, ?4)
             ON CONFLICT(kind, id) DO UPDATE SET sealed = excluded.sealed, rev = records.rev + 1,
               updated = excluded.updated, changed = excluded.changed
             WHERE excluded.changed >= records.changed OR ?5",
            params![x.id, sid.to_string(), sealed, changed, gone],
        )?;
        // D-296: kept in the Stack folder when this vault keeps its pieces there.
        self.externalize_blobs()?;
        Ok(())
    }

    /// D-313: the vault brought back to a backup (`file`: a copy of it, which may be
    /// changed). What was changed since takes the backup's state, what was erased comes back,
    /// what was made goes; every change is dated now, so that the places and the other
    /// computers follow. Left as they are: the organizations' spaces, the settings (but the
    /// columns), the computers of the vault, the accounts' contacts links. The pages that are
    /// on both sides are given, as the backup holds them: a page is brought back by a change
    /// of its own (its edits merge, they are never replaced).
    pub fn restore_from(&mut self, file: &Path) -> Result<Restored> {
        self.same_vault(file)?;
        let c = &self.conn;
        c.execute("ATTACH DATABASE ?1 AS o", [file.to_string_lossy().as_ref()])?;
        type Rows = Vec<(String, String, Vec<u8>)>;
        let r = (|| -> Result<(usize, Vec<String>, Rows)> {
            let tx = c.unchecked_transaction()?;
            let now = crate::now_ms();
            // What stays as it is, and what the backup holds of this vault's own.
            c.execute_batch(
                "DROP TABLE IF EXISTS temp.held;
                 CREATE TEMP TABLE held (kind TEXT NOT NULL, id TEXT NOT NULL,
                   PRIMARY KEY (kind, id));
                 INSERT INTO temp.held SELECT kind, id FROM o.records
                   WHERE space IN (SELECT id FROM o.spaces WHERE org IS NULL);",
            )?;
            const STAY: &str = "('device', 'mbox', 'mirror')";
            const OWN: &str = "(SELECT id FROM main.spaces WHERE org IS NULL)";
            let mut n = c.execute(
                "INSERT INTO main.spaces(id, wrapped_key, sealed, rev, changed)
                   SELECT id, wrapped_key, sealed, rev, ?1 FROM o.spaces WHERE org IS NULL
                   ON CONFLICT(id) DO UPDATE SET wrapped_key = excluded.wrapped_key,
                     sealed = excluded.sealed, rev = main.spaces.rev + 1,
                     changed = max(excluded.changed, main.spaces.changed + 1)
                   WHERE main.spaces.org IS NULL AND main.spaces.sealed != excluded.sealed",
                [now],
            )?;
            c.execute(
                "UPDATE main.spaces SET changed = max(changed, 1 + (SELECT p.at FROM main.purged p
                     WHERE p.kind = 'space' AND p.id = spaces.id))
                   WHERE org IS NULL AND id IN (SELECT id FROM main.purged WHERE kind = 'space')",
                [],
            )?;
            c.execute(
                "DELETE FROM main.purged WHERE kind = 'space'
                   AND id IN (SELECT id FROM main.spaces WHERE org IS NULL)",
                [],
            )?;
            // Made since.
            let pieces: Vec<String> = c
                .prepare(&format!(
                    "SELECT id FROM main.records m WHERE kind = 'blob' AND space IN {OWN}
                       AND NOT EXISTS (SELECT 1 FROM temp.held h
                         WHERE h.kind = m.kind AND h.id = m.id)"
                ))?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            c.execute(
                &format!(
                    "INSERT INTO main.purged(kind, id, at, space, sent)
                       SELECT kind, id, max(?1, changed), space, 1 FROM main.records m
                       WHERE space IN {OWN} AND kind NOT IN {STAY}
                         AND NOT EXISTS (SELECT 1 FROM temp.held h
                           WHERE h.kind = m.kind AND h.id = m.id)
                       ON CONFLICT(kind, id) DO UPDATE SET at = excluded.at,
                         space = excluded.space, sent = 1"
                ),
                [now],
            )?;
            n += c.execute(
                &format!(
                    "DELETE FROM main.records WHERE space IN {OWN} AND kind NOT IN {STAY}
                       AND NOT EXISTS (SELECT 1 FROM temp.held h
                         WHERE h.kind = records.kind AND h.id = records.id)"
                ),
                [],
            )?;
            // The pages of both sides that differ.
            let pages: Rows = c
                .prepare(&format!(
                    "SELECT t.id, t.space, t.sealed FROM o.records t
                       JOIN main.records m USING (kind, id)
                       WHERE t.kind = 'page' AND m.space IN {OWN} AND t.sealed != m.sealed"
                ))?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            // Changed or erased since. A piece is told by its date (its bytes may be in the
            // Stack folder).
            n += c.execute(
                &format!(
                    "INSERT INTO main.records(kind, id, space, sealed, rev, updated, deleted, changed)
                       SELECT t.kind, t.id, t.space, t.sealed, t.rev, t.updated, t.deleted,
                         max(?1, 1 + coalesce(p.at, 0))
                       FROM o.records t JOIN temp.held h USING (kind, id)
                         LEFT JOIN main.purged p USING (kind, id)
                       WHERE t.kind NOT IN {STAY}
                       ON CONFLICT(kind, id) DO UPDATE SET
                         space = excluded.space,
                         sealed = CASE WHEN records.kind = 'page' THEN records.sealed
                                       ELSE excluded.sealed END,
                         rev = records.rev + 1, updated = excluded.updated,
                         deleted = excluded.deleted,
                         changed = max(excluded.changed, records.changed + 1)
                       WHERE records.space IN {OWN}
                         AND (records.deleted IS NOT excluded.deleted
                           OR (records.kind != 'page' AND records.space != excluded.space)
                           OR (records.kind NOT IN ('page', 'blob')
                               AND records.sealed != excluded.sealed)
                           OR (records.kind = 'blob' AND length(excluded.sealed) > 0 AND records.sealed != excluded.sealed
                               AND records.changed !=
                               (SELECT x.changed FROM o.records x
                                  WHERE x.kind = 'blob' AND x.id = records.id)))"
                ),
                [now],
            )?;
            c.execute(
                "DELETE FROM main.purged WHERE EXISTS (SELECT 1 FROM main.records r
                   WHERE r.kind = purged.kind AND r.id = purged.id)",
                [],
            )?;
            c.execute(&format!("DELETE FROM main.merges WHERE space IN {OWN}"), [])?;
            // The spaces made since, now empty.
            c.execute(
                "INSERT INTO main.purged(kind, id, at)
                   SELECT 'space', id, max(?1, changed) FROM main.spaces
                   WHERE org IS NULL AND id != ?2
                     AND id NOT IN (SELECT id FROM o.spaces)
                     AND NOT EXISTS (SELECT 1 FROM main.records r WHERE r.space = spaces.id)
                   ON CONFLICT(kind, id) DO UPDATE SET at = excluded.at",
                params![now, self.home.to_string()],
            )?;
            c.execute(
                "DELETE FROM main.spaces WHERE org IS NULL
                   AND id IN (SELECT id FROM main.purged WHERE kind = 'space')
                   AND NOT EXISTS (SELECT 1 FROM main.records r WHERE r.space = spaces.id)",
                [],
            )?;
            n += c.execute(
                "INSERT INTO main.settings(key, sealed, changed)
                   SELECT key, sealed, ?1 FROM o.settings
                     WHERE key IN ('vault_columns', 'contact_columns')
                   ON CONFLICT(key) DO UPDATE SET sealed = excluded.sealed,
                     changed = max(excluded.changed, settings.changed + 1)
                   WHERE settings.sealed != excluded.sealed",
                [now],
            )?;
            c.execute_batch("DROP TABLE temp.held")?;
            tx.commit()?;
            Ok((n, pieces, pages))
        })();
        c.execute("DETACH DATABASE o", [])?;
        let (changed, pieces, rows) = r?;
        self.reload_space_keys()?;
        for id in pieces {
            self.remove_piece(&id);
        }
        self.externalize_blobs()?;
        let mut pages = vec![];
        for (id, space, sealed) in rows {
            let (Ok(pid), Ok(sid)) = (id.parse(), space.parse()) else {
                continue;
            };
            let sid = SpaceId(sid);
            let Ok(key) = self.key(sid) else { continue };
            if let Ok(doc) = seamline_crypto::open(key, &crate::aad("page", &id, &sid), &sealed) {
                pages.push((cleis_core::PageId(pid), sid, doc));
            }
        }
        Ok(Restored { changed, pages })
    }

    /// Another person's vault is refused (nothing of it opens here).
    fn same_vault(&self, file: &Path) -> Result<()> {
        let o = crate::LockedVault::open(file)?;
        let theirs = meta_get(&o.conn, "account_public")?;
        if theirs.is_none() || theirs != meta_get(&self.conn, "account_public")? {
            return Err(StoreError::OtherVault);
        }
        Ok(())
    }

    fn merge_from(&mut self, snapshot: &Path, left: &[String]) -> Result<SyncReport> {
        self.same_vault(snapshot)?;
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
                        AND NOT EXISTS (SELECT 1 FROM main.purged p
                          WHERE p.kind = 'space' AND p.id = t.id AND p.at >= t.changed))
                 + (SELECT count(*) FROM o.settings t LEFT JOIN main.settings m USING (key)
                      WHERE m.key IS NULL OR t.changed > m.changed)
                 + (SELECT count(*) FROM o.records t JOIN main.records m USING (kind, id)
                      WHERE t.kind = 'page' AND m.changed >= t.changed AND t.sealed != m.sealed
                        AND 'page' NOT IN (SELECT kind FROM temp.left_out)
                        AND m.space NOT IN (SELECT id FROM main.spaces WHERE org IS NOT NULL))",
            )?;
            // Spaces first: records point at them.
            c.execute_batch(
                "INSERT INTO main.spaces(id, wrapped_key, sealed, rev, changed)
                   SELECT id, wrapped_key, sealed, rev, changed FROM o.spaces t WHERE t.org IS NULL
                     AND (NOT EXISTS (SELECT 1 FROM main.purged p
                            WHERE p.kind = 'space' AND p.id = t.id AND p.at >= t.changed)
                          -- Something written in it elsewhere since: kept with its space.
                          OR EXISTS (SELECT 1 FROM o.records r WHERE r.space = t.id))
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
                   AND EXISTS (SELECT 1 FROM main.purged p
                     WHERE p.kind = 'space' AND p.id = spaces.id AND p.at >= spaces.changed)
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
                ..Default::default()
            })
        })();
        c.execute("DETACH DATABASE o", [])?;
        let report = r?;
        // New spaces came in: load their keys.
        self.reload_space_keys()?;
        // D-296: pieces that came with the copy go to the Stack folder.
        self.externalize_blobs()?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use crate::{LockedVault, Vault};
    use cleis_core::{Contact, Entry};
    use seamline_crypto::KdfParams;

    const PW: &str = "correct horse battery";

    /// D-173: the Library's pieces beside the vault: written apart (not in the copy), read by
    /// the other computer, taken away once erased; a copy of an older Cleis is moved apart.
    #[test]
    fn files_kept_apart() {
        use crate::LeftOut;
        let d = tempfile::tempdir().unwrap();
        let place = d.path().join("place/vault.cleis");
        let mut a = Vault::create(
            &d.path().join("a.cleis"),
            PW,
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        let space = a.home_space();
        let file = cleis_core::PageId::new();
        let key = a.blob_key(space).unwrap();
        for n in 0..2u32 {
            let sealed = key.seal(file, n, format!("piece {n}").as_bytes()).unwrap();
            a.put_sealed_blob(space, file, n, &sealed).unwrap();
        }
        let none = LeftOut::default();
        let (r, _, plan) = a.sync_with_place(&place, &none, true).unwrap();
        assert!(r.created);
        assert_eq!(plan.put.len(), 2);
        let blobs = |p: &std::path::Path| -> i64 {
            rusqlite::Connection::open(p)
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM records WHERE kind = 'blob'",
                    [],
                    |r| r.get(0),
                )
                .unwrap()
        };
        assert_eq!(blobs(&place), 0, "no piece in the copy");
        // Nothing new: nothing to move, nothing to send.
        let (r, _, plan) = a.sync_with_place(&place, &none, true).unwrap();
        assert!(plan.is_empty() && r.sent == 0, "{r:?} {plan:?}");

        // B, from the place: the pieces to read.
        let b_path = d.path().join("b.cleis");
        std::fs::copy(&place, &b_path).unwrap();
        let mut b = LockedVault::open(&b_path).unwrap().unlock(PW).unwrap();
        let (r, _, plan) = b.sync_with_place(&place, &none, true).unwrap();
        assert_eq!(plan.get.len(), 2);
        assert_eq!(r.received, 0);
        for x in &plan.get {
            let (_, _, sealed) = a_piece(&a, &x.id);
            assert_eq!(x.name, crate::piece_name(&x.id, &sealed));
            b.put_piece(x, &sealed).unwrap();
        }
        assert!(b.sealed_blob(file, 1).unwrap().is_some());
        let (_, _, plan) = b.sync_with_place(&place, &none, true).unwrap();
        assert!(plan.is_empty(), "{plan:?}");

        // 22/12/2026: a content written again on A (a document edited) reaches B, which does
        // not put its older one back.
        let newer = key.seal(file, 0, b"piece 0, edited").unwrap();
        a.put_sealed_blob(space, file, 0, &newer).unwrap();
        let (_, _, plan) = a.sync_with_place(&place, &none, true).unwrap();
        assert_eq!((plan.put.len(), plan.drop.len()), (1, 1), "{plan:?}");
        let (r, _, plan) = b.sync_with_place(&place, &none, true).unwrap();
        assert_eq!(r.sent, 0, "{r:?}");
        assert_eq!((plan.put.len(), plan.get.len()), (0, 1), "{plan:?}");
        b.put_piece(&plan.get[0], &newer).unwrap();
        assert_eq!(b.sealed_blob(file, 0).unwrap().unwrap().1, newer);
        for v in [&mut b, &mut a] {
            let (r, _, plan) = v.sync_with_place(&place, &none, true).unwrap();
            assert!(plan.is_empty() && r.sent == 0, "{r:?} {plan:?}");
        }

        // A list written before 0.5.8 (no dates): taken as it is.
        {
            let c = rusqlite::Connection::open(&place).unwrap();
            c.execute_batch("ALTER TABLE files_apart DROP COLUMN changed;")
                .unwrap();
        }
        let (r, _, plan) = b.sync_with_place(&place, &none, true).unwrap();
        assert!(plan.is_empty() && r.sent == 0, "{r:?} {plan:?}");

        // The pieces kept in the Stack folder. Not told where it is yet (the first second
        // after unlocking): nothing is written nor taken away at the place; a file gone from
        // it is read back.
        let dir = d.path().join("encrypted");
        a.use_blob_dir(Some(dir.clone()));
        a.externalize_blobs().unwrap();
        let again = key.seal(file, 1, b"piece 1, edited").unwrap();
        a.put_sealed_blob(space, file, 1, &again).unwrap();
        a.use_blob_dir(None);
        let (_, _, plan) = a.sync_with_place(&place, &none, true).unwrap();
        assert!(plan.is_empty(), "{plan:?}");
        a.use_blob_dir(Some(dir.clone()));
        let (_, _, plan) = a.sync_with_place(&place, &none, true).unwrap();
        assert_eq!((plan.put.len(), plan.drop.len()), (1, 1), "{plan:?}");
        a.use_blob_dir(None);

        // Erased on A: taken away from the place.
        a.purge_blobs(file, 1).unwrap();
        let (_, _, plan) = a.sync_with_place(&place, &none, true).unwrap();
        assert_eq!(plan.drop.len(), 1, "{plan:?}");

        // A copy written by an older Cleis (pieces inside): moved apart.
        let old = d.path().join("old/vault.cleis");
        a.sync_with(&old).unwrap();
        assert_eq!(blobs(&old), 1);
        a.use_blob_dir(Some(dir));
        let (r, _, plan) = a.sync_with_place(&old, &none, true).unwrap();
        assert_eq!(blobs(&old), 0);
        assert_eq!(plan.put.len(), 1);
        assert!(r.sent >= 1);
    }

    fn a_piece(v: &Vault, id: &str) -> (String, String, Vec<u8>) {
        v.conn
            .query_row(
                "SELECT id, space, sealed FROM records WHERE kind = 'blob' AND id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
    }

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
    use seamline_crypto::KdfParams;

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

#[cfg(test)]
mod restore_tests {
    use crate::{LockedVault, Vault};
    use cleis_core::Entry;
    use seamline_crypto::KdfParams;

    const PW: &str = "correct horse battery";

    /// D-313: a backup brought back: changed since, erased since, made since; the sync place
    /// and another computer follow; the settings, the computers and the pages' documents stay.
    #[test]
    fn a_backup_brought_back() {
        let d = tempfile::tempdir().unwrap();
        let place = d.path().join("place.cleis");
        let kdf = KdfParams::insecure_for_tests;
        let mut a = Vault::create(&d.path().join("a.cleis"), PW, kdf()).unwrap();
        let home = a.home_space();
        let one = |t: &str| {
            let mut e = Entry::new(home, t);
            e.updated = 10;
            e
        };
        let (mut kept, erased, trashed) = (one("Kept"), one("Erased"), one("Trashed"));
        for e in [&kept, &erased, &trashed] {
            a.put_entry(e).unwrap();
        }
        let (page, page2) = (cleis_core::PageId::new(), cleis_core::PageId::new());
        a.put_page(page, home, 1, b"doc 1").unwrap();
        a.put_page(page2, home, 1, b"same").unwrap();
        let file = cleis_core::PageId::new();
        let key = a.blob_key(home).unwrap();
        let piece = |n: u32, t: &[u8]| key.seal(file, n, t).unwrap();
        a.put_sealed_blob(home, file, 0, &piece(0, b"before"))
            .unwrap();
        a.sync_with(&place).unwrap();
        let b_path = d.path().join("b.cleis");
        std::fs::copy(&place, &b_path).unwrap();
        let mut b = LockedVault::open(&b_path).unwrap().unlock(PW).unwrap();
        let backup = d.path().join("backup.cleis");
        a.copy_to(&backup).unwrap();

        // Since: one changed, one erased, one in the trash, one made, a page and a file
        // changed, a folder of its own made.
        std::thread::sleep(std::time::Duration::from_millis(5));
        kept.name = "Changed".into();
        a.put_entry(&kept).unwrap();
        a.delete_entry(erased.id).unwrap();
        a.purge_entry(erased.id).unwrap();
        a.delete_entry(trashed.id).unwrap();
        a.put_entry(&one("Made since")).unwrap();
        a.put_page(page, home, 2, b"doc 2").unwrap();
        a.put_sealed_blob(home, file, 0, &piece(0, b"after"))
            .unwrap();
        a.put_sealed_blob(home, file, 1, &piece(1, b"more"))
            .unwrap();
        let mut p = a.preferences().unwrap();
        p.lock_after_mins = Some(77);
        a.set_preferences(&mut p).unwrap();
        a.sync_with(&place).unwrap();
        b.sync_with(&place).unwrap();
        assert_eq!(b.entries().unwrap().len(), 2, "B has what was done since");

        let before = d.path().join("before.cleis");
        a.copy_to(&before).unwrap();
        let tmp = d.path().join("tmp.cleis");
        std::fs::copy(&backup, &tmp).unwrap();
        let r = a.restore_from(&tmp).unwrap();
        assert_eq!(r.pages, vec![(page, home, b"doc 1".to_vec())]);
        assert!(r.changed >= 5, "{r:?}");
        let names = |v: &Vault| {
            let mut n: Vec<String> = v
                .entries()
                .unwrap()
                .into_iter()
                .map(|e| e.name.clone())
                .collect();
            n.sort();
            n
        };
        let as_was = ["Erased", "Kept", "Trashed"];
        assert_eq!(names(&a), as_was);
        assert!(a.trashed_entries().unwrap().is_empty());
        assert_eq!(a.preferences().unwrap().lock_after_mins, Some(77));
        let blob = |v: &Vault, n| v.sealed_blob(file, n).unwrap().map(|x| x.1);
        assert_eq!(key.open(file, 0, &blob(&a, 0).unwrap()).unwrap(), b"before");
        assert!(blob(&a, 1).is_none());

        // The place, then the other computer.
        a.sync_with(&place).unwrap();
        b.sync_with(&place).unwrap();
        assert_eq!(names(&b), as_was);
        assert_eq!(key.open(file, 0, &blob(&b, 0).unwrap()).unwrap(), b"before");
        assert!(blob(&b, 1).is_none());
        a.sync_with(&place).unwrap();
        assert_eq!(names(&a), as_was);

        // The backup made just before gives everything back.
        std::fs::copy(&before, &tmp).unwrap();
        a.restore_from(&tmp).unwrap();
        a.sync_with(&place).unwrap();
        b.sync_with(&place).unwrap();
        for v in [&a, &b] {
            assert_eq!(names(v), ["Changed", "Made since"]);
            assert_eq!(v.trashed_entries().unwrap().len(), 1);
        }
        // Brought back twice: nothing more to do.
        std::fs::copy(&before, &tmp).unwrap();
        let r = a.restore_from(&tmp).unwrap();
        assert_eq!(r.changed, 0, "{r:?}");
    }

    /// D-313: a space erased since comes back with what it held, here and elsewhere.
    #[test]
    fn a_space_brought_back() {
        use crate::{EncryptionMode, SpaceKind};
        let d = tempfile::tempdir().unwrap();
        let place = d.path().join("place.cleis");
        let mut a = Vault::create(
            &d.path().join("a.cleis"),
            PW,
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        let sp = a
            .create_space(
                "Travel",
                SpaceKind::Personal,
                EncryptionMode::EndToEnd,
                false,
            )
            .unwrap();
        let had = a.spaces().unwrap().len();
        a.put_entry(&Entry::new(sp, "Ticket")).unwrap();
        a.sync_with(&place).unwrap();
        let b_path = d.path().join("b.cleis");
        std::fs::copy(&place, &b_path).unwrap();
        let mut b = LockedVault::open(&b_path).unwrap().unlock(PW).unwrap();
        let backup = d.path().join("backup.cleis");
        a.copy_to(&backup).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        a.delete_space(sp, a.home_space()).unwrap();
        a.sync_with(&place).unwrap();
        b.sync_with(&place).unwrap();
        assert_eq!(b.spaces().unwrap().len(), had - 1);
        a.restore_from(&backup).unwrap();
        assert_eq!(a.entries().unwrap()[0].space, sp);
        a.sync_with(&place).unwrap();
        b.sync_with(&place).unwrap();
        a.sync_with(&place).unwrap();
        for v in [&a, &b] {
            assert_eq!(v.spaces().unwrap().len(), had);
            assert_eq!(v.entries().unwrap()[0].space, sp);
        }
    }

    /// Another person's backup changes nothing.
    #[test]
    fn a_backup_of_another_vault_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let mk = |n: &str| {
            Vault::create(&d.path().join(n), PW, KdfParams::insecure_for_tests()).unwrap()
        };
        let mut a = mk("a.cleis");
        let b = mk("b.cleis");
        let f = d.path().join("f.cleis");
        b.copy_to(&f).unwrap();
        assert!(matches!(
            a.restore_from(&f),
            Err(crate::StoreError::OtherVault)
        ));
    }

    /// D-313: a damaged record is left aside and told once; the others are read.
    #[test]
    fn a_damaged_record_hides_nothing_else() {
        let d = tempfile::tempdir().unwrap();
        let a = Vault::create(
            &d.path().join("a.cleis"),
            PW,
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        let home = a.home_space();
        let (x, y) = (Entry::new(home, "Good"), Entry::new(home, "Damaged"));
        a.put_entry(&x).unwrap();
        a.put_entry(&y).unwrap();
        let page = cleis_core::PageId::new();
        a.put_page(page, home, 1, b"doc").unwrap();
        a.conn
            .execute(
                "UPDATE main.records SET sealed = x'00112233' WHERE id IN (?1, ?2)",
                [y.id.to_string(), page.to_string()],
            )
            .unwrap();
        assert_eq!(a.entries().unwrap().len(), 1);
        assert!(a.pages().unwrap().is_empty());
        let mut told = a.new_unread();
        told.sort_by(|a, b| a.kind.cmp(&b.kind));
        assert_eq!(
            told.iter()
                .map(|u| (u.kind.as_str(), u.id.clone()))
                .collect::<Vec<_>>(),
            [("entry", y.id.to_string()), ("page", page.to_string())]
        );
        a.entries().unwrap();
        assert!(a.new_unread().is_empty(), "told once");
        assert!(a.has_unread("entry", Some(home)) && !a.has_unread("contact", None));
        // Written again: read like the others.
        a.put_entry(&y).unwrap();
        assert_eq!(a.entries().unwrap().len(), 2);
        assert!(!a.has_unread("entry", None));
    }
}
