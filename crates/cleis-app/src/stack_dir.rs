//! D-296 (mockup 87b, validated 17/12/2026): Stack in a folder of its own, kept beside the
//! vault (`<the vault's folder>/Stack`, or the folder chosen in Settings › Stack).
//!
//! First step: the folders set to Readable are written there as files one opens without
//! Cleis — a page as Markdown (its sub-pages in a folder of the same name), a table as CSV (its
//! rows' pages in its folder), a file as itself — and kept up to date; a file of an Encrypted
//! folder opened from Cleis is copied, readable, into `.cleis/open`, erased when Cleis locks or
//! quits. `.cleis/index.json` notes what was written, so that only what changed is written
//! again and only what Cleis wrote is removed.

use crate::app::{CleisApp, Session};
use cleis_core::library::{NodeKind, Protection};
use cleis_core::{PageId, SpaceId};
use gpui_kit::Context;
use gpui_kit::prelude::*;
use sha2::Digest;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Encrypted copies opened now, and the index of what was written.
pub const INNER: &str = ".cleis";

/// The files' pieces, sealed, out of the vault file (D-296, step 2).
pub const PIECES: &str = ".encrypted";

/// In the index: a file taken into the Library from the folder, its page not made yet (as its
/// id), or its new content not read in yet (as its hash).
pub const PENDING: &str = "pending";

/// The most of a library's files read out of the vault in one round (the rest at the next).
const ROUND_BYTES: u64 = 64 * 1024 * 1024;

/// The Stack folder: the one chosen in Settings, else `Stack` beside the vault.
pub fn path(vault: &Path) -> PathBuf {
    if let Some(p) = crate::folders::location().stack {
        return p;
    }
    default_for(vault)
}

/// Beside the vault: the folder chosen at the first start (or Cleis's own), then `Stack`.
pub fn default_for(vault: &Path) -> PathBuf {
    vault
        .parent()
        .map(Path::to_path_buf)
        .or_else(crate::folders::data_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("Stack")
}

/// Where an Encrypted file opened from Cleis is copied, readable (one folder per running copy).
pub fn open_dir(stack: &Path) -> PathBuf {
    stack
        .join(INNER)
        .join("open")
        .join(std::process::id().to_string())
}

/// A file written by Cleis, as the index keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Written {
    /// The page or file it comes from.
    pub id: String,
    /// SHA-256 of what was written.
    pub hash: String,
    pub size: u64,
    /// Seconds since 1970 when written: a file changed since is read back.
    pub mtime: u64,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Index {
    pub files: BTreeMap<String, Written>,
}

impl Index {
    pub fn read(stack: &Path) -> Index {
        std::fs::read(stack.join(INNER).join("index.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    fn write(&self, stack: &Path) -> std::io::Result<()> {
        let dir = stack.join(INNER);
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join("index.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, dir.join("index.json"))
    }
}

/// What one place of the tree holds.
pub enum Out {
    Text(String),
    /// A file's content, its SHA-256 as the Library knows it.
    File(PageId, String),
}

/// The tree of the Readable folders: each path (with `/`, relative to the Stack folder) and
/// what it holds.
pub fn plan(s: &Session) -> Vec<(String, String, Out)> {
    plan_full(s).0
}

/// Where a file dropped in a folder of the tree goes: its space, and the folder or page it
/// lies in (`None`: the top of the space).
pub type Dirs = HashMap<String, (SpaceId, Option<PageId>)>;

/// The tree and its folders (each folder of the tree, by its path).
pub fn plan_full(s: &Session) -> (Vec<(String, String, Out)>, Dirs) {
    // S-13: nothing of an organization kept in memory goes to this computer's folder (its
    // server keeps it, D-303: `stack_org`).
    plan_where(s, &|s, space| {
        !s.hides("library", space) && !s.vault.is_volatile(space).unwrap_or(false)
    })
}

/// The tree of the Readable folders of the spaces `keep` takes.
pub fn plan_where(
    s: &Session,
    keep: &dyn Fn(&Session, SpaceId) -> bool,
) -> (Vec<(String, String, Out)>, Dirs) {
    let ui = &s.library;
    let mut kids: HashMap<Option<PageId>, Vec<PageId>> = HashMap::new();
    for (id, n) in &ui.nodes {
        if n.meta.trashed.is_some() || n.meta.template {
            continue;
        }
        kids.entry(n.meta.parent).or_default().push(*id);
    }
    for v in kids.values_mut() {
        v.sort_by(|a, b| {
            let (x, y) = (&ui.nodes[a].meta, &ui.nodes[b].meta);
            x.order
                .partial_cmp(&y.order)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });
    }
    let spaces: HashMap<SpaceId, String> =
        crate::screens::library::sections(s).into_iter().collect();
    let mut out = vec![];
    let mut dirs: Dirs = HashMap::new();
    let mut taken: HashMap<String, usize> = HashMap::new();
    let roots = kids.get(&None).cloned().unwrap_or_default();
    for id in roots {
        let n = &ui.nodes[&id];
        let Some(space) = spaces.get(&n.space) else {
            continue;
        };
        if !keep(s, n.space) {
            continue;
        }
        let dir = safe(space);
        dirs.entry(dir.clone()).or_insert((n.space, None));
        walk(s, &kids, id, &dir, &mut taken, &mut out, &mut dirs);
    }
    (out, dirs)
}

fn walk(
    s: &Session,
    kids: &HashMap<Option<PageId>, Vec<PageId>>,
    id: PageId,
    dir: &str,
    taken: &mut HashMap<String, usize>,
    out: &mut Vec<(String, String, Out)>,
    dirs: &mut Dirs,
) {
    let ui = &s.library;
    let n = &ui.nodes[&id];
    // An Encrypted folder stays sealed: nothing of it is written in clear.
    if crate::screens::lib_files::protection_of(s, id).0 == Protection::Encrypted {
        return;
    }
    let title = crate::screens::library::title_of(ui, id);
    let children = kids.get(&Some(id)).cloned().unwrap_or_default();
    let mut unique = |base: String, ext: &str| -> String {
        let key = format!("{dir}/{base}{ext}").to_lowercase();
        let n = taken.entry(key).or_insert(0);
        *n += 1;
        if *n == 1 {
            format!("{dir}/{base}{ext}")
        } else {
            format!("{dir}/{base} ({n}){ext}")
        }
    };
    match n.meta.kind {
        NodeKind::File => {
            let Some(f) = n.meta.file.as_ref() else {
                return;
            };
            let name = crate::screens::lib_files::safe_name(&n.meta.title);
            let (stem, ext) = match name.rsplit_once('.') {
                Some((a, b)) if !a.is_empty() => (a.to_owned(), format!(".{b}")),
                _ if !f.ext.is_empty() => (name.clone(), format!(".{}", f.ext)),
                _ => (name.clone(), String::new()),
            };
            let path = unique(stem, &ext);
            out.push((path, id.to_string(), Out::File(id, f.hash.clone())));
        }
        NodeKind::Folder => {
            let path = unique(safe(&title), "");
            dirs.insert(path.clone(), (n.space, Some(id)));
            for k in children {
                walk(s, kids, k, &path, taken, out, dirs);
            }
        }
        NodeKind::Table => {
            let base = safe(&title);
            let csv = crate::screens::table_ctx::table_csv(s, id, None);
            let path = unique(base.clone(), ".csv");
            out.push((path.clone(), id.to_string(), Out::Text(csv)));
            let sub = path.trim_end_matches(".csv").to_owned();
            for k in children {
                walk(s, kids, k, &sub, taken, out, dirs);
            }
        }
        NodeKind::Page => {
            let base = safe(&title);
            let text = format!(
                "# {title}\n\n{}",
                cleis_core::library::blocks_markdown_with(
                    &crate::screens::lib_blocks::with_synced(s, &n.blocks),
                    &|b| crate::screens::lib_blocks::export_lines(s, id, b),
                )
            );
            let path = unique(base.clone(), ".md");
            out.push((path.clone(), id.to_string(), Out::Text(text)));
            let sub = path.trim_end_matches(".md").to_owned();
            dirs.insert(sub.clone(), (n.space, Some(id)));
            for k in children {
                walk(s, kids, k, &sub, taken, out, dirs);
            }
        }
    }
}

/// A title as a file or folder name.
pub(crate) fn safe(name: &str) -> String {
    let n = crate::screens::lib_files::safe_name(name.trim());
    let n = n.trim_end_matches(['.', ' ']).to_owned();
    if n.is_empty() || n.starts_with('.') {
        format!("_{n}")
    } else {
        n
    }
}

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// One round of writing, made on the interface's thread and done on another.
pub struct Round {
    stack: PathBuf,
    texts: Vec<(String, String, String)>,
    files: Vec<(String, String, crate::screens::lib_files::Sealed)>,
    /// Paths planned whose content is already there, with the page or file they hold.
    kept: Vec<(String, String)>,
    /// Files left for the next round (too much read already).
    more: bool,
}

/// What a round did.
#[derive(Debug, Default)]
pub struct Done {
    pub written: usize,
    pub removed: usize,
    pub more: bool,
    pub error: Option<String>,
}

/// The round to do now: what the tree should hold and is not on disk yet.
pub fn round(s: &Session, stack: &Path) -> Round {
    let index = Index::read(stack);
    let mut texts = vec![];
    let mut files = vec![];
    let mut kept = vec![];
    let mut read = 0u64;
    let mut more = false;
    for (path, id, out) in plan(s) {
        match out {
            Out::Text(t) => {
                let hash = hex(&sha2::Sha256::digest(t.as_bytes()));
                if index.files.get(&path).is_some_and(|w| w.hash == hash)
                    && stack.join(&path).exists()
                {
                    kept.push((path, id));
                } else {
                    texts.push((path, id, t));
                }
            }
            Out::File(fid, hash) => {
                if index.files.get(&path).is_some_and(|w| w.hash == hash)
                    && stack.join(&path).exists()
                {
                    kept.push((path, id));
                    continue;
                }
                // Changed outside Cleis and not read back yet: left as it is.
                if index.files.get(&path).is_some_and(|w| w.hash == PENDING) {
                    kept.push((path, id));
                    continue;
                }
                let size = crate::screens::lib_files::file_of(s, fid)
                    .map(|f| f.1.size)
                    .unwrap_or(0);
                if read > 0 && read + size > ROUND_BYTES {
                    more = true;
                    // Kept in the index until it is written.
                    kept.push((path, id));
                    continue;
                }
                match crate::screens::lib_files::sealed_of(s, fid) {
                    Ok(sealed) => {
                        read += size;
                        files.push((path, id, sealed));
                    }
                    // Not fully arrived yet: the next round.
                    Err(_) => kept.push((path, id)),
                }
            }
        }
    }
    Round {
        stack: stack.to_path_buf(),
        texts,
        files,
        kept,
        more,
    }
}

impl Round {
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty() && self.files.is_empty()
    }

    /// Writes the round (any thread): each file by a temporary name then renamed; what Cleis
    /// wrote before and is no longer planned is removed, unless it was changed since.
    pub fn run(self) -> Done {
        let mut done = Done {
            more: self.more,
            ..Default::default()
        };
        let mut index = Index::read(&self.stack);
        let mut planned: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (rel, id) in self.kept {
            if let Some(w) = index.files.get_mut(&rel) {
                w.id = id;
            }
            planned.insert(rel);
        }
        let put = |rel: &str, id: &str, bytes: &[u8], index: &mut Index| -> Result<(), String> {
            let path = self.stack.join(rel);
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let tmp = path.with_extension("cleis-part");
            std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
            index.files.insert(
                rel.to_owned(),
                Written {
                    id: id.to_owned(),
                    hash: hex(&sha2::Sha256::digest(bytes)),
                    size: bytes.len() as u64,
                    mtime: mtime_of(&path),
                },
            );
            Ok(())
        };
        for (rel, id, text) in &self.texts {
            planned.insert(rel.clone());
            match put(rel, id, text.as_bytes(), &mut index) {
                Ok(()) => done.written += 1,
                Err(e) => done.error = Some(e),
            }
        }
        for (rel, id, sealed) in self.files {
            planned.insert(rel.clone());
            let r = crate::screens::lib_files::open_sealed(sealed)
                .and_then(|bytes| put(&rel, &id, &bytes, &mut index));
            match r {
                Ok(()) => done.written += 1,
                Err(e) => done.error = Some(e),
            }
        }
        // What Cleis wrote and no longer plans: removed, when it is still what was written.
        let gone: Vec<String> = index
            .files
            .iter()
            .filter(|(k, w)| !planned.contains(*k) && w.id != PENDING)
            .map(|(k, _)| k.clone())
            .collect();
        for rel in gone {
            let path = self.stack.join(&rel);
            let w = &index.files[&rel];
            let same = std::fs::read(&path)
                .map(|b| hex(&sha2::Sha256::digest(&b)) == w.hash)
                .unwrap_or(true);
            if same {
                let _ = std::fs::remove_file(&path);
                done.removed += 1;
                remove_empty_dirs(&self.stack, path.parent());
            }
            index.files.remove(&rel);
        }
        if let Err(e) = index.write(&self.stack) {
            done.error = Some(e.to_string());
        }
        done
    }
}

fn mtime_of(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// A CSV line read back: its row (`None`: a new one) and the values (column, text) to set.
type LineSets = (Option<PageId>, Vec<(String, String)>);

/// What changed in the folder outside Cleis since Cleis wrote it.
#[derive(Debug, PartialEq)]
pub enum Edit {
    /// A page's Markdown.
    Page(PageId, String),
    /// A table's CSV.
    Table(PageId, String),
    /// A file's new content, on disk at this path.
    File(PageId, PathBuf),
    /// A file put in a folder of the tree: its space, the folder or page it lies in.
    New(SpaceId, Option<PageId>, PathBuf),
}

/// The folder looked at for changes made outside Cleis (size and date first, content only
/// when they differ). The index is noted at once, so that one change is read back once.
/// `files`: the ids of the Library's files, read back as files whatever their name (a `.csv`
/// or `.md` put in a page is a file, not a table or a page).
pub fn edited_outside(
    stack: &Path,
    dirs: &Dirs,
    files: &std::collections::HashSet<String>,
) -> Vec<Edit> {
    let mut index = Index::read(stack);
    let mut out = vec![];
    let mut noted = false;
    for (rel, w) in index.files.iter_mut() {
        let path = stack.join(rel);
        let Ok(m) = std::fs::metadata(&path) else {
            continue;
        };
        if m.len() == w.size && mtime_of(&path) == w.mtime {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        w.size = m.len();
        w.mtime = mtime_of(&path);
        noted = true;
        if hex(&sha2::Sha256::digest(&bytes)) == w.hash {
            continue;
        }
        let Ok(id) = w.id.parse() else {
            continue;
        };
        let id = PageId(id);
        let text = || String::from_utf8_lossy(&bytes).into_owned();
        let file = files.contains(&w.id);
        if rel.ends_with(".md") && !file {
            out.push(Edit::Page(id, text()));
        } else if rel.ends_with(".csv") && !file {
            out.push(Edit::Table(id, text()));
        } else {
            w.hash = PENDING.into();
            out.push(Edit::File(id, path));
        }
    }
    // Files put in a folder of the tree by hand.
    for (dir, (space, parent)) in dirs {
        let Ok(rd) = std::fs::read_dir(stack.join(dir)) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.ends_with(".cleis-part") {
                continue;
            }
            let rel = format!("{dir}/{name}");
            if index.files.contains_key(&rel) || !e.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            // A page's sub-pages folder holds Markdown written by Cleis only.
            if name.ends_with(".md") || name.ends_with(".csv") {
                continue;
            }
            let path = e.path();
            index.files.insert(
                rel,
                Written {
                    id: PENDING.into(),
                    hash: String::new(),
                    size: std::fs::metadata(&path).map_or(0, |m| m.len()),
                    mtime: mtime_of(&path),
                },
            );
            noted = true;
            out.push(Edit::New(*space, *parent, path));
        }
    }
    if noted {
        let _ = index.write(stack);
    }
    out
}

/// Folders left empty by a removal, up to the Stack folder.
fn remove_empty_dirs(stack: &Path, mut dir: Option<&Path>) {
    while let Some(d) = dir {
        if d == stack || !d.starts_with(stack) {
            break;
        }
        if std::fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// The files and bytes the folder holds (Settings › Stack), `.cleis` aside.
pub fn usage(stack: &Path) -> (u64, u64) {
    fn walk(d: &Path, top: bool, acc: &mut (u64, u64)) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if top && e.file_name() == INNER {
                continue;
            }
            match e.metadata() {
                Ok(m) if m.is_dir() => walk(&p, false, acc),
                Ok(m) => {
                    acc.0 += 1;
                    acc.1 += m.len();
                }
                Err(_) => {}
            }
        }
    }
    let mut acc = (0, 0);
    walk(stack, true, &mut acc);
    acc
}

/// The copies opened by earlier runs that did not quit (a crash): their folders erased.
pub fn erase_stale_open(stack: &Path) {
    let dir = stack.join(INNER).join("open");
    let mine = std::process::id().to_string();
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_name().to_string_lossy() != mine {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// The state shown in Settings › Stack and kept between rounds.
/// What `clear_left` did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Cleared {
    /// Files Cleis wrote, untouched since, erased.
    pub erased: usize,
    /// Files changed or put there by hand: the folder sent to the Recycle Bin or the Trash.
    pub recycled: usize,
    pub error: Option<String>,
}

/// D-303: the server keeps the readable tree of an organization kept there only
/// (`stack_org`); the old folder of this computer stays as it is all the same (18/12/2026:
/// never taken off by Cleis, the user removes it).
const SERVER_KEEPS_STACK: bool = false;

/// D-300: the folder `top` (an organization's, written before its data moved to its server
/// only, 0.5.2) taken off this computer. What Cleis wrote and nobody changed is erased; if
/// anything else is left, the folder goes to the Recycle Bin (Trash), never erased outright;
/// with no Recycle Bin here, it stays and the error says so.
pub fn clear_left(stack: &Path, top: &str) -> Cleared {
    let mut out = Cleared::default();
    let dir = stack.join(top);
    if !dir.is_dir() {
        return out;
    }
    let mut index = Index::read(stack);
    let prefix = format!("{top}/");
    let ours: Vec<String> = index
        .files
        .keys()
        .filter(|k| k.starts_with(&prefix))
        .cloned()
        .collect();
    for rel in ours {
        let path = stack.join(&rel);
        let same = std::fs::read(&path)
            .map(|b| hex(&sha2::Sha256::digest(&b)) == index.files[&rel].hash)
            .unwrap_or(false);
        if same && std::fs::remove_file(&path).is_ok() {
            out.erased += 1;
            index.files.remove(&rel);
        } else if !path.exists() {
            index.files.remove(&rel);
        }
    }
    let left = files_under(&dir);
    if left == 0 {
        let _ = std::fs::remove_dir_all(&dir);
    } else {
        match cleis_autofill::recycle(&dir) {
            Ok(()) => {
                out.recycled = left;
                index.files.retain(|k, _| !k.starts_with(&prefix));
            }
            Err(e) => out.error = Some(e),
        }
    }
    if let Err(e) = index.write(stack) {
        out.error.get_or_insert(e.to_string());
    }
    out
}

fn files_under(d: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(d) else {
        return 0;
    };
    rd.flatten()
        .map(|e| {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                files_under(&e.path())
            } else {
                1
            }
        })
        .sum()
}

#[derive(Default)]
pub struct StackState {
    /// A round under way.
    pub busy: bool,
    /// Something changed since the last round (or the last round left files for later).
    pub dirty: bool,
    /// The Library's state the last round saw (its pages' dates and protections).
    pub seen: u64,
    /// Files and bytes in the folder, read after each round.
    pub usage: Option<(u64, u64)>,
    pub error: Option<String>,
    /// Tests: the folder used in place of the real one (never the user's folders).
    pub stand_in: Option<PathBuf>,
    /// The folder, as the last tick found it (shown in Settings › Stack).
    pub folder: Option<PathBuf>,
    /// When the Markdown files were last looked at for edits made outside Cleis.
    pub scanned: Option<std::time::Instant>,
    /// The tree's folders, with the mark of the Library they were made from.
    pub dirs: Option<(u64, Dirs)>,
    /// D-300: the organizations kept on their server whose old folder was looked at.
    pub cleared: std::collections::HashSet<String>,
    /// D-303: the organizations whose server keeps their Stack, by key.
    pub remote: HashMap<String, crate::stack_org::Remote>,
}

/// A cheap mark of what the tree depends on: pages, titles, places, protections, files.
pub(crate) fn mark(s: &Session) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (id, n) in &s.library.nodes {
        id.0.hash(&mut h);
        n.meta.updated.hash(&mut h);
        n.meta.title.hash(&mut h);
        n.meta.parent.map(|p| p.0).hash(&mut h);
        n.meta.trashed.hash(&mut h);
        format!("{:?}", n.meta.protection).hash(&mut h);
        n.meta.file.as_ref().map(|f| f.hash.clone()).hash(&mut h);
        n.cells.len().hash(&mut h);
    }
    format!("{:?}", s.prefs.library.protection_default()).hash(&mut h);
    // Mockup 88a: an organization's choice for what has none.
    for x in &s.shared_labels {
        (x.space.0, x.encrypt_new()).hash(&mut h);
    }
    h.finish()
}

impl CleisApp {
    /// The Stack folder of this vault (the tests' stand-in first); `None` in the demo.
    pub fn stack_folder(&mut self) -> Option<PathBuf> {
        let demo = self.demo || self.no_shortcuts;
        let vault = self.path.clone();
        let s = self.session()?;
        if let Some(p) = &s.stack.stand_in {
            return Some(p.clone());
        }
        (!demo).then(|| path(&vault))
    }

    /// The vault told where its files are, before anything reads them (a sync, a backup and
    /// the first second after unlocking included: 22/12/2026).
    pub fn stack_ready(&mut self) -> Option<PathBuf> {
        let stack = self.stack_folder()?;
        let s = self.session()?;
        if s.stack.folder.as_ref() != Some(&stack) {
            // The copies a run that did not quit (a crash) left open, erased once.
            erase_stale_open(&stack);
            s.stack.folder = Some(stack.clone());
            // D-296, step 2: the files' pieces kept in the folder, out of the vault file.
            s.vault.use_blob_dir(Some(stack.join(PIECES)));
        }
        Some(stack)
    }

    /// Called every second: a round when the Library changed (or files were left for later).
    pub fn stack_tick(&mut self, cx: &mut Context<Self>) {
        let Some(stack) = self.stack_ready() else {
            return;
        };
        let Some(s) = self.session() else { return };
        // The pieces still in the vault file moved out, 16 (64 MiB) a second.
        if let Err(e) = s.vault.externalize_some(16) {
            s.stack.error = Some(e.to_string());
        }
        if s.stack.busy {
            return;
        }
        // D-300: an organization kept on its server only leaves nothing in this folder.
        // 18/12/2026 (user's report): never while its server does not keep the readable tree
        // itself (D-303): nothing of this computer's folder is taken off before.
        let left: Vec<(String, String)> = crate::org::memberships(&s.vault)
            .into_iter()
            .map(|m| (m.key(), m.name.clone()))
            .filter(|(k, _)| {
                SERVER_KEEPS_STACK && s.vault.is_volatile_org(k) && !s.stack.cleared.contains(k)
            })
            .collect();
        // The tree made only when there is something to clear (it was at each tick, every page
        // written in Markdown each second; audit of 22/12/2026).
        let tops: std::collections::HashSet<String> = if left.is_empty() {
            Default::default()
        } else {
            plan_full(s).1.into_keys().collect()
        };
        for (key, name) in left {
            s.stack.cleared.insert(key);
            let top = safe(&name);
            // A Private folder of the same name stays.
            if tops
                .iter()
                .any(|d| d == &top || d.starts_with(&format!("{top}/")))
            {
                continue;
            }
            let c = clear_left(&stack, &top);
            if let Some(e) = c.error {
                s.stack.error = Some(e);
            } else if c.erased + c.recycled > 0 {
                s.stack.usage = Some(usage(&stack));
                s.toast_tone(
                    if c.recycled > 0 {
                        crate::trf!(
                            "{} removed from this computer · files changed here in the Recycle Bin",
                            name
                        )
                    } else {
                        crate::trf!("{} removed from this computer", name)
                    },
                    true,
                );
            }
        }
        // The tree needs every page: read once (never a round on a partly read Library,
        // which would take its files for removed).
        if !s.library.loaded {
            self.load_library();
        }
        let Some(s) = self.session() else { return };
        // D-313: nor with a page that does not open.
        if !s.library.loaded || s.vault.has_unread("page", None) {
            return;
        }
        // D-296: a page's Markdown changed outside Cleis, merged into the page (every 3 s).
        let scan = s
            .stack
            .scanned
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(3));
        if scan {
            s.stack.scanned = Some(std::time::Instant::now());
            // The folders' names, made again only when the Library changed.
            let m = mark(s);
            if s.stack.dirs.as_ref().is_none_or(|(at, _)| *at != m) {
                s.stack.dirs = Some((m, plan_full(s).1));
            }
            let dirs = s
                .stack
                .dirs
                .as_ref()
                .map(|(_, d)| d.clone())
                .unwrap_or_default();
            let files: std::collections::HashSet<String> = s
                .library
                .nodes
                .iter()
                .filter(|(_, n)| n.meta.kind == cleis_core::library::NodeKind::File)
                .map(|(id, _)| id.to_string())
                .collect();
            let edits = edited_outside(&stack, &dirs, &files);
            if !edits.is_empty() {
                for e in edits {
                    match e {
                        Edit::Page(page, text) => self.merge_markdown(page, &text, cx),
                        Edit::Table(table, text) => self.merge_csv(table, &text, cx),
                        Edit::File(id, path) => self.replace_file_from(id, path, cx),
                        Edit::New(space, parent, path) => self.upload_paths(
                            crate::screens::lib_files::UploadTo {
                                space,
                                parent,
                                blocks: None,
                            },
                            vec![path],
                            cx,
                        ),
                    }
                }
                if let Some(s) = self.session() {
                    s.toast_tone(crate::i18n::tr("Changed outside Cleis: merged"), true);
                }
            }
        }
        let Some(s) = self.session() else { return };
        let m = mark(s);
        if m == s.stack.seen && !s.stack.dirty {
            return;
        }
        s.stack.seen = m;
        s.stack.dirty = false;
        let round = round(s, &stack);
        if round.is_empty() && s.stack.usage.is_some() {
            // Nothing new to write; removals still follow the index.
            let r = round.run();
            if r.removed > 0 {
                s.stack.usage = Some(usage(&stack));
            }
            return;
        }
        s.stack.busy = true;
        let task = cx.background_spawn(async move {
            let done = round.run();
            let u = usage(&stack);
            (done, u)
        });
        cx.spawn(async move |this, cx| {
            let (done, u) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(s) = this.session() {
                    s.stack.busy = false;
                    s.stack.dirty = done.more;
                    s.stack.usage = Some(u);
                    s.stack.error = done.error;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A page's Markdown, edited outside Cleis, merged into it (D-296): what changed is set,
    /// added or removed block by block, one step of Ctrl+Z.
    pub fn merge_markdown(&mut self, page: PageId, text: &str, cx: &mut Context<Self>) {
        use cleis_core::md_merge::Op;
        let Some(s) = self.session() else { return };
        let Some(n) = s.library.nodes.get(&page) else {
            return;
        };
        if n.meta.kind != NodeKind::Page {
            return;
        }
        let title = n.meta.title.clone();
        let blocks = n.blocks.clone();
        let ops = cleis_core::md_merge::plan(
            &title,
            &blocks,
            &|b| crate::screens::lib_blocks::export_lines(s, page, b),
            text,
        );
        if ops.is_empty() {
            // Nothing Cleis reads: written again at the next round.
            s.stack.seen = 0;
            return;
        }
        self.lib_change(
            page,
            move |d| {
                use cleis_core::library::Place;
                for op in &ops {
                    match op {
                        Op::Title(t) => d.set_title(t)?,
                        Op::Set {
                            id,
                            kind,
                            text,
                            checked,
                        } => {
                            d.set_kind(id, *kind)?;
                            d.set_text(id, text)?;
                            d.set_checked(id, *checked)?;
                        }
                        Op::Insert { after, block } => {
                            let place = match after {
                                Some(a) => Place::After(a.clone()),
                                None => match d.blocks().first() {
                                    Some(f) => Place::Before(f.id.clone()),
                                    None => Place::End,
                                },
                            };
                            d.insert(place, block)?;
                        }
                        Op::Remove(id) => d.remove(id)?,
                    }
                }
                Ok(())
            },
            cx,
        );
        if let Some(s) = self.session() {
            s.stack.seen = 0;
        }
    }

    /// A table's CSV, edited outside Cleis, read back: each value changed set by its column's
    /// kind; a line added at the end becomes a row. A line removed removes nothing.
    pub fn merge_csv(&mut self, table: PageId, text: &str, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let Some(n) = s
            .library
            .nodes
            .get(&table)
            .filter(|n| n.meta.kind == cleis_core::library::NodeKind::Table)
        else {
            return;
        };
        let lines = crate::screens::lib_files::csv_rows(text, ',');
        let Some((head, body)) = lines.split_first() else {
            return;
        };
        let fields: Vec<Option<(String, cleis_core::library::Field)>> = head
            .iter()
            .map(|h| {
                n.fields
                    .iter()
                    .find(|f| f.name == h.trim())
                    .map(|f| (f.id.clone(), f.clone()))
            })
            .collect();
        let rows = crate::screens::table_ctx::view_rows_of(s, table, None);
        // Each line: its row (`None`: a new one) and the values that differ.
        let mut plan: Vec<LineSets> = vec![];
        for (i, line) in body.iter().enumerate() {
            if line.iter().all(|c| c.trim().is_empty()) {
                continue;
            }
            let row = rows.get(i).copied();
            let mut sets = vec![];
            for (k, f) in fields.iter().enumerate() {
                let Some((fid, field)) = f else { continue };
                let v = line.get(k).map(String::as_str).unwrap_or("");
                let now = row
                    .map(|r| crate::screens::table_ctx::value_text(s, r, field))
                    .unwrap_or_default();
                if v.trim() != now.trim() {
                    sets.push((fid.clone(), v.to_owned()));
                }
            }
            if row.is_none() || !sets.is_empty() {
                plan.push((row, sets));
            }
        }
        for (row, sets) in plan {
            let row = match row {
                Some(r) => r,
                None => match self.new_row(table, vec![], cx) {
                    Some(r) => r,
                    None => continue,
                },
            };
            for (field, value) in sets {
                self.set_cell_text(table, row, &field, &value, cx);
            }
        }
        if let Some(s) = self.session() {
            s.stack.seen = 0;
        }
    }

    /// A file of the tree changed outside Cleis: its new content read in, piece by piece, in
    /// place of the old (the same file of the Library, its pages keep showing it).
    pub fn replace_file_from(&mut self, id: PageId, path: PathBuf, cx: &mut Context<Self>) {
        self.replace_file_with(id, path, false, cx);
    }

    /// The same; `taken`: a copy made for it (D-303), removed once read.
    pub fn replace_file_with(
        &mut self,
        id: PageId,
        path: PathBuf,
        taken: bool,
        cx: &mut Context<Self>,
    ) {
        use crate::screens::lib_files::{ext_of, read_seal};
        use cleis_core::library::CHUNK;
        let Some(s) = self.session() else { return };
        let Some(n) = s.library.nodes.get(&id) else {
            return;
        };
        let (space, name) = (n.space, n.meta.title.clone());
        let Ok(key) = s.vault.blob_key(space) else {
            return;
        };
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        let chunks = size.div_ceil(CHUNK as u64).max(1) as u32;
        cx.spawn(async move |this, cx| {
            let mut hasher = sha2::Sha256::new();
            let mut pieces = Vec::with_capacity(chunks as usize);
            for k in 0..chunks {
                let (p, key2, h) = (path.clone(), key.clone(), hasher.clone());
                match cx
                    .background_spawn(async move { read_seal(&p, k, &key2, id, h) })
                    .await
                {
                    Ok((sealed, h2, _)) => {
                        hasher = h2;
                        pieces.push(sealed);
                    }
                    Err(_) => {
                        if taken {
                            let _ = std::fs::remove_file(&path);
                        }
                        return;
                    }
                }
            }
            if taken {
                let _ = std::fs::remove_file(&path);
            }
            let info = cleis_core::library::FileInfo {
                size,
                ext: ext_of(&name),
                hash: hex(&hasher.finalize()),
                chunks,
            };
            let _ = this.update(cx, |this, cx| {
                let Some(s) = this.session() else { return };
                for (k, sealed) in pieces.iter().enumerate() {
                    if s.vault
                        .put_sealed_blob(space, id, k as u32, sealed)
                        .is_err()
                    {
                        return;
                    }
                }
                let _ = s.vault.purge_blobs(id, chunks);
                this.lib_change(id, |d| d.set_file(&info), cx);
                if let Some(s) = this.session() {
                    s.stack.seen = 0;
                }
            });
        })
        .detach();
    }

    /// Settings › Stack › Change…: the folder chosen; what Cleis wrote moves there.
    pub fn choose_stack_folder(&mut self, cx: &mut Context<Self>) {
        let Some(old) = self.stack_folder() else {
            return;
        };
        let start = old.parent().map(Path::to_path_buf).unwrap_or(old.clone());
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(crate::i18n::tr("Choose").into()),
        });
        let _ = start;
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(base) = paths.into_iter().next() else {
                return;
            };
            let new = if base.file_name().is_some_and(|n| n == "Stack") {
                base
            } else {
                base.join("Stack")
            };
            // The pieces kept in the vault while the folder moves (on another thread).
            let _ = this.update(cx, |this, _| {
                if let Some(s) = this.session() {
                    s.vault.use_blob_dir(None);
                }
            });
            let (from, to) = (old.clone(), new.clone());
            let r = cx
                .background_spawn(async move { move_folder(&from, &to) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if r.is_err()
                    && let Some(s) = this.session()
                {
                    s.vault.use_blob_dir(Some(old.join(PIECES)));
                }
                match r {
                    Ok(()) => {
                        let mut l = crate::folders::location();
                        l.stack = Some(new.clone());
                        let _ = crate::folders::save_location(&l);
                        if let Some(s) = this.session() {
                            s.vault.use_blob_dir(Some(new.join(PIECES)));
                            s.stack.dirty = true;
                            s.stack.usage = Some(usage(&new));
                            s.toast_tone(crate::i18n::tr("Stack folder moved"), true);
                        }
                    }
                    Err(e) => {
                        if let Some(s) = this.session() {
                            s.toast_tone(crate::trf!("Not moved: {}", e), false);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Settings › Stack › Open: the folder in Explorer or the Finder.
    pub fn open_stack_folder(&mut self, cx: &mut Context<Self>) {
        let Some(stack) = self.stack_folder() else {
            return;
        };
        let _ = std::fs::create_dir_all(&stack);
        cx.open_with_system(&stack);
    }
}

/// What Cleis wrote in the old folder, moved to the new one (the old folder left empty).
pub fn move_folder(old: &Path, new: &Path) -> Result<(), String> {
    if old == new {
        return Ok(());
    }
    if new.starts_with(old) {
        return Err("the new folder is inside the old one".into());
    }
    std::fs::create_dir_all(new).map_err(|e| e.to_string())?;
    if !old.exists() {
        return Ok(());
    }
    if std::fs::rename(old, new).is_ok() {
        return Ok(());
    }
    copy_tree(old, new).map_err(|e| e.to_string())?;
    std::fs::remove_dir_all(old).map_err(|e| e.to_string())
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let p = e.path();
        let q = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&p, &q)?;
        } else {
            std::fs::copy(&p, &q)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_for_every_system() {
        assert_eq!(safe("A/B: c?"), "A_B_ c_");
        assert_eq!(safe(".hidden"), "_.hidden");
        assert_eq!(safe("  "), "file");
        assert_eq!(safe("Trailing. "), "Trailing");
    }

    #[test]
    fn an_organizations_old_folder_is_taken_off() {
        let d = tempfile::tempdir().unwrap();
        let stack = d.path();
        let mut index = Index::default();
        for (rel, text) in [("Org/A.md", "# A"), ("Org/Sub/B.csv", "x,y")] {
            let p = stack.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
            index.files.insert(
                rel.into(),
                Written {
                    id: "1".into(),
                    hash: hex(&sha2::Sha256::digest(text.as_bytes())),
                    size: text.len() as u64,
                    mtime: 0,
                },
            );
        }
        std::fs::create_dir_all(stack.join("Private")).unwrap();
        std::fs::write(stack.join("Private").join("Mine.md"), "# Mine").unwrap();
        index.write(stack).unwrap();
        let c = clear_left(stack, "Org");
        assert_eq!((c.erased, c.recycled, c.error), (2, 0, None));
        assert!(!stack.join("Org").exists());
        assert!(stack.join("Private").join("Mine.md").exists());
        assert!(Index::read(stack).files.is_empty());
        // Changed here: never erased outright (no Recycle Bin on Linux: it stays, said).
        std::fs::create_dir_all(stack.join("Org")).unwrap();
        std::fs::write(stack.join("Org").join("Hand.txt"), "mine").unwrap();
        let c = clear_left(stack, "Org");
        assert_eq!(c.erased, 0);
        assert!(stack.join("Org").join("Hand.txt").exists() || c.recycled == 1);
        assert_eq!(clear_left(stack, "Absent"), Cleared::default());
    }

    #[test]
    fn the_folder_moves_whole() {
        let d = tempfile::tempdir().unwrap();
        let old = d.path().join("a").join("Stack");
        std::fs::create_dir_all(old.join("Space")).unwrap();
        std::fs::write(old.join("Space").join("Page.md"), "# Page").unwrap();
        let new = d.path().join("b").join("Stack");
        move_folder(&old, &new).unwrap();
        assert!(!old.exists());
        assert_eq!(
            std::fs::read_to_string(new.join("Space").join("Page.md")).unwrap(),
            "# Page"
        );
        assert!(move_folder(&new, &new.join("in")).is_err());
    }

    #[test]
    fn usage_leaves_the_inner_folder_out() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(INNER)).unwrap();
        std::fs::write(d.path().join(INNER).join("index.json"), "{}").unwrap();
        std::fs::create_dir_all(d.path().join("S")).unwrap();
        std::fs::write(d.path().join("S").join("a.md"), "12345").unwrap();
        assert_eq!(usage(d.path()), (1, 5));
    }
}
