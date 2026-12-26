//! Cleis' folders on this computer (D-209). Windows: `%APPDATA%\Cleis` (and `%LOCALAPPDATA%\Cleis`
//! for the running copy's lock); macOS: `~/Library/Application Support/Cleis`. Up to 0.3.8 they
//! carried the publisher's name (`%APPDATA%\matv-studio\Cleis\data`,
//! `~/Library/Application Support/com.matv-studio.Cleis`): the first start of 0.3.9 moves
//! everything there to the new folder, checks it, and goes back if anything does not match.
//! Linux keeps its folders (`~/.local/share/cleis`).
//!
//! What moves: the vault and every file beside it (`vault.cleis.*`, backups, `appearance.json`).
//! What stays: a server hosted on this computer (`server`, `server-2`…), which a system service
//! may run from where it is; its folder is remembered by its full path. The lock of the running
//! copy is not moved (each version keeps its own).
//!
//! The check: before anything moves, the vault answers SQLite's `quick_check` and every file is
//! listed with its size; after, every file is there with the same size (and, when the folder had
//! to be copied rather than renamed, the same SHA-256), and the vault answers `quick_check` again.
//! Any difference: what was moved goes back, Cleis opens the vault where it was and says so.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

const APP: &str = "Cleis";

fn project() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("com", "matv-studio", "Cleis")
}

/// The publisher's name left out of the folders (Windows and macOS).
const RENAMED: bool = cfg!(any(windows, target_os = "macos"));

/// Where the vault and its files live.
pub fn data_dir() -> Option<PathBuf> {
    if RENAMED {
        directories::BaseDirs::new().map(|b| b.data_dir().join(APP))
    } else {
        project().map(|d| d.data_dir().to_path_buf())
    }
}

/// Where the running copy's lock lives (D-75).
pub fn local_dir() -> Option<PathBuf> {
    if RENAMED {
        directories::BaseDirs::new().map(|b| b.data_local_dir().join(APP))
    } else {
        project().map(|d| d.data_local_dir().to_path_buf())
    }
}

/// Theme and accent, read before the vault opens.
pub fn appearance_file() -> Option<PathBuf> {
    if RENAMED {
        data_dir().map(|d| d.join("appearance.json"))
    } else {
        project().map(|d| d.config_dir().join("appearance.json"))
    }
}

/// The folders of 0.3.8 and before (Windows and macOS only).
#[derive(Clone, Debug)]
pub struct Old {
    pub data: PathBuf,
    /// `appearance.json` (the data folder itself on macOS).
    pub config: PathBuf,
    /// The lock of a running 0.3.8 or earlier.
    pub local: PathBuf,
}

pub fn old() -> Option<Old> {
    if !RENAMED {
        return None;
    }
    let p = project()?;
    Some(Old {
        data: p.data_dir().to_path_buf(),
        config: p.config_dir().to_path_buf(),
        local: p.data_local_dir().to_path_buf(),
    })
}

/// What the start found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to move (a new install, or already moved).
    Nothing,
    /// Moved and checked: so many files.
    Moved(usize),
    /// Not moved (the reason, in English): the vault stays where it was.
    Kept(String),
}

/// Why the move did not happen, shown once the main window is open.
static NOTICE: Mutex<Option<String>> = Mutex::new(None);

pub fn take_notice() -> Option<String> {
    NOTICE.lock().ok().and_then(|mut n| n.take())
}

/// D-211: a vault kept elsewhere than the data folder (chosen at creation or moved later), and
/// a move asked for the next start. Written in the data folder (`location.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Location {
    pub vault: Option<PathBuf>,
    pub move_to: Option<PathBuf>,
    /// D-296: the Stack folder chosen in Settings (else `Stack` beside the vault).
    pub stack: Option<PathBuf>,
    /// D-314: at the next start, the vault kept on this computer and the folder it was in kept
    /// in step (`keep_here`).
    pub keep_here: bool,
}

fn location_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join("location.json"))
}

pub fn location() -> Location {
    location_file()
        .and_then(|f| std::fs::read(f).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_location(l: &Location) -> Result<(), String> {
    let f = location_file().ok_or("no data folder")?;
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    if l == &Location::default() {
        let _ = std::fs::remove_file(&f);
        return Ok(());
    }
    let b = serde_json::to_vec_pretty(l).map_err(|e| e.to_string())?;
    crate::remote::write_atomic(&f, &b)
}

/// The vault in the data folder.
pub fn default_vault() -> PathBuf {
    data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("vault.cleis")
}

/// At start, before the vault is chosen: the old folder moved into the new one when the new one
/// holds no vault yet (D-209), then a move asked from Settings (D-211). Gives the vault to open.
pub fn start() -> PathBuf {
    let mut loc = location();
    let mut vault = match &loc.vault {
        Some(v) => v.clone(),
        None => moved_from_old(),
    };
    if std::mem::take(&mut loc.keep_here) {
        if let Some(d) = data_dir() {
            clean_cut_short(&d);
        }
        let to = home_for_vault();
        let r = keep_here(&vault, &to, cleis_core::now()).and_then(|k| {
            let mut l = loc.clone();
            stack_stays(&mut l, &vault);
            l.vault = (k.vault != default_vault()).then(|| k.vault.clone());
            if let Err(e) = save_location(&l) {
                k.undo(&to);
                return Err(e);
            }
            Ok((k, l))
        });
        match r {
            Ok((k, l)) => {
                if let Some(from) = vault.parent() {
                    k.settle(from, &to);
                }
                log(
                    &to,
                    &format!("vault kept here, its shared copy at {}", vault.display()),
                );
                loc = l;
                vault = k.vault;
            }
            Err(why) => {
                log(&to, &format!("vault not kept here: {why}"));
                if let Ok(mut n) = NOTICE.lock() {
                    *n = Some(why);
                }
                let _ = save_location(&loc);
            }
        }
    }
    if let Some(to) = loc.move_to.take() {
        match move_vault(&vault, &to) {
            Outcome::Moved(n) => {
                stack_stays(&mut loc, &vault);
                vault = to.join(vault.file_name().unwrap_or("vault.cleis".as_ref()));
                log(&to, &format!("vault moved here: {n} files"));
                if let Some(d) = data_dir() {
                    log(&d, &format!("vault moved to {}: {n} files", to.display()));
                }
            }
            Outcome::Kept(why) => {
                if let Some(d) = data_dir() {
                    log(&d, &format!("vault not moved to {}: {why}", to.display()));
                }
                if let Ok(mut n) = NOTICE.lock() {
                    *n = Some(why);
                }
            }
            Outcome::Nothing => {}
        }
        loc.vault = (vault != default_vault()).then(|| vault.clone());
        let _ = save_location(&loc);
    }
    vault
}

/// The Stack folder beside a vault that goes elsewhere stays where it is, and is written down:
/// it holds the contents of the Library's files (D-296), which no longer are in the vault file.
/// Before 0.5.9 a moved vault looked for them beside its new place (D-314).
fn stack_stays(loc: &mut Location, vault: &Path) {
    if loc.stack.is_none() {
        let beside = crate::stack_dir::default_for(vault);
        if beside.is_dir() {
            loc.stack = Some(beside);
        }
    }
}

/// D-314: where a vault taken out of a synchronized folder is kept: Cleis' data folder, or a
/// folder in it when a vault is there already.
fn home_for_vault() -> PathBuf {
    let d = data_dir().unwrap_or_else(|| PathBuf::from("."));
    let taken = std::fs::read_dir(&d)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("vault.cleis"));
    if taken {
        return (1..)
            .map(|n| d.join(format!("Vault {n}")))
            .find(|p| !p.exists())
            .unwrap_or(d);
    }
    d
}

/// Files beside a vault that only the computer working in it writes: a copy kept in step at a
/// place never has them. There, the vault is open somewhere: nothing else may write it.
pub fn in_use_elsewhere(vault: &Path) -> bool {
    [".sync.json", ".device", ".unlock"].iter().any(|x| {
        let mut p = vault.as_os_str().to_owned();
        p.push(x);
        Path::new(&p).exists()
    })
}

/// D-314: whether `dir` is kept on several computers by another program (Synology Drive,
/// OneDrive, Dropbox…) or is on a network share: a vault must not be worked in there (it is a
/// database, replaced whole by the program while Cleis has it open). Told by the marks these
/// programs leave in the folder they keep, then by the usual names. `None` is not a proof: the
/// user can say so too.
pub fn synced_by(dir: &Path) -> Option<&'static str> {
    const MARKS: [(&str, &str); 7] = [
        (".SynologyWorkingDirectory", "Synology Drive"),
        (".SynologyDrive", "Synology Drive"),
        (".dropbox", "Dropbox"),
        (".dropbox.cache", "Dropbox"),
        (".stfolder", "Syncthing"),
        (".nextcloudsync.log", "Nextcloud"),
        (".owncloudsync.log", "ownCloud"),
    ];
    for d in dir.ancestors() {
        if let Some((_, by)) = MARKS.iter().find(|(m, _)| d.join(m).exists()) {
            return Some(by);
        }
    }
    let shown = dir.to_string_lossy();
    if shown.starts_with("\\\\") && !shown.starts_with("\\\\?\\") {
        return Some("Network share");
    }
    for part in dir.components() {
        let n: String = part
            .as_os_str()
            .to_string_lossy()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        for (start, by) in [
            ("synologydrive", "Synology Drive"),
            ("cloudstation", "Synology Drive"),
            ("onedrive", "OneDrive"),
            ("dropbox", "Dropbox"),
            ("googledrive", "Google Drive"),
            ("nextcloud", "Nextcloud"),
            ("owncloud", "ownCloud"),
            ("iclouddrive", "iCloud Drive"),
            ("mobiledocuments", "iCloud Drive"),
            ("kdrive", "kDrive"),
            ("pclouddrive", "pCloud"),
        ] {
            if n.starts_with(start) {
                return Some(by);
            }
        }
    }
    None
}

/// What `keep_here` did: the new vault, what it made (undone if it cannot be written down), and
/// what is left where the vault was, taken away once it is.
#[derive(Debug)]
pub struct KeptHere {
    pub vault: PathBuf,
    made: Vec<PathBuf>,
    left: Vec<PathBuf>,
}

/// Lists what a `keep_here` under way makes, so that one cut short (a power cut) is cleaned up
/// at the next start and done again.
const UNDER_WAY: &str = "keep-here.partial";

/// A `keep_here` cut short: what it had made taken away (only that: its list was written first,
/// of files that did not exist). The vault and its files are still where they were.
fn clean_cut_short(to: &Path) {
    let mark = to.join(UNDER_WAY);
    let Ok(list) = std::fs::read_to_string(&mark) else {
        return;
    };
    for line in list.lines().filter(|l| !l.is_empty()) {
        let _ = std::fs::remove_file(to.join(line));
    }
    let _ = std::fs::remove_file(&mark);
}

/// D-314 (mockup 100): the vault worked in inside a synchronized folder is copied to `to`, on
/// this computer, where Cleis works from then on; the file stays where it was, under the same
/// name, as the copy kept in step: the other computers keep their link to it. What lives beside
/// it (`vault.cleis.*`, the backups) is copied too, and a backup made. Nothing is taken away from
/// where the vault was before the new place is written down (`KeptHere::settle`): cut short or
/// refused at any moment, Cleis opens the vault where it was.
pub fn keep_here(vault: &Path, to: &Path, now: i64) -> Result<KeptHere, String> {
    let (Some(from), Some(name)) = (vault.parent(), vault.file_name()) else {
        return Err("the vault has no folder".into());
    };
    if !vault.exists() {
        return Err("the vault is not where it was".into());
    }
    if same_dir(from, to) {
        return Err("the vault is there already".into());
    }
    let text = |e: std::io::Error| e.to_string();
    let new = to.join(name);
    // 1. Everything in the one file (a run that did not quit leaves some beside it), and sound.
    cleis_store::settle(vault)?;
    quick_check(vault)?;
    // 2. What goes with this computer: the files named after the vault, each backup.
    let name = name.to_string_lossy().into_owned();
    let mut copies: Vec<(PathBuf, PathBuf)> = vec![];
    for e in std::fs::read_dir(from).map_err(text)?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with(&format!("{name}.")) {
            let mut l = vec![];
            files(from, &e.path(), &mut l).map_err(text)?;
            copies.extend(
                l.into_iter()
                    .map(|(rel, _)| (from.join(&rel), to.join(&rel))),
            );
        }
    }
    let mut left: Vec<PathBuf> = copies.iter().map(|(a, _)| a.clone()).collect();
    let kept = to.join("backups");
    for (b, _, _) in crate::sync::backups(vault) {
        let there = kept.join(b.file_name().unwrap_or_default());
        left.push(b.clone());
        if !there.exists() {
            copies.push((b, there));
        }
    }
    copies.push((
        vault.to_path_buf(),
        kept.join(format!("vault-{}.cleis", crate::sync::stamp(now))),
    ));
    copies.push((vault.to_path_buf(), new.clone()));
    if let Some((_, t)) = copies.iter().find(|(_, t)| t.exists()) {
        return Err(format!("{} is already there", t.display()));
    }
    // 3. Copied and compared, what is made being written down first.
    std::fs::create_dir_all(&kept).map_err(text)?;
    let mut list: Vec<String> = copies
        .iter()
        .filter_map(|(_, t)| Some(t.strip_prefix(to).ok()?.to_string_lossy().into_owned()))
        .collect();
    let config = crate::sync::config_path(Path::new(&name));
    list.push(config.to_string_lossy().into_owned());
    std::fs::write(to.join(UNDER_WAY), list.join("\n")).map_err(text)?;
    let done = KeptHere {
        vault: new.clone(),
        made: copies.iter().map(|(_, t)| t.clone()).collect(),
        left,
    };
    let r = (|| -> Result<(), String> {
        for (a, b) in &copies {
            if let Some(d) = b.parent() {
                std::fs::create_dir_all(d).map_err(text)?;
            }
            std::fs::copy(a, b).map_err(text)?;
            if sha_file(a).map_err(text)? != sha_file(b).map_err(text)? {
                return Err(format!("{} did not arrive whole", b.display()));
            }
        }
        quick_check(&new)
    })();
    if let Err(e) = r {
        done.undo(to);
        return Err(e);
    }
    // 4. The file left there, kept in step from now on.
    let mut c = crate::sync::load_config(&new);
    // The local copies of the network places (`vault.cleis.remote…`) came along.
    let follow = |p: &mut PathBuf| {
        if let Ok(rel) = p.strip_prefix(from)
            && *p != vault
            && to.join(rel).exists()
        {
            *p = to.join(rel);
        }
    };
    if let Some(p) = c.place.as_mut() {
        follow(p);
    }
    for x in &mut c.copies {
        follow(&mut x.place);
    }
    c.keep_in_step(vault);
    crate::sync::save_config(&new, &c);
    Ok(done)
}

impl KeptHere {
    /// Nothing made is left.
    pub fn undo(&self, to: &Path) {
        for f in &self.made {
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_file(crate::sync::config_path(&self.vault));
        let _ = std::fs::remove_file(to.join(UNDER_WAY));
    }

    /// The new place written down: this computer's files taken away from the shared folder.
    pub fn settle(&self, from: &Path, to: &Path) {
        for f in &self.left {
            let _ = std::fs::remove_file(f);
        }
        // Emptied folders only.
        let _ = std::fs::remove_dir(from.join("backups"));
        let _ = std::fs::remove_file(to.join(UNDER_WAY));
    }
}

/// D-209 at start: the vault to open once the old folder is dealt with.
fn moved_from_old() -> PathBuf {
    let new = data_dir().unwrap_or_else(|| PathBuf::from("."));
    let vault = new.join("vault.cleis");
    let Some(old) = old() else {
        return vault;
    };
    match migrate(&old, &new) {
        Outcome::Kept(why) => {
            log(&new, &format!("not moved: {why}"));
            if let Ok(mut n) = NOTICE.lock() {
                *n = Some(why);
            }
            old.data.join("vault.cleis")
        }
        Outcome::Moved(n) => {
            log(
                &new,
                &format!("moved {n} files from {}", old.data.display()),
            );
            vault
        }
        Outcome::Nothing => vault,
    }
}

/// A line in `migration.log` of the new folder (no secrets: names and sizes only).
fn log(dir: &Path, line: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("migration.log"))
    {
        let _ = writeln!(f, "{} {line}", cleis_core::now());
    }
}

/// Entries of the old data folder that stay there.
fn stays(name: &str, path: &Path) -> bool {
    name == "instance.lock"
        || name == "instance.port"
        || name == "migration.log"
        // A server hosted here: a service may run it from this folder.
        || (path.is_dir() && path.join("server.db").exists())
}

/// Every file under `p` (or `p` itself), with its size, relative to `base`.
fn files(base: &Path, p: &Path, out: &mut Vec<(PathBuf, u64)>) -> std::io::Result<()> {
    let m = std::fs::symlink_metadata(p)?;
    if m.is_dir() {
        for e in std::fs::read_dir(p)? {
            files(base, &e?.path(), out)?;
        }
    } else {
        out.push((p.strip_prefix(base).unwrap_or(p).to_path_buf(), m.len()));
    }
    Ok(())
}

fn sha_file(p: &Path) -> std::io::Result<[u8; 32]> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
}

fn quick_check(vault: &Path) -> Result<(), String> {
    cleis_store::quick_check(vault)
}

/// Moves `from` to `to`: renamed (same disk), else copied, every file's SHA-256 compared, then
/// the original removed. `true`: renamed.
fn move_entry(from: &Path, to: &Path) -> Result<bool, String> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(true);
    }
    copy_tree(from, to).map_err(|e| e.to_string())?;
    let mut list = vec![];
    files(from, from, &mut list).map_err(|e| e.to_string())?;
    for (rel, _) in &list {
        let (a, b) = if rel.as_os_str().is_empty() {
            (from.to_path_buf(), to.to_path_buf())
        } else {
            (from.join(rel), to.join(rel))
        };
        if sha_file(&a).map_err(|e| e.to_string())? != sha_file(&b).map_err(|e| e.to_string())? {
            let _ = remove(to);
            return Err(format!("{} differs once copied", rel.display()));
        }
    }
    remove(from).map_err(|e| e.to_string())?;
    Ok(false)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

fn remove(p: &Path) -> std::io::Result<()> {
    if p.is_dir() {
        std::fs::remove_dir_all(p)
    } else {
        std::fs::remove_file(p)
    }
}

/// The move itself (folders given: tests).
pub fn migrate(old: &Old, new: &Path) -> Outcome {
    let old_vault = old.data.join("vault.cleis");
    if new.join("vault.cleis").exists() || !old_vault.exists() {
        return Outcome::Nothing;
    }
    // 1. What moves, and the check before.
    let mut moving: Vec<(PathBuf, PathBuf)> = vec![];
    let Ok(rd) = std::fs::read_dir(&old.data) else {
        return Outcome::Kept("its folder cannot be read".into());
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let p = e.path();
        if !stays(&name, &p) {
            moving.push((p, new.join(&name)));
        }
    }
    // Windows: the appearance was in its own folder.
    let look = old.config.join("appearance.json");
    if old.config != old.data && look.exists() {
        moving.push((look, new.join("appearance.json")));
    }
    if let Some((_, to)) = moving.iter().find(|(_, to)| to.exists()) {
        return Outcome::Kept(format!("{} is already there", to.display()));
    }
    let count = match move_checked(
        &moving,
        &old_vault,
        &new.join("vault.cleis"),
        &old.data,
        new,
    ) {
        Outcome::Moved(n) => n,
        other => return other,
    };
    // 5. What is left of the old folders: nothing but a hosted server, or nothing at all.
    let _ = std::fs::remove_file(old.data.join("instance.lock"));
    let _ = std::fs::remove_file(old.data.join("instance.port"));
    for d in [&old.config, &old.data] {
        let _ = std::fs::remove_dir(d);
    }
    if let Some(parent) = old.data.parent() {
        // Windows: `matv-studio\Cleis\data` → `matv-studio\Cleis`, then `matv-studio`.
        let _ = std::fs::remove_dir(parent);
        if let Some(pp) = parent.parent() {
            let _ = std::fs::remove_dir(pp);
        }
    }
    Outcome::Moved(count)
}

/// D-211: the vault and what lives beside it (its `vault.cleis.*` files, the backups) moved into
/// `to`, with the same check as D-209.
pub fn move_vault(vault: &Path, to: &Path) -> Outcome {
    let Some(from) = vault.parent() else {
        return Outcome::Kept("the vault has no folder".into());
    };
    let name = vault
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if !vault.exists() {
        return Outcome::Kept("the vault is not where it was".into());
    }
    if same_dir(from, to) {
        return Outcome::Nothing;
    }
    let mut moving: Vec<(PathBuf, PathBuf)> = vec![];
    let Ok(rd) = std::fs::read_dir(from) else {
        return Outcome::Kept("its folder cannot be read".into());
    };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n == name || n.starts_with(&format!("{name}.")) || n.starts_with(&format!("{name}-")) {
            moving.push((e.path(), to.join(&n)));
        }
    }
    let backups = crate::sync::backups_dir(vault);
    if backups.is_dir() {
        moving.push((backups, to.join("backups")));
    }
    if let Some((_, t)) = moving.iter().find(|(_, t)| t.exists()) {
        return Outcome::Kept(format!("{} is already there", t.display()));
    }
    if let Err(e) = std::fs::create_dir_all(to) {
        return Outcome::Kept(e.to_string());
    }
    move_checked(&moving, vault, &to.join(&name), from, to)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Moves each `(from, to)`, checked before and after (the vault answers `quick_check`, every
/// file arrives at its size); any difference puts everything back. The sync places' local
/// copies under `old_dir` follow to `new_dir`.
fn move_checked(
    moving: &[(PathBuf, PathBuf)],
    old_vault: &Path,
    new_vault: &Path,
    old_dir: &Path,
    new: &Path,
) -> Outcome {
    if let Err(e) = quick_check(old_vault) {
        return Outcome::Kept(e);
    }
    let mut before: Vec<(PathBuf, u64)> = vec![];
    for (from, _) in moving {
        let mut l = vec![];
        if let Err(e) = files(from, from, &mut l) {
            return Outcome::Kept(e.to_string());
        }
        before.extend(l.into_iter().map(|(r, n)| (from.join(r), n)));
    }
    if let Err(e) = std::fs::create_dir_all(new) {
        return Outcome::Kept(e.to_string());
    }
    // 2. The move; anything wrong puts back what was moved.
    let mut done: Vec<(PathBuf, PathBuf)> = vec![];
    let undo = |done: &[(PathBuf, PathBuf)]| {
        for (from, to) in done.iter().rev() {
            let _ = move_entry(to, from);
        }
    };
    for (from, to) in moving {
        match move_entry(from, to) {
            Ok(_) => done.push((from.clone(), to.clone())),
            Err(e) => {
                undo(&done);
                return Outcome::Kept(e);
            }
        }
    }
    // 3. The check after: every file there with its size, the vault sound.
    for (path, size) in &before {
        let Some((from, to)) = moving.iter().find(|(f, _)| path.starts_with(f)) else {
            continue;
        };
        let rel = path.strip_prefix(from).unwrap_or(Path::new(""));
        let now = if rel.as_os_str().is_empty() {
            to.clone()
        } else {
            to.join(rel)
        };
        let same = std::fs::metadata(&now).is_ok_and(|m| m.len() == *size);
        if !same {
            undo(&done);
            return Outcome::Kept(format!("{} did not arrive whole", now.display()));
        }
    }
    if let Err(e) = quick_check(new_vault) {
        undo(&done);
        return Outcome::Kept(e);
    }
    // 4. Paths written beside the vault: the local copies of the sync places.
    let mut c = crate::sync::load_config(new_vault);
    let mut changed = false;
    let mut follow = |p: &mut PathBuf| {
        if let Ok(rel) = p.strip_prefix(old_dir) {
            *p = new.join(rel);
            changed = true;
        }
    };
    if let Some(p) = c.place.as_mut() {
        follow(p);
    }
    for copy in &mut c.copies {
        follow(&mut copy.place);
    }
    if changed {
        crate::sync::save_config(new_vault, &c);
    }
    Outcome::Moved(before.len())
}

/// The old running copy's lock folder, once it has gone (Windows; on macOS it is the old data
/// folder, emptied by the move).
pub fn tidy_old_local(old: &Old) {
    if old.local == old.data {
        return;
    }
    let _ = std::fs::remove_file(old.local.join("instance.lock"));
    let _ = std::fs::remove_file(old.local.join("instance.port"));
    let _ = std::fs::remove_dir(&old.local);
    if let Some(parent) = old.local.parent() {
        let _ = std::fs::remove_dir(parent);
        if let Some(pp) = parent.parent() {
            let _ = std::fs::remove_dir(pp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault_at(p: &Path) {
        let c = rusqlite::Connection::open(p).unwrap();
        c.execute_batch("CREATE TABLE t(x); INSERT INTO t VALUES (1);")
            .unwrap();
    }

    fn layout(root: &Path) -> (Old, PathBuf) {
        let old = Old {
            data: root.join("Roaming/matv-studio/Cleis/data"),
            config: root.join("Roaming/matv-studio/Cleis/config"),
            local: root.join("Local/matv-studio/Cleis/data"),
        };
        std::fs::create_dir_all(&old.data).unwrap();
        std::fs::create_dir_all(&old.config).unwrap();
        (old, root.join("Roaming/Cleis"))
    }

    /// Every file under `d` with its contents (to tell that nothing changed).
    fn all(d: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut l = vec![];
        files(d, d, &mut l).unwrap();
        l.sort();
        l.into_iter()
            .map(|(p, _)| (p.clone(), std::fs::read(d.join(p)).unwrap()))
            .collect()
    }

    /// D-314: a vault worked in inside a synchronized folder: kept here, the shared file at the
    /// same place under the same name, this computer's files gone from there.
    #[test]
    fn vault_kept_here_and_shared_copy_left() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("SynologyDrive/Cleis");
        let home = dir.path().join("home/Cleis");
        std::fs::create_dir_all(shared.join("backups")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let v = shared.join("vault.cleis");
        vault_at(&v);
        std::fs::write(shared.join("vault.cleis.unlock"), b"u").unwrap();
        std::fs::write(shared.join("vault.cleis.device"), b"d").unwrap();
        std::fs::write(shared.join("vault.cleis.remote"), b"r").unwrap();
        std::fs::write(shared.join("backups/vault-1.cleis"), b"b").unwrap();
        crate::sync::save_config(
            &v,
            &crate::sync::SyncConfig {
                place: Some(shared.join("vault.cleis.remote")),
                ..Default::default()
            },
        );
        std::fs::write(shared.join("notes.txt"), b"mine").unwrap();
        assert!(in_use_elsewhere(&v));
        let k = keep_here(&v, &home, 1_800_000_000).unwrap();
        // Before the new place is written down, everything is still where it was.
        assert!(in_use_elsewhere(&v) && shared.join("backups/vault-1.cleis").exists());
        k.settle(&shared, &home);
        assert_eq!(k.vault, home.join("vault.cleis"));
        quick_check(&k.vault).unwrap();
        assert!(v.exists() && !in_use_elsewhere(&v));
        assert_eq!(std::fs::read(shared.join("notes.txt")).unwrap(), b"mine");
        let left: Vec<PathBuf> = all(&shared).into_iter().map(|(p, _)| p).collect();
        assert_eq!(left, [PathBuf::from("notes.txt"), "vault.cleis".into()]);
        assert_eq!(
            std::fs::read(home.join("vault.cleis.unlock")).unwrap(),
            b"u"
        );
        // The backup of that day beside the one there was.
        assert_eq!(crate::sync::backups(&k.vault).len(), 2);
        // A main place already: kept, the shared file a copy place beside it.
        let c = crate::sync::load_config(&k.vault);
        assert_eq!(c.place, Some(home.join("vault.cleis.remote")));
        assert_eq!(c.copies.len(), 1);
        assert_eq!(c.copies[0].place, v);
        assert!(!home.join(UNDER_WAY).exists());
    }

    /// Refused or cut short at any file: the shared folder is as it was, and the next try works.
    #[test]
    fn keep_here_cut_short_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let shared = dir.path().join("Dropbox");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let v = shared.join("vault.cleis");
        vault_at(&v);
        cleis_store::settle(&v).unwrap();
        std::fs::write(shared.join("vault.cleis.unlock"), b"u").unwrap();
        let before = all(&shared);
        // A file in the way: refused.
        std::fs::write(home.join("vault.cleis.unlock"), b"other").unwrap();
        assert!(keep_here(&v, &home, 1).is_err());
        assert_eq!(all(&shared), before);
        assert_eq!(all(&home).len(), 1);
        std::fs::remove_file(home.join("vault.cleis.unlock")).unwrap();
        // The power cut once everything is copied, before the place is written down.
        let k = keep_here(&v, &home, 1).unwrap();
        drop(k);
        assert_eq!(all(&shared), before);
        clean_cut_short(&home);
        let left: Vec<_> = all(&home).into_iter().map(|(p, _)| p).collect();
        assert!(left.is_empty(), "{left:?}");
        // A damaged vault is not copied.
        let bad = shared.join("bad.cleis");
        std::fs::write(&bad, b"not a database at all, whatever its name says").unwrap();
        assert!(keep_here(&bad, &home, 2).is_err());
    }

    /// A vault that goes elsewhere leaves its Stack folder, and still finds it (D-314).
    #[test]
    fn stack_folder_found_after_a_move() {
        let dir = tempfile::tempdir().unwrap();
        let v = dir.path().join("a/vault.cleis");
        let mut loc = Location::default();
        stack_stays(&mut loc, &v);
        assert_eq!(loc.stack, None);
        std::fs::create_dir_all(dir.path().join("a/Stack")).unwrap();
        stack_stays(&mut loc, &v);
        assert_eq!(loc.stack, Some(dir.path().join("a/Stack")));
        // The one chosen in Settings stays the one.
        stack_stays(&mut loc, &dir.path().join("b/vault.cleis"));
        assert_eq!(loc.stack, Some(dir.path().join("a/Stack")));
    }

    #[test]
    fn synchronized_folders_told() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("Perso/Cleis")).unwrap();
        assert_eq!(synced_by(&d.join("Perso/Cleis")), None);
        std::fs::create_dir_all(d.join("Perso/.SynologyWorkingDirectory")).unwrap();
        assert_eq!(synced_by(&d.join("Perso/Cleis")), Some("Synology Drive"));
        for (p, by) in [
            ("/Users/lea/SynologyDrive/Cleis", "Synology Drive"),
            (
                "/Users/lea/Library/CloudStorage/OneDrive-Example/x",
                "OneDrive",
            ),
            (
                "/Users/lea/Library/CloudStorage/GoogleDrive-a@example-studio.com/My Drive",
                "Google Drive",
            ),
            (
                "/Users/lea/Library/Mobile Documents/com~apple~CloudDocs",
                "iCloud Drive",
            ),
            ("/home/lea/Dropbox (Personal)/Cleis", "Dropbox"),
        ] {
            assert_eq!(synced_by(Path::new(p)), Some(by), "{p}");
        }
        assert_eq!(
            synced_by(Path::new("\\\\nas\\home\\Cleis")),
            Some("Network share")
        );
        assert_eq!(synced_by(Path::new("/Users/lea/Documents/Cleis")), None);
    }

    #[test]
    fn moved_checked_and_paths_followed() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = layout(dir.path());
        vault_at(&old.data.join("vault.cleis"));
        std::fs::write(old.data.join("vault.cleis.unlock"), b"u").unwrap();
        std::fs::write(old.data.join("vault.cleis.remote"), b"copy").unwrap();
        std::fs::create_dir_all(old.data.join("backups")).unwrap();
        std::fs::write(old.data.join("backups/vault-1.cleis"), b"b").unwrap();
        std::fs::create_dir_all(old.data.join("server")).unwrap();
        std::fs::write(old.data.join("server/server.db"), b"s").unwrap();
        std::fs::write(old.data.join("instance.lock"), b"").unwrap();
        std::fs::write(old.config.join("appearance.json"), b"{}").unwrap();
        let c = crate::sync::SyncConfig {
            place: Some(old.data.join("vault.cleis.remote")),
            device: "d".into(),
            ..Default::default()
        };
        crate::sync::save_config(&old.data.join("vault.cleis"), &c);

        assert_eq!(migrate(&old, &new), Outcome::Moved(6));
        for f in [
            "vault.cleis",
            "vault.cleis.unlock",
            "vault.cleis.remote",
            "backups/vault-1.cleis",
            "appearance.json",
        ] {
            assert!(new.join(f).exists(), "{f}");
        }
        // The hosted server stays where its service may run it; nothing else is left.
        assert!(old.data.join("server/server.db").exists());
        assert!(!old.data.join("vault.cleis").exists());
        assert!(!old.config.exists());
        let c = crate::sync::load_config(&new.join("vault.cleis"));
        assert_eq!(c.place, Some(new.join("vault.cleis.remote")));
        // Once moved, nothing more to do.
        assert_eq!(migrate(&old, &new), Outcome::Nothing);
    }

    #[test]
    fn everything_moved_leaves_no_old_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = layout(dir.path());
        vault_at(&old.data.join("vault.cleis"));
        assert_eq!(migrate(&old, &new), Outcome::Moved(1));
        assert!(!dir.path().join("Roaming/matv-studio").exists());
    }

    #[test]
    fn a_damaged_vault_or_a_clash_moves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = layout(dir.path());
        std::fs::write(old.data.join("vault.cleis"), b"not a database").unwrap();
        assert!(matches!(migrate(&old, &new), Outcome::Kept(_)));
        assert!(old.data.join("vault.cleis").exists());
        assert!(!new.join("vault.cleis").exists());

        let dir = tempfile::tempdir().unwrap();
        let (old, new) = layout(dir.path());
        vault_at(&old.data.join("vault.cleis"));
        std::fs::write(old.data.join("vault.cleis.device"), b"a").unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("vault.cleis.device"), b"b").unwrap();
        assert!(matches!(migrate(&old, &new), Outcome::Kept(_)));
        assert!(old.data.join("vault.cleis").exists());
        assert!(!new.join("vault.cleis").exists());
    }

    #[test]
    fn a_vault_already_in_the_new_folder_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = layout(dir.path());
        vault_at(&old.data.join("vault.cleis"));
        std::fs::create_dir_all(&new).unwrap();
        vault_at(&new.join("vault.cleis"));
        assert_eq!(migrate(&old, &new), Outcome::Nothing);
        assert!(old.data.join("vault.cleis").exists());
    }

    #[test]
    fn a_vault_moved_with_its_files_and_backups() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("data");
        std::fs::create_dir_all(from.join("backups")).unwrap();
        vault_at(&from.join("vault.cleis"));
        std::fs::write(from.join("vault.cleis.device"), b"d").unwrap();
        std::fs::write(from.join("vault.cleis.remote"), b"r").unwrap();
        std::fs::write(from.join("backups/vault-1.cleis"), b"b").unwrap();
        std::fs::write(from.join("appearance.json"), b"{}").unwrap();
        let c = crate::sync::SyncConfig {
            place: Some(from.join("vault.cleis.remote")),
            device: "d".into(),
            ..Default::default()
        };
        crate::sync::save_config(&from.join("vault.cleis"), &c);
        let to = dir.path().join("Documents/Coffre");
        assert_eq!(
            move_vault(&from.join("vault.cleis"), &to),
            Outcome::Moved(5)
        );
        for f in [
            "vault.cleis",
            "vault.cleis.device",
            "vault.cleis.remote",
            "backups/vault-1.cleis",
        ] {
            assert!(to.join(f).exists(), "{f}");
            assert!(!from.join(f).exists(), "{f}");
        }
        assert!(
            from.join("appearance.json").exists(),
            "Cleis' own files stay"
        );
        let c = crate::sync::load_config(&to.join("vault.cleis"));
        assert_eq!(c.place, Some(to.join("vault.cleis.remote")));
        // A clash moves nothing.
        std::fs::create_dir_all(dir.path().join("other")).unwrap();
        std::fs::write(dir.path().join("other/vault.cleis.device"), b"x").unwrap();
        assert!(matches!(
            move_vault(&to.join("vault.cleis"), &dir.path().join("other")),
            Outcome::Kept(_)
        ));
        assert!(to.join("vault.cleis").exists());
    }

    #[test]
    fn a_copy_across_disks_is_compared() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        std::fs::create_dir_all(a.join("sub")).unwrap();
        std::fs::write(a.join("sub/x"), b"x").unwrap();
        copy_tree(&a, &dir.path().join("b")).unwrap();
        assert_eq!(
            sha_file(&a.join("sub/x")).unwrap(),
            sha_file(&dir.path().join("b/sub/x")).unwrap()
        );
    }
}
