//! Local vault file: a single SQLite database where every sensitive value is sealed
//! (AES-256-GCM) before it is written. Works fully offline; the server and the shared
//! folder modes reuse the same sealed records.
//!
//! Key hierarchy:
//! - master password → Argon2id → `MasterKey.encryption`
//! - which seals the account secrets (X25519 + Ed25519 private keys)
//! - each space key is wrapped (X25519) to the account's public key
//! - each record is sealed with its space key, AAD = `kind:id:space`.
//!
//! What stays in clear in the file: ids, space of each record, revision numbers and
//! timestamps (needed to sync). Names, usernames, passwords, notes, contacts, columns and
//! preferences are all sealed.

#![forbid(unsafe_code)]

use cleis_core::column::{ColumnDef, default_contact_columns, default_vault_columns};
use cleis_core::settings::Preferences;
use cleis_core::work::{Group, Mirror, Reply};
use cleis_core::{
    Contact, ContactId, Entry, EntryId, Event, EventId, GroupId, SpaceId, Task, TaskId,
};
use rusqlite::{Connection, OptionalExtension, params};
use seamline_crypto::{
    CryptoError, KdfParams, KeyPair, SigningKeyPair, SymmetricKey, derive_master_key, open,
    random_bytes, seal, unwrap_key, wrap_key,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::path::Path;
use thiserror::Error;
use zeroize::Zeroizing;

const FORMAT: i64 = 1;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("wrong password")]
    WrongPassword,
    #[error("this vault has no password")]
    NoPassword,
    #[error("this vault has no recovery key")]
    NoRecoveryKey,
    #[error("wrong recovery key")]
    WrongRecoveryKey,
    #[error("this computer's key no longer opens the vault")]
    WrongDeviceKey,
    #[error("this file is not a Cleis vault")]
    NotAVault,
    #[error("this vault was created by a newer version of Cleis")]
    TooNew,
    #[error("a file already exists there")]
    Exists,
    #[error("file error: {0}")]
    Io(String),
    /// D-296: a piece of a file kept in the Stack folder could not be read or written.
    #[error("a piece of a file in the Stack folder: {0}")]
    Piece(String),
    #[error("this file holds another person's vault")]
    OtherVault,
    #[error("unknown space")]
    UnknownSpace,
    #[error("the vault is damaged: {0}")]
    Corrupt(&'static str),
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;

mod adopt;
mod org;
mod pieces;
mod sync;
mod unlock;

pub use adopt::Imported;
pub use org::{Rekeyed, Waiting, open_space_info, seal_space_info};
pub use sync::{
    Copier, FilesPlan, LeftOut, Listed, Restored, SyncReport, piece_name, pieces_listed,
    quick_check, settle,
};
pub use unlock::{format_recovery, parse_recovery};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpaceKind {
    Personal,
    Organization,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncryptionMode {
    /// The organisation server keeps a recovery copy of the space key.
    Standard,
    /// Only members hold the key.
    EndToEnd,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceInfo {
    pub id: SpaceId,
    pub name: String,
    pub kind: SpaceKind,
    pub mode: EncryptionMode,
    /// Contacts folder rather than a vault space.
    pub for_contacts: bool,
    /// An organization's contacts outside any folder ("Uncategorized", 27/11/2026).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unfiled: bool,
    /// The folder's icon (mockup 48g, an icon name of the app); `None`: the folder icon. Sealed
    /// with the rest, so an organization's spaces show theirs to every member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// An organization's calendar (0.3.0, D-149): its shared events and tasks, the answers, the
    /// groups and the members' published calendars; given to every member, never listed in the
    /// Vault.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub calendar: bool,
    /// The organization's admins' own space (mockup 69d): the mailbox of its contacts; opened
    /// through the organization key, never listed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub admin: bool,
    /// The organization's Billing space (lot 70, D-245): quotes, invoices, purchases, the
    /// catalog; only its members open it (and see the Billing tab); never listed in the Vault.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub billing: bool,
    /// D-251: a space of another app of the organization (`reelin`): its records are that app's,
    /// Cleis lists it nowhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// Mockup 98 (D-305): a Stack space of the organization (pages of the Library, never listed
    /// in the Vault); everyone's unless reserved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub library: bool,
}

#[derive(Serialize, Deserialize, zeroize::Zeroize, zeroize::ZeroizeOnDrop)]
struct AccountSecrets {
    x25519: [u8; 32],
    ed25519: [u8; 32],
}

/// A vault file that has not been unlocked yet.
pub struct LockedVault {
    conn: Connection,
}

/// An unlocked vault. Keys live only in this value and are wiped when it is dropped.
pub struct Vault {
    conn: Connection,
    account: KeyPair,
    signing: SigningKeyPair,
    space_keys: BTreeMap<SpaceId, SymmetricKey>,
    /// Seals vault-level data (columns, preferences): the personal space key.
    home: SpaceId,
    /// D-296: where the pieces of the Library's files are kept, out of the vault file.
    blob_dir: Option<std::path::PathBuf>,
    /// S-13: organizations kept in memory only (their keys, as `org` of their spaces).
    volatile: std::collections::BTreeSet<String>,
    /// 22/12/2026 (D-313): the records that do not open, by kind and id.
    unread: std::cell::RefCell<BTreeMap<(String, String), Unread>>,
}

/// A record left aside because it does not open or read (its bytes damaged, a key that is not
/// its own): the others are shown, it stays in the file as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub kind: String,
    pub id: String,
    pub space: SpaceId,
    pub error: String,
    told: bool,
}

fn configure(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    // Freed pages are overwritten, so deleted records do not linger in the file.
    conn.pragma_update(None, "secure_delete", "ON")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

/// The vault file and the organizations kept in memory (S-13).
pub(crate) const DBS: [&str; 2] = ["main", "vol"];

const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value BLOB NOT NULL) STRICT;
CREATE TABLE spaces (
    id TEXT PRIMARY KEY,
    wrapped_key BLOB NOT NULL,
    sealed BLOB NOT NULL,
    rev INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE TABLE records (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    space TEXT NOT NULL REFERENCES spaces(id),
    sealed BLOB NOT NULL,
    rev INTEGER NOT NULL,
    updated INTEGER NOT NULL,
    deleted INTEGER,
    PRIMARY KEY (kind, id)
) STRICT;
CREATE INDEX records_space ON records(space, kind);
CREATE TABLE settings (key TEXT PRIMARY KEY, sealed BLOB NOT NULL) STRICT;
";

/// 0.5.3 (mockup 91, S-13): the spaces of an organization reached on a server live in memory
/// only (`vol`, attached to the vault's connection), never in the file. Reads see both through
/// temporary views of the same names (`records`, `spaces`, `purged`, `merges`); writes name
/// their schema (`main.` or `vol.`, [`Vault::sch`]). Idempotent (a vault locked and unlocked
/// keeps its connection).
fn attach_volatile(conn: &Connection) -> Result<()> {
    let there: bool = conn
        .prepare("SELECT 1 FROM pragma_database_list WHERE name = 'vol'")?
        .exists([])?;
    if !there {
        conn.execute_batch(
            "ATTACH DATABASE ':memory:' AS vol;
             CREATE TABLE vol.spaces (id TEXT PRIMARY KEY, wrapped_key BLOB NOT NULL,
               sealed BLOB NOT NULL, rev INTEGER NOT NULL DEFAULT 1,
               changed INTEGER NOT NULL DEFAULT 0, org TEXT, key_gen INTEGER NOT NULL DEFAULT 1) STRICT;
             CREATE TABLE vol.records (kind TEXT NOT NULL, id TEXT NOT NULL, space TEXT NOT NULL,
               sealed BLOB NOT NULL, rev INTEGER NOT NULL, updated INTEGER NOT NULL, deleted INTEGER,
               changed INTEGER NOT NULL DEFAULT 0, pushed INTEGER NOT NULL DEFAULT 0,
               PRIMARY KEY (kind, id)) STRICT;
             CREATE INDEX vol.records_space ON records(space, kind);
             CREATE INDEX vol.records_unsent ON records(space) WHERE changed > pushed;
             CREATE TABLE vol.purged (kind TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL,
               space TEXT, sent INTEGER NOT NULL DEFAULT 1, PRIMARY KEY (kind, id)) STRICT;
             CREATE TABLE vol.merges (kind TEXT NOT NULL, id TEXT NOT NULL, space TEXT NOT NULL,
               sealed BLOB NOT NULL, at INTEGER NOT NULL) STRICT;
             CREATE TABLE vol.again (kind TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY (kind, id)) STRICT;
             CREATE TABLE vol.cursors (org TEXT PRIMARY KEY, seq INTEGER NOT NULL) STRICT;",
        )?;
    }
    conn.execute_batch(
        "CREATE TEMP VIEW IF NOT EXISTS spaces AS
           SELECT rowid AS ord, id, wrapped_key, sealed, rev, changed, org, key_gen FROM main.spaces
           UNION ALL SELECT rowid + 1000000000000, id, wrapped_key, sealed, rev, changed, org, key_gen FROM vol.spaces;
         CREATE TEMP VIEW IF NOT EXISTS records AS
           SELECT kind, id, space, sealed, rev, updated, deleted, changed, pushed FROM main.records
           UNION ALL SELECT kind, id, space, sealed, rev, updated, deleted, changed, pushed FROM vol.records;
         CREATE TEMP VIEW IF NOT EXISTS purged AS
           SELECT kind, id, at, space, sent FROM main.purged
           UNION ALL SELECT kind, id, at, space, sent FROM vol.purged;
         CREATE TEMP VIEW IF NOT EXISTS merges AS
           SELECT kind, id, space, sealed, at FROM main.merges
           UNION ALL SELECT kind, id, space, sealed, at FROM vol.merges;",
    )?;
    Ok(())
}

/// Columns and table added for sync (25/11/2026): when each row last changed on any device, and
/// records erased for good, so a merge neither brings them back nor loses them. Idempotent.
fn migrate(conn: &Connection) -> Result<()> {
    let has = |table: &str, col: &str| -> Result<bool> {
        let mut st = conn.prepare(&format!(
            "SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"
        ))?;
        Ok(st.exists([col])?)
    };
    for t in ["records", "spaces", "settings"] {
        if !has(t, "changed")? {
            conn.execute_batch(&format!(
                "ALTER TABLE {t} ADD COLUMN changed INTEGER NOT NULL DEFAULT 0"
            ))?;
        }
    }
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS purged (kind TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (kind, id)) STRICT;",
    )?;
    // Pages edited apart (D-151): the copy a sync did not keep, still sealed, waits here for the
    // app to merge it into the kept one (`Vault::take_merges`).
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS merges (kind TEXT NOT NULL, id TEXT NOT NULL, space TEXT NOT NULL, sealed BLOB NOT NULL, at INTEGER NOT NULL) STRICT;",
    )?;
    // D-310: records of an organization written again after being erased, until its server has
    // taken them back (`Changes::again`).
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS again (kind TEXT NOT NULL, id TEXT NOT NULL, PRIMARY KEY (kind, id)) STRICT;",
    )?;
    // Organization spaces (D-59): which organization a space comes from (NULL: this vault's own),
    // its key generation; for records, the `changed` last agreed with the server; for erasures
    // in an organization space, whether the server was told.
    for (t, col, def) in [
        ("spaces", "org", "TEXT"),
        ("spaces", "key_gen", "INTEGER NOT NULL DEFAULT 1"),
        ("records", "pushed", "INTEGER NOT NULL DEFAULT 0"),
        ("purged", "space", "TEXT"),
        ("purged", "sent", "INTEGER NOT NULL DEFAULT 1"),
    ] {
        if !has(t, col)? {
            conn.execute_batch(&format!("ALTER TABLE {t} ADD COLUMN {col} {def}"))?;
        }
    }
    // Events and tasks (0.3.0, D-148): vaults made before kept records to entries and contacts
    // with a CHECK, which SQLite cannot drop: the table is rebuilt without it, in one
    // transaction, rows, revisions and sync columns kept.
    let sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'records'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if sql.is_some_and(|s| s.contains("CHECK")) {
        conn.execute_batch(
            "BEGIN IMMEDIATE;
             CREATE TABLE records_v3 (
                 kind TEXT NOT NULL,
                 id TEXT NOT NULL,
                 space TEXT NOT NULL REFERENCES spaces(id),
                 sealed BLOB NOT NULL,
                 rev INTEGER NOT NULL,
                 updated INTEGER NOT NULL,
                 deleted INTEGER,
                 changed INTEGER NOT NULL DEFAULT 0,
                 pushed INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (kind, id)
             ) STRICT;
             INSERT INTO records_v3(kind, id, space, sealed, rev, updated, deleted, changed, pushed)
               SELECT kind, id, space, sealed, rev, updated, deleted, changed, pushed FROM records;
             DROP TABLE records;
             ALTER TABLE records_v3 RENAME TO records;
             CREATE INDEX records_space ON records(space, kind);
             COMMIT;",
        )?;
    }
    // 22/12/2026 (audit): what an organization's server has not got yet, asked every second:
    // found here, without walking through the files' pieces to read two numbers.
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS records_unsent ON records(space) WHERE changed > pushed;",
    )?;
    Ok(())
}

/// Milliseconds since 1970: orders changes made on different devices.
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Unwraps every space key wrapped to this account (others' spaces are skipped).
fn load_space_keys(
    conn: &Connection,
    account: &KeyPair,
) -> Result<BTreeMap<SpaceId, SymmetricKey>> {
    let mut space_keys = BTreeMap::new();
    let mut st = conn.prepare("SELECT id, wrapped_key FROM spaces")?;
    let rows = st.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
    })?;
    for row in rows {
        let (id, wrapped) = row?;
        let sid = SpaceId(id.parse().map_err(|_| StoreError::Corrupt("space id"))?);
        if let Ok(k) = unwrap_key(account, &wrapped, sid.0.as_bytes()) {
            space_keys.insert(sid, k);
        }
    }
    Ok(space_keys)
}

fn meta_get(conn: &Connection, key: &str) -> Result<Option<Vec<u8>>> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()?)
}

fn meta_set(conn: &Connection, key: &str, value: &[u8]) -> Result<()> {
    conn.execute("INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value])?;
    Ok(())
}

fn aad(kind: &str, id: &str, space: &SpaceId) -> Vec<u8> {
    format!("cleis/{kind}/{id}/{space}").into_bytes()
}

fn blob_id(file: cleis_core::PageId, n: u32) -> String {
    format!("{file}.{n}")
}

/// The key of a space's files, to seal and open their pieces on another thread (D-157).
#[derive(Clone)]
pub struct BlobKey {
    key: SymmetricKey,
    space: SpaceId,
}

impl BlobKey {
    pub fn space(&self) -> SpaceId {
        self.space
    }
    pub fn seal(&self, file: cleis_core::PageId, n: u32, plain: &[u8]) -> Result<Vec<u8>> {
        Ok(seal(
            &self.key,
            &aad("blob", &blob_id(file, n), &self.space),
            plain,
        )?)
    }
    pub fn open(&self, file: cleis_core::PageId, n: u32, sealed: &[u8]) -> Result<Vec<u8>> {
        Ok(open(
            &self.key,
            &aad("blob", &blob_id(file, n), &self.space),
            sealed,
        )?)
    }
}

impl Vault {
    /// Creates a new vault file with one personal space for passwords and one for contacts.
    ///
    /// The file is built under a temporary name next to `path` and renamed once complete, so
    /// an interruption (crash, power loss, full disk) never leaves a half-made vault behind that
    /// the next launch would take for a real one. An existing file at `path` is never replaced.
    pub fn create(path: &Path, password: &str, kdf: KdfParams) -> Result<Self> {
        if path.exists() {
            return Err(StoreError::Exists);
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(format!(".creating-{}", std::process::id()));
        let tmp = std::path::PathBuf::from(tmp);
        let cleanup = |p: &Path| {
            for suffix in ["", "-wal", "-shm", "-journal"] {
                let mut f = p.as_os_str().to_owned();
                f.push(suffix);
                let _ = std::fs::remove_file(std::path::PathBuf::from(f));
            }
        };
        cleanup(&tmp);
        let built = Self::build(&tmp, password, kdf);
        let mut v = match built {
            Ok(v) => v,
            Err(e) => {
                cleanup(&tmp);
                return Err(e);
            }
        };
        // Close (checkpoints the WAL into the main file), rename, reopen with the same keys.
        let conn = std::mem::replace(&mut v.conn, Connection::open_in_memory()?);
        if let Err((_, e)) = conn.close() {
            cleanup(&tmp);
            return Err(e.into());
        }
        if let Err(e) = std::fs::rename(&tmp, path) {
            cleanup(&tmp);
            return Err(StoreError::Io(e.to_string()));
        }
        cleanup(&tmp);
        let conn = Connection::open(path)?;
        configure(&conn)?;
        attach_volatile(&conn)?;
        v.conn = conn;
        Ok(v)
    }

    fn build(path: &Path, password: &str, kdf: KdfParams) -> Result<Self> {
        let conn = Connection::open(path)?;
        configure(&conn)?;
        conn.execute_batch(SCHEMA)?;
        migrate(&conn)?;
        attach_volatile(&conn)?;
        let salt: [u8; 16] = random_bytes()?;
        meta_set(&conn, "format", &FORMAT.to_be_bytes())?;
        meta_set(&conn, "kdf", &serde_json::to_vec(&kdf)?)?;
        meta_set(&conn, "salt", &salt)?;
        let account = KeyPair::generate()?;
        let signing = SigningKeyPair::generate()?;
        let mut v = Vault {
            conn,
            account,
            signing,
            space_keys: BTreeMap::new(),
            home: SpaceId::new(),
            blob_dir: None,
            volatile: Default::default(),
            unread: Default::default(),
        };
        v.seal_account(password, &salt, kdf)?;
        let home = v.create_space(
            "My vault",
            SpaceKind::Personal,
            EncryptionMode::EndToEnd,
            false,
        )?;
        v.home = home;
        meta_set(&v.conn, "home", home.0.as_bytes())?;
        v.create_space(
            "My contacts",
            SpaceKind::Personal,
            EncryptionMode::EndToEnd,
            true,
        )?;
        v.set_setting("vault_columns", &default_vault_columns("EUR"))?;
        v.set_setting("contact_columns", &default_contact_columns())?;
        v.set_setting("preferences", &Preferences::default())?;
        Ok(v)
    }

    fn seal_account(&self, password: &str, salt: &[u8; 16], kdf: KdfParams) -> Result<()> {
        let mk = derive_master_key(password, salt, kdf)?;
        let secrets = AccountSecrets {
            x25519: *self.account.secret_bytes(),
            ed25519: *self.signing.secret_bytes(),
        };
        let plain = Zeroizing::new(serde_json::to_vec(&secrets)?);
        drop(secrets);
        let sealed = seal(&mk.encryption, b"cleis/account", &plain)?;
        meta_set(&self.conn, "account", &sealed)?;
        meta_set(&self.conn, "account_public", &self.account.public().0)?;
        Ok(())
    }

    /// Whether `password` opens this vault (asked again before changing it). Takes as long as
    /// an unlock: run it off the interface thread.
    pub fn check_password(&self, password: &str) -> Result<bool> {
        self.password_check()?.check(password)
    }

    /// What checking the master password needs, read now and checked elsewhere (another thread:
    /// the vault's connection stays here).
    pub fn password_check(&self) -> Result<PasswordCheck> {
        let kdf: KdfParams = serde_json::from_slice(
            &meta_get(&self.conn, "kdf")?.ok_or(StoreError::Corrupt("kdf"))?,
        )?;
        let salt: [u8; 16] = meta_get(&self.conn, "salt")?
            .ok_or(StoreError::Corrupt("salt"))?
            .try_into()
            .map_err(|_| StoreError::Corrupt("salt"))?;
        let sealed = meta_get(&self.conn, "account")?.ok_or(StoreError::Corrupt("account"))?;
        Ok(PasswordCheck { kdf, salt, sealed })
    }

    /// The vault's key derivation settings (kept when the password changes).
    pub fn kdf(&self) -> Result<KdfParams> {
        Ok(serde_json::from_slice(
            &meta_get(&self.conn, "kdf")?.ok_or(StoreError::Corrupt("kdf"))?,
        )?)
    }

    pub(crate) fn reload_space_keys(&mut self) -> Result<()> {
        self.space_keys = load_space_keys(&self.conn, &self.account)?;
        Ok(())
    }

    /// Brings the key derivation up to `kdf` with the same password (audit S-12); the date of
    /// the last password change stays.
    pub fn upgrade_kdf(&mut self, password: &str, kdf: KdfParams) -> Result<()> {
        let salt: [u8; 16] = random_bytes()?;
        let tx = self.conn.unchecked_transaction()?;
        meta_set(&self.conn, "kdf", &serde_json::to_vec(&kdf)?)?;
        meta_set(&self.conn, "salt", &salt)?;
        self.seal_account(password, &salt, kdf)?;
        tx.commit()?;
        Ok(())
    }

    /// Re-seals the account secrets under a new master password. Records are untouched.
    pub fn change_password(&mut self, new_password: &str, kdf: KdfParams) -> Result<()> {
        let salt: [u8; 16] = random_bytes()?;
        let tx = self.conn.unchecked_transaction()?;
        meta_set(&self.conn, "kdf", &serde_json::to_vec(&kdf)?)?;
        meta_set(&self.conn, "salt", &salt)?;
        self.seal_account(new_password, &salt, kdf)?;
        meta_set(&self.conn, "password_changed", &now_ms().to_be_bytes())?;
        tx.commit()?;
        Ok(())
    }

    pub fn create_space(
        &mut self,
        name: &str,
        kind: SpaceKind,
        mode: EncryptionMode,
        for_contacts: bool,
    ) -> Result<SpaceId> {
        let id = SpaceId::new();
        let key = SymmetricKey::generate()?;
        let info = SpaceInfo {
            id,
            name: name.to_owned(),
            kind,
            mode,
            for_contacts,
            unfiled: false,
            icon: None,
            calendar: false,
            admin: false,
            billing: false,
            app: None,
            library: false,
        };
        let wrapped = wrap_key(&self.account.public(), &key, id.0.as_bytes())?;
        let sealed = seal(
            &key,
            &aad("space", &id.to_string(), &id),
            &serde_json::to_vec(&info)?,
        )?;
        self.conn.execute(
            "INSERT INTO main.spaces(id, wrapped_key, sealed, changed) VALUES (?1, ?2, ?3, ?4)",
            params![id.to_string(), wrapped, sealed, now_ms()],
        )?;
        self.space_keys.insert(id, key);
        Ok(id)
    }

    /// Marks a space as an organization's calendar (D-149; the demo, the tests: the app makes
    /// them through the organization).
    /// Lot 70 (D-245): the organization's Billing space (the demo makes one this way).
    pub fn mark_billing(&mut self, id: SpaceId) -> Result<()> {
        self.update_space(id, |info| info.billing = true)
    }
    /// The organization's admins' space (mockup 69d; the demo makes one this way).
    pub fn mark_admin(&mut self, id: SpaceId) -> Result<()> {
        self.update_space(id, |info| info.admin = true)
    }
    pub fn mark_calendar(&mut self, id: SpaceId) -> Result<()> {
        self.update_space(id, |info| info.calendar = true)
    }

    pub fn rename_space(&mut self, id: SpaceId, name: &str) -> Result<()> {
        self.update_space(id, |info| info.name = name.to_owned())
    }

    /// Sets a folder's icon (mockup 48g); `None`: back to the folder icon.
    pub fn set_space_icon(&mut self, id: SpaceId, icon: Option<&str>) -> Result<()> {
        self.update_space(id, |info| info.icon = icon.map(str::to_owned))
    }

    /// Changes a space's sealed info and seals it again with its key.
    fn update_space(&mut self, id: SpaceId, f: impl FnOnce(&mut SpaceInfo)) -> Result<()> {
        let mut info = self
            .spaces()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or(StoreError::UnknownSpace)?;
        f(&mut info);
        let key = self.key(id)?;
        let sealed = seal(
            key,
            &aad("space", &id.to_string(), &id),
            &serde_json::to_vec(&info)?,
        )?;
        for db in DBS {
            self.conn.execute(
                &format!(
                    "UPDATE {db}.spaces SET sealed = ?2, rev = rev + 1, changed = MAX(?3, changed + 1) WHERE id = ?1"
                ),
                params![id.to_string(), sealed, now_ms()],
            )?;
        }
        Ok(())
    }

    pub fn spaces(&self) -> Result<Vec<SpaceInfo>> {
        let mut st = self
            .conn
            .prepare("SELECT id, sealed FROM spaces ORDER BY ord")?;
        let rows = st.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
        })?;
        let mut out = vec![];
        for row in rows {
            let (id, sealed) = row?;
            let sid = SpaceId(id.parse().map_err(|_| StoreError::Corrupt("space id"))?);
            let Ok(key) = self.key(sid) else { continue }; // not shared with this account
            let one = open(key, &aad("space", &id, &sid), &sealed)
                .map_err(StoreError::from)
                .and_then(|plain| Ok(serde_json::from_slice(&plain)?));
            if let Some(v) = self.read_or_note("space", &id, sid, one) {
                out.push(v);
            }
        }
        Ok(out)
    }

    fn key(&self, space: SpaceId) -> Result<&SymmetricKey> {
        self.space_keys.get(&space).ok_or(StoreError::UnknownSpace)
    }

    /// Ed25519 identity of this account (activity log, signed writes).
    pub fn signing_key(&self) -> &SigningKeyPair {
        &self.signing
    }

    pub fn account_public(&self) -> seamline_crypto::PublicKey {
        self.account.public()
    }

    fn put<T: Serialize>(
        &self,
        kind: &str,
        id: &str,
        space: SpaceId,
        updated: i64,
        value: &T,
    ) -> Result<()> {
        let plain = Zeroizing::new(serde_json::to_vec(value)?);
        self.put_raw(kind, id, space, updated, &plain)
    }

    fn put_raw(
        &self,
        kind: &str,
        id: &str,
        space: SpaceId,
        updated: i64,
        plain: &[u8],
    ) -> Result<()> {
        let sealed = seal(self.key(space)?, &aad(kind, id, &space), plain)?;
        let db = self.sch(space)?;
        // Moved between this computer and an organization kept in memory: one row, never two.
        let rev = self.leave_other(db, kind, id)?;
        self.conn.execute(
            &format!("INSERT INTO {db}.records(kind, id, space, sealed, rev, updated, deleted, changed) VALUES (?1, ?2, ?3, ?4, ?7, ?5, NULL, ?6)
             ON CONFLICT(kind, id) DO UPDATE SET space = excluded.space, sealed = excluded.sealed,
               rev = records.rev + 1, updated = excluded.updated, deleted = NULL,
               changed = MAX(excluded.changed, records.changed + 1)"),
            params![kind, id, space.to_string(), sealed, updated, now_ms(), rev + 1],
        )?;
        self.unerase(kind, id, space)
    }

    /// Written again after being erased (Ctrl+Z in the calendar): no longer erased; in an
    /// organization's space, its server is told so with the record (D-310).
    fn unerase(&self, kind: &str, id: &str, space: SpaceId) -> Result<()> {
        let mut was = 0;
        for db in DBS {
            was += self.conn.execute(
                &format!("DELETE FROM {db}.purged WHERE kind = ?1 AND id = ?2"),
                params![kind, id],
            )?;
        }
        if was > 0 {
            let db = self.sch(space)?;
            self.conn.execute(
                &format!(
                    "INSERT OR IGNORE INTO {db}.again(kind, id)
                     SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM {db}.spaces WHERE id = ?3 AND org IS NOT NULL)"
                ),
                params![kind, id, space.to_string()],
            )?;
        }
        Ok(())
    }

    fn load_all<T: DeserializeOwned>(&self, kind: &str, deleted: bool) -> Result<Vec<T>> {
        let sql = if deleted {
            "SELECT id, space, sealed FROM records WHERE kind = ?1 AND deleted IS NOT NULL ORDER BY id"
        } else {
            "SELECT id, space, sealed FROM records WHERE kind = ?1 AND deleted IS NULL ORDER BY id"
        };
        let mut st = self.conn.prepare(sql)?;
        let rows = st.query_map([kind], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        })?;
        let mut out = vec![];
        for row in rows {
            let (id, space, sealed) = row?;
            let sid = SpaceId(
                space
                    .parse()
                    .map_err(|_| StoreError::Corrupt("record space"))?,
            );
            let Ok(key) = self.key(sid) else { continue }; // space not shared with us
            // D-313: one damaged record no longer hides all the others.
            let one = open(key, &aad(kind, &id, &sid), &sealed)
                .map_err(StoreError::from)
                .map(Zeroizing::new)
                .and_then(|plain| Ok(serde_json::from_slice(&plain)?));
            if let Some(v) = self.read_or_note(kind, &id, sid, one) {
                out.push(v);
            }
        }
        Ok(out)
    }

    /// What was read, or the record noted as one that does not open.
    fn read_or_note<T>(&self, kind: &str, id: &str, space: SpaceId, r: Result<T>) -> Option<T> {
        let mut unread = self.unread.borrow_mut();
        let key = (kind.to_owned(), id.to_owned());
        match r {
            Ok(v) => {
                // A good copy came back since (a sync, a restored backup).
                if !unread.is_empty() {
                    unread.remove(&key);
                }
                Some(v)
            }
            Err(e) => {
                unread.entry(key).or_insert_with(|| Unread {
                    kind: kind.to_owned(),
                    id: id.to_owned(),
                    space,
                    error: e.to_string(),
                    told: false,
                });
                None
            }
        }
    }

    /// The records that do not open, each given once (the app writes it in its log).
    pub fn new_unread(&self) -> Vec<Unread> {
        self.unread
            .borrow_mut()
            .values_mut()
            .filter(|u| !u.told)
            .map(|u| {
                u.told = true;
                u.clone()
            })
            .collect()
    }

    /// Whether a record of `kind` does not open (in `space` when given): what follows a list
    /// (a mailbox, a folder) must not take it for erased.
    pub fn has_unread(&self, kind: &str, space: Option<SpaceId>) -> bool {
        self.unread
            .borrow()
            .values()
            .any(|u| u.kind == kind && space.is_none_or(|s| s == u.space) && self.still_there(u))
    }

    /// Still in the vault (one erased since is no longer unread).
    fn still_there(&self, u: &Unread) -> bool {
        self.conn
            .prepare("SELECT 1 FROM records WHERE kind = ?1 AND id = ?2")
            .and_then(|mut st| st.exists([&u.kind, &u.id]))
            .unwrap_or(true)
    }

    fn soft_delete(&self, kind: &str, id: &str, at: i64) -> Result<bool> {
        let mut n = 0;
        for db in DBS {
            n += self.conn.execute(&format!("UPDATE {db}.records SET deleted = ?3, rev = rev + 1, changed = MAX(?4, changed + 1) WHERE kind = ?1 AND id = ?2 AND deleted IS NULL"), params![kind, id, at, now_ms()])?;
        }
        Ok(n == 1)
    }

    fn restore(&self, kind: &str, id: &str) -> Result<bool> {
        let mut n = 0;
        for db in DBS {
            n += self.conn.execute(&format!("UPDATE {db}.records SET deleted = NULL, rev = rev + 1, changed = MAX(?3, changed + 1) WHERE kind = ?1 AND id = ?2 AND deleted IS NOT NULL"), params![kind, id, now_ms()])?;
        }
        Ok(n == 1)
    }

    /// Runs `f` with the temporary views of S-13 dropped (a VACUUM replays the file's schema,
    /// whose unqualified names would meet the views), then puts them back.
    pub(crate) fn without_views<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        self.conn.execute_batch(
            "DROP VIEW IF EXISTS temp.spaces; DROP VIEW IF EXISTS temp.records;
             DROP VIEW IF EXISTS temp.purged; DROP VIEW IF EXISTS temp.merges;",
        )?;
        let r = f(&self.conn);
        attach_volatile(&self.conn)?;
        r
    }

    /// The vault file (never what is kept in memory) copied whole to `dest`.
    pub(crate) fn vacuum_into(&self, dest: &std::path::Path) -> Result<()> {
        self.without_views(|c| {
            c.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])?;
            Ok(())
        })
    }

    /// `main` for this computer's spaces, `vol` for those of an organization kept in memory.
    pub(crate) fn sch(&self, space: SpaceId) -> Result<&'static str> {
        Ok(if self.is_volatile(space)? {
            "vol"
        } else {
            "main"
        })
    }

    /// Whether a space lives in memory only (an organization reached on a server, S-13).
    pub fn is_volatile(&self, space: SpaceId) -> Result<bool> {
        Ok(self
            .conn
            .prepare_cached("SELECT 1 FROM vol.spaces WHERE id = ?1")?
            .exists([space.to_string()])?)
    }

    /// The row `(kind, id)` taken out of the schema other than `db` (a record moved between
    /// this computer and an organization kept in memory); gives its revision (0: none).
    fn leave_other(&self, db: &str, kind: &str, id: &str) -> Result<i64> {
        let other = if db == "vol" { "main" } else { "vol" };
        let rev: Option<i64> = self
            .conn
            .query_row(
                &format!("SELECT rev FROM {other}.records WHERE kind = ?1 AND id = ?2"),
                params![kind, id],
                |r| r.get(0),
            )
            .optional()?;
        if rev.is_some() {
            self.conn.execute(
                &format!("DELETE FROM {other}.records WHERE kind = ?1 AND id = ?2"),
                params![kind, id],
            )?;
        }
        Ok(rev.unwrap_or(0))
    }

    /// Erases a record for good (emptying the trash).
    fn purge(&self, kind: &str, id: &str) -> Result<bool> {
        let row: Option<(String, bool, i64)> = self
            .conn
            .query_row(
                "SELECT r.space, s.org IS NOT NULL, r.changed FROM records r JOIN spaces s ON s.id = r.space WHERE r.kind = ?1 AND r.id = ?2",
                params![kind, id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        // Never before the record's own last change: one dated by a computer whose clock is
        // ahead would come back with the next sync.
        let at = row.as_ref().map_or(0, |r| r.2).max(now_ms());
        let mut n = 0;
        for db in DBS {
            n += self.conn.execute(
                &format!("DELETE FROM {db}.records WHERE kind = ?1 AND id = ?2"),
                params![kind, id],
            )?;
        }
        // Remembered so a sync does not bring it back from another copy; an organization's
        // erasure waits to be sent to its server.
        let (space, org) = row.map(|r| (r.0, r.1)).unzip();
        let db = match space.as_deref().and_then(|s| s.parse().ok()) {
            Some(s) => self.sch(SpaceId(s))?,
            None => "main",
        };
        self.conn.execute(
            &format!("INSERT INTO {db}.purged(kind, id, at, space, sent) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(kind, id) DO UPDATE SET at = excluded.at, space = excluded.space, sent = excluded.sent"),
            params![kind, id, at, space, !org.unwrap_or(false)],
        )?;
        self.no_again(kind, id)?;
        Ok(n == 1)
    }

    /// Not waiting to be taken back any more: erased once more, or the server has answered.
    pub(crate) fn no_again(&self, kind: &str, id: &str) -> Result<()> {
        for db in DBS {
            self.conn.execute(
                &format!("DELETE FROM {db}.again WHERE kind = ?1 AND id = ?2"),
                params![kind, id],
            )?;
        }
        Ok(())
    }

    pub fn put_entry(&self, e: &Entry) -> Result<()> {
        self.put("entry", &e.id.to_string(), e.space, e.updated, e)
    }
    pub fn entries(&self) -> Result<Vec<Entry>> {
        self.load_all("entry", false)
    }
    pub fn trashed_entries(&self) -> Result<Vec<Entry>> {
        self.load_all("entry", true)
    }
    pub fn delete_entry(&self, id: EntryId) -> Result<bool> {
        self.soft_delete("entry", &id.to_string(), cleis_core::now())
    }
    pub fn restore_entry(&self, id: EntryId) -> Result<bool> {
        self.restore("entry", &id.to_string())
    }
    pub fn purge_entry(&self, id: EntryId) -> Result<bool> {
        self.purge("entry", &id.to_string())
    }

    pub fn put_contact(&self, c: &Contact) -> Result<()> {
        self.put("contact", &c.id.to_string(), c.space, c.updated, c)
    }
    pub fn contacts(&self) -> Result<Vec<Contact>> {
        self.load_all("contact", false)
    }
    /// Erases a contact for good (deleting from the inspector, merging duplicates).
    pub fn purge_contact(&self, id: ContactId) -> Result<bool> {
        self.purge("contact", &id.to_string())
    }
    pub fn delete_contact(&self, id: ContactId) -> Result<bool> {
        self.soft_delete("contact", &id.to_string(), cleis_core::now())
    }
    /// Contacts in the trash (30/11/2026), restorable until it is emptied.
    pub fn trashed_contacts(&self) -> Result<Vec<Contact>> {
        self.load_all("contact", true)
    }
    pub fn restore_contact(&self, id: ContactId) -> Result<bool> {
        self.restore("contact", &id.to_string())
    }

    /// A Library page (D-151): its CRDT document as bytes.
    pub fn put_page(
        &self,
        id: cleis_core::PageId,
        space: SpaceId,
        updated: i64,
        doc: &[u8],
    ) -> Result<()> {
        self.put_raw("page", &id.to_string(), space, updated, doc)
    }
    /// Every page this vault can open: id, space, document.
    pub fn pages(&self) -> Result<Vec<(cleis_core::PageId, SpaceId, Vec<u8>)>> {
        self.load_raw("SELECT id, space, sealed FROM records WHERE kind = 'page' AND deleted IS NULL ORDER BY id", "page")
    }
    pub fn purge_page(&self, id: cleis_core::PageId) -> Result<bool> {
        self.purge("page", &id.to_string())
    }
    /// The copies of pages a sync set aside (see the `merges` table), opened; they are gone
    /// from the vault once read.
    pub fn take_merges(&self) -> Result<Vec<(cleis_core::PageId, SpaceId, Vec<u8>)>> {
        let out = self.load_raw(
            "SELECT id, space, sealed FROM merges WHERE kind = 'page' ORDER BY at",
            "page",
        )?;
        for db in DBS {
            self.conn
                .execute(&format!("DELETE FROM {db}.merges WHERE kind = 'page'"), [])?;
        }
        Ok(out)
    }

    /// 16/12/2026: the label colours of an organization that a sync set aside (another
    /// member's, or this vault's own replaced by theirs): merged label by label by the app.
    pub fn take_label_merges(&self) -> Result<Vec<cleis_core::contact::SharedLabels>> {
        let rows: Vec<(String, String, Vec<u8>)> = {
            let mut st = self.conn.prepare(
                "SELECT id, space, sealed FROM merges WHERE kind = 'clabel' ORDER BY at",
            )?;
            let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            it.collect::<std::result::Result<_, _>>()?
        };
        let mut out = vec![];
        for (id, space, sealed) in rows {
            let Ok(sid) = space.parse() else { continue };
            let sid = SpaceId(sid);
            let Ok(key) = self.key(sid) else { continue };
            let Ok(plain) = open(key, &aad("clabel", &id, &sid), &sealed) else {
                continue;
            };
            if let Ok(l) = serde_json::from_slice(&plain) {
                out.push(l);
            }
        }
        for db in DBS {
            self.conn.execute(
                &format!("DELETE FROM {db}.merges WHERE kind = 'clabel'"),
                [],
            )?;
        }
        Ok(out)
    }

    fn load_raw(
        &self,
        sql: &str,
        kind: &str,
    ) -> Result<Vec<(cleis_core::PageId, SpaceId, Vec<u8>)>> {
        let mut st = self.conn.prepare(sql)?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Vec<u8>>(2)?,
            ))
        })?;
        let mut out = vec![];
        for row in rows {
            let (id, space, sealed) = row?;
            let (Ok(pid), Ok(sid)) = (id.parse(), space.parse()) else {
                continue;
            };
            let sid = SpaceId(sid);
            let Ok(key) = self.key(sid) else { continue };
            let one = open(key, &aad(kind, &id, &sid), &sealed).map_err(StoreError::from);
            if let Some(plain) = self.read_or_note(kind, &id, sid, one) {
                out.push((cleis_core::PageId(pid), sid, plain));
            }
        }
        Ok(out)
    }

    // ---- Files of the Library (D-157) ----
    //
    // A file's content is cut in pieces of `cleis_core::library::CHUNK`, each a sealed record of
    // kind `blob` (id `<file>.<n>`) in the file's space: synced, sent to an organization's
    // server and erased like any record.

    /// What seals and opens the pieces of `space`'s files away from the vault (a thread that
    /// reads or writes a big file).
    pub fn blob_key(&self, space: SpaceId) -> Result<BlobKey> {
        Ok(BlobKey {
            key: self.key(space)?.clone(),
            space,
        })
    }
    /// Keeps a piece sealed by [`BlobKey::seal`].
    pub fn put_sealed_blob(
        &self,
        space: SpaceId,
        file: cleis_core::PageId,
        n: u32,
        sealed: &[u8],
    ) -> Result<()> {
        let id = blob_id(file, n);
        let db = self.sch(space)?;
        // D-296: the piece in the Stack folder, its row without bytes (never for an
        // organization kept in memory, S-13).
        let sealed: &[u8] = match &self.blob_dir {
            Some(dir) if db == "main" => {
                Self::write_piece(dir, &id, sealed)?;
                &[]
            }
            _ => sealed,
        };
        self.leave_other(db, "blob", &id)?;
        self.conn.execute(
            &format!("INSERT INTO {db}.records(kind, id, space, sealed, rev, updated, deleted, changed) VALUES ('blob', ?1, ?2, ?3, 1, ?4, NULL, ?5)
             ON CONFLICT(kind, id) DO UPDATE SET space = excluded.space, sealed = excluded.sealed,
               rev = records.rev + 1, updated = excluded.updated, deleted = NULL,
               changed = MAX(excluded.changed, records.changed + 1)"),
            params![id, space.to_string(), sealed, cleis_core::now(), now_ms()],
        )?;
        self.unerase("blob", &id, space)
    }
    /// A piece as kept: its space and its sealed bytes (`None` when it has not come yet).
    pub fn sealed_blob(
        &self,
        file: cleis_core::PageId,
        n: u32,
    ) -> Result<Option<(SpaceId, Vec<u8>)>> {
        let row: Option<(String, Vec<u8>)> = self
            .conn
            .query_row(
                "SELECT space, sealed FROM records WHERE kind = 'blob' AND id = ?1 AND deleted IS NULL",
                params![blob_id(file, n)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((sp, b)) = row else { return Ok(None) };
        let b = self.blob_bytes(&blob_id(file, n), b)?;
        Ok(sp.parse().ok().map(|u| (SpaceId(u), b)))
    }
    /// Erases a file's pieces (the file erased for good, or replaced by a shorter version).
    pub fn purge_blobs(&self, file: cleis_core::PageId, from: u32) -> Result<()> {
        let ids: Vec<String> = {
            let mut st = self
                .conn
                .prepare("SELECT id FROM records WHERE kind = 'blob' AND id LIKE ?1")?;
            let rows = st.query_map(params![format!("{file}.%")], |r| r.get::<_, String>(0))?;
            rows.filter_map(|r| r.ok()).collect()
        };
        for id in ids {
            let n: u32 = id
                .rsplit('.')
                .next()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
            if n >= from {
                self.purge("blob", &id)?;
                self.remove_piece(&id);
            }
        }
        Ok(())
    }

    pub fn put_event(&self, e: &Event) -> Result<()> {
        self.put("event", &e.id.to_string(), e.space, e.updated, e)
    }
    pub fn events(&self) -> Result<Vec<Event>> {
        self.load_all("event", false)
    }
    /// Erases an event for good (emptying the calendar's trash).
    pub fn purge_event(&self, id: EventId) -> Result<bool> {
        self.purge("event", &id.to_string())
    }
    /// Moves an event to the calendar's trash (D-161), restorable until it is emptied.
    pub fn delete_event(&self, id: EventId) -> Result<bool> {
        self.soft_delete("event", &id.to_string(), cleis_core::now())
    }
    pub fn restore_event(&self, id: EventId) -> Result<bool> {
        self.restore("event", &id.to_string())
    }
    pub fn trashed_events(&self) -> Result<Vec<Event>> {
        self.load_all("event", true)
    }

    /// D-176: this computer's line among the vault's devices (in My vault's home space).
    pub fn put_device(&self, d: &cleis_core::device::Device) -> Result<()> {
        self.put("device", &d.id, self.home_space(), d.last_seen, d)
    }
    pub fn devices(&self) -> Result<Vec<cleis_core::device::Device>> {
        self.load_all("device", false)
    }
    /// A computer forgotten: it writes itself back at its next sync if it still has the vault.
    pub fn purge_device(&self, id: &str) -> Result<bool> {
        self.purge("device", id)
    }

    pub fn put_task(&self, t: &Task) -> Result<()> {
        self.put("task", &t.id.to_string(), t.space, t.updated, t)
    }
    pub fn tasks(&self) -> Result<Vec<Task>> {
        self.load_all("task", false)
    }
    pub fn purge_task(&self, id: TaskId) -> Result<bool> {
        self.purge("task", &id.to_string())
    }
    pub fn delete_task(&self, id: TaskId) -> Result<bool> {
        self.soft_delete("task", &id.to_string(), cleis_core::now())
    }
    pub fn restore_task(&self, id: TaskId) -> Result<bool> {
        self.restore("task", &id.to_string())
    }
    pub fn trashed_tasks(&self) -> Result<Vec<Task>> {
        self.load_all("task", true)
    }

    /// A member's answer to an event (`Reply::record_id`), in the event's space.
    pub fn put_reply(&self, space: SpaceId, r: &Reply) -> Result<()> {
        self.put(
            "reply",
            &Reply::record_id(r.event, r.member),
            space,
            r.at,
            r,
        )
    }
    pub fn replies(&self) -> Result<Vec<Reply>> {
        self.load_all("reply", false)
    }
    pub fn purge_reply(&self, event: EventId, member: cleis_core::MemberId) -> Result<bool> {
        self.purge("reply", &Reply::record_id(event, member))
    }

    pub fn put_group(&self, space: SpaceId, g: &Group) -> Result<()> {
        self.put("group", &g.id.to_string(), space, g.updated, g)
    }
    /// The groups with the space they are in.
    pub fn groups(&self) -> Result<Vec<Group>> {
        self.load_all("group", false)
    }
    pub fn purge_group(&self, id: GroupId) -> Result<bool> {
        self.purge("group", &id.to_string())
    }

    /// An organization's calendar link for everyone (mockup 59h), in its calendar space.
    pub fn put_org_sub(&self, space: SpaceId, o: &cleis_core::work::OrgSub) -> Result<()> {
        self.put("osub", &o.id, space, o.updated, o)
    }
    pub fn org_subs(&self) -> Result<Vec<cleis_core::work::OrgSub>> {
        self.load_all("osub", false)
    }
    pub fn purge_org_sub(&self, id: &str) -> Result<bool> {
        self.purge("osub", id)
    }

    /// Billing (lot 70, D-245): a record of one of the `b…` kinds (settings, catalog, costs,
    /// quotes, invoices, purchases, projects, shared figures), sealed in its space.
    pub fn put_bill<T: Serialize>(
        &self,
        kind: &str,
        id: &str,
        space: SpaceId,
        updated: i64,
        value: &T,
    ) -> Result<()> {
        debug_assert!(kind.starts_with('b'));
        self.put(kind, &format!("{id}-{space}"), space, updated, value)
    }
    /// Every record of a Billing kind this vault opens.
    pub fn bills<T: DeserializeOwned>(&self, kind: &str) -> Result<Vec<T>> {
        self.load_all(kind, false)
    }
    pub fn purge_bill(&self, kind: &str, id: &str, space: SpaceId) -> Result<bool> {
        self.purge(kind, &format!("{id}-{space}"))
    }

    /// D-251: a record of one of Reelin's `r.…` kinds, sealed in its space (Cleis never reads
    /// them; Reelin uses these through the same vault).
    pub fn put_reelin<T: Serialize>(
        &self,
        kind: &str,
        id: &str,
        space: SpaceId,
        updated: i64,
        value: &T,
    ) -> Result<()> {
        debug_assert!(kind.starts_with("r.") && cleis_core::is_record_kind(kind));
        self.put(kind, id, space, updated, value)
    }

    /// Every record of a Reelin kind this vault opens.
    pub fn reelin<T: DeserializeOwned>(&self, kind: &str) -> Result<Vec<T>> {
        self.load_all(kind, false)
    }

    /// A Reelin record erased.
    pub fn purge_reelin(&self, kind: &str, id: &str) -> Result<bool> {
        self.purge(kind, id)
    }

    /// An organization's mailbox of contacts (mockup 69d), in its admins' space.
    pub fn put_mailbox(&self, m: &cleis_core::mailbox::Mailbox) -> Result<()> {
        self.put(
            "mbox",
            &format!("{}-{}", m.id, m.space),
            m.space,
            m.updated,
            m,
        )
    }
    /// Every mailbox this vault opens (an admin of its organization).
    pub fn mailboxes(&self) -> Result<Vec<cleis_core::mailbox::Mailbox>> {
        self.load_all("mbox", false)
    }
    pub fn purge_mailbox(&self, space: SpaceId, id: &str) -> Result<bool> {
        self.purge("mbox", &format!("{id}-{space}"))
    }

    /// My calendar as an organization's members may see it (one per member and space).
    pub fn put_mirror(&self, space: SpaceId, m: &Mirror) -> Result<()> {
        self.put(
            "mirror",
            &format!("{}.{}", m.member, space),
            space,
            m.updated,
            m,
        )
    }
    pub fn mirrors(&self) -> Result<Vec<Mirror>> {
        self.load_all("mirror", false)
    }

    /// Writes many records in one transaction (imports).
    pub fn put_entries(&mut self, es: &[Entry]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for e in es {
            self.put_entry(e)?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn put_contacts(&mut self, cs: &[Contact]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for c in cs {
            self.put_contact(c)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn set_setting<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let sealed = seal(
            self.key(self.home)?,
            &aad("setting", key, &self.home),
            &serde_json::to_vec(value)?,
        )?;
        self.conn.execute("INSERT INTO main.settings(key, sealed, changed) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET sealed = excluded.sealed, changed = MAX(excluded.changed, settings.changed + 1)", params![key, sealed, now_ms()])?;
        Ok(())
    }

    fn setting<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let Some(sealed): Option<Vec<u8>> = self
            .conn
            .query_row("SELECT sealed FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?
        else {
            return Ok(None);
        };
        let plain = open(
            self.key(self.home)?,
            &aad("setting", key, &self.home),
            &sealed,
        )?;
        Ok(Some(serde_json::from_slice(&plain)?))
    }

    pub fn vault_columns(&self) -> Result<Vec<ColumnDef>> {
        Ok(match self.setting::<Vec<ColumnDef>>("vault_columns")? {
            // Built-in columns added by a newer version join the saved ones (D-102).
            Some(saved) => {
                cleis_core::column::with_new_builtins(saved, default_vault_columns("EUR"))
            }
            None => default_vault_columns("EUR"),
        })
    }
    pub fn set_vault_columns(&self, c: &[ColumnDef]) -> Result<()> {
        self.set_setting("vault_columns", &c)
    }
    pub fn contact_columns(&self) -> Result<Vec<ColumnDef>> {
        // D-269: built-in columns added by a newer version (Trades) join the saved ones.
        Ok(match self.setting::<Vec<ColumnDef>>("contact_columns")? {
            Some(saved) => cleis_core::column::with_new_contact_builtins(saved),
            None => default_contact_columns(),
        })
    }
    pub fn set_contact_columns(&self, c: &[ColumnDef]) -> Result<()> {
        self.set_setting("contact_columns", &c)
    }
    /// 14/12/2026, contact types retired: what the types held, read once to keep their
    /// fields. The fields of this vault's types (their column ids), and those of the
    /// organizations' types with their definitions (a member had them from the type only).
    pub fn retired_contact_types(
        &self,
    ) -> Result<(
        Vec<cleis_core::ColumnId>,
        Vec<cleis_core::column::ColumnDef>,
    )> {
        #[derive(serde::Deserialize)]
        struct Ty {
            #[serde(default)]
            fields: Vec<cleis_core::ColumnId>,
        }
        #[derive(serde::Deserialize)]
        struct Shared {
            ty: Ty,
            #[serde(default)]
            fields: Vec<cleis_core::column::ColumnDef>,
        }
        let mut ids: Vec<cleis_core::ColumnId> = self
            .setting::<Vec<Ty>>("contact_types")?
            .unwrap_or_default()
            .into_iter()
            .flat_map(|t| t.fields)
            .collect();
        let mut defs = vec![];
        for x in self.load_all::<Shared>("ctype", false)? {
            ids.extend(x.ty.fields);
            defs.extend(x.fields);
        }
        Ok((ids, defs))
    }
    /// The types forgotten once their fields were kept: the setting emptied, the organizations'
    /// type records taken out of this copy (the server keeps them for an older app).
    pub fn forget_contact_types(&self) -> Result<()> {
        self.set_setting("contact_types", &Vec::<()>::new())?;
        #[derive(serde::Deserialize)]
        struct Id {
            ty: IdOnly,
        }
        #[derive(serde::Deserialize)]
        struct IdOnly {
            id: String,
        }
        for x in self.load_all::<Id>("ctype", true)? {
            self.purge("ctype", &x.ty.id)?;
        }
        Ok(())
    }
    /// The colours of an organization's contact labels (one record per organization).
    pub fn put_shared_labels(&self, l: &cleis_core::contact::SharedLabels) -> Result<()> {
        let id = cleis_core::contact::SharedLabels::record_id(l.space);
        self.put("clabel", &id, l.space, l.updated, l)
    }
    pub fn shared_labels(&self) -> Result<Vec<cleis_core::contact::SharedLabels>> {
        self.load_all("clabel", false)
    }
    pub fn preferences(&self) -> Result<Preferences> {
        Ok(self
            .setting::<Preferences>("preferences")?
            .unwrap_or_default()
            .upgraded())
    }
    /// The preferences if they were ever saved (a new vault has none).
    pub fn saved_preferences(&self) -> Result<Option<Preferences>> {
        self.setting::<Preferences>("preferences")
            .map(|p| p.map(Preferences::upgraded))
    }
    /// Saved with a stamp on each setting that changed since the saved ones (D-225: merged
    /// setting by setting after a sync); `p`'s stamps follow.
    pub fn set_preferences(&self, p: &mut Preferences) -> Result<()> {
        let before = self.saved_preferences()?.unwrap_or_default();
        p.stamp_from(&before, now_ms());
        self.set_setting("preferences", p)
    }

    /// Saved as given, stamps included (the merge after a sync).
    pub fn put_preferences(&self, p: &Preferences) -> Result<()> {
        self.set_setting("preferences", p)
    }

    /// Personal space where new entries go by default.
    pub fn home_space(&self) -> SpaceId {
        self.home
    }

    /// Drops every key; the file stays as it is.
    pub fn lock(self) -> LockedVault {
        LockedVault { conn: self.conn }
    }
}

impl LockedVault {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let format = meta_get(&conn, "format")
            .map_err(|_| StoreError::NotAVault)?
            .ok_or(StoreError::NotAVault)?;
        let format = i64::from_be_bytes(format.try_into().map_err(|_| StoreError::NotAVault)?);
        if format > FORMAT {
            return Err(StoreError::TooNew);
        }
        configure(&conn)?;
        migrate(&conn)?;
        Ok(Self { conn })
    }

    pub fn unlock(self, password: &str) -> Result<Vault> {
        if meta_get(&self.conn, "account")?.is_none() {
            return Err(StoreError::NoPassword);
        }
        let kdf: KdfParams = serde_json::from_slice(
            &meta_get(&self.conn, "kdf")?.ok_or(StoreError::Corrupt("kdf"))?,
        )?;
        let salt: [u8; 16] = meta_get(&self.conn, "salt")?
            .ok_or(StoreError::Corrupt("salt"))?
            .try_into()
            .map_err(|_| StoreError::Corrupt("salt"))?;
        let sealed = meta_get(&self.conn, "account")?.ok_or(StoreError::Corrupt("account"))?;
        let mk = derive_master_key(password, &salt, kdf)?;
        let plain = Zeroizing::new(
            open(&mk.encryption, b"cleis/account", &sealed)
                .map_err(|_| StoreError::WrongPassword)?,
        );
        self.unlock_with_secrets(&plain)
    }

    fn home(&self) -> Result<SpaceId> {
        let home_bytes = meta_get(&self.conn, "home")?.ok_or(StoreError::Corrupt("home"))?;
        Ok(SpaceId(
            uuid::Uuid::from_slice(&home_bytes).map_err(|_| StoreError::Corrupt("home"))?,
        ))
    }

    fn unlock_with_secrets(self, plain: &[u8]) -> Result<Vault> {
        let secrets: AccountSecrets = serde_json::from_slice(plain)?;
        let account = KeyPair::from_secret_bytes(secrets.x25519);
        let signing = SigningKeyPair::from_secret_bytes(secrets.ed25519);
        let home = self.home()?;
        attach_volatile(&self.conn)?;
        let space_keys = load_space_keys(&self.conn, &account)?;
        Ok(Vault {
            conn: self.conn,
            account,
            signing,
            space_keys,
            home,
            blob_dir: None,
            volatile: Default::default(),
            unread: Default::default(),
        })
    }
}

impl Vault {
    /// Deletes a personal folder (D-62): everything in it, trash included, moves to `move_to`,
    /// sealed again with that space's key; the folder is remembered as erased so a sync does not
    /// bring it back. The home space and organization spaces cannot be deleted here.
    pub fn delete_space(&mut self, id: SpaceId, move_to: SpaceId) -> Result<usize> {
        if id == self.home_space() || id == move_to {
            return Err(StoreError::UnknownSpace);
        }
        let org: Option<bool> = self
            .conn
            .query_row(
                "SELECT org IS NOT NULL FROM spaces WHERE id = ?1",
                [id.to_string()],
                |r| r.get(0),
            )
            .optional()?;
        if org != Some(false) {
            return Err(StoreError::UnknownSpace);
        }
        let old = self.key(id)?.clone();
        let new = self.key(move_to)?.clone();
        let rows: Vec<(String, String, Vec<u8>)> = {
            let mut st = self
                .conn
                .prepare("SELECT kind, id, sealed FROM records WHERE space = ?1")?;
            st.query_map([id.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?
        };
        let tx = self.conn.unchecked_transaction()?;
        let now = now_ms();
        for (kind, rid, sealed) in &rows {
            let plain = zeroize::Zeroizing::new(open(&old, &aad(kind, rid, &id), sealed)?);
            // The space is inside the sealed item too: written again with the new one.
            let mut v: serde_json::Value = serde_json::from_slice(&plain)?;
            if let Some(o) = v.as_object_mut() {
                o.insert("space".into(), serde_json::to_value(move_to)?);
            }
            let plain = zeroize::Zeroizing::new(serde_json::to_vec(&v)?);
            let resealed = seal(&new, &aad(kind, rid, &move_to), &plain)?;
            self.conn.execute(
                "UPDATE main.records SET space = ?3, sealed = ?4, rev = rev + 1, changed = MAX(?5, changed + 1) WHERE kind = ?1 AND id = ?2",
                params![kind, rid, move_to.to_string(), resealed, now],
            )?;
        }
        self.conn
            .execute("DELETE FROM main.spaces WHERE id = ?1", [id.to_string()])?;
        self.conn.execute(
            "INSERT INTO main.purged(kind, id, at) VALUES ('space', ?1, ?2)
             ON CONFLICT(kind, id) DO UPDATE SET at = excluded.at",
            params![id.to_string(), now],
        )?;
        tx.commit()?;
        self.space_keys.remove(&id);
        Ok(rows.len())
    }
}

/// The master password's check, apart from the vault (`Vault::password_check`).
pub struct PasswordCheck {
    kdf: KdfParams,
    salt: [u8; 16],
    sealed: Vec<u8>,
}

impl PasswordCheck {
    /// Whether `password` opens the vault; takes as long as an unlock.
    pub fn check(&self, password: &str) -> Result<bool> {
        let mk = derive_master_key(password, &self.salt, self.kdf)?;
        Ok(open(&mk.encryption, b"cleis/account", &self.sealed).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cleis_core::contact::Labeled;
    use cleis_core::totp::Totp;

    fn fresh() -> (tempfile::TempDir, std::path::PathBuf, Vault) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.cleis");
        let v = Vault::create(
            &path,
            "correct horse battery",
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        (dir, path, v)
    }

    /// 14/12/2026: the retired contact types are read once (their fields) and forgotten.
    #[test]
    fn retired_contact_types_read_then_forgotten() {
        let (_d, _p, v) = fresh();
        let id = cleis_core::ColumnId("c-langs".into());
        v.set_setting(
            "contact_types",
            &serde_json::json!([{"id": "t1", "name": "Actor", "icon": "mask", "fields": [id.0]}]),
        )
        .unwrap();
        let (ids, defs) = v.retired_contact_types().unwrap();
        assert_eq!(ids, vec![id]);
        assert!(defs.is_empty());
        v.forget_contact_types().unwrap();
        let (ids, _) = v.retired_contact_types().unwrap();
        assert!(ids.is_empty());
    }

    /// Library files (D-157): each piece sealed with its file and number in the AAD (a piece
    /// moved to another file or place does not open), kept across a reopen, purged from a piece.
    #[test]
    fn file_pieces_sealed_bound_and_purged() {
        let (_d, path, v) = fresh();
        let space = v.home_space();
        let (file, other) = (cleis_core::PageId::new(), cleis_core::PageId::new());
        let key = v.blob_key(space).unwrap();
        let parts: Vec<Vec<u8>> = vec![vec![7u8; 1000], b"second piece".to_vec()];
        for (n, p) in parts.iter().enumerate() {
            let sealed = key.seal(file, n as u32, p).unwrap();
            assert!(
                !sealed
                    .windows(p.len().min(12))
                    .any(|w| w == &p[..p.len().min(12)])
            );
            v.put_sealed_blob(space, file, n as u32, &sealed).unwrap();
        }
        let (sp, s0) = v.sealed_blob(file, 0).unwrap().unwrap();
        assert_eq!(sp, space);
        assert_eq!(key.open(file, 0, &s0).unwrap(), parts[0]);
        assert!(key.open(file, 1, &s0).is_err(), "another number");
        assert!(key.open(other, 0, &s0).is_err(), "another file");
        drop(v);
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock("correct horse battery")
            .unwrap();
        let key = v.blob_key(space).unwrap();
        let (_, s1) = v.sealed_blob(file, 1).unwrap().unwrap();
        assert_eq!(key.open(file, 1, &s1).unwrap(), parts[1]);
        v.purge_blobs(file, 1).unwrap();
        assert!(v.sealed_blob(file, 1).unwrap().is_none());
        assert!(v.sealed_blob(file, 0).unwrap().is_some());
        v.purge_blobs(file, 0).unwrap();
        assert!(v.sealed_blob(file, 0).unwrap().is_none());
    }

    #[test]
    fn events_and_tasks_in_a_vault_made_before_them() {
        let (_d, path, v) = fresh();
        let mut e = Entry::new(v.home_space(), "Figma");
        e.password = "s3cret-Figma!".into();
        v.put_entry(&e).unwrap();
        drop(v);
        // The records table of a 0.2 vault: kinds held to entries and contacts.
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE old (kind TEXT NOT NULL CHECK (kind IN ('entry','contact')),
                   id TEXT NOT NULL, space TEXT NOT NULL REFERENCES spaces(id), sealed BLOB NOT NULL,
                   rev INTEGER NOT NULL, updated INTEGER NOT NULL, deleted INTEGER,
                   changed INTEGER NOT NULL DEFAULT 0, pushed INTEGER NOT NULL DEFAULT 0,
                   PRIMARY KEY (kind, id)) STRICT;
                 INSERT INTO old SELECT kind, id, space, sealed, rev, updated, deleted, changed, pushed FROM records;
                 DROP TABLE records; ALTER TABLE old RENAME TO records;
                 CREATE INDEX records_space ON records(space, kind);",
            )
            .unwrap();
            assert!(
                c.execute("UPDATE records SET kind = 'event'", []).is_err(),
                "the old table refuses other kinds"
            );
        }
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock("correct horse battery")
            .unwrap();
        assert_eq!(v.entries().unwrap()[0].password, "s3cret-Figma!");
        let ev = Event {
            space: v.home_space(),
            title: "Design review".into(),
            start: Some(600),
            end: Some(660),
            ..Default::default()
        };
        v.put_event(&ev).unwrap();
        let mut t = Task {
            space: v.home_space(),
            title: "Send the brief".into(),
            subtasks: vec![cleis_core::work::Subtask {
                title: "Draft".into(),
                done: true,
            }],
            ..Default::default()
        };
        v.put_task(&t).unwrap();
        t.done = Some(1);
        v.put_task(&t).unwrap();
        assert_eq!(v.events().unwrap(), vec![ev.clone()]);
        assert_eq!(v.tasks().unwrap(), vec![t.clone()]);
        // Opened again: the migration does not run twice, the rows are there.
        drop(v);
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock("correct horse battery")
            .unwrap();
        assert_eq!(v.tasks().unwrap()[0].subtasks_done(), 1);
        assert!(v.purge_event(ev.id).unwrap());
        assert!(v.events().unwrap().is_empty());
        assert_eq!(v.entries().unwrap().len(), 1);
    }

    #[test]
    fn create_is_atomic_and_never_overwrites() {
        let (dir, path, v) = fresh();
        drop(v);
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.contains("creating"))
            .collect();
        assert!(names.is_empty(), "temporary files left: {names:?}");
        assert!(matches!(
            Vault::create(&path, "another password", KdfParams::insecure_for_tests()),
            Err(StoreError::Exists)
        ));
        // The original is intact and still opens with its own password.
        LockedVault::open(&path)
            .unwrap()
            .unlock("correct horse battery")
            .unwrap();
    }

    #[test]
    fn create_lock_unlock_round_trip() {
        let (_d, path, v) = fresh();
        let mut e = Entry::new(v.home_space(), "Figma");
        e.username = "design@example-studio.com".into();
        e.password = "s3cret-Figma!".into();
        e.totp = Some(Totp::from_base32("JBSWY3DPEHPK3PXP").unwrap());
        v.put_entry(&e).unwrap();
        let contacts_space = v
            .spaces()
            .unwrap()
            .into_iter()
            .find(|s| s.for_contacts)
            .unwrap()
            .id;
        let mut c = Contact::person(contacts_space, "Camille", "Dubois");
        c.emails
            .push(Labeled::new("Work", "camille@example-print.com".into()));
        v.put_contact(&c).unwrap();
        drop(v.lock());

        assert!(matches!(
            LockedVault::open(&path).unwrap().unlock("wrong"),
            Err(StoreError::WrongPassword)
        ));
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock("correct horse battery")
            .unwrap();
        let es = v.entries().unwrap();
        assert_eq!(es.len(), 1);
        assert_eq!(es[0], e);
        assert_eq!(
            v.contacts().unwrap()[0].primary_email().as_deref(),
            Some("camille@example-print.com")
        );
        assert_eq!(v.spaces().unwrap().len(), 2);
        assert_eq!(v.vault_columns().unwrap().len(), 14);
        // D-102: columns saved by an older version gain the new built-in one, hidden.
        let mut old = default_vault_columns("EUR");
        old.retain(|c| c.id.0 != "recovery");
        v.set_vault_columns(&old).unwrap();
        let cols = v.vault_columns().unwrap();
        let r = cols.iter().find(|c| c.id.0 == "recovery").unwrap();
        assert!(!r.visible && r.order > old.iter().map(|c| c.order).max().unwrap());
        assert!(v.preferences().unwrap().tabs.contacts);
    }

    #[test]
    fn nothing_readable_in_the_file() {
        let (_d, path, v) = fresh();
        let mut e = Entry::new(v.home_space(), "VerySecretServiceName");
        e.password = "PlainPasswordMarker".into();
        v.put_entry(&e).unwrap();
        drop(v.lock());
        // Checkpoint the WAL into the main file, then scan every byte on disk.
        let c = Connection::open(&path).unwrap();
        c.pragma_update(None, "wal_checkpoint", "TRUNCATE").unwrap();
        drop(c);
        let mut all = std::fs::read(&path).unwrap();
        for ext in ["-wal", "-shm"] {
            if let Ok(b) = std::fs::read(format!("{}{ext}", path.display())) {
                all.extend(b);
            }
        }
        let hay = String::from_utf8_lossy(&all);
        assert!(!hay.contains("PlainPasswordMarker"));
        assert!(!hay.contains("VerySecretServiceName"));
    }

    #[test]
    fn trash_restore_purge_and_updates() {
        let (_d, _p, v) = fresh();
        let mut e = Entry::new(v.home_space(), "Slack");
        v.put_entry(&e).unwrap();
        e.set_password("new".into(), None);
        v.put_entry(&e).unwrap();
        assert_eq!(v.entries().unwrap()[0].password, "new");
        assert!(v.delete_entry(e.id).unwrap());
        assert!(v.entries().unwrap().is_empty());
        assert_eq!(v.trashed_entries().unwrap().len(), 1);
        assert!(v.restore_entry(e.id).unwrap());
        assert_eq!(v.entries().unwrap().len(), 1);
        assert!(v.purge_entry(e.id).unwrap());
        assert!(v.entries().unwrap().is_empty() && v.trashed_entries().unwrap().is_empty());
    }

    #[test]
    fn weak_kdf_is_raised() {
        let (_d, path, mut v) = fresh();
        assert!(!v.kdf().unwrap().meets_floor());
        let floor = KdfParams {
            memory_kib: KdfParams::FLOOR_MEMORY_KIB,
            iterations: KdfParams::FLOOR_ITERATIONS,
            parallelism: 1,
        };
        v.upgrade_kdf("correct horse battery", floor).unwrap();
        drop(v.lock());
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock("correct horse battery")
            .unwrap();
        assert!(v.kdf().unwrap().meets_floor());
    }

    #[test]
    fn change_password_keeps_data() {
        let (_d, path, mut v) = fresh();
        v.put_entry(&Entry::new(v.home_space(), "GitHub")).unwrap();
        assert!(v.check_password("correct horse battery").unwrap());
        assert!(!v.check_password("wrong").unwrap());
        v.change_password("new pass phrase", KdfParams::insecure_for_tests())
            .unwrap();
        drop(v.lock());
        assert!(
            LockedVault::open(&path)
                .unwrap()
                .unlock("correct horse battery")
                .is_err()
        );
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock("new pass phrase")
            .unwrap();
        assert_eq!(v.entries().unwrap()[0].name, "GitHub");
    }

    #[test]
    fn tampered_record_is_rejected() {
        let (_d, path, v) = fresh();
        let e = Entry::new(v.home_space(), "Bank");
        v.put_entry(&e).unwrap();
        drop(v.lock());
        let c = Connection::open(&path).unwrap();
        // Move the record to another space: AAD no longer matches.
        let other: String = c
            .query_row(
                "SELECT id FROM spaces WHERE id != (SELECT space FROM records LIMIT 1)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        c.execute("UPDATE records SET space = ?1", [other]).unwrap();
        drop(c);
        let v = LockedVault::open(&path)
            .unwrap()
            .unlock("correct horse battery")
            .unwrap();
        assert!(v.entries().unwrap().is_empty());
        assert_eq!(v.new_unread().len(), 1);
    }

    #[test]
    fn rejects_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("other.db");
        Connection::open(&p)
            .unwrap()
            .execute_batch("CREATE TABLE x(a)")
            .unwrap();
        assert!(matches!(LockedVault::open(&p), Err(StoreError::NotAVault)));
    }
}
