//! D-296, step 2: the pieces of the Library's files kept out of the vault file, in the Stack
//! folder (`<Stack>/.encrypted/<2 first characters>/<piece id>.bin`), sealed exactly as they
//! were in the vault. A blob row whose `sealed` is empty has its bytes there.
//!
//! Every path that takes rows out of the vault (a push to the organization's server, the pieces
//! written apart at a place, a vault adopted) reads them through [`Vault::blob_bytes`]; every
//! path that brings rows in (a sync, a pull, a piece from a place) is followed by
//! [`Vault::externalize_blobs`]. Without a folder set, rows keep their bytes as before.

use crate::{Result, StoreError, Vault};
use rusqlite::params;
use std::path::{Path, PathBuf};

impl Vault {
    /// Where the pieces are kept, out of the vault file (`None`: in the vault, as before D-296).
    /// Setting it moves the pieces still in the vault there; gives how many moved.
    pub fn set_blob_dir(&mut self, dir: Option<PathBuf>) -> Result<usize> {
        self.blob_dir = dir;
        self.externalize_blobs()
    }

    pub fn blob_dir(&self) -> Option<&Path> {
        self.blob_dir.as_deref()
    }

    pub(crate) fn piece_path(dir: &Path, id: &str) -> PathBuf {
        let shard: String = id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(2)
            .collect();
        dir.join(if shard.is_empty() { "_".into() } else { shard })
            .join(format!("{id}.bin"))
    }

    /// A blob row's sealed bytes, read from the folder when the row keeps none.
    pub fn blob_bytes(&self, id: &str, sealed: Vec<u8>) -> Result<Vec<u8>> {
        if !sealed.is_empty() {
            return Ok(sealed);
        }
        let Some(dir) = &self.blob_dir else {
            return Ok(sealed);
        };
        std::fs::read(Self::piece_path(dir, id)).map_err(|e| StoreError::Piece(e.to_string()))
    }

    /// A piece written in the folder (by a temporary name, then renamed).
    pub(crate) fn write_piece(dir: &Path, id: &str, sealed: &[u8]) -> Result<()> {
        let path = Self::piece_path(dir, id);
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| StoreError::Piece(e.to_string()))?;
        }
        let tmp = path.with_extension("part");
        std::fs::write(&tmp, sealed).map_err(|e| StoreError::Piece(e.to_string()))?;
        std::fs::rename(&tmp, &path).map_err(|e| StoreError::Piece(e.to_string()))
    }

    pub(crate) fn remove_piece(&self, id: &str) {
        if let Some(dir) = &self.blob_dir {
            let _ = std::fs::remove_file(Self::piece_path(dir, id));
        }
    }

    /// Bytes of the Library's files a whole copy of the vault holds.
    pub fn files_size(&self) -> Result<u64> {
        let mut st = self.conn.prepare(
            "SELECT id, length(sealed) FROM main.records WHERE kind = 'blob' AND deleted IS NULL",
        )?;
        let rows: Vec<(String, i64)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows
            .into_iter()
            .map(|(id, n)| match (&self.blob_dir, n) {
                (Some(dir), 0) => {
                    std::fs::metadata(Self::piece_path(dir, &id)).map_or(0, |m| m.len())
                }
                _ => n as u64,
            })
            .sum())
    }

    /// The pieces still in the vault file written to the folder, their rows emptied (a few
    /// at a time, each written before its row changes). Gives how many moved.
    pub fn externalize_blobs(&self) -> Result<usize> {
        self.externalize_some(usize::MAX)
    }

    /// The folder used from now on, the pieces still in the vault left to
    /// [`Vault::externalize_some`] (a few at a time, so that a big vault moves out unnoticed).
    pub fn use_blob_dir(&mut self, dir: Option<PathBuf>) {
        self.blob_dir = dir;
    }

    /// At most `max` pieces moved out of the vault file; gives how many.
    pub fn externalize_some(&self, max: usize) -> Result<usize> {
        let Some(dir) = &self.blob_dir else {
            return Ok(0);
        };
        let mut moved = 0;
        while moved < max {
            let batch: Vec<(String, Vec<u8>)> = {
                let mut st = self.conn.prepare(
                    "SELECT id, sealed FROM main.records WHERE kind = 'blob' AND length(sealed) > 0 LIMIT 16",
                )?;
                st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?
            };
            if batch.is_empty() {
                break;
            }
            for (id, sealed) in batch {
                Self::write_piece(dir, &id, &sealed)?;
                self.conn.execute(
                    "UPDATE main.records SET sealed = x'' WHERE kind = 'blob' AND id = ?1",
                    params![id],
                )?;
                moved += 1;
            }
        }
        Ok(moved)
    }
}

/// The pieces kept in `dir` written in the rows of a copy of the vault.
pub(crate) fn inline_blobs_in(dir: &Path, conn: &rusqlite::Connection) -> Result<()> {
    let ids: Vec<String> = {
        let mut st =
            conn.prepare("SELECT id FROM main.records WHERE kind = 'blob' AND length(sealed) = 0")?;
        st.query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for id in ids {
        if let Ok(bytes) = std::fs::read(Vault::piece_path(dir, &id)) {
            conn.execute(
                "UPDATE main.records SET sealed = ?2 WHERE kind = 'blob' AND id = ?1",
                params![id, bytes],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::Vault;
    use cleis_core::PageId;
    use seamline_crypto::KdfParams;

    #[test]
    fn pieces_leave_the_vault_and_come_back() {
        let d = tempfile::tempdir().unwrap();
        let mut v = Vault::create(
            &d.path().join("v.cleis"),
            "pw",
            KdfParams::insecure_for_tests(),
        )
        .unwrap();
        let space = v.home_space();
        let key = v.blob_key(space).unwrap();
        let file = PageId::new();
        let sealed = key.seal(file, 0, b"piece zero").unwrap();
        v.put_sealed_blob(space, file, 0, &sealed).unwrap();
        // Set the folder: the piece moves out, still read the same.
        let dir = d.path().join("Stack").join(".encrypted");
        assert_eq!(v.set_blob_dir(Some(dir.clone())).unwrap(), 1);
        let (_, back) = v.sealed_blob(file, 0).unwrap().unwrap();
        assert_eq!(back, sealed);
        assert_eq!(key.open(file, 0, &back).unwrap(), b"piece zero");
        // A new piece goes straight to the folder.
        let s1 = key.seal(file, 1, b"piece one").unwrap();
        v.put_sealed_blob(space, file, 1, &s1).unwrap();
        assert!(Vault::piece_path(&dir, &format!("{file}.1")).exists());
        // A backup copy made whole.
        let copy = d.path().join("copy.cleis");
        v.copy_to(&copy).unwrap();
        assert!(v.files_size().unwrap() > 0);
        let away = d.path().join("away.cleis");
        v.copier().unwrap().copy_to(&away).unwrap();
        assert_eq!(
            std::fs::metadata(&away).unwrap().len(),
            std::fs::metadata(&copy).unwrap().len()
        );
        let conn = rusqlite::Connection::open(&copy).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM main.records WHERE kind = 'blob' AND length(sealed) > 0",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 2);
        // Erased: the piece's file goes too.
        v.purge_blobs(file, 0).unwrap();
        assert!(!Vault::piece_path(&dir, &format!("{file}.1")).exists());
    }
}
