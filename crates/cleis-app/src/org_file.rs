//! 22/12/2026 (D-312): an organization's backup file (`.cleisorg`), written and read a piece at
//! a time, whatever its size. Before 0.5.8 the whole of it was sealed at once, in memory, and
//! the server took 256 MB at most.
//!
//! `CLEISORG2`, 16 random bytes, then pieces of 4 MiB: a length (4 bytes, big endian) and the
//! piece sealed by `seamline_crypto::seal`. Each piece is bound to the file (its random bytes),
//! to its rank and to whether it is the last: none can be changed, moved, taken from another
//! file or left out.

use seamline_crypto::{SymmetricKey, open, random_bytes, seal};
use std::io::{Error, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: &[u8; 9] = b"CLEISORG2";
const PIECE: usize = 4 << 20;
/// Files made before 0.5.8: sealed whole.
const CONTEXT_1: &[u8] = b"cleis/org-backup/v1";
const CONTEXT: &[u8] = b"cleis/org-backup/v2";

fn context(id: &[u8; 16], n: u64, last: bool) -> Vec<u8> {
    let mut c = CONTEXT.to_vec();
    c.extend_from_slice(id);
    c.extend_from_slice(&n.to_be_bytes());
    c.push(u8::from(last));
    c
}

fn bad(e: impl std::fmt::Display) -> Error {
    Error::other(e.to_string())
}

/// Seals what is written to it. [`Sealer::finish`] writes the last piece: a file without it
/// does not open.
pub struct Sealer<'a, W: Write> {
    out: W,
    key: &'a SymmetricKey,
    id: [u8; 16],
    n: u64,
    buf: Vec<u8>,
}

impl<'a, W: Write> Sealer<'a, W> {
    pub fn new(mut out: W, key: &'a SymmetricKey) -> Result<Self, Error> {
        let id = random_bytes().map_err(bad)?;
        out.write_all(MAGIC)?;
        out.write_all(&id)?;
        Ok(Self {
            out,
            key,
            id,
            n: 0,
            buf: Vec::with_capacity(PIECE),
        })
    }

    fn piece(&mut self, last: bool) -> Result<(), Error> {
        let sealed = seal(self.key, &context(&self.id, self.n, last), &self.buf).map_err(bad)?;
        let len = u32::try_from(sealed.len()).map_err(bad)?;
        self.out.write_all(&len.to_be_bytes())?;
        self.out.write_all(&sealed)?;
        self.n += 1;
        self.buf.clear();
        Ok(())
    }

    pub fn finish(mut self) -> Result<W, Error> {
        self.piece(true)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

impl<W: Write> Write for Sealer<'_, W> {
    fn write(&mut self, b: &[u8]) -> Result<usize, Error> {
        if self.buf.len() == PIECE {
            self.piece(false)?;
        }
        let n = b.len().min(PIECE - self.buf.len());
        self.buf.extend_from_slice(&b[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> Result<(), Error> {
        Ok(())
    }
}

/// Opens a backup as it is read.
pub struct Opener<'a> {
    file: std::fs::File,
    key: &'a SymmetricKey,
    id: [u8; 16],
    /// The next piece, and how many there are.
    n: u64,
    pieces: u64,
    buf: Vec<u8>,
    at: usize,
    /// Bytes of what it holds.
    pub len: u64,
}

impl<'a> Opener<'a> {
    /// The error says what is wrong: another key, not a backup, a file cut short.
    pub fn new(path: &Path, key: &'a SymmetricKey) -> Result<Self, String> {
        let wrong = || crate::i18n::tr("wrong backup key").to_owned();
        let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut magic = [0u8; 9];
        let whole = file.metadata().map_err(|e| e.to_string())?.len();
        if whole < 9 || file.read_exact(&mut magic).is_err() || &magic != MAGIC {
            let sealed = std::fs::read(path).map_err(|e| e.to_string())?;
            let buf = open(key, CONTEXT_1, &sealed).map_err(|_| wrong())?;
            let o = Self {
                file,
                key,
                id: [0; 16],
                n: 0,
                pieces: 0,
                len: buf.len() as u64,
                buf,
                at: 0,
            };
            return o.checked();
        }
        let mut id = [0u8; 16];
        file.read_exact(&mut id).map_err(|e| e.to_string())?;
        // What sealing adds to a piece.
        let more = seal(key, b"", b"").map_err(|e| e.to_string())?.len() as u64;
        let cut = || crate::i18n::tr("the backup file is cut short").to_owned();
        let start = 25u64;
        let (mut at, mut len, mut pieces) = (start, 0u64, 0u64);
        while at < whole {
            let mut l = [0u8; 4];
            file.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
            file.read_exact(&mut l).map_err(|_| cut())?;
            let l = u64::from(u32::from_be_bytes(l));
            if l < more || l > PIECE as u64 + more || at + 4 + l > whole {
                return Err(cut());
            }
            len += l - more;
            pieces += 1;
            at += 4 + l;
        }
        if pieces == 0 {
            return Err(cut());
        }
        file.seek(SeekFrom::Start(start))
            .map_err(|e| e.to_string())?;
        let mut o = Self {
            file,
            key,
            id,
            n: 0,
            pieces,
            buf: vec![],
            at: 0,
            len,
        };
        o.next().map_err(|_| {
            // One piece left of a longer file, or another key.
            if pieces == 1 { cut() } else { wrong() }
        })?;
        o.checked()
    }

    fn checked(self) -> Result<Self, String> {
        if self.buf.starts_with(b"SQLite format 3") {
            Ok(self)
        } else {
            Err(crate::i18n::tr("not a server file").to_owned())
        }
    }

    fn next(&mut self) -> Result<(), Error> {
        let mut l = [0u8; 4];
        self.file.read_exact(&mut l)?;
        let l = u32::from_be_bytes(l) as usize;
        if l > PIECE + 64 {
            return Err(bad("piece"));
        }
        let mut sealed = vec![0u8; l];
        self.file.read_exact(&mut sealed)?;
        let last = self.n + 1 == self.pieces;
        self.buf = open(self.key, &context(&self.id, self.n, last), &sealed)
            .map_err(|_| bad(crate::i18n::tr("the backup file is damaged")))?;
        self.at = 0;
        self.n += 1;
        Ok(())
    }

    /// Every piece opened: the file is whole.
    pub fn verify(mut self) -> Result<u64, String> {
        while self.n < self.pieces {
            self.next().map_err(|e| e.to_string())?;
        }
        Ok(self.len)
    }
}

impl Read for Opener<'_> {
    fn read(&mut self, b: &mut [u8]) -> Result<usize, Error> {
        while self.at == self.buf.len() {
            if self.n >= self.pieces {
                return Ok(0);
            }
            self.next()?;
        }
        let n = b.len().min(self.buf.len() - self.at);
        b[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(len: usize) -> Vec<u8> {
        let mut d = b"SQLite format 3\0".to_vec();
        d.extend((d.len()..len).map(|i| (i * 31 % 251) as u8));
        d
    }

    fn sealed(d: &[u8], key: &SymmetricKey) -> Vec<u8> {
        let mut s = Sealer::new(vec![], key).unwrap();
        s.write_all(d).unwrap();
        s.finish().unwrap()
    }

    #[test]
    fn written_and_read_in_pieces() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.cleisorg");
        let key = SymmetricKey::generate().unwrap();
        for len in [16, PIECE - 1, PIECE, PIECE + 1, 2 * PIECE, 2 * PIECE + 7] {
            let d = data(len);
            std::fs::write(&f, sealed(&d, &key)).unwrap();
            let mut o = Opener::new(&f, &key).unwrap();
            assert_eq!(o.len, len as u64);
            let mut back = vec![];
            o.read_to_end(&mut back).unwrap();
            assert!(back == d, "{len}");
            assert_eq!(Opener::new(&f, &key).unwrap().verify(), Ok(len as u64));
        }
    }

    /// Changed, cut at a piece, pieces swapped, one of another file, another key: refused.
    #[test]
    fn nothing_changed_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.cleisorg");
        let key = SymmetricKey::generate().unwrap();
        let d = data(3 * PIECE);
        let whole = sealed(&d, &key);
        let other = sealed(&d, &key);
        let more = seal(&key, b"", b"").unwrap().len();
        let step = 4 + PIECE + more;
        let piece = |of: &[u8], n: usize| of[25 + n * step..25 + (n + 1) * step].to_vec();
        let build = |p: &[Vec<u8>]| {
            let mut b = whole[..25].to_vec();
            p.iter().for_each(|x| b.extend_from_slice(x));
            b
        };
        let (a, b, c) = (piece(&whole, 0), piece(&whole, 1), piece(&whole, 2));
        assert!(build(&[a.clone(), b.clone(), c.clone()]) == whole);
        let mut changed = whole.clone();
        changed[25 + step + 100] ^= 1;
        let cases = [
            changed,
            build(&[a.clone(), b.clone()]),
            build(std::slice::from_ref(&a)),
            build(&[a.clone(), c.clone()]),
            build(&[b.clone(), a.clone(), c.clone()]),
            build(&[a.clone(), piece(&other, 1), c.clone()]),
            whole[..whole.len() - 5].to_vec(),
            whole[..25].to_vec(),
            whole[..12].to_vec(),
        ];
        for (i, x) in cases.iter().enumerate() {
            std::fs::write(&f, x).unwrap();
            let r = Opener::new(&f, &key).and_then(Opener::verify);
            assert!(r.is_err(), "case {i}: {r:?}");
        }
        std::fs::write(&f, &whole).unwrap();
        let k2 = SymmetricKey::generate().unwrap();
        assert!(Opener::new(&f, &k2).is_err());
    }

    /// A backup made before 0.5.8 still opens.
    #[test]
    fn older_backups_open() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.cleisorg");
        let key = SymmetricKey::generate().unwrap();
        let d = data(5000);
        std::fs::write(&f, seal(&key, CONTEXT_1, &d).unwrap()).unwrap();
        let mut o = Opener::new(&f, &key).unwrap();
        assert_eq!(o.len, 5000);
        let mut back = vec![];
        o.read_to_end(&mut back).unwrap();
        assert!(back == d);
        assert_eq!(Opener::new(&f, &key).unwrap().verify(), Ok(5000));
    }
}
