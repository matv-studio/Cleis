//! D-303 (Seamline S-15): the Stack of an organization kept on its server only (S-13, D-299).
//!
//! Nothing of such an organization is written on this computer: its Readable folders are
//! written as files in the `Stack` folder of its server (pages in Markdown, tables in CSV,
//! files as they are), by the members' Cleis, in clear inside TLS (Readable folders are not
//! end-to-end encrypted, D-300). What was changed in that folder on the server's machine is
//! taken back by one Cleis (`take`) and merged into the page, the table or the file, as for
//! the folder on this computer (D-296). Encrypted folders never go there.
//!
//! A round: the server's index read, then on the interface's thread what differs (the files'
//! contents read out of the vault there), then on another thread what is written, taken back
//! and removed. A file this Cleis has not planned itself in this run is never removed (another
//! member's Cleis may know a page this one has not received yet).

use crate::app::{CleisApp, Session};
use crate::stack_dir::{Out, hex, plan_where};
use cleis_core::org::{StackEntry, StackFile, StackGet, StackIndex, StackPut, StackRemove};
use cleis_core::{PageId, SpaceId};
use gpui_kit::Context;
use gpui_kit::prelude::*;
use sha2::Digest;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// The server's index read again at most this often (changes made on its machine).
const EVERY: Duration = Duration::from_secs(5);

/// A server that does not keep the Stack (before Seamline 0.5.6): asked again this late.
const OLD_SERVER: Duration = Duration::from_secs(600);

/// The most of the files' bytes sent in one round (the rest at the next).
const ROUND_BYTES: u64 = 64 * 1024 * 1024;

/// A file too big for one request (the server takes 160 MiB of base64).
const MAX_FILE: u64 = 110 * 1024 * 1024;

/// What one organization's Stack is at, between rounds.
#[derive(Default)]
pub struct Remote {
    pub busy: bool,
    /// The server's files, as the last round left them.
    pub index: Option<StackIndex>,
    /// When the index was read.
    pub read: Option<Instant>,
    /// The Library's mark the last round saw.
    pub seen: u64,
    /// Files left for the next round.
    pub more: bool,
    /// Paths this Cleis planned in this run: only those are ever removed.
    pub planned: HashSet<String>,
    /// The server does not keep the Stack: asked again after this.
    pub old_until: Option<Instant>,
    pub error: Option<String>,
    /// The last round found nothing to do, with this index and this Library: the tree is not
    /// made again (every page written in Markdown and hashed, on the interface's thread, each
    /// five seconds; audit of 22/12/2026).
    pub calm: bool,
}

/// What a round sends.
enum Send {
    Text(String),
    File(crate::screens::lib_files::Sealed),
}

/// A round of one organization, made on the interface's thread.
pub struct Round {
    puts: Vec<(String, Send)>,
    takes: Vec<(String, PageId, Kind)>,
    removes: Vec<(String, String)>,
    more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Page,
    Table,
    File,
}

/// What a round brought back.
pub struct Done {
    index: Option<StackIndex>,
    taken: Vec<(PageId, Kind, Vec<u8>)>,
    error: Option<String>,
    old: bool,
}

/// The organizations kept on their server only, with their spaces.
fn volatile_orgs(s: &Session) -> Vec<(String, HashSet<SpaceId>)> {
    crate::org::memberships(&s.vault)
        .into_iter()
        .map(|m| m.key())
        .filter(|k| s.vault.is_volatile_org(k))
        .map(|k| {
            let spaces = s
                .vault
                .org_spaces(&k)
                .unwrap_or_default()
                .into_iter()
                .map(|(sp, _)| sp)
                .collect();
            (k, spaces)
        })
        .collect()
}

/// The tree of one organization's Readable folders.
pub fn plan_of(s: &Session, spaces: &HashSet<SpaceId>) -> Vec<(String, String, Out)> {
    plan_where(s, &|_, space| spaces.contains(&space)).0
}

/// What to do now, from the server's index the last round read.
fn round_of(s: &Session, spaces: &HashSet<SpaceId>, r: &mut Remote) -> Round {
    let index = r.index.clone().unwrap_or_default();
    let on_server: HashMap<&str, &StackEntry> =
        index.files.iter().map(|e| (e.path.as_str(), e)).collect();
    let files: HashSet<PageId> = s
        .library
        .nodes
        .iter()
        .filter(|(_, n)| n.meta.kind == cleis_core::library::NodeKind::File)
        .map(|(id, _)| *id)
        .collect();
    let mut out = Round {
        puts: vec![],
        takes: vec![],
        removes: vec![],
        more: false,
    };
    let mut planned = HashSet::new();
    let mut sent = 0u64;
    for (path, id, what) in plan_of(s, spaces) {
        planned.insert(path.clone());
        let Ok(page) = id.parse().map(PageId) else {
            continue;
        };
        let hash = match &what {
            Out::Text(t) => hex(&sha2::Sha256::digest(t.as_bytes())),
            Out::File(_, h) => h.clone(),
        };
        if let Some(e) = on_server.get(path.as_str()) {
            if e.hash == hash {
                continue;
            }
            // Changed on the server's machine (or put there by hand): taken back first.
            if e.written.as_deref() != Some(e.hash.as_str()) {
                let kind = if files.contains(&page) {
                    Kind::File
                } else if path.ends_with(".md") {
                    Kind::Page
                } else if path.ends_with(".csv") {
                    Kind::Table
                } else {
                    Kind::File
                };
                out.takes.push((path, page, kind));
                continue;
            }
        }
        match what {
            Out::Text(t) => out.puts.push((path, Send::Text(t))),
            Out::File(fid, _) => {
                let size = crate::screens::lib_files::file_of(s, fid)
                    .map(|f| f.1.size)
                    .unwrap_or(0);
                if size > MAX_FILE {
                    continue;
                }
                if sent > 0 && sent + size > ROUND_BYTES {
                    out.more = true;
                    continue;
                }
                if let Ok(sealed) = crate::screens::lib_files::sealed_of(s, fid) {
                    sent += size;
                    out.puts.push((path, Send::File(sealed)));
                }
            }
        }
    }
    // Written by a Cleis, untouched since, no longer in the tree this Cleis planned before.
    for e in &index.files {
        if !planned.contains(&e.path)
            && r.planned.contains(&e.path)
            && e.written.as_deref() == Some(e.hash.as_str())
        {
            out.removes.push((e.path.clone(), e.hash.clone()));
        }
    }
    r.planned
        .retain(|p| planned.contains(p) || on_server.contains_key(p.as_str()));
    r.planned.extend(planned);
    out
}

impl Round {
    fn is_empty(&self) -> bool {
        self.puts.is_empty() && self.takes.is_empty() && self.removes.is_empty()
    }

    /// Sent to the server (any thread); the index read again at the end.
    fn run(self, client: &seamline_net::Client) -> Done {
        let mut done = Done {
            index: None,
            taken: vec![],
            error: None,
            old: false,
        };
        for (path, take_kind) in self.takes.iter().map(|(p, id, k)| (p, (*id, *k))) {
            let q = StackGet {
                path: path.clone(),
                take: true,
            };
            match client.call::<_, StackFile>("/v1/stack/get", &q) {
                Ok(f) if f.taken => done.taken.push((take_kind.0, take_kind.1, f.data)),
                Ok(_) => {}
                Err(e) => done.error = Some(e.to_string()),
            }
        }
        for (path, what) in self.puts {
            let data = match what {
                Send::Text(t) => t.into_bytes(),
                Send::File(sealed) => match crate::screens::lib_files::open_sealed(sealed) {
                    Ok(b) => b,
                    Err(e) => {
                        done.error = Some(e);
                        continue;
                    }
                },
            };
            let q = StackPut { path, data };
            if let Err(e) = client.call::<_, StackEntry>("/v1/stack/put", &q) {
                done.error = Some(e.to_string());
            }
        }
        for (path, hash) in self.removes {
            let q = StackRemove { path, hash };
            if let Err(e) = client.call::<_, bool>("/v1/stack/remove", &q) {
                done.error = Some(e.to_string());
            }
        }
        match client.get::<StackIndex>("/v1/stack/index") {
            Ok(i) => done.index = Some(i),
            Err(e) => {
                done.old = is_old(&e);
                done.error.get_or_insert(e.to_string());
            }
        }
        done
    }
}

/// A server before Seamline 0.5.6 has no such route.
fn is_old(e: &seamline_net::NetError) -> bool {
    matches!(e, seamline_net::NetError::Api(404 | 405, _))
}

impl CleisApp {
    /// Called every second with the Stack's tick: a round for each organization kept on its
    /// server only, when its Library changed or its server's index is due again.
    pub fn stack_org_tick(&mut self, cx: &mut Context<Self>) {
        let (demo, tests) = (self.demo, self.no_shortcuts);
        let Some(s) = self.session() else { return };
        // Never the network in the demo; in the tests only when asked (`stand_in`).
        if demo || (tests && s.stack.stand_in.is_none()) || !s.library.loaded {
            return;
        }
        let mark = crate::stack_dir::mark(s);
        for (key, spaces) in volatile_orgs(s) {
            let Some(s) = self.session() else { return };
            // A locked part of the Library: its tree is not known here now.
            if spaces
                .iter()
                .any(|sp| s.hides("library", *sp) || s.vault.has_unread("page", Some(*sp)))
            {
                continue;
            }
            let r = s.stack.remote.entry(key.clone()).or_default();
            if r.busy || r.old_until.is_some_and(|t| Instant::now() < t) {
                continue;
            }
            let due = r.read.is_none_or(|t| t.elapsed() >= EVERY);
            if !due && r.seen == mark && !r.more {
                continue;
            }
            let calm = r.calm && r.seen == mark && !r.more;
            r.seen = mark;
            // The first round only reads the index (nothing is known of the server yet).
            let round = if r.index.is_some() && !calm {
                let mut r2 = std::mem::take(r);
                let round = round_of(s, &spaces, &mut r2);
                r2.calm = round.is_empty() && !round.more;
                *s.stack.remote.get_mut(&key).expect("kept") = r2;
                round
            } else {
                Round {
                    puts: vec![],
                    takes: vec![],
                    removes: vec![],
                    more: false,
                }
            };
            let Some(conn) = self.in_org(&key, |a| a.org_conn()).flatten() else {
                continue;
            };
            let Some(s) = self.session() else { return };
            let r = s.stack.remote.get_mut(&key).expect("kept");
            r.busy = true;
            r.more = round.more;
            let empty = round.is_empty();
            let client = conn.client.clone();
            let task = cx.background_spawn(async move {
                if empty {
                    let mut d = Done {
                        index: None,
                        taken: vec![],
                        error: None,
                        old: false,
                    };
                    match client.get::<StackIndex>("/v1/stack/index") {
                        Ok(i) => d.index = Some(i),
                        Err(e) => {
                            d.old = is_old(&e);
                            d.error = Some(e.to_string());
                        }
                    }
                    d
                } else {
                    round.run(&client)
                }
            });
            let key2 = key.clone();
            cx.spawn(async move |this, cx| {
                let done = task.await;
                let _ = this.update(cx, |this, cx| {
                    this.stack_org_done(&key2, done, cx);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn stack_org_done(&mut self, key: &str, done: Done, cx: &mut Context<Self>) {
        let Some(s) = self.session() else { return };
        let r = s.stack.remote.entry(key.to_owned()).or_default();
        r.busy = false;
        r.read = Some(Instant::now());
        if done.old {
            r.old_until = Some(Instant::now() + OLD_SERVER);
            r.index = None;
            r.error = None;
            return;
        }
        let fresh = r.index.is_none() && done.index.is_some();
        if let Some(i) = done.index {
            r.calm &= r.index.as_ref() == Some(&i);
            r.index = Some(i);
        }
        r.error = done.error;
        if fresh {
            // The index known: the round itself at the next tick.
            r.seen = 0;
        }
        if done.taken.is_empty() {
            return;
        }
        for (id, kind, data) in done.taken {
            match kind {
                Kind::Page => {
                    self.merge_markdown(id, &String::from_utf8_lossy(&data), cx);
                }
                Kind::Table => self.merge_csv(id, &String::from_utf8_lossy(&data), cx),
                Kind::File => {
                    // Read in pieces from a copy, removed once read (never kept here).
                    let dir = std::env::temp_dir()
                        .join("cleis-taken")
                        .join(std::process::id().to_string());
                    let path = dir.join(id.to_string());
                    if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, &data).is_ok()
                    {
                        self.replace_file_with(id, path, true, cx);
                    }
                }
            }
        }
        if let Some(s) = self.session() {
            if let Some(r) = s.stack.remote.get_mut(key) {
                r.seen = 0;
            }
            s.toast_tone(crate::i18n::tr("Changed outside Cleis: merged"), true);
        }
    }
}
